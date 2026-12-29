use std::collections::VecDeque;
use std::io;

use bytes::Bytes;

use crate::error::{ProtocolError, SessionEnd};

use super::flight::{Flight, InFlight};

/// A command staged for writing.
struct StagedWrite {
    bytes: Bytes,
    offset: usize,
}

pub(in crate::driver) enum WriteAction<'a> {
    Write(&'a [u8]),
    /// Remove the staged request before writing its first byte.
    Discard,
    Flush,
    Idle,
}

/// The queue of commands that awaiting completion.
#[derive(Default)]
pub(super) struct Flights {
    queue: VecDeque<Flight>,
    staged: Option<StagedWrite>,
}

impl Flights {
    pub(super) fn front(&self) -> Option<&Flight> {
        self.queue.front()
    }

    pub(super) fn front_mut(&mut self) -> Option<&mut Flight> {
        self.queue.front_mut()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Flight> {
        self.queue.iter()
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Flight> {
        self.queue.iter_mut()
    }

    pub(super) fn len(&self) -> usize {
        self.queue.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub(super) fn has_staged_write(&self) -> bool {
        self.staged.is_some()
    }

    pub(super) fn has_fully_written_request(&self) -> bool {
        self.queue.len() > usize::from(self.staged.is_some())
    }

    pub(super) fn stage(&mut self, flight: Flight, bytes: Bytes) {
        assert!(
            self.staged.is_none(),
            "a staged write must finish or be discarded before staging another"
        );
        self.queue.push_back(flight);
        self.staged = Some(StagedWrite { bytes, offset: 0 });
    }

    pub(super) fn next_write_action(
        &self,
        cleaning_up: bool,
        needs_flush: bool,
    ) -> WriteAction<'_> {
        let Some(write) = &self.staged else {
            return if needs_flush {
                WriteAction::Flush
            } else {
                WriteAction::Idle
            };
        };

        let remaining = &write.bytes[write.offset..];
        if write.offset != 0 {
            return WriteAction::Write(remaining);
        }

        let flight = self
            .queue
            .back()
            .expect("the staged write must have a flight at the back of the queue");
        let discard = match &flight.kind {
            InFlight::Query { completion_tx, .. } => cleaning_up || completion_tx.is_canceled(),
            InFlight::Prepare { completion_tx, .. } => cleaning_up || completion_tx.is_canceled(),
            InFlight::Begin { completion_tx, .. } => cleaning_up || completion_tx.is_canceled(),
            InFlight::FinishTransactionScope { .. } | InFlight::Close | InFlight::Reset { .. } => {
                false
            }
        };
        if discard {
            WriteAction::Discard
        } else {
            WriteAction::Write(remaining)
        }
    }

    pub(super) fn record_write(&mut self, result: io::Result<usize>) -> Result<(), SessionEnd> {
        let write = self
            .staged
            .as_mut()
            .expect("only staged requests can be written");
        let result = match result {
            Ok(0) => Err(io::ErrorKind::WriteZero.into()),
            result => {
                // A TLS implementation may write part of a record before returning an error.
                let flight = self
                    .queue
                    .back_mut()
                    .expect("the staged write must have a flight at the back of the queue");
                flight.maybe_sent = true;
                result
            }
        };
        let count = result.map_err(|source| {
            SessionEnd::io("failed to write to the PostgreSQL transport", source)
        })?;

        write.offset += count;
        if write.offset == write.bytes.len() {
            self.staged = None;
        }
        Ok(())
    }

    pub(super) fn discard_staged(&mut self) -> Option<Flight> {
        self.staged.as_ref()?;
        let flight = self
            .queue
            .back()
            .expect("the staged write must have a flight at the back of the queue");
        assert!(
            !flight.maybe_sent,
            "a staged request can be discarded only before writing starts"
        );
        self.staged = None;
        self.queue.pop_back()
    }

    pub(super) fn pop_ready(&mut self) -> Result<Flight, SessionEnd> {
        if self.has_fully_written_request() {
            return Ok(self
                .queue
                .pop_front()
                .expect("a written flight must be at the front of the queue"));
        }

        let error = if let Some(flight) = self.queue.front() {
            let operation = flight.kind.operation();
            ProtocolError::new(format!(
                "received ReadyForQuery while {operation} before the request was fully written"
            ))
        } else {
            ProtocolError::new("received ReadyForQuery with no request in flight")
        };
        Err(SessionEnd::protocol(error))
    }

    pub(super) fn drain(&mut self) -> impl Iterator<Item = Flight> + '_ {
        self.staged = None;
        self.queue.drain(..)
    }
}
