use std::future::Future;

use futures_util::TryFutureExt;
use tokio::net::TcpStream;
#[cfg(unix)]
use tokio::net::UnixStream;
use tokio::time::{Instant, sleep_until};
use tokio_util::compat::TokioAsyncReadCompatExt;

use crate::client::Client;

use super::runtime::{Endpoint, open_tcp};
#[cfg(unix)]
use super::runtime::{open_unix, unix_socket_path};
use super::{Config, ConnectError};

impl Config {
    /// Returns a connected PostgreSQL client and runs its driver in the background on Tokio.
    ///
    /// Run the returned future on a Tokio runtime with I/O and time enabled.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, Config, ConnectError, Endpoint, StartupConfig};
    ///
    /// async fn connect() -> Result<Client, ConnectError> {
    ///     let config = Config {
    ///         endpoint: Endpoint::Tcp {
    ///             host: "127.0.0.1".into(),
    ///             port: 5432,
    ///             tls: None,
    ///         },
    ///         startup: StartupConfig {
    ///             user: "postgres".into(),
    ///             database: "postgres".into(),
    ///             password: None,
    ///         },
    ///     };
    ///     config.connect_tokio().await
    /// }
    /// ```
    pub fn connect_tokio(&self) -> impl Future<Output = Result<Client, ConnectError>> {
        let timer = |deadline| sleep_until(Instant::from_std(deadline));
        async move {
            let (stream, binding) = match &self.endpoint {
                Endpoint::Tcp { host, port, tls } => {
                    open_tcp(
                        TcpStream::connect((host.as_str(), *port))
                            .map_ok(TokioAsyncReadCompatExt::compat),
                        |stream| stream.get_ref().set_nodelay(true),
                        tls.as_ref(),
                    )
                    .await?
                }
                #[cfg(unix)]
                Endpoint::Unix { directory, port } => {
                    let path = unix_socket_path(directory, *port);
                    (
                        open_unix(
                            UnixStream::connect(path).map_ok(TokioAsyncReadCompatExt::compat),
                        )
                        .await?,
                        None,
                    )
                }
            };
            let (client, driver) = self.startup.start_on(stream, binding, timer).await?;
            drop(tokio::spawn(driver));
            Ok(client)
        }
    }
}
