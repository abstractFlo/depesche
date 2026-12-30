use serde::{Deserialize, Serialize};

use crate::id::{AccountId, DraftAttachmentId, DraftId, MessageId, SignatureId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum BodyFormat {
    Html,
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DraftAttachment {
    pub id: DraftAttachmentId,
    pub name: String,
    pub size: u32,
}

/// What the user edits while writing. Recipients stay as typed until the message is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DraftContent {
    pub account_id: AccountId,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub format: BodyFormat,
    /// HTML or plain text, as `format` says.
    pub body: String,
    pub signature_id: Option<SignatureId>,
    /// The message answered or forwarded, kept apart from the body so that its layout survives.
    pub quote: Option<String>,
}

/// How a draft continues an earlier message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DraftOrigin {
    pub answers: Option<MessageId>,
    /// Message-IDs for the References field, oldest first.
    pub references: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: DraftId,
    pub content: DraftContent,
    pub origin: DraftOrigin,
    pub attachments: Vec<DraftAttachment>,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub updated_at: i64,
}

impl DraftContent {
    pub fn is_empty(&self) -> bool {
        self.to.is_empty() && self.cc.is_empty() && self.bcc.is_empty() && self.subject.trim().is_empty() && self.body.trim().is_empty()
    }
}
