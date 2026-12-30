use serde::{Deserialize, Serialize};

use crate::draft::BodyFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Density {
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum MarkRead {
    Immediately,
    AfterDelay,
    Manually,
}

/// What closing the main window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum OnClose {
    /// The user has not decided yet.
    Ask,
    /// The app goes on without a window and keeps fetching mail.
    KeepRunning,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub density: Density,
    pub group_conversations: bool,
    pub newest_message_first: bool,
    pub mark_read: MarkRead,
    /// Remote pictures tell the sender when and where a message was opened.
    pub load_remote_images: bool,
    pub notifications: bool,
    pub sync_interval_minutes: u32,
    /// How many of the newest messages of each folder are kept on this computer.
    pub messages_per_folder: u32,
    pub compose_format: BodyFormat,
    pub quote_original: bool,
    pub on_close: OnClose,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            density: Density::Comfortable,
            group_conversations: true,
            newest_message_first: false,
            mark_read: MarkRead::Immediately,
            load_remote_images: false,
            notifications: true,
            sync_interval_minutes: 5,
            messages_per_folder: 500,
            compose_format: BodyFormat::Html,
            quote_original: true,
            on_close: OnClose::Ask,
        }
    }
}

impl Settings {
    /// Keeps the numbers within what the app can do and a server puts up with.
    pub fn within_limits(mut self) -> Self {
        self.sync_interval_minutes = self.sync_interval_minutes.clamp(1, 24 * 60);
        self.messages_per_folder = self.messages_per_folder.clamp(50, 50_000);
        self
    }
}
