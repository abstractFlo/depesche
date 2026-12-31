//! Keeps the local store and the mail servers the same.
//!
//! Every account has a worker with one connection. It holds no progress of its own: what is missing here is always the
//! difference between the server's UIDs and the stored ones, so a sync that was cut off goes on where it stopped.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use depesche_domain::account::Account;
use depesche_domain::folder::{Folder, FolderRole};
use depesche_domain::id::{AccountId, FolderId, MessageId};
use tokio::sync::Notify;
use tokio::task::{JoinHandle, JoinSet};

use crate::ports::{
    AccountStore, Change, Event, EventSink, FetchedMessage, FlagChange, MailServer, MailSession, MessageFormat, MessageStore, NewMessage, Operation,
    PreferenceStore, SecretStore, Watch,
};
use crate::view::{AccountStatus, SyncState};
use crate::{Error, Result};

/// Few enough that the newest messages show up quickly and little is fetched again after a lost connection.
const FETCH_BATCH: usize = 10;
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);

pub struct SyncPorts {
    pub accounts: Arc<dyn AccountStore>,
    pub messages: Arc<dyn MessageStore>,
    pub preferences: Arc<dyn PreferenceStore>,
    pub secrets: Arc<dyn SecretStore>,
    pub server: Arc<dyn MailServer>,
    pub format: Arc<dyn MessageFormat>,
    pub events: Arc<dyn EventSink>,
}

/// How the rest of the app reaches a worker.
#[derive(Default)]
struct Line {
    call: Notify,
    /// The caller wants all folders looked at, not only its changes sent.
    refresh: AtomicBool,
    state: Mutex<Option<SyncState>>,
}

struct Running {
    line: Arc<Line>,
    task: JoinHandle<()>,
}

pub struct SyncService {
    ports: Arc<SyncPorts>,
    workers: Mutex<HashMap<AccountId, Running>>,
}

impl SyncService {
    pub fn new(ports: SyncPorts) -> Self {
        Self { ports: Arc::new(ports), workers: Mutex::default() }
    }

    pub fn start_all(&self) -> Result<()> {
        for account in self.ports.accounts.accounts()? {
            self.start(account.id);
        }
        Ok(())
    }

    /// Starts the account's worker, or starts it anew with changed settings. Needs a Tokio runtime.
    pub fn start(&self, account: AccountId) {
        let line = Arc::new(Line::default());
        let worker = Arc::new(Worker { account, ports: Arc::clone(&self.ports), line: Arc::clone(&line), synced: AtomicBool::new(false) });
        // one lock for both, or two callers at once would leave a worker nobody can stop
        let mut workers = self.workers();
        if let Some(before) = workers.remove(&account) {
            before.task.abort();
        }
        workers.insert(account, Running { line, task: tokio::spawn(worker.run()) });
    }

    pub fn stop(&self, account: AccountId) {
        if let Some(running) = self.workers().remove(&account) {
            running.task.abort();
        }
    }

    /// Stops the account's worker and gives a connection on which all changes of the user have been made. Whoever takes it
    /// has to `start` the worker again.
    pub async fn take_over(&self, account: AccountId) -> Result<Box<dyn MailSession>> {
        self.stop(account);
        let worker = Worker { account, ports: Arc::clone(&self.ports), line: Arc::default(), synced: AtomicBool::new(false) };
        let mut session = worker.connect(&self.ports.accounts.account(account)?).await?;
        worker.push(&mut *session).await?;
        Ok(session)
    }

    /// Sends the user's changes to the servers.
    pub fn push(&self) {
        for running in self.workers().values() {
            running.line.call.notify_one();
        }
    }

    /// Looks for news in all folders.
    pub fn refresh(&self) {
        for running in self.workers().values() {
            running.line.refresh.store(true, Ordering::Release);
            running.line.call.notify_one();
        }
    }

    pub fn states(&self) -> Vec<AccountStatus> {
        let state_of = |running: &Running| running.line.state.lock().unwrap_or_else(PoisonError::into_inner).clone();
        self.workers().iter().filter_map(|(id, running)| Some(AccountStatus { account_id: *id, state: state_of(running)? })).collect()
    }

    fn workers(&self) -> std::sync::MutexGuard<'_, HashMap<AccountId, Running>> {
        self.workers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Worker {
    account: AccountId,
    ports: Arc<SyncPorts>,
    line: Arc<Line>,
    /// Whether this connection has got through all folders once.
    synced: AtomicBool,
}

impl Worker {
    async fn run(self: Arc<Self>) {
        let mut retry_after = FIRST_RETRY;
        loop {
            let error = self.attempt().await;
            tracing::warn!(account = %self.account, %error, "sync stopped");
            if self.synced.swap(false, Ordering::AcqRel) {
                retry_after = FIRST_RETRY;
            }
            if matches!(error, Error::Network(_)) {
                self.report(SyncState::Offline(error));
                tokio::select! {
                    () = tokio::time::sleep(retry_after) => retry_after = (retry_after * 2).min(LONGEST_RETRY),
                    () = self.line.call.notified() => {}
                }
            } else {
                // trying the same again would fail the same way, and repeated sign-ins lock accounts
                self.report(SyncState::Failed(error));
                self.line.call.notified().await;
            }
        }
    }

    /// Runs in a task of its own, so that a panic ends this attempt and not the worker.
    async fn attempt(self: &Arc<Self>) -> Error {
        // a set ends its tasks when it is dropped, and so when the worker is stopped
        let mut attempt = JoinSet::new();
        let worker = Arc::clone(self);
        attempt.spawn(async move { worker.stay_connected().await });
        match attempt.join_next().await {
            Some(Ok(Err(error))) => error,
            Some(Err(error)) => Error::Internal(error.to_string()),
            None => Error::Internal("the sync did not start".to_owned()),
        }
    }

    async fn stay_connected(&self) -> Result<std::convert::Infallible> {
        self.report(SyncState::Syncing);
        let account = self.ports.accounts.account(self.account)?;
        let mut session = self.connect(&account).await?;
        self.sync_all(&mut *session, &account).await?;
        self.synced.store(true, Ordering::Release);
        loop {
            let interval = Duration::from_secs(u64::from(self.ports.preferences.settings()?.sync_interval_minutes) * 60);
            let folders = self.ports.messages.folders(self.account)?;
            let inbox = folders.iter().find(|folder| folder.role == FolderRole::Inbox).ok_or_else(|| Error::NotFound("the inbox".to_owned()))?;
            let news = session.watch(&inbox.remote_name, &self.line.call, interval).await?;
            self.push(&mut *session).await?;
            if self.line.refresh.swap(false, Ordering::AcqRel) || news == Watch::TimedOut {
                self.sync_all(&mut *session, &account).await?;
            } else if news == Watch::News {
                self.sync_folder(&mut *session, inbox).await?;
            }
        }
    }

    async fn connect(&self, account: &Account) -> Result<Box<dyn MailSession>> {
        let password = self.ports.secrets.password(self.account)?;
        self.ports.server.connect(&account.profile, &password).await
    }

    async fn sync_all(&self, session: &mut dyn MailSession, account: &Account) -> Result<()> {
        self.report(SyncState::Syncing);
        self.ports.messages.save_folders(account.id, &session.folders().await?)?;
        self.ports.events.publish(Event::MailChanged);
        for folder in self.ports.messages.folders(account.id)?.into_iter().filter(|folder| !folder.hidden) {
            self.push(session).await?;
            match self.sync_folder(session, &folder).await {
                // a folder that was just deleted, or that this user may not open
                Err(Error::Refused(reason)) => tracing::warn!(folder = folder.remote_name, reason, "folder skipped"),
                result => result?,
            }
        }
        self.report(SyncState::Idle);
        Ok(())
    }

    async fn sync_folder(&self, session: &mut dyn MailSession, folder: &Folder) -> Result<()> {
        let messages = &self.ports.messages;
        let opened = session.open(&folder.remote_name).await?;
        let known_folder = messages.open_folder(folder.id, opened.uid_validity)?;

        let mut remote = session.uids().await?;
        remote.sort_unstable();
        let on_server: HashSet<u32> = remote.iter().copied().collect();
        let stored: HashSet<u32> = messages.uids(folder.id)?.into_iter().collect();

        let gone: Vec<u32> = stored.difference(&on_server).copied().collect();
        if !gone.is_empty() {
            messages.remove_uids(folder.id, &gone)?;
            self.ports.events.publish(Event::MailChanged);
        }

        let kept: Vec<u32> = stored.intersection(&on_server).copied().collect();
        if let (Some(first), Some(last)) = (kept.iter().min(), kept.iter().max())
            && messages.update_flags(folder.id, &session.flags(*first, *last).await?, !opened.accepts_keywords)?
        {
            self.ports.events.publish(Event::MailChanged);
        }

        let limit = self.ports.preferences.settings()?.messages_per_folder as usize;
        let missing: Vec<u32> = remote.iter().rev().take(limit).filter(|uid| !stored.contains(uid)).copied().collect();
        let mut arrived = Vec::new();
        for batch in missing.chunks(FETCH_BATCH) {
            for fetched in session.fetch(batch).await? {
                let unread = !fetched.flags.seen;
                if let Some(id) = self.store(folder.id, &fetched)?
                    && unread
                {
                    arrived.push(id);
                }
            }
            self.ports.events.publish(Event::MailChanged);
        }
        if known_folder && folder.role == FolderRole::Inbox && !arrived.is_empty() {
            let arrived = arrived.into_iter().map(|id| messages.message(id)).collect::<Result<_>>()?;
            self.ports.events.publish(Event::NewMail(arrived));
        }
        Ok(())
    }

    fn store(&self, folder_id: FolderId, fetched: &FetchedMessage) -> Result<Option<MessageId>> {
        let parsed = self.ports.format.parse(&fetched.source, fetched.received_at);
        self.ports.messages.insert_message(&NewMessage {
            account_id: self.account,
            folder_id,
            uid: Some(fetched.uid),
            flags: &fetched.flags,
            parsed: &parsed,
            source: &fetched.source,
        })
    }

    /// Repeats the user's changes on the server, in the order they were made.
    async fn push(&self, session: &mut dyn MailSession) -> Result<()> {
        for folder in self.ports.messages.due_subscriptions(self.account)? {
            match session.set_subscribed(&folder.remote_name, !folder.hidden).await {
                // what the app shows does not depend on it
                Err(Error::Refused(reason)) => tracing::warn!(folder = folder.remote_name, reason, "subscription not changed"),
                result => result?,
            }
            self.ports.messages.finish_subscription(folder.id, folder.hidden)?;
        }
        for operation in self.ports.messages.pending(self.account)? {
            match self.perform(session, &operation).await {
                // The server will not do it: the next sync brings back what it has instead.
                Err(Error::Refused(reason)) => tracing::warn!(reason, ?operation, "change given up"),
                Err(Error::NotFound(what)) => tracing::warn!(what, ?operation, "change given up"),
                result => result?,
            }
            self.ports.messages.finish(operation.id)?;
        }
        Ok(())
    }

    async fn perform(&self, session: &mut dyn MailSession, operation: &Operation) -> Result<()> {
        let messages = &self.ports.messages;
        let id = operation.message_id;
        if operation.change == Change::Upload {
            return self.upload(session, id).await;
        }
        let Some(location) = messages.remote_location(id)? else {
            return if operation.change == Change::Delete { messages.forget(id) } else { Ok(()) };
        };
        session.open(&location.folder).await?;
        let flag = match operation.change {
            Change::Seen(on) => FlagChange::Seen(on),
            Change::Flagged(on) => FlagChange::Flagged(on),
            Change::Answered => FlagChange::Answered,
            Change::Label { id, on } => {
                let label = self.ports.preferences.labels()?.into_iter().find(|label| label.id == id);
                FlagChange::Keyword { name: label.ok_or_else(|| Error::NotFound("the label".to_owned()))?.keyword, on }
            }
            Change::MoveTo(target) => {
                let folder = messages.folder(target)?;
                if folder.remote_name == location.folder {
                    return Ok(());
                }
                session.move_to(&[location.uid], &folder.remote_name).await?;
                return self.locate(session, id, &folder).await;
            }
            Change::Delete => {
                session.delete(&[location.uid]).await?;
                return messages.forget(id);
            }
            Change::Upload => return Ok(()),
        };
        session.set_flag(location.uid, &flag).await
    }

    async fn upload(&self, session: &mut dyn MailSession, id: MessageId) -> Result<()> {
        let folder = self.ports.messages.folder(self.ports.messages.message(id)?.folder_id)?;
        // an upload whose confirmation got lost must not put a second copy there
        session.open(&folder.remote_name).await?;
        let already_there = match self.ports.messages.message(id)?.envelope.message_id {
            Some(message_id) => session.find(&message_id).await?.is_some(),
            None => false,
        };
        if !already_there {
            session.append(&folder.remote_name, &self.ports.messages.source(id)?).await?;
        }
        self.locate(session, id, &folder).await
    }

    /// Finds the UID a message got in a folder. Without one it is dropped here, and the next sync fetches it anew.
    async fn locate(&self, session: &mut dyn MailSession, id: MessageId, folder: &Folder) -> Result<()> {
        let messages = &self.ports.messages;
        session.open(&folder.remote_name).await?;
        let uid = match messages.message(id)?.envelope.message_id {
            Some(message_id) => session.find(&message_id).await?,
            None => None,
        };
        match uid {
            Some(uid) => messages.set_remote_location(id, folder.id, uid),
            None => messages.forget(id),
        }
    }

    fn report(&self, state: SyncState) {
        *self.line.state.lock().unwrap_or_else(PoisonError::into_inner) = Some(state.clone());
        self.ports.events.publish(Event::SyncState(AccountStatus { account_id: self.account, state }));
    }
}
