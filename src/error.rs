mod session;

use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::io;
use std::num::NonZeroU32;
use std::sync::Arc;

use futures_channel::oneshot;

pub use session::SessionEnd;

/// A malformed or unexpected message from PostgreSQL.
#[derive(Debug)]
pub struct ProtocolError {
    message: Cow<'static, str>,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ProtocolError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as &dyn Error)
    }
}

impl ProtocolError {
    pub(crate) fn new(message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    pub(crate) fn with_source(
        message: impl Into<Cow<'static, str>>,
        source: impl Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(source)),
        }
    }
}

/// An error reported by PostgreSQL.
#[derive(Clone, Debug)]
pub struct DatabaseError(Arc<DatabaseErrorInner>);

#[derive(Debug)]
pub(crate) struct DatabaseErrorInner {
    pub(crate) code: [u8; 5],
    pub(crate) message: String,
    pub(crate) detail: Option<String>,
    pub(crate) hint: Option<String>,
    pub(crate) position: Option<NonZeroU32>,
    pub(crate) schema: Option<String>,
    pub(crate) table: Option<String>,
    pub(crate) column: Option<String>,
    pub(crate) constraint: Option<String>,
}

impl DatabaseError {
    pub(crate) fn new(inner: DatabaseErrorInner) -> Self {
        Self(Arc::new(inner))
    }

    /// The SQLSTATE reported by PostgreSQL.
    pub fn code(&self) -> &str {
        std::str::from_utf8(&self.0.code)
            .expect("the validated SQLSTATE should contain only ASCII bytes")
    }

    /// The primary error message reported by PostgreSQL.
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// Additional details PostgreSQL provided about the error.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.0.detail.as_deref()
    }

    /// PostgreSQL's suggestion for resolving the error.
    #[must_use]
    pub fn hint(&self) -> Option<&str> {
        self.0.hint.as_deref()
    }

    /// The error position reported by PostgreSQL in the original query.
    ///
    /// PostgreSQL counts characters starting at 1.
    #[must_use]
    pub fn position(&self) -> Option<u32> {
        self.0.position.map(NonZeroU32::get)
    }

    /// The schema name reported by PostgreSQL.
    #[must_use]
    pub fn schema(&self) -> Option<&str> {
        self.0.schema.as_deref()
    }

    /// The table name reported by PostgreSQL.
    #[must_use]
    pub fn table(&self) -> Option<&str> {
        self.0.table.as_deref()
    }

    /// The column name reported by PostgreSQL.
    #[must_use]
    pub fn column(&self) -> Option<&str> {
        self.0.column.as_deref()
    }

    /// The constraint name reported by PostgreSQL.
    #[must_use]
    pub fn constraint(&self) -> Option<&str> {
        self.0.constraint.as_deref()
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PostgreSQL error {}: {}", self.code(), self.message())
    }
}

impl Error for DatabaseError {}

/// Identifies the operation that failed when transport I/O or message encoding returns an I/O error.
/// Its display message names the operation, and its source retains the original error.
#[derive(Debug, thiserror::Error)]
#[error("{context}")]
pub(crate) struct OperationError {
    context: &'static str,
    #[source]
    source: io::Error,
}

impl OperationError {
    pub(crate) fn new(context: &'static str, source: io::Error) -> Self {
        Self { context, source }
    }
}

/// Why a request could not be submitted to the driver.
#[derive(Clone, Debug, thiserror::Error)]
pub enum SubmitError {
    #[error("prepared statement belongs to another lease")]
    StatementOutsideLease,
    #[error("SQL contains a NUL byte")]
    SqlContainsNul,
    #[error(transparent)]
    Encode(Arc<dyn Error + Send + Sync>),
    #[error(
        "PostgreSQL {message} message exceeds the {max_bytes}-byte limit (including the message tag and length field)"
    )]
    MessageTooLarge {
        /// PostgreSQL frontend message name.
        message: &'static str,
        /// Maximum encoded size in bytes, including the message tag and length field.
        max_bytes: usize,
    },
    #[error("PostgreSQL connection is closed")]
    Closed,
}

impl SubmitError {
    pub(crate) fn message_too_large(message: &'static str, max_bytes: usize) -> Self {
        Self::MessageTooLarge { message, max_bytes }
    }

    pub(crate) fn encode(context: &'static str, source: io::Error) -> Self {
        Self::Encode(Arc::new(OperationError::new(context, source)))
    }
}

/// Why the driver could not dispatch a submitted request.
#[derive(Clone, Debug, thiserror::Error)]
pub enum DispatchFailure {
    #[error("the request's PostgreSQL lease is no longer active")]
    LeaseInactive,
    #[error("the request's PostgreSQL transaction scope is not active")]
    TransactionScopeInactive,
    #[error("a transaction started by SQL must end before starting a driver-managed transaction")]
    UnmanagedTransactionOpen,
    #[error("the driver is cleaning up an abandoned PostgreSQL transaction")]
    TransactionCleanup,
    #[error("the PostgreSQL transaction must be rolled back")]
    RollbackOnly,
    #[error(transparent)]
    SessionEnded(#[from] SessionEnd),
}

/// Why the driver could not confirm the outcome of a request.
#[derive(Clone, Debug)]
pub enum OutcomeUnknownCause {
    /// The PostgreSQL session ended before the outcome was known.
    SessionEnded(SessionEnd),
    /// The request's completion notification was lost.
    #[non_exhaustive]
    CompletionLost {
        /// The error encountered while receiving the completion notification.
        source: Arc<dyn Error + Send + Sync>,
    },
}

impl fmt::Display for OutcomeUnknownCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SessionEnded(end) => fmt::Display::fmt(end, f),
            Self::CompletionLost { .. } => {
                f.write_str("the PostgreSQL driver did not deliver the command result")
            }
        }
    }
}

impl Error for OutcomeUnknownCause {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::SessionEnded(end) => end.source(),
            Self::CompletionLost { source } => Some(source.as_ref()),
        }
    }
}

/// What is known about a failed request.
#[derive(Clone, Debug)]
pub enum RequestError {
    /// The request was never sent to PostgreSQL.
    NotDispatched(DispatchFailure),
    /// The request may have executed without a confirmed outcome.
    OutcomeUnknown(OutcomeUnknownCause),
    /// PostgreSQL reported an error for this request.
    Database(DatabaseError),
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotDispatched(_) => "request was not sent to PostgreSQL",
            Self::OutcomeUnknown(_) => "PostgreSQL request outcome is unknown",
            Self::Database(_) => "PostgreSQL reported an error for the request",
        })
    }
}

impl Error for RequestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(match self {
            Self::NotDispatched(error) => error,
            Self::OutcomeUnknown(OutcomeUnknownCause::SessionEnded(end)) => end,
            Self::OutcomeUnknown(error) => error,
            Self::Database(error) => error,
        })
    }
}

impl RequestError {
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        match self {
            Self::Database(error) => Some(error),
            Self::NotDispatched(_) | Self::OutcomeUnknown(_) => None,
        }
    }

    pub(crate) fn outcome_unknown(end: SessionEnd) -> Self {
        Self::OutcomeUnknown(OutcomeUnknownCause::SessionEnded(end))
    }

    pub(crate) fn completion_lost(error: oneshot::Canceled) -> Self {
        Self::OutcomeUnknown(OutcomeUnknownCause::CompletionLost {
            source: Arc::new(error),
        })
    }
}

impl From<DispatchFailure> for RequestError {
    fn from(error: DispatchFailure) -> Self {
        Self::NotDispatched(error)
    }
}

impl From<DatabaseError> for RequestError {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}

/// A failure while submitting or executing a command.
#[derive(Clone, Debug, thiserror::Error)]
pub enum ExecuteError {
    /// The request could not be submitted to the driver.
    #[error(transparent)]
    Submission(#[from] SubmitError),
    /// The driver reported a request failure after submission.
    #[error(transparent)]
    Request(#[from] RequestError),
}

impl ExecuteError {
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        match self {
            Self::Request(error) => error.as_database_error(),
            Self::Submission(_) => None,
        }
    }
}
