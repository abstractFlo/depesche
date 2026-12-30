//! Server settings of common providers, so that an address is enough to start.

use serde::Serialize;

use crate::account::{Security, Server};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ProviderHint {
    /// Works with an app password only.
    AppPassword,
    /// IMAP has to be switched on in the provider's own settings first.
    EnableImap,
    /// Needs a sign-in with the provider, which this app cannot do yet.
    OAuthOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServerSuggestion {
    pub incoming: Server,
    pub outgoing: Server,
    pub hint: Option<ProviderHint>,
}

struct Provider {
    domains: &'static [&'static str],
    imap: &'static str,
    smtp: (&'static str, u16),
    hint: Option<ProviderHint>,
}

const PROVIDERS: &[Provider] = &[
    Provider { domains: &["gmail.com", "googlemail.com"], imap: "imap.gmail.com", smtp: ("smtp.gmail.com", 465), hint: Some(ProviderHint::AppPassword) },
    Provider { domains: &["gmx.de", "gmx.net", "gmx.at", "gmx.ch"], imap: "imap.gmx.net", smtp: ("mail.gmx.net", 465), hint: Some(ProviderHint::EnableImap) },
    Provider { domains: &["web.de"], imap: "imap.web.de", smtp: ("smtp.web.de", 587), hint: Some(ProviderHint::EnableImap) },
    Provider {
        domains: &["t-online.de", "magenta.de"],
        imap: "secureimap.t-online.de",
        smtp: ("securesmtp.t-online.de", 465),
        hint: Some(ProviderHint::AppPassword),
    },
    Provider {
        domains: &["icloud.com", "me.com", "mac.com"],
        imap: "imap.mail.me.com",
        smtp: ("smtp.mail.me.com", 587),
        hint: Some(ProviderHint::AppPassword),
    },
    Provider { domains: &["yahoo.com", "yahoo.de"], imap: "imap.mail.yahoo.com", smtp: ("smtp.mail.yahoo.com", 465), hint: Some(ProviderHint::AppPassword) },
    Provider { domains: &["posteo.de", "posteo.net"], imap: "posteo.de", smtp: ("posteo.de", 465), hint: None },
    Provider { domains: &["mailbox.org"], imap: "imap.mailbox.org", smtp: ("smtp.mailbox.org", 465), hint: None },
    Provider {
        domains: &["outlook.com", "outlook.de", "hotmail.com", "hotmail.de", "live.com", "live.de"],
        imap: "outlook.office365.com",
        smtp: ("smtp-mail.outlook.com", 587),
        hint: Some(ProviderHint::OAuthOnly),
    },
];

const IMAP_TLS_PORT: u16 = 993;
const SMTP_TLS_PORT: u16 = 465;

/// The provider's own servers, or the names most hosts use for theirs.
pub fn suggest_servers(address: &str) -> Option<ServerSuggestion> {
    let domain = address.trim().rsplit_once('@')?.1.to_ascii_lowercase();
    if !domain.contains('.') {
        return None;
    }
    let server = |host: String, port: u16| Server {
        host,
        port,
        security: if matches!(port, IMAP_TLS_PORT | SMTP_TLS_PORT) { Security::Tls } else { Security::StartTls },
        username: address.trim().to_owned(),
    };
    let known = PROVIDERS.iter().find(|provider| provider.domains.contains(&domain.as_str()));
    Some(match known {
        Some(provider) => ServerSuggestion {
            incoming: server(provider.imap.to_owned(), IMAP_TLS_PORT),
            outgoing: server(provider.smtp.0.to_owned(), provider.smtp.1),
            hint: provider.hint.clone(),
        },
        None => ServerSuggestion {
            incoming: server(format!("imap.{domain}"), IMAP_TLS_PORT),
            outgoing: server(format!("smtp.{domain}"), SMTP_TLS_PORT),
            hint: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_providers_and_guesses_the_rest() {
        let gmail = suggest_servers("anna@GMAIL.com").unwrap();
        assert_eq!((gmail.incoming.host.as_str(), gmail.hint), ("imap.gmail.com", Some(ProviderHint::AppPassword)));
        assert_eq!(suggest_servers("anna@web.de").unwrap().outgoing.security, Security::StartTls);
        assert_eq!(suggest_servers("anna@example.org").unwrap().incoming.host, "imap.example.org");
        assert_eq!(suggest_servers("anna@"), None);
    }
}
