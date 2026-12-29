use bytes::Bytes;
use std::time::{Duration, Instant};

use crate::driver;
use crate::error::SessionEnd;
use crate::wire;

use super::Session;
use super::flight::{Flight, InFlight};

/// Maximum time to drain an abandoned query after its lease is returned.
const RETURN_QUERY_DRAIN_TIMEOUT: Duration = Duration::from_millis(500);

enum LeasePhase {
    /// The session accepts requests for the current generation.
    Leased,
    /// The lease has been returned.
    /// The driver reads the remaining replies for commands in flight, then rolls back any open transaction it manages.
    Returning(driver::LeaseReturnCallback),
    /// The driver has scheduled `DISCARD ALL`. The reset request holds the pool's callback.
    Resetting,
    Closed,
}

pub(super) struct LeaseState {
    generation: u64,
    phase: LeasePhase,
    /// Holds the names of statements the driver will close after other commands finish.
    statements_to_close: Vec<String>,
}

impl LeaseState {
    pub(super) fn new() -> Self {
        Self {
            generation: 1,
            phase: LeasePhase::Leased,
            statements_to_close: Vec::new(),
        }
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn is_leased(&self) -> bool {
        matches!(self.phase, LeasePhase::Leased)
    }

    pub(super) fn is_returning(&self) -> bool {
        matches!(self.phase, LeasePhase::Returning(_))
    }

    fn begin_reset(&mut self) -> Option<driver::LeaseReturnCallback> {
        match std::mem::replace(&mut self.phase, LeasePhase::Resetting) {
            LeasePhase::Returning(on_return) => Some(on_return),
            phase => {
                self.phase = phase;
                None
            }
        }
    }

    pub(super) fn finish_reset(&mut self) -> u64 {
        assert!(
            matches!(self.phase, LeasePhase::Resetting),
            "a lease reset must be in progress before it can finish"
        );
        self.phase = LeasePhase::Leased;
        self.statements_to_close.clear();
        self.generation += 1;
        self.generation
    }

    pub(super) fn queue_statement_for_close(&mut self, generation: u64, name: String) {
        if generation == self.generation {
            self.statements_to_close.push(name);
        }
    }

    pub(super) fn take_statement_to_close(&mut self) -> Option<String> {
        self.statements_to_close.pop()
    }

    pub(super) fn close(&mut self) {
        self.phase = LeasePhase::Closed;
    }
}

impl Session {
    pub(super) fn return_lease(
        &mut self,
        generation: u64,
        on_return: driver::LeaseReturnCallback,
        now: impl FnOnce() -> Instant,
    ) {
        if generation != self.lease.generation || !self.lease.is_leased() {
            return;
        }

        let now = now();
        let lease_drain_deadline = now + RETURN_QUERY_DRAIN_TIMEOUT;
        self.lease.phase = LeasePhase::Returning(on_return);
        self.backend_receiver.discard_delivery();
        for flight in self.flights.iter_mut() {
            let InFlight::Query {
                row_events_tx,
                completion_tx,
                drain_deadline,
                ..
            } = &mut flight.kind
            else {
                continue;
            };

            let abandoned = completion_tx.is_canceled() || drain_deadline.is_some();
            // Once a query starts writing, the driver must finish it and drain the response.
            if flight.maybe_sent && abandoned {
                *drain_deadline = Some(
                    drain_deadline
                        .map_or(lease_drain_deadline, |time| time.min(lease_drain_deadline)),
                );
            }
            *row_events_tx = None;
        }
        self.start_cleanup_deadline(|| now);
    }

    pub(super) fn schedule_reset(&mut self) -> Result<(), SessionEnd> {
        if self.transaction.status() != wire::TransactionStatus::Idle {
            // PostgreSQL only allows DISCARD ALL outside a transaction.
            return Err(SessionEnd::closed());
        }
        let Some(on_return) = self.lease.begin_reset() else {
            return Ok(());
        };
        let bytes = Bytes::from_static(b"Q\0\0\0\x10DISCARD ALL\0");
        self.flights
            .stage(Flight::new(InFlight::Reset { on_return }), bytes);
        Ok(())
    }
}
