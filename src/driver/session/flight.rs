use std::sync::Arc;
use std::time::Instant;

use asyncband::mpsc;
use futures_channel::oneshot;
use postgres_protocol::message::backend::{
    BIND_COMPLETE_TAG, CLOSE_COMPLETE_TAG, PARSE_COMPLETE_TAG,
};

use crate::client::{PrepareError, StatementHandle, TransactionError};
use crate::driver;
use crate::error::{DatabaseError, DispatchFailure, ProtocolError, RequestError, SessionEnd};
use crate::wire;

use super::prepare::{PrepareMessage, PrepareResponse};

pub(super) enum TransactionFinishAction {
    Requested(driver::TransactionFinishRequest),
    CleanupRollback,
}

/// The SQL command sent to finish a transaction scope.
#[derive(Clone, Copy)]
pub(super) enum FinishCommand {
    Commit,
    Rollback,
    ReleaseSavepoint,
    RollbackAndReleaseSavepoint,
}

pub(super) enum InFlight {
    Query {
        /// A handle that keeps the named statement alive until the query finishes.
        named_statement: Option<StatementHandle>,
        row_events_tx: Option<mpsc::BoundedSender<driver::RowStreamEvent>>,
        completion_tx: oneshot::Sender<Result<Option<u64>, RequestError>>,
        /// Deadline for draining the response after the caller stops waiting. On timeout, the driver closes the connection.
        drain_deadline: Option<Instant>,
    },
    Prepare {
        response: PrepareResponse,
        completion_tx: oneshot::Sender<Result<StatementHandle, PrepareError>>,
    },
    Begin {
        id: u64,
        completion_tx: oneshot::Sender<Result<(), RequestError>>,
    },
    FinishTransactionScope {
        action: TransactionFinishAction,
        scope_index: usize,
        command: FinishCommand,
    },
    /// Closes a named prepared statement after its last handle is dropped.
    Close,
    /// Runs `DISCARD ALL` before the pool lends the connection to another caller.
    Reset {
        on_return: driver::LeaseReturnCallback,
    },
}

impl InFlight {
    pub(super) fn active_row_sender(&self) -> Option<&mpsc::BoundedSender<driver::RowStreamEvent>> {
        let Self::Query {
            row_events_tx: Some(row_events_tx),
            completion_tx,
            ..
        } = self
        else {
            return None;
        };

        // The caller may drop the row stream before the driver receives the query's first response.
        if completion_tx.is_canceled() || row_events_tx.is_disconnected() {
            None
        } else {
            Some(row_events_tx)
        }
    }

    pub(super) fn operation(&self) -> &'static str {
        match self {
            Self::Query { .. } => "executing a query",
            Self::Prepare { .. } => "preparing a statement",
            Self::Begin { .. } => "opening a transaction scope",
            Self::FinishTransactionScope { .. } => "finishing a transaction scope",
            Self::Close => "closing a prepared statement",
            Self::Reset { .. } => "resetting the connection for lease return",
        }
    }

    #[cold]
    #[optimize(size)]
    pub(super) fn unexpected_message(&self, actual: &str) -> SessionEnd {
        if let Self::Prepare { response, .. } = self {
            return response.unexpected_message(actual);
        }

        let operation = self.operation();
        SessionEnd::protocol(ProtocolError::new(format!(
            "received unexpected {actual} while {operation}"
        )))
    }
}

/// Tracks a command in flight.
pub(super) struct Flight {
    pub(super) kind: InFlight,
    pub(super) error: Option<DatabaseError>,
    pub(super) tag: Option<wire::CommandTag>,
    pub(super) empty_query: bool,
    pub(super) rolled_back_and_released: bool,
    pub(super) maybe_sent: bool,
}

impl Flight {
    pub(super) fn new(kind: InFlight) -> Self {
        Self {
            kind,
            error: None,
            tag: None,
            empty_query: false,
            rolled_back_and_released: false,
            maybe_sent: false,
        }
    }

    pub(super) fn blocks_pipelining(&self) -> bool {
        matches!(
            self.kind,
            InFlight::Begin { .. }
                | InFlight::FinishTransactionScope { .. }
                | InFlight::Reset { .. }
        )
    }

    pub(super) fn query_drain_deadline(&self) -> Option<Instant> {
        match &self.kind {
            InFlight::Query { drain_deadline, .. } => *drain_deadline,
            _ => None,
        }
    }

    pub(super) fn handle_message(
        &mut self,
        message: wire::BackendMessage<'_>,
    ) -> Result<Option<driver::RowStreamEvent>, SessionEnd> {
        match message {
            wire::BackendMessage::RowDescription(description) => {
                let operation = self.maybe_sent.then(|| self.kind.operation());
                let decode_error = |source| SessionEnd::decode_message(operation, source);
                match &mut self.kind {
                    InFlight::Prepare { response, .. } => {
                        let columns = description.prepared_columns().map_err(decode_error)?;
                        response.handle(PrepareMessage::RowDescription(columns))?;
                    }
                    kind @ InFlight::Query { .. } => {
                        if kind.active_row_sender().is_some() {
                            let columns = description.collect_columns().map_err(decode_error)?;
                            return Ok(Some(driver::RowStreamEvent::Columns(
                                driver::RowColumns::Portal(columns),
                            )));
                        }
                        description.validate().map_err(decode_error)?;
                    }
                    kind => return Err(kind.unexpected_message("RowDescription")),
                }
            }
            wire::BackendMessage::NoData => match &mut self.kind {
                InFlight::Prepare { response, .. } => response.handle(PrepareMessage::NoData)?,
                InFlight::Query { .. } => return Ok(Some(driver::RowStreamEvent::NoData)),
                kind => return Err(kind.unexpected_message("NoData")),
            },
            wire::BackendMessage::Complete(command_tag)
                if matches!(
                    self.kind,
                    InFlight::Query { .. }
                        | InFlight::Begin { .. }
                        | InFlight::FinishTransactionScope { .. }
                        | InFlight::Reset { .. }
                ) =>
            {
                self.rolled_back_and_released = self.tag == Some(wire::CommandTag::Rollback)
                    && command_tag == wire::CommandTag::Release;
                self.tag = Some(command_tag);
            }
            wire::BackendMessage::EmptyQuery if matches!(self.kind, InFlight::Query { .. }) => {
                self.empty_query = true;
            }
            wire::BackendMessage::Error { error, .. } => {
                self.error.get_or_insert(error);
            }
            message @ wire::BackendMessage::Other(PARSE_COMPLETE_TAG) => match &mut self.kind {
                InFlight::Prepare { response, .. } => {
                    response.handle(PrepareMessage::ParseComplete)?;
                }
                InFlight::Query { .. } => {}
                kind => return Err(kind.unexpected_message(&message.name())),
            },
            wire::BackendMessage::Other(BIND_COMPLETE_TAG)
                if let InFlight::Query {
                    named_statement, ..
                } = &self.kind =>
            {
                if let Some(statement) = named_statement
                    && let Some(columns) = statement.prepared_columns()
                    && self.kind.active_row_sender().is_some()
                {
                    let columns = driver::RowColumns::Prepared(Arc::clone(columns));
                    return Ok(Some(driver::RowStreamEvent::Columns(columns)));
                }
            }
            wire::BackendMessage::Other(CLOSE_COMPLETE_TAG)
                if matches!(self.kind, InFlight::Close) => {}
            message => return Err(self.kind.unexpected_message(&message.name())),
        }
        Ok(None)
    }

    pub(super) fn send_error(self, error: RequestError) {
        // Matching only the sender leaves the statement guard alive through the send.
        match self.kind {
            InFlight::Query { completion_tx, .. } => {
                let _ = completion_tx.send(Err(error));
            }
            InFlight::Prepare { completion_tx, .. } => {
                let _ = completion_tx.send(Err(PrepareError::Request(error)));
            }
            InFlight::Begin { completion_tx, .. } => {
                let _ = completion_tx.send(Err(error));
            }
            InFlight::FinishTransactionScope {
                action: TransactionFinishAction::Requested(request),
                ..
            } => request.send_error(error),
            InFlight::FinishTransactionScope {
                action: TransactionFinishAction::CleanupRollback,
                ..
            }
            | InFlight::Close
            | InFlight::Reset { .. } => {}
        }
    }

    pub(super) fn on_session_end(mut self, cause: &SessionEnd) {
        if let Some(result) = match self.tag {
            Some(wire::CommandTag::Commit) => Some(Ok(())),
            Some(wire::CommandTag::Rollback) => Some(Err(TransactionError::RolledBack)),
            _ => None,
        } && let InFlight::FinishTransactionScope {
            action:
                TransactionFinishAction::Requested(driver::TransactionFinishRequest::Commit(
                    completion_tx,
                )),
            command: FinishCommand::Commit,
            ..
        } = self.kind
        {
            let _ = completion_tx.send(result);
            return;
        }

        let error = if let Some(error) = self.error.take() {
            error.into()
        } else if self.maybe_sent {
            RequestError::outcome_unknown(cause.clone())
        } else {
            DispatchFailure::SessionEnded(cause.clone()).into()
        };
        self.send_error(error);
    }
}
