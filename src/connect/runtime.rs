#[cfg(all(test, async_runtime))]
mod tests;

#[cfg(not(feature = "tls"))]
pub(super) use std::convert::Infallible as Tls;
use std::fmt::{self, Write as _};
#[cfg(async_runtime)]
use std::future::Future;
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(async_runtime)]
use std::pin::pin;
use std::time::{Duration, Instant};

#[cfg(async_runtime)]
use futures_util::future::{Either, select};

#[cfg(async_runtime)]
use crate::client::Client;
#[cfg(async_runtime)]
use crate::driver;

#[cfg(async_runtime)]
use super::Transport;
#[cfg(feature = "tls")]
pub(super) use super::tls::Tls;
use super::{ConnectError, StartupConfig};

pub(super) const HOST_RESOLUTION_FAILED: &str = "failed to resolve the PostgreSQL host";

pub(super) enum AttemptError {
    Connect(io::Error),
    SetNoDelay(io::Error),
    Timeout,
    Stop(ConnectError),
}

impl AttemptError {
    pub(super) fn at_address(
        self,
        address: impl fmt::Debug,
        diagnostics: &mut String,
    ) -> ConnectError {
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

pub(super) fn connect_deadline(timeout: Option<Duration>) -> Option<Instant> {
    timeout
        .filter(|duration| !duration.is_zero())
        .and_then(|duration| Instant::now().checked_add(duration))
}

pub(super) struct ConnectionAttempts<I: Iterator> {
    current: I::Item,
    remaining: I,
    timeout: Option<Duration>,
    diagnostics: String,
}

impl<I: Iterator<Item: Copy + fmt::Debug>> ConnectionAttempts<I> {
    pub(super) fn new(mut addresses: I, timeout: Option<Duration>) -> Result<Self, ConnectError> {
        let current = addresses
            .next()
            .ok_or_else(|| ConnectError::new("no addresses found for the PostgreSQL host"))?;
        Ok(Self {
            current,
            remaining: addresses,
            timeout,
            diagnostics: String::new(),
        })
    }

    pub(super) fn begin(&self) -> (I::Item, Option<Instant>) {
        (self.current, connect_deadline(self.timeout))
    }

    pub(super) fn retry(&mut self, error: AttemptError) -> Result<(), ConnectError> {
        let next = match error {
            AttemptError::Stop(_) => None,
            _ => self.remaining.next(),
        };
        if next.is_some() && self.diagnostics.is_empty() {
            self.diagnostics.push_str("could not connect to PostgreSQL");
        }
        let mut error = error.at_address(self.current, &mut self.diagnostics);
        let Some(next) = next else {
            if !self.diagnostics.is_empty() {
                error.diagnostics = Some(std::mem::take(&mut self.diagnostics).into_boxed_str());
            }
            return Err(error);
        };
        self.current = next;
        Ok(())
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
    #[cfg(async_runtime)]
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
        let addresses = addresses.into_iter();
        async move {
            let mut attempts = ConnectionAttempts::new(addresses, self.connect_timeout)?;
            loop {
                let (address, deadline) = attempts.begin();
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

                match result {
                    Ok(connection) => return Ok(connection),
                    Err(error) => attempts.retry(error)?,
                }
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
