use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

use depesche_domain::conversation::without_copies;
use depesche_domain::folder::FolderRole;
use depesche_domain::id::{AccountId, FolderId, LabelId, MessageId};
use depesche_domain::message::Message;

use crate::ports::{Change, Event, EventSink, File, MessageFormat, MessageStore, PreferenceStore};
use crate::sync::SyncService;
use crate::view::{ConversationQuery, ConversationSummary, MessageBody, Navigation};
use crate::{Error, Result};

/// Reading and filing messages.
pub struct MailService {
    pub messages: Arc<dyn MessageStore>,
    pub preferences: Arc<dyn PreferenceStore>,
    pub format: Arc<dyn MessageFormat>,
    pub sync: Arc<SyncService>,
    pub events: Arc<dyn EventSink>,
}

impl MailService {
    pub fn navigation(&self) -> Result<Navigation> {
        self.messages.navigation()
    }

    pub fn conversations(&self, query: &ConversationQuery) -> Result<Vec<ConversationSummary>> {
        self.messages.conversations(query, self.preferences.settings()?.group_conversations)
    }

    /// The conversation around a message, oldest first. Discarded messages stay out unless it is one itself.
    pub fn conversation(&self, id: MessageId) -> Result<Vec<Message>> {
        let anchor = self.messages.message(id)?;
        if !self.preferences.settings()?.group_conversations {
            return Ok(vec![anchor]);
        }
        let discarded: Vec<FolderId> =
            self.messages.folders(anchor.account_id)?.into_iter().filter(|folder| folder.role.is_discarded()).map(|folder| folder.id).collect();
        let mut messages = self.messages.thread(anchor.thread_id)?;
        messages.retain(|message| message.folder_id == anchor.folder_id || !discarded.contains(&message.folder_id));
        // of several copies, the one in the folder at hand is the one to act on
        messages.sort_by_key(|message| message.folder_id != anchor.folder_id);
        let hashes = RandomState::new();
        let mut messages = without_copies(messages, |message| Ok::<_, Error>(hashes.hash_one(body_of(&self.messages.source(message.id)?))))?;
        messages.sort_by_key(|message| (message.envelope.date, message.id));
        Ok(messages)
    }

    pub fn body(&self, id: MessageId) -> Result<MessageBody> {
        Ok(self.format.body(&self.messages.source(id)?))
    }

    pub fn attachment(&self, id: MessageId, index: u32) -> Result<File> {
        self.format.attachment(&self.messages.source(id)?, index).ok_or_else(|| Error::NotFound("the attachment".to_owned()))
    }

    pub fn source(&self, id: MessageId) -> Result<Vec<u8>> {
        self.messages.source(id)
    }

    pub fn set_seen(&self, messages: &[MessageId], seen: bool) -> Result<()> {
        self.change(messages, &Change::Seen(seen))
    }

    pub fn set_flagged(&self, messages: &[MessageId], flagged: bool) -> Result<()> {
        self.change(messages, &Change::Flagged(flagged))
    }

    pub fn set_label(&self, messages: &[MessageId], label: LabelId, on: bool) -> Result<()> {
        self.change(messages, &Change::Label { id: label, on })
    }

    pub fn move_to(&self, messages: &[MessageId], folder: FolderId) -> Result<()> {
        let account = self.messages.folder(folder)?.account_id;
        for id in messages {
            if self.messages.message(*id)?.account_id != account {
                return Err(Error::Refused("messages cannot move to another account yet".to_owned()));
            }
        }
        self.change(messages, &Change::MoveTo(folder))
    }

    /// Moves messages to the folder their account has for this, such as its archive.
    pub fn move_to_role(&self, messages: &[MessageId], role: FolderRole) -> Result<()> {
        for (account, messages) in self.by_account(messages)? {
            let folder = self.folder_for(account, role)?.ok_or_else(|| Error::NotFound(format!("the {role:?} folder")))?;
            self.change(&messages, &Change::MoveTo(folder))?;
        }
        Ok(())
    }

    /// Moves messages to the trash, and removes those for good that are in it already.
    pub fn delete(&self, messages: &[MessageId]) -> Result<()> {
        for (account, messages) in self.by_account(messages)? {
            let trash = self.folder_for(account, FolderRole::Trash)?.ok_or_else(|| Error::NotFound("the trash folder".to_owned()))?;
            let mut discarded = Vec::new();
            let mut kept = Vec::new();
            for id in messages {
                if self.messages.message(id)?.folder_id == trash { discarded.push(id) } else { kept.push(id) }
            }
            self.change(&discarded, &Change::Delete)?;
            self.change(&kept, &Change::MoveTo(trash))?;
        }
        Ok(())
    }

    fn change(&self, messages: &[MessageId], change: &Change) -> Result<()> {
        if messages.is_empty() {
            return Ok(());
        }
        self.messages.apply(messages, change)?;
        self.events.publish(Event::MailChanged);
        self.sync.push();
        Ok(())
    }

    fn by_account(&self, messages: &[MessageId]) -> Result<BTreeMap<AccountId, Vec<MessageId>>> {
        let mut accounts = BTreeMap::<_, Vec<_>>::new();
        for id in messages {
            accounts.entry(self.messages.message(*id)?.account_id).or_default().push(*id);
        }
        Ok(accounts)
    }

    fn folder_for(&self, account: AccountId, role: FolderRole) -> Result<Option<FolderId>> {
        Ok(self.messages.folders(account)?.into_iter().find(|folder| folder.role == role).map(|folder| folder.id))
    }
}

/// A message without its header, which every server on the way adds to. The first empty line ends it, however it is written.
fn body_of(source: &[u8]) -> &[u8] {
    let is_end = |at: &usize| source[*at..].starts_with(b"\n\r\n") || source[*at..].starts_with(b"\n\n");
    (0..source.len()).find(is_end).map_or(source, |end| &source[end..])
}
