use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use depesche_domain::folder::{Folder, FolderRole};
use depesche_domain::id::{AccountId, FolderId};
use tokio::sync::Mutex;

use crate::ports::{Event, EventSink, MailSession, MessageStore};
use crate::sync::SyncService;
use crate::view::{FolderChoice, FolderRemoval};
use crate::{Error, Result};

/// Few enough for the length servers allow a command.
const BATCH: usize = 500;
/// New mail can arrive while a folder is being emptied.
const ATTEMPTS: usize = 3;

/// Changes to the folders themselves. They happen on the server at once, because only it knows all the mail in them.
pub struct FolderService {
    messages: Arc<dyn MessageStore>,
    sync: Arc<SyncService>,
    events: Arc<dyn EventSink>,
    /// Held while a folder is created, so that nobody else creates it too.
    creating: Mutex<()>,
}

impl FolderService {
    pub fn new(messages: Arc<dyn MessageStore>, sync: Arc<SyncService>, events: Arc<dyn EventSink>) -> Self {
        Self { messages, sync, events, creating: Mutex::default() }
    }

    /// The folder an account has for something, such as its trash. A new mailbox often has none until a mail program
    /// creates it, so a missing one is created on the server.
    pub async fn for_role(&self, account: AccountId, role: FolderRole) -> Result<FolderId> {
        if let Some(id) = self.with_role(account, role)? {
            return Ok(id);
        }
        let _creating = self.creating.lock().await;
        if let Some(id) = self.with_role(account, role)? {
            return Ok(id);
        }
        let result = self.create_on_server(account, role).await;
        self.sync.start(account);
        self.events.publish(Event::MailChanged);
        result?;
        self.with_role(account, role)?.ok_or_else(|| Error::NotFound(format!("the {role:?} folder")))
    }

    fn with_role(&self, account: AccountId, role: FolderRole) -> Result<Option<FolderId>> {
        let folders = self.messages.folders(account)?;
        let find = |role| folders.iter().find(|folder| folder.role == role).map(|folder| folder.id);
        // Gmail has no archive: what leaves the inbox stays in "All Mail"
        Ok(find(role).or_else(|| if role == FolderRole::Archive { find(FolderRole::All) } else { None }))
    }

    async fn create_on_server(&self, account: AccountId, role: FolderRole) -> Result<()> {
        let mut session = self.sync.take_over(account).await?;
        // another program may have created it since the last sync
        self.messages.save_folders(account, &session.folders().await?)?;
        if self.with_role(account, role)?.is_some() {
            return Ok(());
        }
        let name = role.new_name().ok_or_else(|| Error::NotFound(format!("the {role:?} folder")))?;
        let [first, second] = places_for(name, &self.messages.folders(account)?);
        match session.create_folder(&first).await {
            Err(Error::Refused(_)) => session.create_folder(&second).await?,
            result => result?,
        }
        self.messages.save_folders(account, &session.folders().await?)
    }

    /// All folders of an account, hidden ones too.
    pub fn choices(&self, account: AccountId) -> Result<Vec<FolderChoice>> {
        let folders = self.messages.folders(account)?;
        Ok(folders.into_iter().map(|folder| FolderChoice { can_be_hidden: folder.role.can_be_hidden(), folder }).collect())
    }

    /// Shows a folder with those it sits in, or hides it with its subfolders, so that none is shown without its place.
    pub fn show(&self, id: FolderId, shown: bool) -> Result<()> {
        let folder = self.messages.folder(id)?;
        let mut affected = self.messages.folders(folder.account_id)?;
        affected.retain(|other| {
            let belongs = other.id == id || if shown { other.contains(&folder) } else { folder.contains(other) };
            belongs && other.hidden == shown && other.role.can_be_hidden()
        });
        self.messages.set_hidden(&affected.iter().map(|folder| folder.id).collect::<Vec<_>>(), !shown)?;
        self.events.publish(Event::MailChanged);
        // a folder that is shown again has missed everything since
        if shown {
            self.sync.refresh()
        } else {
            self.sync.push()
        }
        Ok(())
    }

    /// What goes when a folder is deleted.
    pub fn removal(&self, id: FolderId) -> Result<FolderRemoval> {
        let folder = self.messages.folder(id)?;
        let mut folders = self.messages.folders(folder.account_id)?;
        folders.retain(|other| other.id == id || folder.contains(other));
        if let Some(needed) = folders.iter().find(|folder| folder.role != FolderRole::Other) {
            return Err(Error::FolderNeeded(needed.name.clone()));
        }
        folders.sort_by_key(|other| other.id != id);
        Ok(FolderRemoval { messages: folders.iter().map(|folder| folder.total).sum(), folders })
    }

    /// Removes all mail in the trash or the junk folder for good, older mail that only the server has too.
    pub async fn clear(&self, id: FolderId) -> Result<()> {
        let folder = self.messages.folder(id)?;
        if !folder.role.is_discarded() {
            return Err(Error::Refused("only the trash and the junk folder can be emptied".to_owned()));
        }
        let result = self.clear_on_server(&folder).await;
        self.sync.start(folder.account_id);
        self.events.publish(Event::MailChanged);
        result
    }

    async fn clear_on_server(&self, folder: &Folder) -> Result<()> {
        let mut session = self.sync.take_over(folder.account_id).await?;
        let opened = session.open(&folder.remote_name).await?;
        self.messages.open_folder(folder.id, opened.uid_validity)?;
        for batch in session.uids().await?.chunks(BATCH) {
            session.delete(batch).await?;
            self.messages.remove_uids(folder.id, batch)?;
        }
        Ok(())
    }

    /// Deletes a folder with its subfolders and moves the mail in them to `destination`. Without one they must be empty.
    pub async fn delete(&self, id: FolderId, destination: Option<FolderId>) -> Result<()> {
        let expected = self.removal(id)?.folders;
        let account = expected[0].account_id;
        let result = self.delete_on_server(&expected, destination).await;
        // it looks at all folders first, so that the app shows what the server has now, whatever happened
        self.sync.start(account);
        self.events.publish(Event::MailChanged);
        result
    }

    async fn delete_on_server(&self, expected: &[Folder], destination: Option<FolderId>) -> Result<()> {
        let Folder { id, account_id: account, .. } = expected[0];
        let mut session = self.sync.take_over(account).await?;

        self.messages.save_folders(account, &session.folders().await?)?;
        let mut doomed = self.removal(id)?.folders;
        let destination = destination.map(|id| self.messages.folder(id)).transpose()?;
        let is_as_expected = doomed.iter().map(|folder| folder.id).eq(expected.iter().map(|folder| folder.id));
        let is_reachable = destination.as_ref().is_none_or(|to| to.account_id == account && doomed.iter().all(|folder| folder.id != to.id));
        if !is_as_expected || !is_reachable {
            return Err(Error::FolderChanged);
        }

        let folders = self.messages.folders(account)?;
        let inbox = folders.iter().find(|folder| folder.role == FolderRole::Inbox).ok_or_else(|| Error::NotFound("the inbox".to_owned()))?;
        // the innermost first: servers keep a folder that still has others in it
        doomed.sort_by_key(|folder| Reverse(folder.remote_name.len()));
        for folder in &doomed {
            self.empty(&mut *session, folder, destination.as_ref()).await?;
            // some servers do not delete the folder that is open
            session.open(&inbox.remote_name).await?;
            session.delete_folder(&folder.remote_name).await?;
        }
        self.messages.save_folders(account, &session.folders().await?)
    }

    /// Returns only once the server has said that nothing is left in the folder.
    async fn empty(&self, session: &mut dyn MailSession, folder: &Folder, destination: Option<&Folder>) -> Result<()> {
        for _ in 0..ATTEMPTS {
            session.open(&folder.remote_name).await?;
            if session.uids().await?.is_empty() {
                return Ok(());
            }
            self.move_all(session, folder, destination.ok_or(Error::FolderChanged)?).await?;
        }
        Err(Error::FolderChanged)
    }

    async fn move_all(&self, session: &mut dyn MailSession, from: &Folder, to: &Folder) -> Result<()> {
        session.open(&to.remote_name).await?;
        let before: HashSet<u32> = session.uids().await?.into_iter().collect();
        session.open(&from.remote_name).await?;
        for batch in session.uids().await?.chunks(BATCH) {
            session.move_to(batch, &to.remote_name).await?;
        }

        // what is known here keeps its labels, which not every server stores
        session.open(&to.remote_name).await?;
        let mut arrived = session.uids().await?;
        arrived.retain(|uid| !before.contains(uid));
        for batch in arrived.chunks(BATCH) {
            self.messages.relocate(from.id, to.id, &session.message_ids(batch).await?)?;
        }
        Ok(())
    }
}

/// Where a new folder can go, the likelier place first: some servers want every folder below the inbox, others none.
fn places_for(name: &str, folders: &[Folder]) -> [String; 2] {
    let inbox = folders.iter().find(|folder| folder.role == FolderRole::Inbox);
    let delimiter = inbox.and_then(|inbox| inbox.delimiter.as_deref()).unwrap_or(".");
    let below = format!("INBOX{delimiter}");
    let mut others = folders.iter().filter(|folder| folder.role != FolderRole::Inbox).peekable();
    let is_below = others.peek().is_some() && others.all(|folder| folder.remote_name.starts_with(&below));
    let (top, nested) = (name.to_owned(), format!("{below}{name}"));
    if is_below { [nested, top] } else { [top, nested] }
}
