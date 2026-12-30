use std::sync::Arc;

use depesche_application::{Error, Result};
use rustls::pki_types::ServerName;
use rustls_platform_verifier::BuilderVerifierExt;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

/// Encrypts a connection and checks the certificate the way the operating system does.
pub async fn encrypt(stream: TcpStream, host: &str) -> Result<TlsStream<TcpStream>> {
    let failed = |error: &dyn std::fmt::Display| Error::Network(error.to_string());
    // ring lacks the new post-quantum key exchange, but unlike aws-lc it needs no CMake and NASM to build for Windows
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .and_then(BuilderVerifierExt::with_platform_verifier)
        .map_err(|error| failed(&error))?
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(|error| failed(&error))?;
    TlsConnector::from(Arc::new(config)).connect(name, stream).await.map_err(|error| failed(&error))
}
