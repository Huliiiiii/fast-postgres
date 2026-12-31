use std::future::Future;

use futures_util::FutureExt;
use smol::net::TcpStream;
#[cfg(unix)]
use smol::net::unix::UnixStream;

use crate::client::Client;

use super::runtime::{Endpoint, open_tcp};
#[cfg(unix)]
use super::runtime::{open_unix, unix_socket_path};
use super::{Config, ConnectError, start_on};

impl Config {
    /// Returns a connected PostgreSQL client and runs its driver in the background on smol.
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
    ///     config.connect_smol().await
    /// }
    /// ```
    pub fn connect_smol(&self) -> impl Future<Output = Result<Client, ConnectError>> {
        let timer = |deadline| smol::Timer::at(deadline).map(|_| ());
        async move {
            let startup = self.startup.startup()?;
            let stream = match &self.endpoint {
                Endpoint::Tcp { host, port, tls } => {
                    open_tcp(
                        TcpStream::connect((host.as_str(), *port)),
                        |stream| stream.set_nodelay(true),
                        tls.as_ref(),
                    )
                    .await?
                }
                #[cfg(unix)]
                Endpoint::Unix { directory, port } => {
                    let path = unix_socket_path(directory, *port);
                    open_unix(UnixStream::connect(path)).await?
                }
            };
            let (client, driver) = start_on(stream, timer, || Ok(startup)).await?;
            smol::spawn(driver).detach();
            Ok(client)
        }
    }
}
