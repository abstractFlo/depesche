//! Puts the adapters into the use cases. The only place that knows both.

use std::error::Error;
use std::sync::{Arc, Mutex};

use depesche_adapters::clock::SystemClock;
use depesche_adapters::imap::Imap;
use depesche_adapters::keychain::Keychain;
use depesche_adapters::mime::Mime;
use depesche_adapters::smtp::Smtp;
use depesche_adapters::sqlite::{self, Database};
use depesche_application::accounts::AccountService;
use depesche_application::compose::ComposeService;
use depesche_application::folders::FolderService;
use depesche_application::mail::MailService;
use depesche_application::preferences::PreferenceService;
use depesche_application::sync::{SyncPorts, SyncService};
use tauri::{AppHandle, Manager};

use crate::events::TauriEvents;

pub struct Services {
    pub accounts: AccountService,
    pub compose: ComposeService,
    pub folders: Arc<FolderService>,
    pub mail: MailService,
    pub preferences: PreferenceService,
    pub sync: Arc<SyncService>,
    /// Windows had no key that opens the database, so the app starts with an empty one.
    pub has_lost_data: bool,
}

/// A development build keeps its test accounts apart from the installed app, under the project's first name.
const PROFILE: &str = if cfg!(debug_assertions) { "mailapp-dev" } else { "depesche" };

/// Deletes the passwords from Windows, which removing the app would leave behind.
pub fn forget_passwords() -> depesche_application::Result<()> {
    Keychain::open(PROFILE)?.forget_all()
}

impl Services {
    pub fn connect(app: &AppHandle) -> Result<Self, Box<dyn Error>> {
        let folder = app.path().app_local_data_dir()?.join(PROFILE);
        std::fs::create_dir_all(&folder)?;

        let secrets = Arc::new(Keychain::open(PROFILE)?);
        let path = folder.join("mail.db");
        let key = secrets.database_key()?;
        let has_lost_data = sqlite::is_encrypted(&path)? && !key.map_or(Ok(false), |key| sqlite::fits(&path, &key))?;
        if has_lost_data {
            sqlite::set_aside(&path)?;
        }
        let key = key.map_or_else(|| secrets.create_database_key(), Ok)?;
        let database = Arc::new(Database::open(&path, &key)?);
        let format = Arc::new(Mime);
        let sender = Arc::new(Smtp);
        let server = Arc::new(Imap);
        let events = Arc::new(TauriEvents::new(app.clone(), database.clone()));

        let sync = Arc::new(SyncService::new(SyncPorts {
            accounts: database.clone(),
            messages: database.clone(),
            preferences: database.clone(),
            secrets: secrets.clone(),
            server: server.clone(),
            format: format.clone(),
            events: events.clone(),
        }));
        let folders = Arc::new(FolderService::new(database.clone(), sync.clone(), events.clone()));
        Ok(Self {
            accounts: AccountService {
                accounts: database.clone(),
                secrets: secrets.clone(),
                server,
                sender: sender.clone(),
                sync: sync.clone(),
                events: events.clone(),
            },
            compose: ComposeService {
                accounts: database.clone(),
                messages: database.clone(),
                drafts: database.clone(),
                preferences: database.clone(),
                secrets,
                sender,
                format: format.clone(),
                clock: Arc::new(SystemClock),
                folders: folders.clone(),
                sync: sync.clone(),
                events: events.clone(),
                sending: Mutex::default(),
            },
            mail: MailService {
                messages: database.clone(),
                preferences: database.clone(),
                format: format.clone(),
                folders: folders.clone(),
                sync: sync.clone(),
                events: events.clone(),
            },
            folders,
            preferences: PreferenceService { store: database, format, sync: sync.clone(), events },
            sync,
            has_lost_data,
        })
    }
}
