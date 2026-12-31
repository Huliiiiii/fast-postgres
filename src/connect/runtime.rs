#[cfg(test)]
mod tests;

#[cfg(not(feature = "tls"))]
pub(super) use std::convert::Infallible as Tls;
use std::fmt::{self, Write as _};
use std::future::Future;
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::time::{Duration, Instant};

use futures_util::future::{Either, select};

use crate::client::Client;
use crate::driver;

#[cfg(feature = "tls")]
pub(super) use super::tls::Tls;
use super::{ConnectError, StartupConfig, Transport};

pub(super) const HOST_RESOLUTION_FAILED: &str = "failed to resolve the PostgreSQL host";

pub(super) enum AttemptError {
    Connect(io::Error),
    SetNoDelay(io::Error),
    Timeout,
    Stop(ConnectError),
}

impl AttemptError {
    fn at_address(self, address: impl fmt::Debug, diagnostics: &mut String) -> ConnectError {
        let (error, stage) = match self {
            Self::Connect(source) => (
                ConnectError::with_source(format!("could not connect to {address:?}"), source),
                None,
            ),
            Self::Timeout => (
                ConnectError::new(format!("connection to {address:?} timed out")),
                Some("connection timed out".into()),
            ),
            Self::SetNoDelay(source) => {
                let stage = "failed to set TCP_NODELAY on the socket";
                (
                    ConnectError::with_source(format!("{stage} ({address:?})"), source),
                    Some(stage.into()),
                )
            }
            Self::Stop(error) => {
                let (context, stage) = if error.as_database_error().is_some() {
                    (
                        format!("PostgreSQL rejected the connection to {address:?}"),
                        None,
                    )
                } else {
                    (format!("{error} ({address:?})"), Some(error.context))
                };
                (
                    ConnectError {
                        context: context.into(),
                        ..error
                    },
                    stage,
                )
            }
        };

        if !diagnostics.is_empty() {
            write!(diagnostics, "\n\n  {address:?}").unwrap();
            if let Some(stage) = stage {
                for line in stage.lines() {
                    write!(diagnostics, "\n    {line}").unwrap();
                }
                error.write_causes(diagnostics, 6).unwrap();
            } else {
                error.write_causes(diagnostics, 4).unwrap();
            }
        }
        error
    }
}

/// Configuration for opening a PostgreSQL connection.
#[derive(Clone)]
pub struct Config {
    /// The server address and transport.
    pub endpoint: Endpoint,
    /// The timeout applies separately to each resolved address.
    /// A zero duration disables the timeout.
    pub connect_timeout: Option<Duration>,
    /// The credentials and session settings to use during connection startup.
    pub startup: StartupConfig,
}

impl Config {
    pub(super) fn connect_addresses<Address, Stream, ConnectFuture, TimerFuture>(
        &self,
        addresses: impl IntoIterator<Item = Address>,
        connect: impl Fn(Address) -> ConnectFuture,
        tls: Option<&Tls>,
        timer: impl Fn(Instant) -> TimerFuture + Copy + Send + 'static,
    ) -> impl Future<Output = Result<(Client, driver::Driver), ConnectError>>
    where
        Address: Copy + fmt::Debug,
        Stream: Transport + 'static,
        ConnectFuture: Future<Output = Result<Stream, AttemptError>>,
        TimerFuture: Future<Output = ()> + Send + 'static,
    {
        let timeout = self.connect_timeout.filter(|duration| !duration.is_zero());
        async move {
            let mut addresses = addresses.into_iter();
            let Some(mut address) = addresses.next() else {
                return Err(ConnectError::new(
                    "no addresses found for the PostgreSQL host",
                ));
            };

            let mut diagnostics = String::new();
            loop {
                let deadline = timeout.and_then(|duration| Instant::now().checked_add(duration));
                let attempt = async {
                    let stream = connect(address).await?;
                    let (stream, binding): (Box<dyn Transport>, _) = match tls {
                        #[cfg(feature = "tls")]
                        Some(tls) => tls.connect(stream).await.map_err(AttemptError::Stop)?,
                        _ => (Box::new(stream), None),
                    };
                    self.startup
                        .start_on(stream, binding, timer)
                        .await
                        .map_err(AttemptError::Stop)
                };

                let result = if let Some(deadline) = deadline {
                    match select(pin!(attempt), pin!(timer(deadline))).await {
                        Either::Left((result, _)) => result,
                        Either::Right(_) => Err(AttemptError::Timeout),
                    }
                } else {
                    attempt.await
                };

                let (error, next) = match result {
                    Ok(connection) => return Ok(connection),
                    Err(error @ AttemptError::Stop(_)) => (error, None),
                    Err(error) => (error, addresses.next()),
                };
                if next.is_some() && diagnostics.is_empty() {
                    diagnostics.push_str("could not connect to PostgreSQL");
                }
                let mut error = error.at_address(address, &mut diagnostics);
                let Some(next) = next else {
                    if !diagnostics.is_empty() {
                        error.diagnostics = Some(diagnostics.into_boxed_str());
                    }
                    return Err(error);
                };
                address = next;
            }
        }
    }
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

/// Controls whether SCRAM authentication uses channel binding.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChannelBinding {
    Disable,
    #[default]
    Prefer,
    Require,
}

#[cfg(unix)]
pub(super) fn unix_socket_path(directory: &Path, port: u16) -> PathBuf {
    directory.join(format!(".s.PGSQL.{port}"))
}
