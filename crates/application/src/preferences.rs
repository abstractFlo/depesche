use std::sync::Arc;

use depesche_domain::id::{LabelId, SignatureId};
use depesche_domain::label::{Label, keyword_for};
use depesche_domain::settings::Settings;
use depesche_domain::signature::Signature;

use crate::Result;
use crate::ports::{Event, EventSink, MessageFormat, PreferenceStore};
use crate::sync::SyncService;

pub struct PreferenceService {
    pub store: Arc<dyn PreferenceStore>,
    pub format: Arc<dyn MessageFormat>,
    pub sync: Arc<SyncService>,
    pub events: Arc<dyn EventSink>,
}

impl PreferenceService {
    pub fn settings(&self) -> Result<Settings> {
        self.store.settings()
    }

    pub fn save_settings(&self, settings: Settings) -> Result<()> {
        let before = self.store.settings()?;
        let settings = settings.within_limits();
        self.store.save_settings(&settings)?;
        if (before.sync_interval_minutes, before.messages_per_folder) != (settings.sync_interval_minutes, settings.messages_per_folder) {
            self.sync.refresh();
        }
        self.changed()
    }

    pub fn labels(&self) -> Result<Vec<Label>> {
        self.store.labels()
    }

    pub fn create_label(&self, name: &str, color: &str) -> Result<LabelId> {
        // two names can spell the same keyword, which would make them one label on the server
        let taken: Vec<_> = self.store.labels()?.into_iter().map(|label| label.keyword.to_lowercase()).collect();
        let base = keyword_for(name);
        let keyword = std::iter::once(base.clone())
            .chain((2..).map(|number| format!("{base}_{number}")))
            .find(|keyword| !taken.contains(&keyword.to_lowercase()))
            .unwrap_or(base);
        let id = self.store.create_label(name.trim(), color, &keyword)?;
        self.sync.refresh(); // messages may carry the keyword already
        self.changed()?;
        Ok(id)
    }

    /// Changes name and colour. The keyword stays, or messages would lose the label.
    pub fn update_label(&self, label: &Label) -> Result<()> {
        self.store.update_label(label)?;
        self.changed()
    }

    pub fn delete_label(&self, id: LabelId) -> Result<()> {
        self.store.delete_label(id)?;
        self.events.publish(Event::MailChanged);
        self.changed()
    }

    pub fn signatures(&self) -> Result<Vec<Signature>> {
        self.store.signatures()
    }

    pub fn create_signature(&self, name: &str) -> Result<SignatureId> {
        let id = self.store.create_signature(name.trim(), "")?;
        self.changed()?;
        Ok(id)
    }

    pub fn update_signature(&self, mut signature: Signature) -> Result<()> {
        signature.html = self.format.sanitize(&signature.html);
        self.store.update_signature(&signature)?;
        self.changed()
    }

    pub fn delete_signature(&self, id: SignatureId) -> Result<()> {
        self.store.delete_signature(id)?;
        self.events.publish(Event::AccountsChanged);
        self.changed()
    }

    fn changed(&self) -> Result<()> {
        self.events.publish(Event::PreferencesChanged);
        Ok(())
    }
}
