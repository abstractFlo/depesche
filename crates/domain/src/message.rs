use serde::{Deserialize, Serialize};

use crate::address::EmailAddress;
use crate::id::{AccountId, FolderId, LabelId, MessageId, ThreadId};

/// The part of a message that comes from its header fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    /// The Message-ID field, without its angle brackets.
    pub message_id: Option<String>,
    /// The messages this one follows, oldest first: References and In-Reply-To.
    pub references: Vec<String>,
    pub from: Option<EmailAddress>,
    pub reply_to: Vec<EmailAddress>,
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
    pub subject: String,
    /// Seconds since 1970.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub date: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    /// Its place among the message's attachments, which is how it is asked for.
    pub index: u32,
    pub name: String,
    pub media_type: String,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: MessageId,
    pub account_id: AccountId,
    pub folder_id: FolderId,
    pub thread_id: ThreadId,
    pub envelope: Envelope,
    pub preview: String,
    pub seen: bool,
    pub flagged: bool,
    pub answered: bool,
    pub label_ids: Vec<LabelId>,
    pub attachments: Vec<Attachment>,
}
