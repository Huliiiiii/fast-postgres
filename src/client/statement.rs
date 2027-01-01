use std::marker::PhantomData;
use std::sync::Arc;

use asyncband::mpsc;

use crate::driver;
use crate::error::{DatabaseError, RequestError, SubmitError};
use crate::params::ParameterTypes;
use crate::wire;

#[derive(Debug, thiserror::Error)]
pub enum PrepareError {
    /// The prepare request could not be submitted to the driver.
    #[error(transparent)]
    Submission(#[from] SubmitError),
    /// The prepare request failed.
    #[error(transparent)]
    Request(#[from] RequestError),
    /// PostgreSQL prepared the SQL with different parameter types than declared.
    #[error(
        "prepared statement parameter OIDs differ from the declaration (expected {expected:?}, received {actual:?})"
    )]
    ParameterTypeMismatch {
        expected: &'static [u32],
        actual: Vec<u32>,
    },
}

impl PrepareError {
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        match self {
            Self::Request(error) => error.as_database_error(),
            Self::Submission(_) | Self::ParameterTypeMismatch { .. } => None,
        }
    }
}

/// A statement name and the connection lease it belongs to.
///
/// The client assigns the name before sending `Parse`.
/// When PostgreSQL replies with `ParseComplete`, the driver moves this value into a [`ParsedStatement`].
pub(crate) struct NamedStatement {
    control_tx: mpsc::UnboundedSender<driver::ControlMessage>,
    connection_identity: Arc<driver::ConnectionState>,
    lease_generation: u64,
    name: String,
}

impl NamedStatement {
    pub(super) fn new(handle: &driver::DriverHandle, lease_generation: u64) -> Self {
        const PREFIX: &str = "tinypg_";
        let mut digits = itoa::Buffer::new();
        let id = digits.format(handle.next_id());
        let mut name = String::with_capacity(PREFIX.len() + id.len());
        name.push_str(PREFIX);
        name.push_str(id);

        Self {
            control_tx: handle.control_tx.clone(),
            connection_identity: Arc::clone(&handle.connection_state),
            lease_generation,
            name,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

/// A named statement that PostgreSQL has acknowledged with `ParseComplete`.
pub(crate) struct ParsedStatement {
    named: NamedStatement,
    pub(crate) prepared_columns: Option<Arc<[wire::ColumnMeta]>>,
}

impl ParsedStatement {
    pub(crate) fn new(named: NamedStatement) -> Self {
        Self {
            named,
            prepared_columns: None,
        }
    }
}

impl Drop for ParsedStatement {
    fn drop(&mut self) {
        let named = &mut self.named;
        let _ = named
            .control_tx
            .send(driver::ControlMessage::CloseStatement {
                lease_generation: named.lease_generation,
                name: std::mem::take(&mut named.name),
            });
    }
}

#[derive(Clone)]
pub(crate) struct StatementHandle(Arc<ParsedStatement>);

impl StatementHandle {
    pub(crate) fn new(statement: ParsedStatement) -> Self {
        Self(Arc::new(statement))
    }

    pub(super) fn name(&self) -> &str {
        self.0.named.name()
    }

    pub(crate) fn prepared_columns(&self) -> Option<&Arc<[wire::ColumnMeta]>> {
        self.0.prepared_columns.as_ref()
    }

    pub(super) fn belongs_to(&self, handle: &driver::DriverHandle, lease_generation: u64) -> bool {
        let named = &self.0.named;
        named.lease_generation == lease_generation
            && Arc::ptr_eq(&named.connection_identity, &handle.connection_state)
    }
}

/// A shared prepared statement with its parameter types.
///
/// Only valid for the lease that prepared it.
pub struct Statement<P: ParameterTypes> {
    pub(super) handle: StatementHandle,
    types: PhantomData<fn() -> P>,
}

impl<P: ParameterTypes> Statement<P> {
    pub(super) fn new(handle: StatementHandle) -> Self {
        Self {
            handle,
            types: PhantomData,
        }
    }

    /// Returns the PostgreSQL parameter OIDs in SQL placeholder order.
    pub fn parameter_oids(&self) -> &'static [u32] {
        P::OIDS
    }
}

impl<P: ParameterTypes> Clone for Statement<P> {
    fn clone(&self) -> Self {
        Self::new(self.handle.clone())
    }
}
