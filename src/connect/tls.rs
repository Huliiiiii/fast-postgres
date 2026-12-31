use std::future::Future;
use std::sync::Arc;

use bytes::BytesMut;
use futures_rustls::TlsConnector;
use futures_util::TryFutureExt;
use futures_util::io::AsyncReadExt;
use postgres_protocol::message::frontend;
use rustls::{ClientConfig, pki_types::ServerName};

use super::{ConnectError, Transport, write_connection_message};

/// Settings for securing a PostgreSQL TCP connection with TLS.
///
/// To supply a custom rustls configuration, construct these settings directly
/// and pass them to [`Endpoint::Tcp`](crate::Endpoint::Tcp).
///
/// ```no_run
/// use std::{error::Error, fs, sync::Arc};
///
/// use fast_postgres::Tls;
/// use rustls::{ClientConfig, RootCertStore, crypto::ring, pki_types::CertificateDer};
///
/// fn tls() -> Result<Tls, Box<dyn Error>> {
///     let mut roots = RootCertStore::empty();
///     roots.add(CertificateDer::from(fs::read("postgres-ca.der")?))?;
///     let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
///         .with_safe_default_protocol_versions()?
///         .with_root_certificates(roots)
///         .with_no_client_auth();
///
///     Ok(Tls {
///         server_name: "db.example.com".try_into()?,
///         config: Arc::new(config),
///     })
/// }
/// ```
#[derive(Clone)]
pub struct Tls {
    /// The DNS name or IP address that rustls verifies against the server certificate.
    pub server_name: ServerName<'static>,
    pub config: Arc<ClientConfig>,
}

impl Tls {
    pub(super) fn connect<S: Transport + 'static>(
        &self,
        mut stream: S,
    ) -> impl Future<Output = Result<Box<dyn Transport>, ConnectError>> {
        async move {
            {
                let mut request = BytesMut::new();
                frontend::ssl_request(&mut request);
                write_connection_message(
                    &mut stream,
                    &request,
                    "failed to write SSLRequest",
                    "failed to flush SSLRequest",
                )
                .await?;
            }

            let mut response = [0];
            stream
                .read_exact(&mut response)
                .await
                .map_err(ConnectError::context(
                    "failed to read the SSLRequest response",
                ))?;
            match response {
                [b'S'] => {}
                [b'N'] => {
                    return Err(ConnectError::new(
                        "PostgreSQL server declined TLS in response to SSLRequest",
                    ));
                }
                _ => return Err(ConnectError::new("invalid response to SSLRequest")),
            }

            let connector = TlsConnector::from(Arc::clone(&self.config));
            Ok(connector
                .connect(self.server_name.clone(), stream)
                .map_err(ConnectError::context("PostgreSQL TLS handshake failed")))
        }
        .try_flatten()
        .map_ok(|stream| Box::new(stream) as Box<dyn Transport>)
    }
}
