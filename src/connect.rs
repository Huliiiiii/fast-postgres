#[cfg(any(feature = "smol", feature = "tokio"))]
mod runtime;
#[cfg(feature = "smol")]
mod smol;
mod startup;
#[cfg(any(feature = "smol", feature = "tokio"))]
mod tls;
#[cfg(feature = "tokio")]
mod tokio;

use std::borrow::Cow;
use std::error::Error;
use std::future::Future;
use std::io;
use std::io::{Read, Write};
use std::time::Instant;

use futures_util::FutureExt;
use futures_util::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use postgres_protocol::message::backend::PARAMETER_STATUS_TAG;

use crate::blocking::BlockingClient;
use crate::client::Client;
use crate::driver::{self, Driver, retry_interrupted};
use crate::error::{DatabaseError, ProtocolError};
use crate::wire::{BackendDecodeError, HEADER_LEN, parse_frame_header, validate_parameter_status};

#[cfg(any(feature = "smol", feature = "tokio"))]
pub use self::runtime::{Config, Endpoint, Tls};
use self::startup::{Startup, StartupAction, StartupServerMessage};

/// A failure during connection setup.
#[derive(Debug, thiserror::Error)]
#[error("{context}")]
pub struct ConnectError {
    context: Cow<'static, str>,
    #[source]
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl ConnectError {
    /// Returns the server error, including its SQLSTATE, if PostgreSQL rejected the connection.
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        self.source.as_deref()?.downcast_ref()
    }

    fn new(context: impl Into<Cow<'static, str>>) -> Self {
        Self {
            context: context.into(),
            source: None,
        }
    }

    fn with_source(context: &'static str, source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            context: context.into(),
            source: Some(Box::new(source)),
        }
    }
}

impl From<DatabaseError> for ConnectError {
    fn from(source: DatabaseError) -> Self {
        Self::with_source("connection rejected by PostgreSQL", source)
    }
}

impl From<ProtocolError> for ConnectError {
    fn from(source: ProtocolError) -> Self {
        Self::with_source(
            "invalid response during PostgreSQL connection setup",
            source,
        )
    }
}

impl From<BackendDecodeError> for ConnectError {
    fn from(error: BackendDecodeError) -> Self {
        match error {
            BackendDecodeError::Protocol(source) => source.into(),
            BackendDecodeError::UnsupportedClientEncoding { reported } => Self::new(format!(
                "PostgreSQL reported client_encoding {reported:?}; UTF8 is required"
            )),
        }
    }
}

impl From<io::Error> for ConnectError {
    fn from(source: io::Error) -> Self {
        Self::with_source("failed to establish a PostgreSQL connection", source)
    }
}

/// A bidirectional async byte stream for a PostgreSQL connection.
/// After startup, the driver uses the same stream to send requests and read responses.
trait Transport: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Transport for T {}

fn write_connection_message(
    stream: &mut (impl AsyncWrite + Unpin),
    bytes: &[u8],
    write_context: &'static str,
    flush_context: &'static str,
) -> impl Future<Output = Result<(), ConnectError>> {
    async move {
        match stream.write_all(bytes).await {
            Ok(()) => (flush_context, stream.flush().await),
            Err(source) => (write_context, Err(source)),
        }
    }
    .map(|(context, result)| result.map_err(|source| ConnectError::with_source(context, source)))
}

fn parse_startup_header(header: &[u8; HEADER_LEN]) -> Result<(u8, usize), ConnectError> {
    let (tag, frame_len) = parse_frame_header(header)?
        .expect("read_exact should have filled the startup response header");
    Ok((tag, frame_len - HEADER_LEN))
}

/// Extends a startup body whose existing bytes have been read in full and returns the next slice to fill.
fn next_startup_body_chunk(body: &mut Vec<u8>, body_len: usize) -> Option<&mut [u8]> {
    const INITIAL_CHUNK_BYTES: usize = 1024;

    let filled = body.len();
    if filled == body_len {
        return None;
    }

    let chunk_len = filled.max(INITIAL_CHUNK_BYTES).min(body_len - filled);
    // Cap geometric growth at the declared length, including on 32-bit targets.
    body.reserve_exact(chunk_len);
    body.resize(filled + chunk_len, 0);
    Some(&mut body[filled..])
}

const READ_STARTUP_HEADER: &str = "failed to read the startup response header";
const READ_STARTUP_BODY: &str = "failed to read the startup response body";
const WRITE_STARTUP: &str = "failed to write a PostgreSQL startup message";
const FLUSH_STARTUP: &str = "failed to flush a PostgreSQL startup message";

fn read_startup_frame(
    stream: &mut impl Transport,
) -> impl Future<Output = Result<(u8, Vec<u8>), ConnectError>> {
    let mut header = [0; HEADER_LEN];
    async move {
        stream
            .read_exact(&mut header)
            .await
            .map_err(|source| ConnectError::with_source(READ_STARTUP_HEADER, source))?;
        let (tag, body_len) = parse_startup_header(&header)?;
        let mut body = Vec::new();
        while let Some(chunk) = next_startup_body_chunk(&mut body, body_len) {
            stream
                .read_exact(chunk)
                .await
                .map_err(|source| ConnectError::with_source(READ_STARTUP_BODY, source))?;
        }
        Ok((tag, body))
    }
}

fn receive_startup_frame<'a>(
    startup: Startup<'a>,
    tag: u8,
    body: &[u8],
) -> Result<StartupAction<'a>, ConnectError> {
    if tag == PARAMETER_STATUS_TAG {
        validate_parameter_status(body)?;
        return Ok(StartupAction::Read(startup));
    }
    startup.receive(StartupServerMessage::parse(tag, body)?)
}

fn start_on<'a, F>(
    mut stream: impl Transport + 'static,
    timer: impl Fn(Instant) -> F + Send + 'static,
    startup: impl FnOnce() -> Result<StartupAction<'a>, ConnectError>,
) -> impl Future<Output = Result<(Client, Driver), ConnectError>>
where
    F: Future<Output = ()> + Send + 'static,
{
    async move {
        let mut action = startup()?;
        loop {
            let (startup, bytes) = match action {
                StartupAction::Write { bytes, startup } => (startup, Some(bytes)),
                StartupAction::Read(startup) => (startup, None),
                StartupAction::Ready => break,
            };
            if let Some(bytes) = bytes {
                write_connection_message(&mut stream, &bytes, WRITE_STARTUP, FLUSH_STARTUP).await?;
            }
            let (tag, body) = read_startup_frame(&mut stream).await?;
            action = receive_startup_frame(startup, tag, &body)?;
        }

        let (handle, lease_generation, driver) = driver::attach(stream, timer);
        Ok((Client::new(handle, lease_generation), driver))
    }
}

fn start_blocking_on<S: Read + Write>(
    mut stream: S,
    mut action: StartupAction<'_>,
) -> Result<BlockingClient<S>, ConnectError> {
    loop {
        let startup = match action {
            StartupAction::Write { bytes, startup } => {
                stream
                    .write_all(&bytes)
                    .map_err(|source| ConnectError::with_source(WRITE_STARTUP, source))?;
                retry_interrupted(|| stream.flush())
                    .map_err(|source| ConnectError::with_source(FLUSH_STARTUP, source))?;
                startup
            }
            StartupAction::Read(startup) => startup,
            StartupAction::Ready => return Ok(BlockingClient::attach(stream)),
        };
        let mut header = [0; HEADER_LEN];
        stream
            .read_exact(&mut header)
            .map_err(|source| ConnectError::with_source(READ_STARTUP_HEADER, source))?;
        let (tag, body_len) = parse_startup_header(&header)?;
        let mut body = Vec::new();
        while let Some(chunk) = next_startup_body_chunk(&mut body, body_len) {
            stream
                .read_exact(chunk)
                .map_err(|source| ConnectError::with_source(READ_STARTUP_BODY, source))?;
        }
        action = receive_startup_frame(startup, tag, &body)?;
    }
}

/// The database and credentials for a PostgreSQL session.
///
/// Connections request and require a UTF-8 client encoding.
/// If PostgreSQL reports a change to another client encoding during use, the driver will close the connection.
#[derive(Clone)]
pub struct StartupConfig {
    /// The PostgreSQL user to connect as.
    pub user: String,
    /// The PostgreSQL database to connect to.
    pub database: String,
    /// The password to use if PostgreSQL requests password authentication.
    pub password: Option<String>,
}

impl StartupConfig {
    fn startup(&self) -> Result<StartupAction<'_>, ConnectError> {
        Startup::start(&self.user, &self.database, self.password.as_deref())
    }

    /// Starts a PostgreSQL session over a connected blocking transport.
    pub fn connect_blocking_on<S: Read + Write>(
        &self,
        transport: S,
    ) -> Result<BlockingClient<S>, ConnectError> {
        start_blocking_on(transport, self.startup()?)
    }

    /// Starts a PostgreSQL session over a connected asynchronous transport.
    ///
    /// The returned driver handles communication with PostgreSQL.
    /// Run it in a background task, as shown below.
    ///
    /// `timer` is used internally by the driver.
    /// `timer(deadline)` must return a future that waits until `deadline`.
    ///
    /// # Connecting with smol
    ///
    /// ```no_run
    /// use fast_postgres::StartupConfig;
    /// use futures_util::TryStreamExt;
    /// use smol::{Timer, net::TcpStream};
    ///
    /// fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     smol::block_on(async {
    ///         let transport = TcpStream::connect(("127.0.0.1", 5432)).await?;
    ///         let startup = StartupConfig {
    ///             user: "postgres".into(),
    ///             database: "postgres".into(),
    ///             password: None,
    ///         };
    ///         let (client, driver) = startup
    ///             .connect_on(transport, |deadline| async move {
    ///                 Timer::at(deadline).await;
    ///             })
    ///             .await?;
    ///         smol::spawn(driver).detach();
    ///
    ///         let rows = client
    ///             .query::<()>("SELECT 42", ())
    ///             .decode(|row| row.try_get::<i32>(0))
    ///             .await?;
    ///         assert_eq!(rows.try_collect::<Vec<_>>().await?, [42]);
    ///         Ok(())
    ///     })
    /// }
    /// ```
    pub fn connect_on<F>(
        &self,
        transport: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
        timer: impl Fn(Instant) -> F + Send + 'static,
    ) -> impl Future<Output = Result<(Client, Driver), ConnectError>>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        start_on(transport, timer, || self.startup())
    }
}
