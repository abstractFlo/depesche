use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use depesche_domain::address::EmailAddress;
use depesche_domain::conversation::{Recipients, forward_subject, reply_recipients, reply_subject};
use depesche_domain::draft::{BodyFormat, Draft, DraftContent, DraftOrigin};
use depesche_domain::folder::FolderRole;
use depesche_domain::id::{AccountId, DraftAttachmentId, DraftId, MessageId};
use depesche_domain::message::Message;
use serde::Deserialize;

use crate::folders::FolderService;
use crate::ports::{
    AccountStore, Change, Clock, DraftStore, Event, EventSink, File, Flags, MailSender, MessageFormat, MessageStore, NewMessage, OutgoingMessage,
    PreferenceStore, SecretStore,
};
use crate::sync::SyncService;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ComposeRequest {
    #[serde(rename_all = "camelCase")]
    New { account_id: Option<AccountId>, to: Vec<String> },
    #[serde(rename_all = "camelCase")]
    Reply { message_id: MessageId, everyone: bool },
    #[serde(rename_all = "camelCase")]
    Forward { message_id: MessageId },
}

pub struct ComposeService {
    pub accounts: Arc<dyn AccountStore>,
    pub messages: Arc<dyn MessageStore>,
    pub drafts: Arc<dyn DraftStore>,
    pub preferences: Arc<dyn PreferenceStore>,
    pub secrets: Arc<dyn SecretStore>,
    pub sender: Arc<dyn MailSender>,
    pub format: Arc<dyn MessageFormat>,
    pub clock: Arc<dyn Clock>,
    pub folders: Arc<FolderService>,
    pub sync: Arc<SyncService>,
    pub events: Arc<dyn EventSink>,
    /// The drafts on their way to a server.
    pub sending: Mutex<HashSet<DraftId>>,
}

/// Holds a draft while it is sent.
struct Sending<'a> {
    drafts: &'a Mutex<HashSet<DraftId>>,
    id: DraftId,
}

impl<'a> Sending<'a> {
    fn begin(drafts: &'a Mutex<HashSet<DraftId>>, id: DraftId) -> Option<Self> {
        let is_free = drafts.lock().unwrap_or_else(PoisonError::into_inner).insert(id);
        // lazily: a `Self` made for nothing would release the draft again when it is dropped
        is_free.then(|| Self { drafts, id })
    }
}

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.drafts.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.id);
    }
}

impl ComposeService {
    pub fn drafts(&self) -> Result<Vec<Draft>> {
        self.drafts.drafts()
    }

    pub fn draft(&self, id: DraftId) -> Result<Draft> {
        self.drafts.draft(id)
    }

    pub fn start(&self, request: &ComposeRequest) -> Result<DraftId> {
        let id = match request {
            ComposeRequest::New { account_id, to } => {
                let account = match account_id {
                    Some(id) => *id,
                    None => self.accounts.accounts()?.first().ok_or_else(|| Error::NotFound("the account".to_owned()))?.id,
                };
                let mut content = self.empty_content(account)?;
                content.to = to.clone();
                self.drafts.create_draft(&content, &DraftOrigin::default())?
            }
            ComposeRequest::Reply { message_id, everyone } => self.start_reply(&self.messages.message(*message_id)?, *everyone)?,
            ComposeRequest::Forward { message_id } => self.start_forward(&self.messages.message(*message_id)?)?,
        };
        self.events.publish(Event::DraftsChanged);
        Ok(id)
    }

    pub fn save(&self, id: DraftId, content: &DraftContent) -> Result<()> {
        self.drafts.update_draft(id, content)?;
        self.events.publish(Event::DraftsChanged);
        Ok(())
    }

    pub fn discard(&self, id: DraftId) -> Result<()> {
        self.drafts.delete_draft(id)?;
        self.events.publish(Event::DraftsChanged);
        Ok(())
    }

    pub fn attach(&self, id: DraftId, files: &[File]) -> Result<Draft> {
        for file in files {
            self.drafts.add_attachment(id, file)?;
        }
        self.drafts.draft(id)
    }

    pub fn detach(&self, id: DraftId, attachment: DraftAttachmentId) -> Result<Draft> {
        self.drafts.remove_attachment(id, attachment)?;
        self.drafts.draft(id)
    }

    /// Whether a message is on its way to a server, which ending the app would cut off.
    pub fn is_sending(&self) -> bool {
        !self.sending.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
    }

    /// Sends a draft. It stays a draft until the server has taken the message.
    pub async fn send(&self, id: DraftId) -> Result<()> {
        let _sending = Sending::begin(&self.sending, id).ok_or_else(|| Error::Refused("the message is already being sent".to_owned()))?;
        let draft = self.drafts.draft(id)?;
        let account = self.accounts.account(draft.content.account_id)?;
        let to = parse_all(&draft.content.to)?;
        let cc = parse_all(&draft.content.cc)?;
        let bcc = parse_all(&draft.content.bcc)?;
        let recipients: Vec<_> = to.iter().chain(&cc).chain(&bcc).cloned().collect();
        if recipients.is_empty() {
            return Err(Error::NoRecipient);
        }

        let (html, text) = self.write_body(&draft.content)?;
        let source = self.format.build(&OutgoingMessage {
            from: account.profile.sender(),
            to,
            cc,
            subject: draft.content.subject.clone(),
            html,
            text,
            references: draft.origin.references.clone(),
            files: self.drafts.attachment_files(id)?,
        })?;
        self.sender.send(&account.profile, &self.secrets.password(account.id)?, &recipients, &source).await?;

        // The message is out: from here on nothing may look like a failure, or it would be sent twice.
        if let Err(error) = self.drafts.delete_draft(id) {
            tracing::error!(%error, "a sent draft stayed");
        }
        if let Err(error) = self.file_sent(&draft, &source).await {
            tracing::warn!(%error, "the sent message was not filed");
        }
        self.events.publish(Event::DraftsChanged);
        self.events.publish(Event::MailChanged);
        self.sync.push();
        Ok(())
    }

    /// Puts a copy into the sent folder. Where the provider does so itself, the upload finds that one and adds no second.
    async fn file_sent(&self, draft: &Draft, source: &[u8]) -> Result<()> {
        if let Some(original) = draft.origin.answers {
            self.messages.apply(&[original], &Change::Answered)?;
        }
        let account_id = draft.content.account_id;
        let folder_id = self.folders.for_role(account_id, FolderRole::Sent).await?;
        let parsed = self.format.parse(source, self.clock.now());
        let flags = Flags { seen: true, ..Flags::default() };
        let message = NewMessage { account_id, folder_id, uid: None, flags: &flags, parsed: &parsed, source };
        if let Some(id) = self.messages.insert_message(&message)? {
            self.messages.apply(&[id], &Change::Upload)?;
        }
        Ok(())
    }

    fn empty_content(&self, account: AccountId) -> Result<DraftContent> {
        Ok(DraftContent {
            account_id: account,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: String::new(),
            format: self.preferences.settings()?.compose_format,
            body: String::new(),
            signature_id: self.accounts.account(account)?.profile.signature_id,
            quote: None,
        })
    }

    fn start_reply(&self, original: &Message, everyone: bool) -> Result<DraftId> {
        let own_address = self.accounts.account(original.account_id)?.profile.address;
        let Recipients { to, cc } = reply_recipients(&original.envelope, &own_address, everyone);
        let mut content = self.empty_content(original.account_id)?;
        content.to = to.iter().map(ToString::to_string).collect();
        content.cc = cc.iter().map(ToString::to_string).collect();
        content.subject = reply_subject(&original.envelope.subject);
        if self.preferences.settings()?.quote_original {
            let author = original.envelope.from.as_ref().map_or_else(String::new, |from| self.format.to_html(from.display_name()));
            let heading = format!("Am {} schrieb {author}:", self.clock.describe(original.envelope.date));
            content.quote = Some(format!("<p>{heading}</p><blockquote type=\"cite\">{}</blockquote>", self.quotable(original.id)?));
        }
        self.drafts.create_draft(&content, &DraftOrigin { answers: Some(original.id), references: references_after(original) })
    }

    fn start_forward(&self, original: &Message) -> Result<DraftId> {
        let mut content = self.empty_content(original.account_id)?;
        content.subject = forward_subject(&original.envelope.subject);
        let list = |addresses: &[EmailAddress]| addresses.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        let mut fields = vec![
            ("Von", original.envelope.from.as_ref().map(ToString::to_string).unwrap_or_default()),
            ("Datum", self.clock.describe(original.envelope.date)),
            ("Betreff", original.envelope.subject.clone()),
            ("An", list(&original.envelope.to)),
        ];
        if !original.envelope.cc.is_empty() {
            fields.push(("Cc", list(&original.envelope.cc)));
        }
        let head: Vec<_> = fields.iter().map(|(name, value)| format!("<b>{name}:</b> {}", self.format.to_html(value))).collect();
        content.quote = Some(format!("<p>Weitergeleitete Nachricht</p><p>{}</p>{}", head.join("<br>"), self.quotable(original.id)?));

        let draft = self.drafts.create_draft(&content, &DraftOrigin { answers: None, references: references_after(original) })?;
        let source = self.messages.source(original.id)?;
        for attachment in &original.attachments {
            if let Some(file) = self.format.attachment(&source, attachment.index) {
                self.drafts.add_attachment(draft, &file)?;
            }
        }
        Ok(draft)
    }

    fn quotable(&self, id: MessageId) -> Result<String> {
        Ok(self.format.quote(&self.messages.source(id)?))
    }

    /// Puts body, signature and quote together, as HTML with its text version or as text alone.
    fn write_body(&self, content: &DraftContent) -> Result<(Option<String>, String)> {
        let signature = match content.signature_id {
            Some(id) => self.preferences.signatures()?.into_iter().find(|signature| signature.id == id).map(|signature| signature.html),
            None => None,
        };
        let mut text = match content.format {
            BodyFormat::Html => self.format.to_text(&content.body),
            BodyFormat::Plain => content.body.clone(),
        };
        text.truncate(text.trim_end().len());
        if let Some(signature) = &signature {
            text.push_str("\n\n-- \n");
            text.push_str(self.format.to_text(signature).trim());
        }
        if let Some(quote) = &content.quote {
            text.push_str("\n\n");
            for line in self.format.to_text(quote).trim().lines() {
                text.push_str(if line.starts_with('>') { ">" } else { "> " });
                text.push_str(line);
                text.push('\n');
            }
        }
        let html = (content.format == BodyFormat::Html).then(|| {
            let signature = signature.map(|html| format!("<div class=\"signature\"><p>-- </p>{html}</div>")).unwrap_or_default();
            format!("<div>{}</div>{signature}{}", self.format.sanitize(&content.body), content.quote.as_deref().unwrap_or_default())
        });
        Ok((html, text))
    }
}

fn parse_all(addresses: &[String]) -> Result<Vec<EmailAddress>> {
    addresses.iter().map(|address| EmailAddress::parse(address).map_err(Error::from)).collect()
}

fn references_after(original: &Message) -> Vec<String> {
    original.envelope.references.iter().chain(&original.envelope.message_id).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_on_its_way_only_once() {
        let drafts = Mutex::default();
        let first = Sending::begin(&drafts, DraftId(1));
        assert!(first.is_some());
        assert!(Sending::begin(&drafts, DraftId(1)).is_none());
        assert!(Sending::begin(&drafts, DraftId(2)).is_some());
        // a refused second attempt has not released it
        assert!(Sending::begin(&drafts, DraftId(1)).is_none());
        drop(first);
        assert!(Sending::begin(&drafts, DraftId(1)).is_some());
    }
}
