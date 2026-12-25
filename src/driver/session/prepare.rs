use std::sync::Arc;

use futures_channel::oneshot;

use crate::client::{NamedStatement, ParsedStatement, PrepareError, StatementHandle};
use crate::error::{ProtocolError, RequestError, SessionEnd};
use crate::wire::ColumnMeta;

use super::receive::BackendReceiver;

pub(super) struct ParameterMismatch {
    expected: &'static [u32],
    actual: Vec<u32>,
}

impl From<ParameterMismatch> for PrepareError {
    fn from(ParameterMismatch { expected, actual }: ParameterMismatch) -> Self {
        Self::ParameterTypeMismatch { expected, actual }
    }
}

pub(super) enum PrepareDescription {
    AwaitingParameterDescription(&'static [u32]),
    AwaitingResultDescription(Option<ParameterMismatch>),
    DescriptionReceived(Option<ParameterMismatch>),
}

pub(super) enum PrepareMessage<'a> {
    ParseComplete,
    ParameterDescription {
        backend_receiver: &'a mut BackendReceiver,
        length: usize,
        operation: Option<&'static str>,
    },
    RowDescription(Option<Arc<[ColumnMeta]>>),
    NoData,
}

impl PrepareMessage<'_> {
    fn name(&self) -> &'static str {
        match self {
            Self::ParseComplete => "ParseComplete",
            Self::ParameterDescription { .. } => "ParameterDescription",
            Self::RowDescription(_) => "RowDescription",
            Self::NoData => "NoData",
        }
    }
}

pub(super) enum PrepareResponse {
    AwaitingParseComplete {
        statement: Option<NamedStatement>,
        expected: &'static [u32],
    },
    Parsed {
        statement: ParsedStatement,
        description: PrepareDescription,
    },
}

impl PrepareResponse {
    pub(super) fn new(statement: NamedStatement, expected: &'static [u32]) -> Self {
        Self::AwaitingParseComplete {
            statement: Some(statement),
            expected,
        }
    }

    #[cold]
    #[optimize(size)]
    pub(super) fn unexpected_message(&self, actual: &str) -> SessionEnd {
        let expected = match self {
            Self::AwaitingParseComplete { .. } => "ParseComplete",
            Self::Parsed { description, .. } => match description {
                PrepareDescription::AwaitingParameterDescription(_) => "ParameterDescription",
                PrepareDescription::AwaitingResultDescription(_) => "RowDescription or NoData",
                PrepareDescription::DescriptionReceived(_) => "ReadyForQuery",
            },
        };
        SessionEnd::protocol(ProtocolError::new(format!(
            "received {actual} while waiting for {expected} to complete statement preparation"
        )))
    }

    pub(super) fn handle(&mut self, message: PrepareMessage<'_>) -> Result<(), SessionEnd> {
        let name = message.name();
        match message {
            PrepareMessage::ParseComplete
                if let Self::AwaitingParseComplete {
                    statement,
                    expected,
                } = self =>
            {
                let statement = statement
                    .take()
                    .expect("the prepare response still owns the statement before ParseComplete");
                *self = Self::Parsed {
                    statement: ParsedStatement::new(statement),
                    description: PrepareDescription::AwaitingParameterDescription(*expected),
                };
            }
            PrepareMessage::ParameterDescription {
                backend_receiver,
                length,
                operation,
            } if let Self::Parsed { description, .. } = self
                && let PrepareDescription::AwaitingParameterDescription(expected) = description =>
            {
                let expected = *expected;
                let mismatch = backend_receiver
                    .check_parameter_oids(length, expected)
                    .map_err(|source| SessionEnd::decode_message(operation, source))?
                    .map(|actual| ParameterMismatch { expected, actual });
                *description = PrepareDescription::AwaitingResultDescription(mismatch);
            }
            PrepareMessage::RowDescription(columns) => {
                self.receive_result_description(name, columns)?;
            }
            PrepareMessage::NoData => self.receive_result_description(name, None)?,
            _ => return Err(self.unexpected_message(name)),
        }
        Ok(())
    }

    fn receive_result_description(
        &mut self,
        name: &str,
        columns: Option<Arc<[ColumnMeta]>>,
    ) -> Result<(), SessionEnd> {
        if let Self::Parsed {
            statement,
            description,
        } = self
            && let PrepareDescription::AwaitingResultDescription(mismatch) = description
        {
            statement.prepared_columns = columns;
            *description = PrepareDescription::DescriptionReceived(mismatch.take());
            Ok(())
        } else {
            Err(self.unexpected_message(name))
        }
    }

    /// Reports the result at ReadyForQuery and transfers the parsed statement on success.
    pub(super) fn finish(
        self,
        completion_tx: oneshot::Sender<Result<StatementHandle, PrepareError>>,
    ) -> Result<(), SessionEnd> {
        let Self::Parsed {
            statement,
            description: PrepareDescription::DescriptionReceived(mismatch),
        } = self
        else {
            let end = self.unexpected_message("ReadyForQuery");
            let error = RequestError::outcome_unknown(end.clone());
            let _ = completion_tx.send(Err(PrepareError::Request(error)));
            return Err(end);
        };
        let result = match mismatch {
            Some(mismatch) => Err(PrepareError::from(mismatch)),
            None => Ok(StatementHandle::new(statement)),
        };
        let _ = completion_tx.send(result);
        Ok(())
    }
}
