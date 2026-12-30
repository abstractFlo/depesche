use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use depesche_domain::folder::{Folder, FolderRole};
use depesche_domain::id::FolderId;

use crate::ports::{Event, EventSink, MailSession, MessageStore};
use crate::sync::SyncService;
use crate::view::FolderRemoval;
use crate::{Error, Result};

/// Few enough for the length servers allow a command.
const BATCH: usize = 500;
/// New mail can arrive while a folder is being emptied.
const ATTEMPTS: usize = 3;

/// Changes to the folders themselves. They happen on the server at once, because only it knows all the mail in them.
pub struct FolderService {
    pub messages: Arc<dyn MessageStore>,
    pub sync: Arc<SyncService>,
    pub events: Arc<dyn EventSink>,
}

impl FolderService {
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
