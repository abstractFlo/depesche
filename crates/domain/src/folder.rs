use serde::{Deserialize, Serialize};

use crate::id::{AccountId, FolderId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum FolderRole {
    Inbox,
    Drafts,
    Sent,
    Archive,
    Junk,
    Trash,
    /// A provider's view of everything, such as Gmail's "All Mail".
    All,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: FolderId,
    pub account_id: AccountId,
    /// The full name on the server, which IMAP commands use.
    pub remote_name: String,
    /// What sets the names of its subfolders apart on the server, if known.
    pub delimiter: Option<String>,
    pub name: String,
    /// How deep it sits below other folders.
    pub depth: u32,
    pub role: FolderRole,
    /// Whether the user does not want to see it. It is not synced then.
    pub hidden: bool,
    pub unread: u32,
    pub total: u32,
}

impl Folder {
    /// Whether the other folder sits somewhere below this one.
    pub fn contains(&self, other: &Self) -> bool {
        let below = |delimiter: &String| other.remote_name.strip_prefix(&self.remote_name)?.strip_prefix(delimiter.as_str());
        self.account_id == other.account_id && self.delimiter.as_ref().and_then(below).is_some()
    }
}

impl FolderRole {
    /// For servers that do not say what a folder is for (RFC 6154), by the names clients give them.
    pub fn from_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "inbox" | "posteingang" => Self::Inbox,
            "drafts" | "draft" | "entwürfe" | "entwurf" => Self::Drafts,
            "sent"
            | "sent items"
            | "sent messages"
            | "sent mail"
            | "sent-mail"
            | "gesendet"
            | "gesendete objekte"
            | "gesendete elemente"
            | "gesendete nachrichten" => Self::Sent,
            "archive" | "archives" | "archiv" => Self::Archive,
            "junk" | "junk e-mail" | "junk mail" | "spam" | "spamverdacht" | "junk-e-mail" => Self::Junk,
            "trash"
            | "deleted"
            | "deleted items"
            | "deleted messages"
            | "papierkorb"
            | "gelöscht"
            | "gelöschte objekte"
            | "gelöschte elemente"
            | "gelöschte nachrichten" => Self::Trash,
            _ => Self::Other,
        }
    }

    /// What to call the folder on a server that has none for this. `from_name` reads it back.
    pub fn new_name(self) -> Option<&'static str> {
        match self {
            Self::Drafts => Some("Drafts"),
            Self::Sent => Some("Sent"),
            Self::Archive => Some("Archive"),
            Self::Junk => Some("Junk"),
            Self::Trash => Some("Trash"),
            Self::Inbox | Self::All | Self::Other => None,
        }
    }

    /// Whether the app works without showing it.
    pub fn can_be_hidden(self) -> bool {
        matches!(self, Self::Archive | Self::All | Self::Other)
    }

    /// Mail that is not part of a conversation any more, unless one looks into the folder itself.
    pub fn is_discarded(self) -> bool {
        matches!(self, Self::Junk | Self::Trash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(remote_name: &str) -> Folder {
        let (id, account_id) = (FolderId(1), AccountId(1));
        Folder {
            id,
            account_id,
            remote_name: remote_name.into(),
            delimiter: Some(".".into()),
            name: String::new(),
            depth: 0,
            role: FolderRole::Other,
            hidden: false,
            unread: 0,
            total: 0,
        }
    }

    /// Otherwise the app would not recognise the folder it has just created, and create it again.
    #[test]
    fn a_created_folder_is_recognised() {
        for role in [FolderRole::Drafts, FolderRole::Sent, FolderRole::Archive, FolderRole::Junk, FolderRole::Trash] {
            assert_eq!(role.new_name().map(FolderRole::from_name), Some(role));
        }
    }

    /// Deleting a folder takes along what it contains.
    #[test]
    fn a_similar_name_does_not_make_a_subfolder() {
        let projects = folder("Projekte");
        assert!(projects.contains(&folder("Projekte.Website")));
        assert!(projects.contains(&folder("Projekte.Website.Alt")));
        for other in ["Projekte", "Projekte Alt", "Projekte Alt.Website", "Alt.Projekte.Website"] {
            assert!(!projects.contains(&folder(other)), "{other}");
        }
    }
}
