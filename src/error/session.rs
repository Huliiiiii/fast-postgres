use std::error::Error;
use std::fmt;
use std::io;
use std::sync::Arc;

use super::{DatabaseError, OperationError, ProtocolError};

/// The reason a session was retired after a failure.
#[derive(Debug, thiserror::Error)]
enum SessionFailure {
    #[error(transparent)]
    Io(OperationError),
    #[error(transparent)]
    Protocol(ProtocolError),
    #[error("PostgreSQL reported client_encoding {reported:?}; UTF8 is required")]
    UnsupportedClientEncoding { reported: String },
    #[error("PostgreSQL response exceeds the size limit")]
    ResponseTooLarge,
    #[error("PostgreSQL connection cleanup timed out")]
    CleanupTimeout,
    #[error("{context}")]
    Database {
        context: &'static str,
        #[source]
        source: DatabaseError,
    },
}

/// Why the driver could no longer use the session.
///
/// Follow the [`Error::source`] chain for the operation that failed and its cause.
#[derive(Clone, Debug)]
pub struct SessionEnd(Option<Arc<SessionFailure>>);

impl SessionEnd {
    pub(crate) fn closed() -> Self {
        Self(None)
    }

    fn from_failure(failure: SessionFailure) -> Self {
        Self(Some(Arc::new(failure)))
    }

    #[cfg(test)]
    pub(crate) fn is_cleanup_timeout(&self) -> bool {
        matches!(self.0.as_deref(), Some(SessionFailure::CleanupTimeout))
    }

    pub(crate) fn io(context: &'static str, source: io::Error) -> Self {
        Self::from_failure(SessionFailure::Io(OperationError::new(context, source)))
    }

    pub(crate) fn protocol(error: ProtocolError) -> Self {
        Self::from_failure(SessionFailure::Protocol(error))
    }

    pub(crate) fn unsupported_client_encoding(reported: String) -> Self {
        Self::from_failure(SessionFailure::UnsupportedClientEncoding { reported })
    }

    #[cold]
    #[optimize(size)]
    pub(crate) fn decode_message(operation: Option<&'static str>, source: ProtocolError) -> Self {
        let error = match operation {
            Some(operation) => ProtocolError::with_source(
                format!("failed to decode a server message while {operation}"),
                source,
            ),
            None => source,
        };
        Self::protocol(error)
    }

    pub(crate) fn response_too_large() -> Self {
        Self::from_failure(SessionFailure::ResponseTooLarge)
    }

    pub(crate) fn cleanup_timeout() -> Self {
        Self::from_failure(SessionFailure::CleanupTimeout)
    }

    pub(crate) fn cleanup(error: DatabaseError) -> Self {
        Self::from_failure(SessionFailure::Database {
            context: "PostgreSQL transaction cleanup failed",
            source: error,
        })
    }

    pub(crate) fn reset(error: DatabaseError) -> Self {
        Self::from_failure(SessionFailure::Database {
            context: "PostgreSQL lease reset failed",
            source: error,
        })
    }

    pub(crate) fn fatal(error: DatabaseError) -> Self {
        Self::from_failure(SessionFailure::Database {
            context: "PostgreSQL terminated the session",
            source: error,
        })
    }
}

impl fmt::Display for SessionEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_some() {
            f.write_str("PostgreSQL session ended")
        } else {
            f.write_str("PostgreSQL connection is closed")
        }
    }
}

impl Error for SessionEnd {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(match self.0.as_deref()? {
            SessionFailure::Io(error) => error,
            SessionFailure::Protocol(error) => error,
            failure => failure,
        })
    }
}
