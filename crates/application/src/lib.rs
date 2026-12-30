//! What the app does: use cases on top of the domain, and the ports the outside world plugs into.

pub mod accounts;
pub mod compose;
pub mod error;
pub mod folders;
pub mod mail;
pub mod ports;
pub mod preferences;
pub mod sync;
pub mod view;

pub use error::{Error, Result};
