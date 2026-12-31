mod channel_binding;

use std::future::Future;
use std::sync::Arc;

use bytes::BytesMut;
use futures_rustls::TlsConnector;
use futures_util::io::AsyncReadExt;
use futures_util::{FutureExt, TryFutureExt};
use postgres_protocol::message::frontend;
use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use rustls::{ClientConfig, ClientConnection, RootCertStore};

use super::{ChannelBinding, ConnectError, ScramBinding, Transport, write_connection_message};

/// Settings for securing a PostgreSQL TCP connection with TLS.
///
/// To supply a custom rustls configuration, construct these settings directly
/// and pass them to [`Endpoint::Tcp`](crate::Endpoint::Tcp).
///
/// ```no_run
/// use std::{error::Error, fs, sync::Arc};
///
/// use fast_postgres::{ChannelBinding, Tls};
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
///         channel_binding: ChannelBinding::Prefer,
///     })
/// }
/// ```
#[derive(Clone)]
pub struct Tls {
    /// The DNS name or IP address that rustls verifies against the server certificate.
    pub server_name: ServerName<'static>,
    pub config: Arc<ClientConfig>,
    pub channel_binding: ChannelBinding,
}

impl Tls {
    pub(super) fn from_options(
        host: &str,
        root_cert: Option<&str>,
        channel_binding: ChannelBinding,
    ) -> Result<Self, ConnectError> {
        let server_name = ServerName::try_from(host)
            .map_err(ConnectError::context("invalid TLS server name"))?
            .to_owned();

        let roots = if let Some(path) = root_cert {
            let certificates = CertificateDer::pem_file_iter(path)
                .map_err(ConnectError::context("failed to open sslrootcert"))?;
            let mut roots = RootCertStore::empty();
            for certificate in certificates {
                let certificate =
                    certificate.map_err(ConnectError::context("failed to read sslrootcert"))?;
                roots.add(certificate).map_err(ConnectError::context(
                    "invalid root certificate in sslrootcert",
                ))?;
            }
            if roots.is_empty() {
                return Err(ConnectError::new(
                    "sslrootcert contains no PEM certificates",
                ));
            }
            roots
        } else {
            RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())
        };

        let config =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(ConnectError::context("failed to configure TLS"))?
                .with_root_certificates(roots)
                .with_no_client_auth();
        Ok(Self {
            server_name,
            config: Arc::new(config),
            channel_binding,
        })
    }

    pub(super) fn connect<S: Transport + 'static>(
        &self,
        mut stream: S,
    ) -> impl Future<Output = Result<(Box<dyn Transport>, Option<ScramBinding>), ConnectError>>
    {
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
        .map(|result| {
            let stream = result?;
            let binding = self.channel_binding.for_session(stream.get_ref().1)?;
            Ok((Box::new(stream) as Box<dyn Transport>, binding))
        })
    }
}

impl ChannelBinding {
    fn for_session(self, session: &ClientConnection) -> Result<Option<ScramBinding>, ConnectError> {
        if self == Self::Disable {
            return Ok(None);
        }
        let digest = session
            .peer_certificates()
            .and_then(|chain| chain.first())
            .and_then(|leaf| channel_binding::tls_server_end_point(leaf.as_ref()));
        match digest {
            Some(tls_server_end_point) => Ok(Some(ScramBinding {
                tls_server_end_point,
                required: self == Self::Require,
            })),
            None if self == Self::Require => Err(ConnectError::new(
                "no supported tls-server-end-point binding for this server certificate",
            )),
            None => Ok(None),
        }
    }
}
