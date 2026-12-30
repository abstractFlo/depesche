use std::time::Duration;

use async_trait::async_trait;
use depesche_application::ports::MailSender;
use depesche_application::{Error, Result};
use depesche_domain::account::{AccountProfile, Security};
use depesche_domain::address::EmailAddress;
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::response::{Category, Detail, Severity};
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

const TIMEOUT: Duration = Duration::from_secs(60);

pub struct Smtp;

type Transport = AsyncSmtpTransport<Tokio1Executor>;

fn transport(account: &AccountProfile, password: &str) -> Result<Transport> {
    let server = &account.outgoing;
    let parameters = || TlsParameters::new(server.host.clone()).map_err(failed);
    let tls = match server.security {
        Security::Tls => Tls::Wrapper(parameters()?),
        Security::StartTls => Tls::Required(parameters()?),
        Security::None => Tls::None,
    };
    Ok(Transport::builder_dangerous(&server.host)
        .port(server.port)
        .tls(tls)
        .credentials(Credentials::new(server.username.clone(), password.to_owned()))
        .timeout(Some(TIMEOUT))
        .build())
}

#[async_trait]
impl MailSender for Smtp {
    async fn check(&self, account: &AccountProfile, password: &str) -> Result<()> {
        if transport(account, password)?.test_connection().await.map_err(failed)? {
            Ok(())
        } else {
            Err(Error::Refused("the outgoing server does not answer as expected".to_owned()))
        }
    }

    async fn send(&self, account: &AccountProfile, password: &str, recipients: &[EmailAddress], source: &[u8]) -> Result<()> {
        let address = |address: &str| address.parse::<Address>().map_err(|_| Error::InvalidAddress(address.to_owned()));
        let to = recipients.iter().map(|recipient| address(&recipient.address)).collect::<Result<Vec<_>>>()?;
        let envelope = Envelope::new(Some(address(&account.address)?), to).map_err(|_| Error::NoRecipient)?;
        transport(account, password)?.send_raw(&envelope, source).await.map_err(failed)?;
        Ok(())
    }
}

fn failed(error: lettre::transport::smtp::Error) -> Error {
    let text = std::error::Error::source(&error).map_or_else(|| error.to_string(), ToString::to_string);
    match error.status() {
        // 53x: the server is not happy with who signs in
        Some(code) if code.severity == Severity::PermanentNegativeCompletion && code.category == Category::Unspecified3 && code.detail != Detail::Two => {
            Error::Authentication(text)
        }
        Some(_) => Error::Refused(text),
        None => Error::Network(text),
    }
}
