//! What the UI asks for and gets.

use depesche_domain::folder::Folder;
use depesche_domain::id::{AccountId, FolderId, LabelId, MessageId, ThreadId};
use depesche_domain::message::Message;
use serde::{Deserialize, Serialize};

/// Which messages a list shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", tag = "kind", content = "id")]
pub enum MailView {
    /// The inboxes of all accounts together.
    Inbox,
    Flagged,
    Folder(FolderId),
    Label(LabelId),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ConversationQuery {
    pub view: MailView,
    pub search: String,
    pub unread_only: bool,
    pub limit: u32,
}

/// A row of the list: the newest message the view holds of a conversation, and what the rest adds up to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub thread_id: ThreadId,
    pub latest: Message,
    /// The messages of the conversation in this view, which actions on the row apply to.
    pub message_ids: Vec<MessageId>,
    /// All messages of the conversation, answers in other folders included.
    pub message_count: u32,
    pub unread: bool,
    pub flagged: bool,
    pub has_attachments: bool,
    pub label_ids: Vec<LabelId>,
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Navigation {
    pub folders: Vec<Folder>,
    pub inbox_unread: u32,
    pub flagged: u32,
    pub label_unread: Vec<(LabelId, u32)>,
    pub drafts: u32,
}

/// A folder in the list where the user picks those to see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FolderChoice {
    pub folder: Folder,
    pub can_be_hidden: bool,
}

/// What goes when a folder is deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FolderRemoval {
    /// The folder itself, then its subfolders.
    pub folders: Vec<Folder>,
    /// How much mail is known to be in them. The server can have more.
    pub messages: u32,
}

/// A message's content, safe to show: scripts and forms are gone, inline pictures are part of the HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct MessageBody {
    pub html: Option<String>,
    pub text: String,
    pub has_remote_images: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", tag = "kind", content = "error")]
pub enum SyncState {
    Syncing,
    Idle,
    /// Tries again by itself.
    Offline(crate::Error),
    /// Waits for the user, such as for a new password.
    Failed(crate::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    pub account_id: AccountId,
    pub state: SyncState,
}

/// A newer version of the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    /// What changes with it: its section of CHANGELOG.md.
    pub notes: String,
}
