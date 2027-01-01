//! What the use cases need from the outside. Adapters implement these traits.

use std::time::Duration;

use async_trait::async_trait;
use depesche_domain::account::{Account, AccountProfile};
use depesche_domain::address::EmailAddress;
use depesche_domain::draft::{Draft, DraftContent, DraftOrigin};
use depesche_domain::folder::{Folder, FolderRole};
use depesche_domain::id::{AccountId, DraftAttachmentId, DraftId, FolderId, LabelId, MessageId, OperationId, SignatureId, ThreadId};
use depesche_domain::label::Label;
use depesche_domain::message::{Attachment, Envelope, Message};
use depesche_domain::settings::Settings;
use depesche_domain::signature::Signature;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::Result;
use crate::view::{AccountStatus, ConversationQuery, ConversationSummary, MessageBody, Navigation};

// ---- the local store ----

pub trait AccountStore: Send + Sync {
    fn accounts(&self) -> Result<Vec<Account>>;
    fn account(&self, id: AccountId) -> Result<Account>;
    fn create_account(&self, profile: &AccountProfile) -> Result<AccountId>;
    fn update_account(&self, account: &Account) -> Result<()>;
    /// Removes the account with everything that belongs to it.
    fn delete_account(&self, id: AccountId) -> Result<()>;
}

/// A change the user made, applied here at once and on the server as soon as it can be reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Seen(bool),
    Flagged(bool),
    Answered,
    Label {
        id: LabelId,
        on: bool,
    },
    MoveTo(FolderId),
    /// Removes the message for good.
    Delete,
    /// Puts a message that exists only here, such as one just sent, into its folder on the server.
    Upload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub id: OperationId,
    pub message_id: MessageId,
    pub change: Change,
}

/// Where the server has a message, which a pending move can make differ from where the app shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteLocation {
    pub folder: String,
    pub uid: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    pub seen: bool,
    pub flagged: bool,
    pub answered: bool,
    pub keywords: Vec<String>,
}

pub struct NewMessage<'a> {
    pub account_id: AccountId,
    pub folder_id: FolderId,
    /// `None` for a message the server does not have yet.
    pub uid: Option<u32>,
    pub flags: &'a Flags,
    pub parsed: &'a ParsedMessage,
    pub source: &'a [u8],
}

pub trait MessageStore: Send + Sync {
    fn navigation(&self) -> Result<Navigation>;
    fn folders(&self, account: AccountId) -> Result<Vec<Folder>>;
    fn folder(&self, id: FolderId) -> Result<Folder>;
    /// Makes the account's folders those of the server. Those the user has hidden stay hidden, unless the app needs them now.
    fn save_folders(&self, account: AccountId, folders: &[RemoteFolder]) -> Result<()>;
    /// Shows or hides folders and queues their subscription for the server, both or neither.
    fn set_hidden(&self, folders: &[FolderId], hidden: bool) -> Result<()>;
    /// The folders whose subscription the server still has to change.
    fn due_subscriptions(&self, account: AccountId) -> Result<Vec<Folder>>;
    /// Notes what the server was told. It stays due when the user has changed it again meanwhile.
    fn finish_subscription(&self, folder: FolderId, hidden: bool) -> Result<()>;
    /// Notes the folder's UIDVALIDITY and forgets its messages when it changed. True when the folder was synced before.
    fn open_folder(&self, folder: FolderId, uid_validity: u32) -> Result<bool>;

    fn uids(&self, folder: FolderId) -> Result<Vec<u32>>;
    /// Adds a message and joins the conversations it links; `None` when it is already there.
    fn insert_message(&self, message: &NewMessage<'_>) -> Result<Option<MessageId>>;
    fn remove_uids(&self, folder: FolderId, uids: &[u32]) -> Result<()>;
    /// Takes over the server's flags, except where a change of the user is still on its way. True when something changed.
    /// With `keep_labels` the server cannot store keywords, so the labels here stay.
    fn update_flags(&self, folder: FolderId, flags: &[(u32, Flags)], keep_labels: bool) -> Result<bool>;

    fn conversations(&self, query: &ConversationQuery, grouped: bool) -> Result<Vec<ConversationSummary>>;
    fn message(&self, id: MessageId) -> Result<Message>;
    /// All messages of a conversation, oldest first.
    fn thread(&self, id: ThreadId) -> Result<Vec<Message>>;
    fn source(&self, id: MessageId) -> Result<Vec<u8>>;

    /// Applies a change and queues it for the server, both or neither.
    fn apply(&self, messages: &[MessageId], change: &Change) -> Result<()>;
    fn pending(&self, account: AccountId) -> Result<Vec<Operation>>;
    fn remote_location(&self, message: MessageId) -> Result<Option<RemoteLocation>>;
    fn set_remote_location(&self, message: MessageId, folder: FolderId, uid: u32) -> Result<()>;
    /// Notes that the server moved messages, given by UID and Message-ID, from one folder to another.
    fn relocate(&self, from: FolderId, to: FolderId, messages: &[(u32, String)]) -> Result<()>;
    fn finish(&self, operation: OperationId) -> Result<()>;
    /// Removes a message from the store only.
    fn forget(&self, message: MessageId) -> Result<()>;
}

pub trait DraftStore: Send + Sync {
    fn drafts(&self) -> Result<Vec<Draft>>;
    fn draft(&self, id: DraftId) -> Result<Draft>;
    fn create_draft(&self, content: &DraftContent, origin: &DraftOrigin) -> Result<DraftId>;
    fn update_draft(&self, id: DraftId, content: &DraftContent) -> Result<()>;
    fn delete_draft(&self, id: DraftId) -> Result<()>;
    fn add_attachment(&self, draft: DraftId, file: &File) -> Result<()>;
    fn remove_attachment(&self, draft: DraftId, id: DraftAttachmentId) -> Result<()>;
    fn attachment_files(&self, draft: DraftId) -> Result<Vec<File>>;
}

pub trait PreferenceStore: Send + Sync {
    fn settings(&self) -> Result<Settings>;
    fn save_settings(&self, settings: &Settings) -> Result<()>;
    fn labels(&self) -> Result<Vec<Label>>;
    fn create_label(&self, name: &str, color: &str, keyword: &str) -> Result<LabelId>;
    fn update_label(&self, label: &Label) -> Result<()>;
    fn delete_label(&self, id: LabelId) -> Result<()>;
    fn signatures(&self) -> Result<Vec<Signature>>;
    fn create_signature(&self, name: &str, html: &str) -> Result<SignatureId>;
    fn update_signature(&self, signature: &Signature) -> Result<()>;
    fn delete_signature(&self, id: SignatureId) -> Result<()>;
}

/// Passwords, kept by the operating system.
pub trait SecretStore: Send + Sync {
    fn password(&self, account: AccountId) -> Result<String>;
    fn set_password(&self, account: AccountId, password: &str) -> Result<()>;
    fn delete_password(&self, account: AccountId) -> Result<()>;
}

// ---- the mail servers ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFolder {
    pub remote_name: String,
    pub delimiter: Option<String>,
    pub name: String,
    pub depth: u32,
    pub role: FolderRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenedFolder {
    pub uid_validity: u32,
    /// Whether the server stores labels.
    pub accepts_keywords: bool,
}

#[derive(Debug, Clone)]
pub struct FetchedMessage {
    pub uid: u32,
    pub flags: Flags,
    /// When the server received it, for messages without a usable date.
    pub received_at: i64,
    pub source: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagChange {
    Seen(bool),
    Flagged(bool),
    Answered,
    Keyword { name: String, on: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watch {
    /// The server reported news in the inbox.
    News,
    /// Somebody called for the connection.
    Called,
    TimedOut,
}

#[async_trait]
pub trait MailServer: Send + Sync {
    async fn connect(&self, account: &AccountProfile, password: &str) -> Result<Box<dyn MailSession>>;
}

/// A signed-in connection. Methods on messages work in the folder opened last.
#[async_trait]
pub trait MailSession: Send {
    async fn folders(&mut self) -> Result<Vec<RemoteFolder>>;
    async fn open(&mut self, folder: &str) -> Result<OpenedFolder>;
    async fn create_folder(&mut self, folder: &str) -> Result<()>;
    /// Says whether other mail programs should show the folder.
    async fn set_subscribed(&mut self, folder: &str, on: bool) -> Result<()>;
    async fn delete_folder(&mut self, folder: &str) -> Result<()>;
    async fn uids(&mut self) -> Result<Vec<u32>>;
    /// The Message-IDs of those messages that have one.
    async fn message_ids(&mut self, uids: &[u32]) -> Result<Vec<(u32, String)>>;
    async fn fetch(&mut self, uids: &[u32]) -> Result<Vec<FetchedMessage>>;
    /// The flags of all messages from `first` to `last`.
    async fn flags(&mut self, first: u32, last: u32) -> Result<Vec<(u32, Flags)>>;
    async fn set_flag(&mut self, uid: u32, change: &FlagChange) -> Result<()>;
    async fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<()>;
    /// Removes messages for good.
    async fn delete(&mut self, uids: &[u32]) -> Result<()>;
    async fn append(&mut self, folder: &str, source: &[u8]) -> Result<()>;
    async fn find(&mut self, message_id: &str) -> Result<Option<u32>>;
    /// Waits in the inbox for news, a call or the end of the time.
    async fn watch(&mut self, inbox: &str, call: &Notify, timeout: Duration) -> Result<Watch>;
}

#[async_trait]
pub trait MailSender: Send + Sync {
    /// Signs in without sending anything.
    async fn check(&self, account: &AccountProfile, password: &str) -> Result<()>;
    async fn send(&self, account: &AccountProfile, password: &str, recipients: &[EmailAddress], source: &[u8]) -> Result<()>;
}

// ---- the message format ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub media_type: String,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedMessage {
    pub envelope: Envelope,
    pub preview: String,
    /// The whole text, for the search.
    pub text: String,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone)]
pub struct OutgoingMessage {
    pub from: EmailAddress,
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub subject: String,
    pub html: Option<String>,
    pub text: String,
    pub references: Vec<String>,
    pub files: Vec<File>,
}

pub trait MessageFormat: Send + Sync {
    /// Always finds something to show, however broken the message is.
    fn parse(&self, source: &[u8], received_at: i64) -> ParsedMessage;
    fn body(&self, source: &[u8]) -> MessageBody;
    /// The message as HTML to stand below an answer, without anything that could change the looks of the answer itself.
    fn quote(&self, source: &[u8]) -> String;
    fn attachment(&self, source: &[u8], index: u32) -> Option<File>;
    fn build(&self, message: &OutgoingMessage) -> Result<Vec<u8>>;
    fn sanitize(&self, html: &str) -> String;
    fn to_text(&self, html: &str) -> String;
    fn to_html(&self, text: &str) -> String;
}

// ---- the rest of the world ----

pub trait Clock: Send + Sync {
    fn now(&self) -> i64;
    /// The time in the user's time zone, for the line above a quoted message.
    fn describe(&self, timestamp: i64) -> String;
}

#[derive(Debug, Clone)]
pub enum Event {
    AccountsChanged,
    MailChanged,
    DraftsChanged,
    PreferencesChanged,
    SyncState(AccountStatus),
    /// Unread mail that arrived in an inbox since the last look.
    NewMail(Vec<Message>),
}

pub trait EventSink: Send + Sync {
    fn publish(&self, event: Event);
}
