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
    PARAMETER_STATUS_TAG, READY_FOR_QUERY_TAG,
};

use crate::client::PrepareError;
use crate::driver;
use crate::error::{DispatchFailure, ProtocolError, RequestError, SessionEnd};
use crate::wire;

use self::flight::{FinishCommand, Flight, InFlight, TransactionFinishAction};
use self::lease::LeaseState;
use self::prepare::{PrepareMessage, PrepareResponse};
use self::receive::BackendReceiver;
use self::transaction::TransactionState;
use self::write::Flights;

pub(super) use self::write::WriteAction;

/// Maximum number of commands that can await a response on one connection.
const MAX_IN_FLIGHT: usize = 16;
/// Default time limit for session cleanup.
const DEFAULT_CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);

/// The slot for the next request to schedule.
/// The driver leaves later requests in the channel while this slot is occupied.
enum RequestSlot {
    Empty,
    Pending(driver::Request),
    Closed,
}

impl RequestSlot {
    fn take_pending(&mut self) -> Option<driver::Request> {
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

    pub(super) const fn is_cleaning_up(&self) -> bool {
        self.cleanup_deadline.is_some()
    }

    pub(super) fn is_awaiting_response(&self) -> bool {
        self.flights.has_fully_written_request()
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
                    output,
                    drain_deadline,
                    ..
                },
            maybe_sent: true,
            ..
        }) = self.flights.front_mut()
        else {
            return;
        };
        if drain_deadline.is_some() || !output.is_canceled() {
            return;
        }

        *drain_deadline = Some(now() + DEFAULT_CLEANUP_TIMEOUT);
        output.discard_rows();
        self.backend_receiver.discard_delivery();
    }

    fn query_output(&mut self) -> Option<&mut driver::QueryOutput> {
        if self.cleanup_deadline.is_some() {
            return None;
        }

        match &mut self.flights.front_mut()?.kind {
            InFlight::Query {
                output,
                drain_deadline: None,
                ..
            } => Some(output),
            _ => None,
        }
    }

    pub(super) fn has_abandoned_query(&mut self) -> bool {
        self.query_output()
            .is_some_and(|output| output.is_canceled())
    }

    pub(super) fn poll_query_abandonment(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.query_output()
            .map_or(Poll::Pending, |output| output.poll_canceled(cx))
    }

    pub(super) fn next_write_action(&self) -> WriteAction<'_> {
        self.flights
            .next_write_action(self.cleanup_deadline.is_some(), self.needs_flush)
    }

    pub(super) fn receive_request(&mut self, request: Option<driver::Request>) {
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
        permit: Option<mpsc::Permit<'_, driver::RowStreamEvent>>,
    ) {
        self.backend_receiver.complete_row_delivery(permit);
    }

    pub(super) fn retry_row_delivery(&mut self) {
        self.backend_receiver.retry_row_delivery();
    }

    pub(super) fn discard_write(&mut self) {
        if let Some(flight) = self.flights.discard_staged() {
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
            if let InFlight::Query { output, .. } = &mut flight.kind {
                output.discard_rows();
            }
        }
    }

    fn start_cleanup_deadline(&mut self, now: impl FnOnce() -> Instant) {
        self.cleanup_deadline
            .get_or_insert_with(|| now() + DEFAULT_CLEANUP_TIMEOUT);
    }

    pub(super) fn control(
        &mut self,
        message: driver::ControlMessage,
        now: impl FnOnce() -> Instant,
    ) {
        match message {
            driver::ControlMessage::AbortScope {
                lease_generation,
                scope_id,
            } if lease_generation == self.lease.generation() => {
                if self.transaction.abandon_scope(scope_id) {
                    self.discard_query_rows();
                    self.start_cleanup_deadline(now);
                } else if self.flights.iter().any(|flight| {
                    flight.maybe_sent
                        && matches!(flight.kind, InFlight::Begin { id, .. } if id == scope_id)
                }) {
                    self.start_cleanup_deadline(now);
                }
            }
            driver::ControlMessage::CloseStatement {
                lease_generation,
                name,
            } => self.lease.queue_statement_for_close(lease_generation, name),
            driver::ControlMessage::ReturnLease {
                lease_generation,
                on_return,
            } => self.return_lease(lease_generation, on_return, now),
            _ => {}
        }
    }

    fn stage_transaction_finish(&mut self, scope_index: usize, action: TransactionFinishAction) {
        let commit_requested = matches!(
            action,
            TransactionFinishAction::Requested(driver::TransactionFinishRequest::Commit(_))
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

    fn schedule_request(&mut self, request: driver::Request, now: impl FnOnce() -> Instant) {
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
            driver::RequestCommand::Begin { .. } | driver::RequestCommand::Finish(_)
        );
        if transition && !self.flights.is_empty() {
            self.request_slot = RequestSlot::Pending(request);
            return;
        }

        let driver::Request { bytes, command, .. } = request;
        match command {
            driver::RequestCommand::Query {
                named_statement,
                output,
            } => {
                let flight = Flight::new(InFlight::Query {
                    named_statement,
                    output,
                    drain_deadline: None,
                });
                self.flights.stage(flight, bytes);
            }
            driver::RequestCommand::Prepare {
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
            driver::RequestCommand::Begin { id, completion_tx } => {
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
            driver::RequestCommand::Finish(request) => {
                let scope_index = self
                    .transaction
                    .current_scope_index()
                    .expect("finishing a matched scope requires an open transaction");

                let commit = matches!(request, driver::TransactionFinishRequest::Commit(_));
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

    fn handle_ready_for_query(
        &mut self,
        status: wire::TransactionStatus,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), SessionEnd> {
        let flight = self.flights.pop_ready()?;
        self.transaction.set_status(status);

        if matches!(
            flight.kind,
            InFlight::Query { .. } | InFlight::Prepare { .. } | InFlight::Close
        ) && !self.transaction.is_empty()
            && status == wire::TransactionStatus::Idle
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
            InFlight::Query { output, .. } => {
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
                    output.finish(Err(RequestError::outcome_unknown(end.clone())));
                    return Err(end);
                };
                output.finish(result);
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
                if status != wire::TransactionStatus::Idle
                    || flight.tag != Some(wire::CommandTag::DiscardAll)
                {
                    let command = flight
                        .tag
                        .as_ref()
                        .map_or("missing", wire::CommandTag::diagnostic_label);
                    let status = status.description();
                    return Err(SessionEnd::protocol(ProtocolError::new(format!(
                        "lease reset requires CommandComplete for DISCARD ALL and an idle \
                         ReadyForQuery. CommandComplete was {command} and ReadyForQuery \
                         reported the connection was {status}"
                    ))));
                }

                self.backend_receiver.release_batch_buffers();
                self.backend_receiver.release_large_buffer();
                let generation = self.lease.finish_reset();
                self.cleanup_deadline = None;
                on_return(generation);
            }
        }
        Ok(())
    }

    fn handle_parameter_description(&mut self, length: usize) -> Result<(), SessionEnd> {
        let flight = self.flights.front_mut().ok_or_else(|| {
            SessionEnd::protocol(ProtocolError::new(
                "received ParameterDescription with no request in flight",
            ))
        })?;

        let operation = flight.maybe_sent.then(|| flight.kind.operation());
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
        tag: u8,
        length: usize,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), SessionEnd> {
        let message = self
            .backend_receiver
            .decode(tag, length)
            .map_err(|error| match error {
                wire::BackendDecodeError::Protocol(source) => {
                    let operation = self
                        .flights
                        .front()
                        .filter(|flight| flight.maybe_sent)
                        .map(|flight| flight.kind.operation());
                    SessionEnd::decode_message(operation, source)
                }
                wire::BackendDecodeError::UnsupportedClientEncoding { reported } => {
                    SessionEnd::unsupported_client_encoding(reported)
                }
            })?;

        match message {
            wire::BackendMessage::Other(
                PARAMETER_STATUS_TAG | NOTICE_RESPONSE_TAG | NOTIFICATION_RESPONSE_TAG,
            ) => {}
            wire::BackendMessage::Ready(status) => {
                self.backend_receiver.consume_frame(length);
                return self.handle_ready_for_query(status, now);
            }
            wire::BackendMessage::Error { error, fatal: true } => {
                return Err(SessionEnd::fatal(error));
            }
            message => {
                let flight = self.flights.front_mut().ok_or_else(|| {
                    let actual = message.name();
                    SessionEnd::protocol(ProtocolError::new(format!(
                        "received {actual} with no request in flight"
                    )))
                })?;

                if let Some(event) = flight.handle_message(message)?
                    && let InFlight::Query { output, .. } = &mut flight.kind
                {
                    output.deliver(&mut self.backend_receiver, event);
                }
            }
        }
        self.backend_receiver.consume_frame(length);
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
        let query_drain_deadline = self
            .flights
            .front()
            .filter(|flight| !returning || flight.maybe_sent)
            .and_then(Flight::query_drain_deadline);
        let deadline = self
            .cleanup_deadline
            .into_iter()
            .chain(query_drain_deadline)
            .min();

        // Check here because draining buffered responses can bypass the driver's wait loop.
        if returning && query_drain_deadline.is_some() && deadline.is_some_and(|time| time <= now())
        {
            return Err(SessionEnd::cleanup_timeout());
        }

        // Limit how many messages or row batches the driver processes before checking for cleanup.
        const RECEIVE_BUDGET: usize = 32;
        let mut remaining = RECEIVE_BUDGET;
        while remaining > 0 && self.backend_receiver.can_read() {
            let Some((tag, length)) = self.backend_receiver.peek_complete_frame()? else {
                break;
            };
            remaining -= 1;

            if tag == DATA_ROW_TAG {
                let flight = self.flights.front_mut().ok_or_else(|| {
                    SessionEnd::protocol(ProtocolError::new(
                        "received DataRow with no request in flight",
                    ))
                })?;
                let InFlight::Query { output, .. } = &mut flight.kind else {
                    return Err(flight.kind.unexpected_message("DataRow"));
                };

                if let Some(batch) = self.backend_receiver.take_rows(length, output.wants_rows()) {
                    output.deliver(
                        &mut self.backend_receiver,
                        driver::RowStreamEvent::Rows(batch),
                    );
                }
                if !output.has_batch() {
                    return Ok(SessionStep::Recheck);
                }
            } else if tag == PARAMETER_DESCRIPTION_TAG {
                self.handle_parameter_description(length)?;
            } else {
                self.handle_backend_message(tag, length, &now)?;
                if tag == READY_FOR_QUERY_TAG || !self.backend_receiver.can_read() {
                    return Ok(SessionStep::Recheck);
                }
            }
        }

        // Give the blocking consumer its first batch before another socket read can block.
        if let Some(Flight {
            kind: InFlight::Query { output, .. },
            ..
        }) = self.flights.front_mut()
            && output.has_batch()
        {
            output.start_streaming(&mut self.backend_receiver);
            return Ok(SessionStep::Recheck);
        }
        if remaining == 0 {
            return Ok(SessionStep::Recheck);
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
