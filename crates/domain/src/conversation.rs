//! Rules for what belongs together and who gets an answer.

use std::collections::HashSet;

use crate::address::EmailAddress;
use crate::message::{Envelope, Message};

/// A message can lie in several folders (sent to oneself, Gmail's "All Mail"); a conversation shows it once.
/// Expects the copies to prefer first.
pub fn without_copies(messages: Vec<Message>) -> Vec<Message> {
    let mut known = HashSet::new();
    messages.into_iter().filter(|message| message.envelope.message_id.as_ref().is_none_or(|id| known.insert(id.clone()))).collect()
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

    fn addresses(list: &[&str]) -> Vec<EmailAddress> {
        list.iter().map(|address| EmailAddress::new(None, address)).collect()
    }

    fn envelope(from: &str, to: &[&str], cc: &[&str]) -> Envelope {
        Envelope { from: Some(EmailAddress::new(None, from)), to: addresses(to), cc: addresses(cc), ..Envelope::default() }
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
