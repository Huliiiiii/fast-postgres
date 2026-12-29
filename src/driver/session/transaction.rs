use std::time::Instant;

use bytes::{BufMut, Bytes, BytesMut};

use crate::client::TransactionError;
use crate::driver;
use crate::error::{DispatchFailure, ProtocolError, SessionEnd};
use crate::wire;

use super::Session;
use super::flight::{FinishCommand, Flight, InFlight, TransactionFinishAction};

const BEGIN_MESSAGE: &[u8] = b"Q\0\0\0\x0aBEGIN\0";
const COMMIT_MESSAGE: &[u8] = b"Q\0\0\0\x0bCOMMIT\0";
const ROLLBACK_MESSAGE: &[u8] = b"Q\0\0\0\x0dROLLBACK\0";

enum SavepointCommand {
    Create,
    Release,
    RollbackAndRelease,
}

impl SavepointCommand {
    fn message(self, id: u64) -> Bytes {
        let (prefix, suffix) = match self {
            Self::Create => ("SAVEPOINT fp_", None),
            Self::Release => ("RELEASE SAVEPOINT fp_", None),
            Self::RollbackAndRelease => {
                ("ROLLBACK TO SAVEPOINT fp_", Some("; RELEASE SAVEPOINT fp_"))
            }
        };

        let mut digits = itoa::Buffer::new();
        let id = digits.format(id).as_bytes();
        let sql_len = prefix.len() + id.len() + suffix.map_or(0, |s| s.len() + id.len());
        let frame_len = wire::HEADER_LEN + sql_len + 1;
        let len = i32::try_from(frame_len - 1)
            .expect("the savepoint command and its length field fit in i32");

        let mut buffer = BytesMut::with_capacity(frame_len);
        buffer.put_u8(b'Q');
        buffer.put_i32(len);
        buffer.put_slice(prefix.as_bytes());
        buffer.put_slice(id);

        if let Some(suffix) = suffix {
            buffer.put_slice(suffix.as_bytes());
            buffer.put_slice(id);
        }

        buffer.put_u8(0);
        buffer.freeze()
    }
}

/// An open driver-managed transaction or savepoint.
struct TransactionScope {
    id: u64,
    abandoned: bool,
}

/// Tracks open driver-managed scopes and the latest transaction status reported by PostgreSQL.
pub(super) struct TransactionState {
    /// Stack of open transaction scopes.
    scopes: Vec<TransactionScope>,
    status: wire::TransactionStatus,
}

impl TransactionState {
    pub(super) fn new() -> Self {
        Self {
            scopes: Vec::new(),
            status: wire::TransactionStatus::Idle,
        }
    }

    pub(super) fn status(&self) -> wire::TransactionStatus {
        self.status
    }

    pub(super) fn set_status(&mut self, status: wire::TransactionStatus) {
        self.status = status;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }

    pub(super) fn current_scope_id(&self) -> u64 {
        // Bare client and lease requests use scope zero outside a transaction.
        self.scopes.last().map_or(0, |scope| scope.id)
    }

    pub(super) fn current_scope_index(&self) -> Option<usize> {
        self.scopes.len().checked_sub(1)
    }

    pub(super) fn begin_message(&self, id: u64) -> Result<Bytes, DispatchFailure> {
        if self.scopes.is_empty() {
            if self.status != wire::TransactionStatus::Idle {
                return Err(DispatchFailure::UnmanagedTransactionOpen);
            }
            Ok(Bytes::from_static(BEGIN_MESSAGE))
        } else {
            Ok(SavepointCommand::Create.message(id))
        }
    }

    pub(super) fn requires_rollback(&self, index: usize) -> bool {
        index != 0 && self.status == wire::TransactionStatus::Failed
    }

    pub(super) fn finish_message(&self, index: usize, command: FinishCommand) -> Bytes {
        match command {
            FinishCommand::Commit => Bytes::from_static(COMMIT_MESSAGE),
            FinishCommand::Rollback => Bytes::from_static(ROLLBACK_MESSAGE),
            FinishCommand::ReleaseSavepoint => {
                SavepointCommand::Release.message(self.scopes[index].id)
            }
            FinishCommand::RollbackAndReleaseSavepoint => {
                SavepointCommand::RollbackAndRelease.message(self.scopes[index].id)
            }
        }
    }

    pub(super) fn first_abandoned(&self) -> Option<usize> {
        self.scopes.iter().position(|scope| scope.abandoned)
    }

    /// Marks the matching open scope as abandoned so the driver can schedule its rollback.
    /// Returns whether the scope was found.
    pub(super) fn abandon_scope(&mut self, id: u64) -> bool {
        let Some(scope) = self.scopes.iter_mut().find(|scope| scope.id == id) else {
            return false;
        };
        scope.abandoned = true;
        true
    }

    fn abandon_scope_at(&mut self, index: usize) {
        self.scopes[index].abandoned = true;
    }

    /// Adds the opened transaction or savepoint to the stack.
    fn complete_begin(&mut self, id: u64, abandoned: bool) {
        self.scopes.push(TransactionScope { id, abandoned });
    }

    /// Removes the finished scope and its descendants.
    fn complete_finish_at(&mut self, index: usize) {
        assert!(
            index < self.scopes.len(),
            "the finished scope must still be open"
        );
        self.scopes.truncate(index);
    }

    fn clear(&mut self) {
        self.scopes.clear();
    }
}

impl Session {
    fn clear_cleanup_deadline_if_done(&mut self) {
        if self.lease.is_leased() && self.transaction.first_abandoned().is_none() {
            self.cleanup_deadline = None;
        }
    }

    fn validate_failed_begin_status(
        &self,
        status: wire::TransactionStatus,
    ) -> Result<(), ProtocolError> {
        if self.transaction.is_empty() {
            if status == wire::TransactionStatus::Idle {
                Ok(())
            } else {
                let status = status.description();
                Err(ProtocolError::new(format!(
                    "ReadyForQuery reported the connection was {status} after \
                     BEGIN failed. Expected it to be idle"
                )))
            }
        } else if matches!(
            status,
            wire::TransactionStatus::InTransaction | wire::TransactionStatus::Failed
        ) {
            Ok(())
        } else {
            let status = status.description();
            Err(ProtocolError::new(format!(
                "ReadyForQuery reported the connection was {status} after \
                 SAVEPOINT failed. Expected it to be in an active or failed transaction"
            )))
        }
    }

    fn validate_begin_completion(
        &self,
        flight: &Flight,
        status: wire::TransactionStatus,
    ) -> Result<(), ProtocolError> {
        if flight.error.is_some() {
            return self.validate_failed_begin_status(status);
        }

        let expected_tag = if self.transaction.is_empty() {
            wire::CommandTag::Begin
        } else {
            wire::CommandTag::Savepoint
        };
        if status == wire::TransactionStatus::InTransaction
            && flight.tag.as_ref() == Some(&expected_tag)
        {
            Ok(())
        } else {
            let command = expected_tag.diagnostic_label();
            let status = status.description();
            let actual = flight
                .tag
                .as_ref()
                .map_or("missing", wire::CommandTag::diagnostic_label);
            Err(ProtocolError::new(format!(
                "{command} requires a matching CommandComplete and a ReadyForQuery in \
                 an active transaction. CommandComplete was {actual} and ReadyForQuery \
                 reported the connection was {status}"
            )))
        }
    }

    #[cold]
    #[optimize(size)]
    fn unexpected_finish_response(
        flight: &Flight,
        status: wire::TransactionStatus,
        command: &str,
        expected: &str,
    ) -> ProtocolError {
        let actual = if flight.rolled_back_and_released {
            "ROLLBACK followed by RELEASE"
        } else {
            flight
                .tag
                .as_ref()
                .map_or("missing", wire::CommandTag::diagnostic_label)
        };
        let status = status.description();
        ProtocolError::new(format!(
            "{command} requires {expected}. Command completion was {actual} and \
             ReadyForQuery reported the connection was {status}"
        ))
    }

    fn validate_finish_completion(
        flight: &Flight,
        status: wire::TransactionStatus,
        command: FinishCommand,
    ) -> Result<(), ProtocolError> {
        if flight.error.is_some() {
            return Ok(());
        }

        match command {
            FinishCommand::Commit => {
                if status == wire::TransactionStatus::Idle
                    && matches!(
                        flight.tag,
                        Some(wire::CommandTag::Commit | wire::CommandTag::Rollback)
                    )
                {
                    Ok(())
                } else {
                    Err(Self::unexpected_finish_response(
                        flight,
                        status,
                        "COMMIT",
                        "CommandComplete for COMMIT or ROLLBACK and an idle ReadyForQuery",
                    ))
                }
            }
            FinishCommand::Rollback => {
                if status == wire::TransactionStatus::Idle
                    && flight.tag == Some(wire::CommandTag::Rollback)
                {
                    Ok(())
                } else {
                    Err(Self::unexpected_finish_response(
                        flight,
                        status,
                        "ROLLBACK",
                        "CommandComplete for ROLLBACK and an idle ReadyForQuery",
                    ))
                }
            }
            FinishCommand::ReleaseSavepoint => {
                if status == wire::TransactionStatus::InTransaction
                    && flight.tag == Some(wire::CommandTag::Release)
                {
                    Ok(())
                } else {
                    Err(Self::unexpected_finish_response(
                        flight,
                        status,
                        "RELEASE SAVEPOINT",
                        "CommandComplete for RELEASE and a ReadyForQuery in an active transaction",
                    ))
                }
            }
            FinishCommand::RollbackAndReleaseSavepoint => {
                if status == wire::TransactionStatus::InTransaction
                    && flight.rolled_back_and_released
                {
                    Ok(())
                } else {
                    Err(Self::unexpected_finish_response(
                        flight,
                        status,
                        "ROLLBACK TO SAVEPOINT followed by RELEASE SAVEPOINT",
                        "CommandComplete for ROLLBACK followed by RELEASE and a ReadyForQuery in an active transaction",
                    ))
                }
            }
        }
    }

    fn validate_transaction_completion(
        &self,
        flight: &Flight,
        status: wire::TransactionStatus,
    ) -> Result<(), ProtocolError> {
        match &flight.kind {
            InFlight::Begin { .. } => self.validate_begin_completion(flight, status),
            InFlight::FinishTransactionScope { command, .. } => {
                Self::validate_finish_completion(flight, status, *command)
            }
            _ => Ok(()),
        }
    }

    pub(super) fn complete_transaction(
        &mut self,
        flight: Flight,
        status: wire::TransactionStatus,
        now: impl FnOnce() -> Instant,
    ) -> Result<(), SessionEnd> {
        if let Err(protocol_error) = self.validate_transaction_completion(&flight, status) {
            let error = SessionEnd::protocol(protocol_error);
            flight.on_session_end(&error);
            return Err(error);
        }

        match flight.kind {
            InFlight::Begin { id, completion_tx } => {
                let result = if let Some(error) = flight.error {
                    self.clear_cleanup_deadline_if_done();
                    Err(error.into())
                } else {
                    let abandoned = completion_tx.is_canceled();
                    self.transaction.complete_begin(id, abandoned);
                    if abandoned {
                        self.start_cleanup_deadline(now);
                    }
                    // Dropping the guard after this point queues AbortScope even if delivery races.
                    Ok(())
                };
                let _ = completion_tx.send(result);
            }
            InFlight::FinishTransactionScope {
                action,
                scope_index,
                command,
            } => {
                if let Some(error) = flight.error {
                    if matches!(command, FinishCommand::ReleaseSavepoint) {
                        self.transaction.abandon_scope_at(scope_index);
                        self.start_cleanup_deadline(now);
                    } else if matches!(command, FinishCommand::Commit)
                        && status == wire::TransactionStatus::Idle
                    {
                        self.transaction.clear();
                        self.clear_cleanup_deadline_if_done();
                    } else {
                        if let TransactionFinishAction::Requested(request) = action {
                            request.send_error(error.clone().into());
                        }
                        return Err(SessionEnd::cleanup(error));
                    }
                    if let TransactionFinishAction::Requested(request) = action {
                        request.send_error(error.into());
                    }
                    return Ok(());
                }

                self.transaction.complete_finish_at(scope_index);
                self.clear_cleanup_deadline_if_done();
                match action {
                    TransactionFinishAction::Requested(
                        driver::TransactionFinishRequest::Commit(completion_tx),
                    ) => {
                        let result = if matches!(command, FinishCommand::Commit)
                            && flight.tag == Some(wire::CommandTag::Rollback)
                        {
                            Err(TransactionError::RolledBack)
                        } else {
                            Ok(())
                        };
                        let _ = completion_tx.send(result);
                    }
                    TransactionFinishAction::Requested(
                        driver::TransactionFinishRequest::Rollback(completion_tx),
                    ) => {
                        let _ = completion_tx.send(Ok(()));
                    }
                    TransactionFinishAction::CleanupRollback => {}
                }
            }
            _ => unreachable!("only begin and finish complete a transaction transition"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;

    #[test]
    fn committing_a_savepoint_encodes_a_release_for_its_scope() {
        let mut transaction = TransactionState::new();
        transaction.complete_begin(41, false);
        transaction.complete_begin(42, false);

        assert_eq!(
            transaction.finish_message(1, FinishCommand::ReleaseSavepoint),
            wire::simple("RELEASE SAVEPOINT fp_42").unwrap()
        );
    }
}
