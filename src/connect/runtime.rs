use std::future::{Future, ready};
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_util::{FutureExt, TryFutureExt};
use rustls::{ClientConfig, pki_types::ServerName};

use super::{ConnectError, StartupConfig, Transport, tls::negotiate_tls};

/// Configuration for opening a PostgreSQL connection.
#[derive(Clone)]
pub struct Config {
    /// The server address and transport.
    pub endpoint: Endpoint,
    /// The database and credentials to use during connection startup.
    pub startup: StartupConfig,
}

/// The address and transport for a PostgreSQL connection.
#[derive(Clone)]
pub enum Endpoint {
    /// A TCP connection, optionally secured with TLS.
    Tcp {
        /// The server's DNS name or IP address.
        host: String,
        /// The server's TCP port.
        port: u16,
        /// TLS settings. `Some` requires TLS, and `None` uses plain TCP.
        tls: Option<Tls>,
    },
    /// A Unix socket connection.
    #[cfg(unix)]
    Unix {
        /// The directory containing the PostgreSQL socket.
        directory: PathBuf,
        /// The port in the socket filename `.s.PGSQL.{port}`.
        port: u16,
    },
}

/// Settings for securing a PostgreSQL TCP connection with TLS.
#[derive(Clone)]
pub struct Tls {
    /// The DNS name or IP address that rustls verifies against the server certificate.
    pub server_name: String,
    /// The rustls client configuration.
    pub config: Arc<ClientConfig>,
}

pub(super) fn open_tcp<S: Transport + 'static>(
    connect: impl Future<Output = io::Result<S>>,
    set_nodelay: impl FnOnce(&S) -> io::Result<()>,
    tls: Option<&Tls>,
) -> impl Future<Output = Result<Box<dyn Transport>, ConnectError>> {
    async move {
        let tls = if let Some(tls) = tls {
            let server_name = ServerName::try_from(tls.server_name.clone())
                .map_err(|source| ConnectError::with_source("invalid TLS server name", source))?;
            Some((server_name, tls))
        } else {
            None
        };
        let stream = connect.await.map_err(|source| {
            ConnectError::with_source("failed to open a TCP connection", source)
        })?;
        set_nodelay(&stream).map_err(|source| {
            ConnectError::with_source("failed to set TCP_NODELAY on the socket", source)
        })?;
        let transport = if let Some((server_name, tls)) = tls {
            negotiate_tls(stream, server_name, tls.config.clone())
                .map_ok(|stream| Box::new(stream) as Box<dyn Transport>)
                .right_future()
        } else {
            ready(Ok(Box::new(stream) as Box<dyn Transport>)).left_future()
        };
        Ok(transport)
    }
    .try_flatten()
}

#[cfg(unix)]
pub(super) fn open_unix<S: Transport + 'static>(
    connect: impl Future<Output = io::Result<S>>,
) -> impl Future<Output = Result<Box<dyn Transport>, ConnectError>> {
    connect.map(|result| {
        result
            .map(|stream| Box::new(stream) as Box<dyn Transport>)
            .map_err(|source| {
                ConnectError::with_source("failed to connect to the Unix socket", source)
            })
    })
}

#[cfg(unix)]
pub(super) fn unix_socket_path(directory: &Path, port: u16) -> PathBuf {
    directory.join(format!(".s.PGSQL.{port}"))
}
