#[cfg(not(feature = "tls"))]
pub(super) use std::convert::Infallible as Tls;
use std::future::Future;
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};

#[cfg(unix)]
use futures_util::FutureExt;

#[cfg(feature = "tls")]
pub(super) use super::tls::Tls;
use super::{ConnectError, ScramBinding, StartupConfig, Transport};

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
        /// `Some(config)` requires TLS, and `None` uses plain TCP.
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

#[cfg(feature = "tls")]
/// Controls whether SCRAM authentication uses channel binding.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChannelBinding {
    Disable,
    #[default]
    Prefer,
    Require,
}

pub(super) async fn open_tcp<S: Transport + 'static>(
    connect: impl Future<Output = io::Result<S>>,
    set_nodelay: impl FnOnce(&S) -> io::Result<()>,
    tls: Option<&Tls>,
) -> Result<(Box<dyn Transport>, Option<ScramBinding>), ConnectError> {
    let stream = connect
        .await
        .map_err(ConnectError::context("failed to open a TCP connection"))?;
    set_nodelay(&stream).map_err(ConnectError::context(
        "failed to set TCP_NODELAY on the socket",
    ))?;
    match tls {
        #[cfg(feature = "tls")]
        Some(tls) => tls.connect(stream).await,
        _ => Ok((Box::new(stream), None)),
    }
}

#[cfg(unix)]
pub(super) fn open_unix<S: Transport + 'static>(
    connect: impl Future<Output = io::Result<S>>,
) -> impl Future<Output = Result<Box<dyn Transport>, ConnectError>> {
    connect.map(|result| {
        result
            .map(|stream| Box::new(stream) as Box<dyn Transport>)
            .map_err(ConnectError::context(
                "failed to connect to the Unix socket",
            ))
    })
}

#[cfg(unix)]
pub(super) fn unix_socket_path(directory: &Path, port: u16) -> PathBuf {
    directory.join(format!(".s.PGSQL.{port}"))
}
