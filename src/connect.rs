#[cfg(async_runtime)]
mod runtime;
#[cfg(feature = "smol")]
mod smol;
mod startup;
#[cfg(all(async_runtime, feature = "tls"))]
mod tls;
#[cfg(feature = "tokio")]
mod tokio;
#[cfg(async_runtime)]
mod url;

use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::io;
use std::io::{Read, Write};
use std::time::Instant;

use futures_util::TryFutureExt;
use futures_util::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use postgres_protocol::message::backend::PARAMETER_STATUS_TAG;

use crate::blocking;
use crate::client::Client;
use crate::driver;
use crate::error::{DatabaseError, ProtocolError};
use crate::wire;

#[cfg(all(async_runtime, feature = "tls"))]
pub use self::runtime::ChannelBinding;
#[cfg(async_runtime)]
pub use self::runtime::{Config, Endpoint};
use self::startup::{ScramBinding, Startup, StartupAction, StartupServerMessage};
#[cfg(all(async_runtime, feature = "tls"))]
pub use self::tls::Tls;

/// A failure during connection setup.
#[derive(thiserror::Error)]
#[error("{context}")]
pub struct ConnectError {
    context: Cow<'static, str>,
    diagnostics: Option<Box<str>>,
    #[source]
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl fmt::Debug for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            let mut debug = f.debug_struct("ConnectError");
            debug.field("context", &self.context);
            if let Some(diagnostics) = &self.diagnostics {
                debug.field("diagnostics", diagnostics);
            }
            return debug.field("source", &self.source).finish();
        }

        if let Some(diagnostics) = &self.diagnostics {
            return f.write_str(diagnostics);
        }

        f.write_str(&self.context)?;
        self.write_causes(f, 2)
    }
}

impl ConnectError {
    fn write_causes(&self, out: &mut impl fmt::Write, mut indent: usize) -> fmt::Result {
        let mut cause = self.source();
        while let Some(source) = cause {
            let message = source.downcast_ref::<DatabaseError>().map_or_else(
                || source.to_string(),
                |db| format!("{} (SQLSTATE {})", db.message(), db.code()),
            );
            for line in message.lines() {
                write!(out, "\n{:indent$}{line}", "")?;
            }
            indent += 2;
            cause = source.source();
        }
        Ok(())
    }

    /// Returns the server error, including its SQLSTATE, if PostgreSQL rejected the connection.
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        self.source()?.downcast_ref()
    }

    fn new(context: impl Into<Cow<'static, str>>) -> Self {
        Self {
            context: context.into(),
            diagnostics: None,
            source: None,
        }
    }

    fn context<E: Error + Send + Sync + 'static>(context: &'static str) -> impl FnOnce(E) -> Self {
        move |source| Self::with_source(context, source)
    }

    fn with_source(
        context: impl Into<Cow<'static, str>>,
        source: impl Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            context: context.into(),
            diagnostics: None,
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

impl From<wire::BackendDecodeError> for ConnectError {
    fn from(error: wire::BackendDecodeError) -> Self {
        match error {
            wire::BackendDecodeError::Protocol(source) => source.into(),
            wire::BackendDecodeError::UnsupportedClientEncoding { reported } => Self::new(format!(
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
    let write_error = ConnectError::context(write_context);
    let flush_error = ConnectError::context(flush_context);
    async move {
        stream.write_all(bytes).await.map_err(write_error)?;
        stream.flush().await.map_err(flush_error)
    }
}

fn parse_startup_header(header: &[u8; wire::HEADER_LEN]) -> Result<(u8, usize), ConnectError> {
    let (tag, frame_len) = wire::parse_frame_header(header)?
        .expect("read_exact should have filled the startup response header");
    Ok((tag, frame_len - wire::HEADER_LEN))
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
    let mut header = [0; wire::HEADER_LEN];
    async move {
        stream
            .read_exact(&mut header)
            .await
            .map_err(ConnectError::context(READ_STARTUP_HEADER))?;
        let (tag, body_len) = parse_startup_header(&header)?;
        let mut body = Vec::new();
        while let Some(chunk) = next_startup_body_chunk(&mut body, body_len) {
            stream
                .read_exact(chunk)
                .await
                .map_err(ConnectError::context(READ_STARTUP_BODY))?;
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
        wire::validate_parameter_status(body)?;
        return Ok(StartupAction::Read(startup));
    }
    startup.receive(StartupServerMessage::parse(tag, body)?)
}

fn start_blocking_on<S: Read + Write>(
    mut stream: S,
    mut action: StartupAction<'_>,
) -> Result<blocking::Client<S>, ConnectError> {
    loop {
        let startup = match action {
            StartupAction::Write { bytes, startup } => {
                stream
                    .write_all(&bytes)
                    .map_err(ConnectError::context(WRITE_STARTUP))?;
                driver::retry_interrupted(|| stream.flush())
                    .map_err(ConnectError::context(FLUSH_STARTUP))?;
                startup
            }
            StartupAction::Read(startup) => startup,
            StartupAction::Ready => return Ok(blocking::Client::attach(stream)),
        };
        let mut header = [0; wire::HEADER_LEN];
        stream
            .read_exact(&mut header)
            .map_err(ConnectError::context(READ_STARTUP_HEADER))?;
        let (tag, body_len) = parse_startup_header(&header)?;
        let mut body = Vec::new();
        while let Some(chunk) = next_startup_body_chunk(&mut body, body_len) {
            stream
                .read_exact(chunk)
                .map_err(ConnectError::context(READ_STARTUP_BODY))?;
        }
        action = receive_startup_frame(startup, tag, &body)?;
    }
}

/// Credentials and settings for starting a PostgreSQL session.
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
    /// The application name to send to PostgreSQL at startup.
    pub application_name: Option<String>,
}

impl StartupConfig {
    fn start_on<F>(
        &self,
        mut stream: impl Transport + 'static,
        binding: Option<ScramBinding>,
        timer: impl Fn(Instant) -> F + Send + 'static,
    ) -> impl Future<Output = Result<(Client, driver::Driver), ConnectError>>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        async move {
            let mut action = Startup::start(self, binding)?;
            loop {
                let (startup, bytes) = match action {
                    StartupAction::Write { bytes, startup } => (startup, Some(bytes)),
                    StartupAction::Read(startup) => (startup, None),
                    StartupAction::Ready => break,
                };
                if let Some(bytes) = bytes {
                    write_connection_message(&mut stream, &bytes, WRITE_STARTUP, FLUSH_STARTUP)
                        .await?;
                }
                let (tag, body) = read_startup_frame(&mut stream).await?;
                action = receive_startup_frame(startup, tag, &body)?;
            }

            Ok(stream)
        }
        .map_ok(move |stream| {
            let (handle, lease_generation, driver) = driver::attach(stream, timer);
            (Client::new(handle, lease_generation), driver)
        })
    }

    /// Starts a PostgreSQL session over a connected blocking transport.
    pub fn connect_blocking_on<S: Read + Write>(
        &self,
        transport: S,
    ) -> Result<blocking::Client<S>, ConnectError> {
        start_blocking_on(transport, Startup::start(self, None)?)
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
    /// use smol::{Timer, net::TcpStream};
    ///
    /// fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     smol::block_on(async {
    ///         let transport = TcpStream::connect(("127.0.0.1", 5432)).await?;
    ///         let startup = StartupConfig {
    ///             user: "postgres".into(),
    ///             database: "postgres".into(),
    ///             password: None,
    ///             application_name: None,
    ///         };
    ///         let (_client, driver) = startup
    ///             .connect_on(transport, |deadline| async move {
    ///                 Timer::at(deadline).await;
    ///             })
    ///             .await?;
    ///         smol::spawn(driver).detach();
    ///
    ///         Ok(())
    ///     })
    /// }
    /// ```
    pub fn connect_on<F>(
        &self,
        transport: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
        timer: impl Fn(Instant) -> F + Send + 'static,
    ) -> impl Future<Output = Result<(Client, driver::Driver), ConnectError>>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.start_on(transport, None, timer)
    }
}
