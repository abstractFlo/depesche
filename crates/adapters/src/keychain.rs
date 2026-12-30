use std::collections::HashMap;

use depesche_application::ports::SecretStore;
use depesche_application::{Error, Result};
use depesche_domain::id::AccountId;
use keyring_core::Entry;

/// Passwords in the credential store of Windows.
pub struct Keychain {
    service: String,
}

impl Keychain {
    /// `service` keeps the passwords of different installations apart.
    pub fn open(service: &str) -> Result<Self> {
        #[cfg(windows)]
        keyring_core::set_default_store(windows_native_keyring_store::Store::new().map_err(failed)?);
        Ok(Self { service: service.to_owned() })
    }

    /// Deletes the passwords of all accounts, for removing the app.
    pub fn forget_all(&self) -> Result<()> {
        let pattern = format!(r"^account-\d+\.{}$", self.service);
        for entry in Entry::search(&HashMap::from([("pattern", pattern.as_str())])).map_err(failed)? {
            entry.delete_credential().map_err(failed)?;
        }
        Ok(())
    }

    fn entry(&self, account: AccountId) -> Result<Entry> {
        Entry::new(&self.service, &format!("account-{account}")).map_err(failed)
    }
}

impl SecretStore for Keychain {
    fn password(&self, account: AccountId) -> Result<String> {
        self.entry(account)?.get_password().map_err(|error| match error {
            keyring_core::Error::NoEntry => Error::Authentication("no password is stored".to_owned()),
            error => failed(error),
        })
    }

    fn set_password(&self, account: AccountId, password: &str) -> Result<()> {
        self.entry(account)?.set_password(password).map_err(failed)
    }

    fn delete_password(&self, account: AccountId) -> Result<()> {
        match self.entry(account)?.delete_credential() {
            Err(keyring_core::Error::NoEntry) => Ok(()),
            result => result.map_err(failed),
        }
    }
}

fn failed(error: keyring_core::Error) -> Error {
    Error::Secrets(error.to_string())
}
