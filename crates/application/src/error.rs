use depesche_domain::account::InvalidAccount;
use depesche_domain::address::InvalidAddress;
use serde::Serialize;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What can go wrong, told apart by what the user can do about it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
pub enum Error {
    #[error("the server cannot be reached: {0}")]
    Network(String),
    #[error("the server refused the sign-in: {0}")]
    Authentication(String),
    #[error("the server refused: {0}")]
    Refused(String),
    #[error("not an e-mail address: {0}")]
    InvalidAddress(String),
    #[error("the message has no recipient")]
    NoRecipient,
    #[error("the account is incomplete: {0}")]
    InvalidAccount(String),
    #[error("{0} no longer exists")]
    NotFound(String),
    #[error("the mailbox needs the folder {0}")]
    FolderNeeded(String),
    #[error("the folder has just changed on the server")]
    FolderChanged,
    #[error("the local database failed: {0}")]
    Storage(String),
    #[error("the keychain failed: {0}")]
    Secrets(String),
    #[error("the update failed: {0}")]
    UpdateFailed(String),
    #[error("the update does not come from the makers of the app: {0}")]
    UpdateUntrusted(String),
    #[error("a message is being sent or cannot be saved")]
    MessageUnderWay,
    #[error("the app made a mistake: {0}")]
    Internal(String),
}

impl From<InvalidAccount> for Error {
    fn from(error: InvalidAccount) -> Self {
        Self::InvalidAccount(error.to_string())
    }
}

impl From<InvalidAddress> for Error {
    fn from(error: InvalidAddress) -> Self {
        Self::InvalidAddress(error.0)
    }
}
