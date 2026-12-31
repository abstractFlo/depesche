use serde::{Deserialize, Serialize};

use crate::address::EmailAddress;
use crate::id::{AccountId, SignatureId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Security {
    /// Encrypted from the first byte.
    Tls,
    /// Starts in the clear and has to switch to TLS before anything secret is sent.
    StartTls,
    /// Only for a server on this machine.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub security: Security,
    pub username: String,
}

/// Everything about an account the user can change. The password lives in the system's keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AccountProfile {
    /// What the sidebar calls it, such as "Privat".
    pub label: String,
    pub sender_name: String,
    pub address: String,
    pub color: String,
    pub incoming: Server,
    pub outgoing: Server,
    pub signature_id: Option<SignatureId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Account {
    pub id: AccountId,
    #[serde(flatten)]
    pub profile: AccountProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidAccount {
    #[error("the e-mail address is not valid")]
    Address,
    #[error("a server needs a host name, a port and a user name")]
    Server,
    #[error("only a server on this computer may be used without encryption")]
    Unencrypted,
}

impl AccountProfile {
    /// Without the spaces that come along when an address or a server name is pasted.
    pub fn trimmed(mut self) -> Self {
        for text in [&mut self.address, &mut self.incoming.host, &mut self.incoming.username, &mut self.outgoing.host, &mut self.outgoing.username] {
            *text = text.trim().to_owned();
        }
        self
    }

    pub fn validate(&self) -> Result<(), InvalidAccount> {
        EmailAddress::parse(&self.address).map_err(|_| InvalidAccount::Address)?;
        self.incoming.validate()?;
        self.outgoing.validate()
    }

    pub fn sender(&self) -> EmailAddress {
        EmailAddress::new(Some(&self.sender_name), &self.address)
    }
}

impl Server {
    fn validate(&self) -> Result<(), InvalidAccount> {
        let host = self.host.trim();
        if host.is_empty() || host.contains(char::is_whitespace) || self.port == 0 || self.username.trim().is_empty() {
            return Err(InvalidAccount::Server);
        }
        if self.security == Security::None && !is_this_machine(host) {
            return Err(InvalidAccount::Unencrypted);
        }
        Ok(())
    }
}

fn is_this_machine(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str, security: Security) -> Server {
        Server { host: host.into(), port: 993, security, username: "anna".into() }
    }

    #[test]
    fn passwords_never_travel_in_the_clear() {
        assert_eq!(server("imap.example.org", Security::None).validate(), Err(InvalidAccount::Unencrypted));
        assert_eq!(server("localhost.example.org", Security::None).validate(), Err(InvalidAccount::Unencrypted));
        assert_eq!(server("127.0.0.1", Security::None).validate(), Ok(()));
        assert_eq!(server("imap.example.org", Security::StartTls).validate(), Ok(()));
    }

    #[test]
    fn pasted_spaces_do_not_reach_the_connection() {
        let profile = AccountProfile {
            label: "Privat".into(),
            sender_name: "Anna".into(),
            address: "anna@example.org ".into(),
            color: "#4a7fd6".into(),
            incoming: server(" imap.example.org", Security::Tls),
            outgoing: server("smtp.example.org\t", Security::Tls),
            signature_id: None,
        }
        .trimmed();
        assert_eq!(
            (profile.address.as_str(), profile.incoming.host.as_str(), profile.outgoing.host.as_str()),
            ("anna@example.org", "imap.example.org", "smtp.example.org")
        );
    }
}
