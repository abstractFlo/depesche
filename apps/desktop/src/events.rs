use std::sync::Arc;

use depesche_application::ports::{Event, EventSink, PreferenceStore};
use depesche_domain::message::Message;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

/// Tells all windows what changed, and Windows about new mail.
pub struct TauriEvents {
    app: AppHandle,
    preferences: Arc<dyn PreferenceStore>,
}

impl TauriEvents {
    pub fn new(app: AppHandle, preferences: Arc<dyn PreferenceStore>) -> Self {
        Self { app, preferences }
    }

    fn notify(&self, messages: &[Message]) {
        if !self.preferences.settings().is_ok_and(|settings| settings.notifications) {
            return;
        }
        let (title, body) = match messages {
            [message] => {
                let sender = message.envelope.from.as_ref().map_or("Neue Nachricht", |from| from.display_name());
                (sender.to_owned(), message.envelope.subject.clone())
            }
            messages => ("Neue Nachrichten".to_owned(), format!("{} ungelesene Nachrichten sind angekommen", messages.len())),
        };
        if let Err(error) = self.app.notification().builder().title(title).body(body).show() {
            tracing::warn!(%error, "the notification was not shown");
        }
    }
}

impl EventSink for TauriEvents {
    fn publish(&self, event: Event) {
        let sent = match event {
            Event::AccountsChanged => self.app.emit("accounts-changed", ()),
            Event::MailChanged => self.app.emit("mail-changed", ()),
            Event::DraftsChanged => self.app.emit("drafts-changed", ()),
            Event::PreferencesChanged => self.app.emit("preferences-changed", ()),
            Event::SyncState(status) => self.app.emit("sync-state", status),
            Event::NewMail(messages) => {
                self.notify(&messages);
                Ok(())
            }
        };
        if let Err(error) = sent {
            tracing::error!(%error, "an event did not reach the windows");
        }
    }
}
