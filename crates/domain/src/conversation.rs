//! Rules for what belongs together and who gets an answer.

use std::collections::{HashMap, HashSet};

use crate::address::EmailAddress;
use crate::message::{Envelope, Message};

/// A message can lie in several folders (sent to oneself, Gmail's "All Mail"); a conversation shows it once.
/// Expects the copies to prefer first.
///
/// The sender chooses the Message-ID, so it alone does not make a copy, or a forged message could hide the real one. `content`
/// stands for what a message says, and is asked for only where an ID occurs more than once.
pub fn without_copies<E>(messages: Vec<Message>, content: impl Fn(&Message) -> Result<u64, E>) -> Result<Vec<Message>, E> {
    let mut uses = HashMap::new();
    for id in messages.iter().filter_map(|message| message.envelope.message_id.clone()) {
        *uses.entry(id).or_insert(0) += 1;
    }
    let mut known = HashSet::new();
    let mut kept = Vec::new();
    for message in messages {
        let is_alone = message.envelope.message_id.as_ref().is_none_or(|id| uses[id] == 1);
        if is_alone || known.insert((message.envelope.clone(), content(&message)?)) {
            kept.push(message);
        }
    }
    Ok(kept)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recipients {
    pub to: Vec<EmailAddress>,
    pub cc: Vec<EmailAddress>,
}

/// Who an answer goes to. Answering one's own message continues it, so it goes to the same people again.
pub fn reply_recipients(original: &Envelope, own_address: &str, everyone: bool) -> Recipients {
    let is_own = |address: &EmailAddress| address.is_same_mailbox(own_address);
    let sender: Vec<_> = if original.reply_to.is_empty() { original.from.iter().cloned().collect() } else { original.reply_to.clone() };

    if original.from.as_ref().is_some_and(is_own) {
        return Recipients { to: original.to.clone(), cc: if everyone { original.cc.clone() } else { Vec::new() } };
    }
    if !everyone {
        return Recipients { to: sender, cc: Vec::new() };
    }
    let mut seen: HashSet<String> = sender.iter().map(|address| address.address.to_lowercase()).collect();
    let mut others = |list: &[EmailAddress]| -> Vec<EmailAddress> {
        list.iter().filter(|address| !is_own(address) && seen.insert(address.address.to_lowercase())).cloned().collect()
    };
    let mut to = sender;
    to.extend(others(&original.to));
    Recipients { to, cc: others(&original.cc) }
}

const REPLY_PREFIXES: &[&str] = &["re:", "aw:", "antw:"];
const FORWARD_PREFIXES: &[&str] = &["fwd:", "fw:", "wg:"];

pub fn reply_subject(subject: &str) -> String {
    prefixed(subject, "Re: ", REPLY_PREFIXES)
}

pub fn forward_subject(subject: &str) -> String {
    prefixed(subject, "Fwd: ", FORWARD_PREFIXES)
}

fn prefixed(subject: &str, prefix: &str, known: &[&str]) -> String {
    let lower = subject.trim().to_lowercase();
    if known.iter().any(|known| lower.starts_with(known)) { subject.trim().to_owned() } else { format!("{prefix}{}", subject.trim()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{AccountId, FolderId, MessageId, ThreadId};

    fn addresses(list: &[&str]) -> Vec<EmailAddress> {
        list.iter().map(|address| EmailAddress::new(None, address)).collect()
    }

    fn envelope(from: &str, to: &[&str], cc: &[&str]) -> Envelope {
        Envelope { from: Some(EmailAddress::new(None, from)), to: addresses(to), cc: addresses(cc), ..Envelope::default() }
    }

    #[test]
    fn a_forged_message_id_hides_nothing() {
        let message = |id: i64, from: &str| Message {
            id: MessageId(id),
            account_id: AccountId(1),
            folder_id: FolderId(id),
            thread_id: ThreadId(1),
            envelope: Envelope { message_id: Some("a".into()), ..envelope(from, &[], &[]) },
            preview: String::new(),
            seen: false,
            flagged: false,
            answered: false,
            label_ids: Vec::new(),
            attachments: Vec::new(),
        };
        let shown = |contents: [u64; 2], from: [&str; 2]| {
            let messages = vec![message(0, from[0]), message(1, from[1])];
            without_copies(messages, |message| Ok::<_, ()>(contents[usize::try_from(message.id.0).unwrap()])).unwrap().len()
        };
        assert_eq!(shown([7, 7], ["anna@x.org", "anna@x.org"]), 1);
        assert_eq!(shown([7, 8], ["anna@x.org", "anna@x.org"]), 2);
        assert_eq!(shown([7, 7], ["anna@x.org", "eve@x.org"]), 2);
    }

    #[test]
    fn answers_everyone_but_oneself_once() {
        let original = envelope("anna@x.org", &["me@x.org", "ben@x.org"], &["Ben@x.org", "cleo@x.org"]);
        let recipients = reply_recipients(&original, "ME@x.org", true);
        assert_eq!(recipients, Recipients { to: addresses(&["anna@x.org", "ben@x.org"]), cc: addresses(&["cleo@x.org"]) });
        assert_eq!(reply_recipients(&original, "me@x.org", false).to, addresses(&["anna@x.org"]));
    }

    #[test]
    fn answering_oneself_writes_to_the_same_people() {
        let original = envelope("me@x.org", &["anna@x.org"], &["ben@x.org"]);
        assert_eq!(reply_recipients(&original, "me@x.org", false).to, addresses(&["anna@x.org"]));
    }

    #[test]
    fn prefers_the_reply_to_address() {
        let original = Envelope { reply_to: addresses(&["list@x.org"]), ..envelope("anna@x.org", &["me@x.org"], &[]) };
        assert_eq!(reply_recipients(&original, "me@x.org", false).to, addresses(&["list@x.org"]));
    }

    #[test]
    fn subjects_get_one_prefix() {
        assert_eq!(reply_subject("Angebot"), "Re: Angebot");
        assert_eq!(reply_subject("AW: Angebot"), "AW: Angebot");
        assert_eq!(forward_subject("Re: Angebot"), "Fwd: Re: Angebot");
    }
}
