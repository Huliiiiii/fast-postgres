use std::future::Future;
use std::sync::Arc;

use bytes::BytesMut;
use futures_rustls::{TlsConnector, client::TlsStream};
use futures_util::TryFutureExt;
use futures_util::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use postgres_protocol::message::frontend;
use rustls::{ClientConfig, pki_types::ServerName};

use super::{ConnectError, write_connection_message};

/// Negotiates PostgreSQL TLS using rustls.
///
/// # Errors
///
/// Returns an error if the SSLRequest exchange fails, the server refuses TLS, or the TLS handshake fails.
pub(super) fn negotiate_tls<S>(
    mut stream: S,
    server_name: ServerName<'static>,
    config: Arc<ClientConfig>,
) -> impl Future<Output = Result<TlsStream<S>, ConnectError>>
where
    S: AsyncRead + AsyncWrite + Unpin,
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
        Ok(TlsConnector::from(config)
            .connect(server_name, stream)
            .map_err(ConnectError::context("PostgreSQL TLS handshake failed")))
    }
    .try_flatten()
}
