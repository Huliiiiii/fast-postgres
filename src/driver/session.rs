mod flight;
mod lease;
mod prepare;
mod receive;
mod transaction;
mod write;

#[cfg(test)]
mod tests;

use std::io;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use asyncband::mpsc;
use postgres_protocol::message::backend::{
    DATA_ROW_TAG, NOTICE_RESPONSE_TAG, NOTIFICATION_RESPONSE_TAG, PARAMETER_DESCRIPTION_TAG,
    PARAMETER_STATUS_TAG, READY_FOR_QUERY_TAG, ROW_DESCRIPTION_TAG,
};

use super::{ControlMessage, Request, RequestCommand, RowStreamEvent, TransactionFinishRequest};
use crate::client::PrepareError;
use crate::error::{DispatchFailure, ProtocolError, RequestError, SessionEnd};
use crate::wire::{self, BackendDecodeError, BackendMessage, CommandTag, TransactionStatus};

use self::flight::{FinishCommand, Flight, InFlight, TransactionFinishAction};
use self::lease::LeaseState;
use self::prepare::{PrepareMessage, PrepareResponse};
use self::receive::BackendReceiver;
use self::transaction::TransactionState;
use self::write::Flights;

pub(super) use self::write::WriteAction;

/// Maximum number of commands that can await a response on one connection.
const MAX_IN_FLIGHT: usize = 16;
/// Maximum number of backend messages to process individually before returning to the driver.
const MAX_BUFFERED_RESPONSES: usize = 32;
/// Default time limit for session cleanup.
const DEFAULT_CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);

/// The slot for the next request to schedule.
/// The driver leaves later requests in the channel while this slot is occupied.
enum RequestSlot {
    Empty,
    Pending(Request),
    Closed,
}

impl RequestSlot {
    fn take_pending(&mut self) -> Option<Request> {
        match std::mem::replace(self, Self::Empty) {
            Self::Pending(request) => Some(request),
            state => {
                *self = state;
                None
            }
        }
    }
}

pub(super) enum SessionStep {
    Recheck,
    Finished,
    Wait { cleanup_deadline: Option<Instant> },
}

/// The PostgreSQL protocol state for one connection.
pub(super) struct Session {
    request_slot: RequestSlot,
    backend_receiver: BackendReceiver,
    flights: Flights,
    needs_flush: bool,
    transaction: TransactionState,
    lease: LeaseState,
    cleanup_deadline: Option<Instant>,
}

impl Session {
    pub(super) fn new() -> Self {
        Self {
            request_slot: RequestSlot::Empty,
            backend_receiver: BackendReceiver::new(),
            flights: Flights::default(),
            needs_flush: false,
            transaction: TransactionState::new(),
            lease: LeaseState::new(),
            cleanup_deadline: None,
        }
    }

    pub(super) fn lease_generation(&self) -> u64 {
        self.lease.generation()
    }

    pub(super) fn can_receive_request(&self) -> bool {
        matches!(self.request_slot, RequestSlot::Empty)
    }

    pub(super) fn is_awaiting_response(&self) -> bool {
        self.flights.has_written_flight()
    }

    pub(super) fn backend_receiver(&self) -> &BackendReceiver {
        &self.backend_receiver
    }

    fn start_abandoned_query_drain(&mut self, now: impl FnOnce() -> Instant) {
        if self.cleanup_deadline.is_some() {
            return;
        }

        // The driver can discard an abandoned query before writing any of its bytes.
        let Some(Flight {
            kind:
                InFlight::Query {
                    row_events_tx,
                    completion_tx,
                    abandon_deadline,
                    ..
                },
            sent: true,
            ..
        }) = self.flights.front_mut()
        else {
            return;
        };
        if abandon_deadline.is_some() || !completion_tx.is_canceled() {
            return;
        }

        *abandon_deadline = Some(now() + DEFAULT_CLEANUP_TIMEOUT);
        *row_events_tx = None;
        self.backend_receiver.discard_delivery();
    }

    pub(super) fn poll_query_abandonment(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if self.cleanup_deadline.is_some() {
            return Poll::Pending;
        }

        match self.flights.front_mut() {
            Some(Flight {
                kind:
                    InFlight::Query {
                        completion_tx,
                        abandon_deadline: None,
                        ..
                    },
                ..
            }) => completion_tx.poll_canceled(cx),
            _ => Poll::Pending,
        }
    }

    pub(super) fn next_write_action(&self) -> WriteAction<'_> {
        self.flights
            .next_write_action(self.cleanup_deadline.is_some(), self.needs_flush)
    }

    pub(super) fn receive_request(&mut self, request: Option<Request>) {
        assert!(
            self.can_receive_request(),
            "the request slot must be empty before receiving another request"
        );

        self.request_slot = match request {
            Some(request) => RequestSlot::Pending(request),
            None => RequestSlot::Closed,
        };
    }

    pub(super) fn receive_data(&mut self, bytes: &[u8]) -> Result<(), SessionEnd> {
        self.backend_receiver.append(bytes)
    }

    pub(super) fn wrote(&mut self, result: io::Result<usize>) -> Result<(), SessionEnd> {
        self.flights.record_write(result)?;
        self.needs_flush = true;
        Ok(())
    }

    pub(super) fn flushed(&mut self, result: io::Result<()>) -> Result<(), SessionEnd> {
        result
            .map_err(|source| SessionEnd::io("failed to flush the PostgreSQL transport", source))?;

        self.needs_flush = false;
        Ok(())
    }

    pub(super) fn complete_row_delivery(
        &mut self,
        permit: Option<mpsc::Permit<'_, RowStreamEvent>>,
    ) {
        self.backend_receiver.complete_row_delivery(permit);
    }

    pub(super) fn retry_row_delivery(&mut self) {
        self.backend_receiver.retry_row_delivery();
    }

    fn release_idle_batch_buffers(&mut self) {
        if self.flights.is_empty() {
            self.backend_receiver.release_batch_buffers();
        }
    }

    pub(super) fn discard_write(&mut self) {
        if let Some(flight) = self.flights.discard_staged() {
            self.release_idle_batch_buffers();

            if self.cleanup_deadline.is_some() {
                let cause = if self.lease.is_returning() {
                    DispatchFailure::LeaseInactive
                } else {
                    DispatchFailure::TransactionCleanup
                };
                flight.send_error(cause.into());
            }
        }
    }

    fn discard_query_rows(&mut self) {
        self.backend_receiver.discard_delivery();
        for flight in self.flights.iter_mut() {
            if let InFlight::Query { row_events_tx, .. } = &mut flight.kind {
                *row_events_tx = None;
            }
        }
    }

    fn start_cleanup_deadline(&mut self, now: impl FnOnce() -> Instant) {
        self.cleanup_deadline
            .get_or_insert_with(|| now() + DEFAULT_CLEANUP_TIMEOUT);
    }

    pub(super) fn control(&mut self, message: ControlMessage, now: impl FnOnce() -> Instant) {
        match message {
            ControlMessage::AbortScope {
                lease_generation,
                scope_id,
            } if lease_generation == self.lease.generation() => {
                if self.transaction.abandon_scope(scope_id) {
                    self.discard_query_rows();
                    self.start_cleanup_deadline(now);
                } else if self.flights.iter().any(|flight| {
                    flight.sent
                        && matches!(flight.kind, InFlight::Begin { id, .. } if id == scope_id)
                }) {
                    self.start_cleanup_deadline(now);
                }
            }
            ControlMessage::CloseStatement {
                lease_generation,
                name,
            } => self.lease.queue_statement_for_close(lease_generation, name),
            ControlMessage::ReturnLease {
                lease_generation,
                on_return,
            } => self.return_lease(lease_generation, on_return, now),
            _ => {}
        }
    }

    fn stage_transaction_finish(&mut self, scope_index: usize, action: TransactionFinishAction) {
        let commit_requested = matches!(
            action,
            TransactionFinishAction::Requested(TransactionFinishRequest::Commit(_))
        );
        let command = if scope_index == 0 {
            if commit_requested {
                FinishCommand::Commit
            } else {
                FinishCommand::Rollback
            }
        } else if commit_requested {
            FinishCommand::ReleaseSavepoint
        } else {
            FinishCommand::RollbackAndReleaseSavepoint
        };

        let bytes = self.transaction.finish_message(scope_index, command);
        let flight = Flight::new(InFlight::FinishTransactionScope {
            action,
            scope_index,
            command,
        });
        self.flights.stage(flight, bytes);
    }

    fn schedule_request(&mut self, request: Request, now: impl FnOnce() -> Instant) {
        if request.command.is_disconnected() {
            return;
        }
        if request.lease_generation != self.lease.generation() {
            request.command.reject(DispatchFailure::LeaseInactive);
            return;
        }
        if request.scope_id != self.transaction.current_scope_id() {
            request
                .command
                .reject(DispatchFailure::TransactionScopeInactive);
            return;
        }

        let transition = matches!(
            request.command,
            RequestCommand::Begin { .. } | RequestCommand::Finish(_)
        );
        if transition && !self.flights.is_empty() {
            self.request_slot = RequestSlot::Pending(request);
            return;
        }

        let Request { bytes, command, .. } = request;
        match command {
            RequestCommand::Query {
                named_statement,
                row_events_tx,
                completion_tx,
            } => {
                let flight = Flight::new(InFlight::Query {
                    _named_statement: named_statement,
                    row_events_tx,
                    completion_tx,
                    abandon_deadline: None,
                });
                self.flights.stage(flight, bytes);
            }
            RequestCommand::Prepare {
                statement,
                oids,
                completion_tx,
            } => {
                let flight = Flight::new(InFlight::Prepare {
                    response: PrepareResponse::new(statement, oids),
                    completion_tx,
                });
                self.flights.stage(flight, bytes);
            }
            RequestCommand::Begin { id, completion_tx } => {
                let bytes = match self.transaction.begin_message(id) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        let _ = completion_tx.send(Err(error.into()));
                        return;
                    }
                };

                self.flights
                    .stage(Flight::new(InFlight::Begin { id, completion_tx }), bytes);
            }
            RequestCommand::Finish(request) => {
                let scope_index = self
                    .transaction
                    .current_scope_index()
                    .expect("finishing a matched scope requires an open transaction");

                let commit = matches!(request, TransactionFinishRequest::Commit(_));
                if commit && self.transaction.requires_rollback(scope_index) {
                    self.start_cleanup_deadline(now);
                    self.stage_transaction_finish(
                        scope_index,
                        TransactionFinishAction::CleanupRollback,
                    );
                    request.send_error(DispatchFailure::RollbackOnly.into());
                } else {
                    self.stage_transaction_finish(
                        scope_index,
                        TransactionFinishAction::Requested(request),
                    );
                }
            }
        }
    }

    fn schedule_next_write(
        &mut self,
        now: impl FnOnce() -> Instant,
        max_in_flight: usize,
    ) -> Result<(), SessionEnd> {
        if self.flights.has_staged_write()
            || self.flights.len() >= max_in_flight
            || self.flights.iter().any(Flight::blocks_pipelining)
        {
            return Ok(());
        }

        let returning = self.lease.is_returning();
        let rollback_scope = if returning && !self.transaction.is_empty() {
            Some(0)
        } else {
            self.transaction.first_abandoned()
        };

        // Cleanup takes priority over new work, but earlier commands must finish first.
        if let Some(scope_index) = rollback_scope {
            if self.flights.is_empty() {
                self.stage_transaction_finish(
                    scope_index,
                    TransactionFinishAction::CleanupRollback,
                );
            }
        } else if returning {
            if self.flights.is_empty() {
                self.schedule_reset()?;
            }
        } else if self
            .flights
            .iter()
            .all(|flight| matches!(flight.kind, InFlight::Close))
            && let Some(name) = self.lease.take_statement_to_close()
        {
            // Wait for other commands to finish. Each Close has its own Sync.
            let bytes = wire::close(&name);
            self.flights.stage(Flight::new(InFlight::Close), bytes);
        } else if let Some(request) = self.request_slot.take_pending() {
            self.schedule_request(request, now);
        }

        Ok(())
    }

    fn complete_sync(
        &mut self,
        status: TransactionStatus,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), SessionEnd> {
        let flight = self.flights.pop_ready()?;
        self.transaction.set_status(status);
        self.release_idle_batch_buffers();

        if matches!(
            flight.kind,
            InFlight::Query { .. } | InFlight::Prepare { .. } | InFlight::Close
        ) && !self.transaction.is_empty()
            && status == TransactionStatus::Idle
        {
            let operation = flight.kind.operation();
            let status = status.description();
            let error = SessionEnd::protocol(ProtocolError::new(format!(
                "ReadyForQuery reported the connection was {status} after {operation}. \
                 Expected it to be in an active or failed transaction because a driver-managed \
                 transaction is open"
            )));
            flight.on_session_end(&error);
            return Err(error);
        }

        match flight.kind {
            InFlight::Query { completion_tx, .. } => {
                let result = if let Some(error) = flight.error {
                    Err(error.into())
                } else if let Some(tag) = flight.tag {
                    Ok(tag.row_count())
                } else if flight.empty_query {
                    Ok(None)
                } else {
                    let end = SessionEnd::protocol(ProtocolError::new(
                        "received ReadyForQuery for a query before CommandComplete, \
                         EmptyQueryResponse, or ErrorResponse",
                    ));
                    let _ = completion_tx.send(Err(RequestError::outcome_unknown(end.clone())));
                    return Err(end);
                };
                let _ = completion_tx.send(result);
            }
            InFlight::Prepare {
                response,
                completion_tx,
            } => {
                if let Some(error) = flight.error {
                    let _ = completion_tx.send(Err(PrepareError::Request(error.into())));
                } else {
                    response.finish(completion_tx)?;
                }
            }
            InFlight::Close => {}
            InFlight::Begin { .. } | InFlight::FinishTransactionScope { .. } => {
                self.complete_transaction(flight, status, now)?;
            }
            InFlight::Reset { on_return } => {
                if let Some(error) = flight.error {
                    return Err(SessionEnd::reset(error));
                }
                if status != TransactionStatus::Idle || flight.tag != Some(CommandTag::DiscardAll) {
                    let command = flight
                        .tag
                        .as_ref()
                        .map_or("missing", CommandTag::diagnostic_label);
                    let status = status.description();
                    return Err(SessionEnd::protocol(ProtocolError::new(format!(
                        "lease reset requires CommandComplete for DISCARD ALL and an idle \
                         ReadyForQuery. CommandComplete was {command} and ReadyForQuery \
                         reported the connection was {status}"
                    ))));
                }

                self.backend_receiver.release_large_buffer();
                let generation = self.lease.finish_reset();
                self.cleanup_deadline = None;
                on_return(generation);
            }
        }
        Ok(())
    }

    fn decode_backend_message(
        &mut self,
        tag: u8,
        length: usize,
    ) -> Result<BackendMessage, SessionEnd> {
        self.backend_receiver
            .decode(tag, length)
            .map_err(|error| match error {
                BackendDecodeError::Protocol(source) => {
                    let operation = self
                        .flights
                        .front()
                        .filter(|flight| flight.sent)
                        .map(|flight| flight.kind.operation());
                    SessionEnd::decode_message(operation, source)
                }
                BackendDecodeError::UnsupportedClientEncoding { reported } => {
                    SessionEnd::unsupported_client_encoding(reported)
                }
            })
    }

    fn handle_parameter_description(&mut self, length: usize) -> Result<(), SessionEnd> {
        let flight = self.flights.front_mut().ok_or_else(|| {
            SessionEnd::protocol(ProtocolError::new(
                "received ParameterDescription with no request in flight",
            ))
        })?;

        let operation = flight.sent.then(|| flight.kind.operation());
        let InFlight::Prepare { response, .. } = &mut flight.kind else {
            return Err(flight.kind.unexpected_message("ParameterDescription"));
        };

        response.handle(PrepareMessage::ParameterDescription {
            backend_receiver: &mut self.backend_receiver,
            length,
            operation,
        })
    }

    fn handle_backend_message(
        &mut self,
        message: BackendMessage,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), SessionEnd> {
        match message {
            BackendMessage::Other(
                PARAMETER_STATUS_TAG | NOTICE_RESPONSE_TAG | NOTIFICATION_RESPONSE_TAG,
            ) => return Ok(()),
            BackendMessage::Ready(status) => return self.complete_sync(status, now),
            BackendMessage::Error { error, fatal: true } => {
                return Err(SessionEnd::fatal(error));
            }
            _ => {}
        }

        let flight = self.flights.front_mut().ok_or_else(|| {
            let actual = message.name();
            SessionEnd::protocol(ProtocolError::new(format!(
                "received {actual} with no request in flight"
            )))
        })?;

        if let Some(columns) = flight.handle_message(message)?
            && let Some(row_events_tx) = flight.kind.active_row_sender()
        {
            self.backend_receiver
                .deliver_row_event(row_events_tx, RowStreamEvent::RowDescription(columns));
        }
        Ok(())
    }

    // The clock is injected for tests and sampled only when a deadline needs it.
    pub(super) fn advance_with_flight_limit(
        &mut self,
        now: impl Fn() -> Instant,
        max_in_flight: usize,
    ) -> Result<SessionStep, SessionEnd> {
        self.backend_receiver.discard_disconnected_delivery();
        self.start_abandoned_query_drain(&now);

        self.schedule_next_write(&now, max_in_flight)?;
        if matches!(self.request_slot, RequestSlot::Closed) && self.flights.is_empty() {
            return Ok(SessionStep::Finished);
        }

        let returning = self.lease.is_returning();
        let abandon_deadline = self
            .flights
            .front()
            .filter(|flight| !returning || flight.sent)
            .and_then(Flight::query_abandon_deadline);
        let deadline = self
            .cleanup_deadline
            .into_iter()
            .chain(abandon_deadline)
            .min();

        // Check here because draining buffered responses can bypass the driver's wait loop.
        if returning && abandon_deadline.is_some() && deadline.is_some_and(|time| time <= now()) {
            return Err(SessionEnd::cleanup_timeout());
        }

        for index in 0..MAX_BUFFERED_RESPONSES {
            if !self.backend_receiver.can_read() {
                break;
            }
            let Some((tag, length)) = self.backend_receiver.peek_complete_frame()? else {
                break;
            };

            if tag == DATA_ROW_TAG {
                let flight = self.flights.front().ok_or_else(|| {
                    SessionEnd::protocol(ProtocolError::new(
                        "received DataRow with no request in flight",
                    ))
                })?;
                if !matches!(flight.kind, InFlight::Query { .. }) {
                    return Err(flight.kind.unexpected_message("DataRow"));
                }

                self.backend_receiver
                    .deliver_rows(flight.kind.active_row_sender(), length);
                return Ok(SessionStep::Recheck);
            }

            if tag == PARAMETER_DESCRIPTION_TAG {
                self.handle_parameter_description(length)?;
            } else if tag == ROW_DESCRIPTION_TAG
                && let Some(flight) = self.flights.front_mut()
                && let operation = flight.sent.then(|| flight.kind.operation())
                && let InFlight::Prepare { response, .. } = &mut flight.kind
            {
                self.backend_receiver
                    .validate_row_description(length)
                    .map_err(|source| SessionEnd::decode_message(operation, source))?;
                response.handle(PrepareMessage::RowDescription)?;
            } else {
                let message = self.decode_backend_message(tag, length)?;
                self.handle_backend_message(message, &now)?;
            }

            if tag == READY_FOR_QUERY_TAG || index + 1 == MAX_BUFFERED_RESPONSES {
                return Ok(SessionStep::Recheck);
            }
        }

        if deadline.is_some_and(|time| time <= now()) {
            return Err(SessionEnd::cleanup_timeout());
        }
        Ok(SessionStep::Wait {
            cleanup_deadline: deadline,
        })
    }

    pub(super) fn advance(&mut self, now: impl Fn() -> Instant) -> Result<SessionStep, SessionEnd> {
        self.advance_with_flight_limit(now, MAX_IN_FLIGHT)
    }

    pub(super) fn close(&mut self, cause: &SessionEnd) {
        self.lease.close();

        for flight in self.flights.drain() {
            flight.on_session_end(cause);
        }

        if let Some(request) = self.request_slot.take_pending() {
            request
                .command
                .reject(DispatchFailure::SessionEnded(cause.clone()));
        }
    }
}
