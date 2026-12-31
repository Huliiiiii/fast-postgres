use std::future::Future;
use std::num::NonZeroUsize;

use futures_util::FutureExt;
#[cfg(unix)]
use futures_util::TryFutureExt;
use smol::net::TcpStream;
#[cfg(unix)]
use smol::net::unix::UnixStream;

use crate::client::Client;
use crate::pool::Pool;

#[cfg(unix)]
use super::runtime::unix_socket_path;
use super::runtime::{AttemptError, Endpoint, HOST_RESOLUTION_FAILED};
use super::{Config, ConnectError};

impl Config {
    /// Returns a connected PostgreSQL client and runs its driver in the background on smol.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, Config, ConnectError};
    ///
    /// async fn connect_local() -> Result<Client, ConnectError> {
    ///     let config = Config::from_url("postgresql://app@127.0.0.1/mydb?sslmode=disable")?;
    ///     config.connect_smol().await
    /// }
    /// ```
    pub fn connect_smol(&self) -> impl Future<Output = Result<Client, ConnectError>> {
        let timer = |deadline| smol::Timer::at(deadline).map(|_| ());
        async move {
            let (client, driver) = match &self.endpoint {
                Endpoint::Tcp { host, port, tls } => {
                    let addresses = smol::net::resolve((host.as_str(), *port))
                        .await
                        .map_err(ConnectError::context(HOST_RESOLUTION_FAILED))?;
                    let connect = |address| async move {
                        let stream = TcpStream::connect(address)
                            .await
                            .map_err(AttemptError::Connect)?;
                        stream.set_nodelay(true).map_err(AttemptError::SetNoDelay)?;
                        Ok(stream)
                    };
                    self.connect_addresses(addresses, connect, tls.as_ref(), timer)
                        .await?
                }
                #[cfg(unix)]
                Endpoint::Unix { directory, port } => {
                    let path = unix_socket_path(directory, *port);
                    let connect = |path| UnixStream::connect(path).map_err(AttemptError::Connect);
                    self.connect_addresses([path.as_path()], connect, None, timer)
                        .await?
                }
            };
            smol::spawn(driver).detach();
            Ok(client)
        }
    }

    /// Creates a pool that calls [`Config::connect_smol`] on demand.
    pub fn pool_smol(self, max_connections: NonZeroUsize) -> Pool {
        Pool::with_connector(max_connections, move || {
            let config = self.clone();
            async move { config.connect_smol().await }
        })
    }
}
