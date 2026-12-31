use std::sync::Arc;

use depesche_domain::account::{Account, AccountProfile};
use depesche_domain::id::AccountId;

use crate::ports::{AccountStore, Event, EventSink, MailSender, MailServer, SecretStore};
use crate::sync::SyncService;
use crate::{Error, Result};

pub struct AccountService {
    pub accounts: Arc<dyn AccountStore>,
    pub secrets: Arc<dyn SecretStore>,
    pub server: Arc<dyn MailServer>,
    pub sender: Arc<dyn MailSender>,
    pub sync: Arc<SyncService>,
    pub events: Arc<dyn EventSink>,
}

impl AccountService {
    pub fn list(&self) -> Result<Vec<Account>> {
        self.accounts.accounts()
    }

    /// Adds an account once both of its servers accept the sign-in.
    pub async fn add(&self, profile: AccountProfile, password: &str) -> Result<AccountId> {
        let profile = profile.trimmed();
        self.check(&profile, password).await?;
        let id = self.accounts.create_account(&profile)?;
        if let Err(error) = self.secrets.set_password(id, password) {
            self.accounts.delete_account(id)?;
            return Err(error);
        }
        self.sync.start(id);
        self.events.publish(Event::AccountsChanged);
        Ok(id)
    }

    /// `password` is `None` when the user left it as it is.
    pub async fn update(&self, account: Account, password: Option<&str>) -> Result<()> {
        let account = Account { profile: account.profile.trimmed(), ..account };
        let current = self.accounts.account(account.id)?;
        let servers_changed = (&current.profile.incoming, &current.profile.outgoing) != (&account.profile.incoming, &account.profile.outgoing);
        if servers_changed || password.is_some() {
            let moved = current.profile.incoming.host != account.profile.incoming.host || current.profile.outgoing.host != account.profile.outgoing.host;
            let password = match password {
                Some(password) => password.to_owned(),
                // the stored password goes only to the servers it was entered for
                None if moved => return Err(Error::Authentication("another server needs the password again".to_owned())),
                None => self.secrets.password(account.id)?,
            };
            self.check(&account.profile, &password).await?;
            self.secrets.set_password(account.id, &password)?;
        } else {
            account.profile.validate()?;
        }
        self.accounts.update_account(&account)?;
        if servers_changed || password.is_some() {
            self.sync.start(account.id);
        }
        self.events.publish(Event::AccountsChanged);
        Ok(())
    }

    pub fn remove(&self, id: AccountId) -> Result<()> {
        self.sync.stop(id);
        self.accounts.delete_account(id)?;
        self.events.publish(Event::AccountsChanged);
        self.events.publish(Event::MailChanged);
        self.secrets.delete_password(id)
    }

    async fn check(&self, profile: &AccountProfile, password: &str) -> Result<()> {
        profile.validate()?;
        if password.is_empty() {
            return Err(Error::Authentication("no password".to_owned()));
        }
        let (incoming, outgoing) = tokio::join!(self.server.connect(profile, password), self.sender.check(profile, password));
        incoming?;
        outgoing
    }
}
