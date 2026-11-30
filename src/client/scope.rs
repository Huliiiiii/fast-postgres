use std::future::Future;

use asyncband::mpsc;
use bytes::Bytes;
use futures_channel::oneshot;

use crate::driver::{ControlMessage, DriverHandle, RESULT_QUEUE_CAPACITY, Request, RequestCommand};
use crate::error::{DispatchFailure, ExecuteError, RequestError, SessionEnd, SubmitError};
use crate::params::{Encode, ParameterTypes};
use crate::wire::{self, PortalDescription};

use super::{NamedStatement, PrepareError, Rows, Statement, StatementHandle, Transaction};

enum QueryStatement<'a> {
    Text(&'a str),
    Prepared(&'a StatementHandle),
}

impl QueryStatement<'_> {
    fn validate(&self, handle: &DriverHandle, lease: u64) -> Result<(), SubmitError> {
        if let Self::Prepared(statement) = self
            && !statement.belongs_to(handle, lease)
        {
            return Err(SubmitError::StatementOutsideLease);
        }
        Ok(())
    }

    fn encode<P: ParameterTypes>(
        &self,
        values: &P::Values<'_>,
        description: PortalDescription,
    ) -> Result<(Bytes, Option<StatementHandle>), SubmitError> {
        values.with_bindings(|params| match *self {
            Self::Text(sql) => {
                let bytes = wire::query(
                    wire::Query::Text { sql, oids: P::OIDS },
                    params,
                    description,
                )?;
                Ok((bytes, None))
            }
            Self::Prepared(handle) => {
                let bytes = wire::query(
                    wire::Query::Prepared {
                        statement_name: handle.name(),
                    },
                    params,
                    description,
                )?;
                Ok((bytes, Some(handle.clone())))
            }
        })
    }
}

pub(super) struct Closed;

impl From<Closed> for SubmitError {
    fn from(_: Closed) -> Self {
        Self::Closed
    }
}

impl From<Closed> for RequestError {
    fn from(_: Closed) -> Self {
        DispatchFailure::SessionEnded(SessionEnd::closed()).into()
    }
}

/// Identifies the connection lease and transaction scope for an outgoing request.
#[derive(Clone, Copy)]
pub(super) struct RequestScope<'a> {
    handle: &'a DriverHandle,
    lease: u64,
    id: u64,
}

impl<'a> RequestScope<'a> {
    pub(super) fn new(handle: &'a DriverHandle, lease: u64) -> Self {
        Self {
            handle,
            lease,
            id: 0,
        }
    }

    pub(super) fn abort(self) {
        let _ = self.handle.control_tx.send(ControlMessage::AbortScope {
            lease_generation: self.lease,
            scope_id: self.id,
        });
    }

    /// Reserve a slot in the request queue for a new request.
    pub(super) fn reserve_slot(
        self,
    ) -> impl Future<Output = Result<mpsc::Permit<'a, Request>, Closed>> {
        let handle = self.handle;
        async move {
            if handle.is_closed() {
                return Err(Closed);
            }
            let slot = match handle.request_tx.try_reserve() {
                Ok(slot) => slot,
                Err(mpsc::TrySendError::Full(())) => {
                    handle.request_tx.reserve().await.map_err(|_| Closed)?
                }
                Err(mpsc::TrySendError::Disconnected(())) => return Err(Closed),
            };
            // Draining the queue during shutdown can grant a slot after the driver closes.
            if handle.is_closed() {
                return Err(Closed);
            }
            Ok(slot)
        }
    }

    /// Enqueues a request and returns its completion receiver.
    pub(super) fn enqueue<T, E>(
        self,
        slot: mpsc::Permit<'a, Request>,
        make_request: impl FnOnce(oneshot::Sender<Result<T, E>>) -> RequestCommand,
        bytes: Bytes,
    ) -> Result<oneshot::Receiver<Result<T, E>>, Closed> {
        // The driver can close while the caller encodes the request after reserving a slot.
        if self.handle.is_closed() {
            return Err(Closed);
        }
        let (completion_tx, completion_rx) = oneshot::channel();
        slot.send(Request {
            lease_generation: self.lease,
            scope_id: self.id,
            bytes,
            command: make_request(completion_tx),
        })
        .map_err(|_| Closed)?;
        Ok(completion_rx)
    }

    /// Sends a transaction request to the driver and returns a receiver for its result.
    pub(super) async fn send_transaction_request<T, E>(
        &self,
        make_request: impl FnOnce(oneshot::Sender<Result<T, E>>) -> RequestCommand,
    ) -> Result<oneshot::Receiver<Result<T, E>>, Closed> {
        let slot = self.reserve_slot().await?;
        self.enqueue(slot, make_request, Bytes::new())
    }

    fn send_query<P: ParameterTypes, F>(
        self,
        query: QueryStatement<'_>,
        values: P::Values<'_>,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'a, F>, SubmitError>> {
        async move {
            query.validate(self.handle, self.lease)?;
            let slot = self.reserve_slot().await?;
            let (bytes, named_statement) =
                query.encode::<P>(&values, PortalDescription::Include)?;

            let (row_events_tx, row_events_rx) = mpsc::bounded(RESULT_QUEUE_CAPACITY);
            let completion_recv = self.enqueue(
                slot,
                |completion_tx| RequestCommand::Query {
                    named_statement,
                    row_events_tx: Some(row_events_tx),
                    completion_tx,
                },
                bytes,
            )?;
            Ok(Rows::new(row_events_rx, completion_recv, decode))
        }
    }

    fn send_execute<P: ParameterTypes>(
        self,
        query: QueryStatement<'_>,
        values: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        async move {
            query.validate(self.handle, self.lease)?;
            let slot = self.reserve_slot().await.map_err(SubmitError::from)?;
            let (bytes, named_statement) = query.encode::<P>(&values, PortalDescription::Omit)?;

            let completion_recv = self
                .enqueue(
                    slot,
                    |completion_tx| RequestCommand::Query {
                        named_statement,
                        row_events_tx: None,
                        completion_tx,
                    },
                    bytes,
                )
                .map_err(SubmitError::from)?;
            completion_recv
                .await
                .unwrap_or_else(|error| Err(RequestError::completion_lost(error)))
                .map_err(ExecuteError::from)
        }
    }

    pub(super) fn query<P: ParameterTypes, F>(
        self,
        sql: &str,
        values: P::Values<'_>,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'a, F>, SubmitError>> {
        self.send_query::<P, _>(QueryStatement::Text(sql), values, decode)
    }

    pub(super) fn query_prepared<P: ParameterTypes, F>(
        self,
        statement: &Statement<P>,
        values: P::Values<'_>,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'a, F>, SubmitError>> {
        self.send_query::<P, _>(QueryStatement::Prepared(&statement.handle), values, decode)
    }

    pub(super) fn execute<P: ParameterTypes>(
        self,
        sql: &str,
        values: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.send_execute::<P>(QueryStatement::Text(sql), values)
    }

    pub(super) fn execute_prepared<P: ParameterTypes>(
        self,
        statement: &Statement<P>,
        values: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.send_execute::<P>(QueryStatement::Prepared(&statement.handle), values)
    }

    pub(super) fn prepare<P: ParameterTypes>(
        self,
        sql: &str,
    ) -> impl Future<Output = Result<Statement<P>, PrepareError>> {
        async move {
            let completion_recv = {
                let slot = self.reserve_slot().await.map_err(SubmitError::from)?;
                let statement = NamedStatement::new(self.handle, self.lease);
                let bytes = wire::prepare(sql, statement.name(), P::OIDS)?;
                self.enqueue(
                    slot,
                    |completion_tx| RequestCommand::Prepare {
                        statement,
                        oids: P::OIDS,
                        completion_tx,
                    },
                    bytes,
                )
                .map_err(SubmitError::from)?
            };
            completion_recv
                .await
                .unwrap_or_else(|error| Err(RequestError::completion_lost(error).into()))
                .map(Statement::new)
        }
    }

    pub(super) fn begin(self) -> impl Future<Output = Result<Transaction<'a>, RequestError>> {
        async move {
            let id = self.handle.next_id();
            let transaction = Transaction::new(Self { id, ..self });
            let completion_recv = self
                .send_transaction_request(|completion_tx| RequestCommand::Begin {
                    id,
                    completion_tx,
                })
                .await?;
            completion_recv
                .await
                .unwrap_or_else(|error| Err(RequestError::completion_lost(error)))?;
            Ok(transaction)
        }
    }
}
