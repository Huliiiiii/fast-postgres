use std::marker::PhantomData;
use std::ops::Range;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, ready};

use asyncband::mpsc;
use futures_channel::oneshot;
use futures_util::Stream;

use crate::driver::RowStreamEvent;
use crate::error::{ProtocolError, RequestError, SubmitError};
use crate::wire::{ColumnMeta, Row, RowFrames, check_compatibility};
use crate::{DecodeError, RowTypes};

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error(transparent)]
    Submission(#[from] SubmitError),
    #[error(transparent)]
    Request(#[from] RequestError),
    /// PostgreSQL sent a malformed row.
    #[error("invalid PostgreSQL query row")]
    InvalidRow(#[source] ProtocolError),
    /// Decoding the result columns or a row failed.
    #[error(transparent)]
    Decode(DecodeError),
    /// The request failed and its result columns were incompatible with the typed decoder.
    #[error("{request} ({columns})")]
    RequestWithColumnError {
        #[source]
        request: RequestError,
        columns: DecodeError,
    },
}

enum RowStream {
    Reading {
        row_events_rx: mpsc::BoundedReceiver<RowStreamEvent>,
        batch: Option<RowFrames>,
    },
    Drained,
    IncompatibleColumns(DecodeError),
    Failed,
}

enum Completion {
    Pending(oneshot::Receiver<Result<Option<u64>, RequestError>>),
    Complete(Option<u64>),
}

/// A stream of decoded query rows.
///
/// A result validation or decoding error ends iteration.
pub struct Rows<'a, F> {
    scope: PhantomData<&'a ()>,
    stream: RowStream,
    completion: Completion,
    columns: Option<Box<[ColumnMeta]>>,
    values: Vec<Option<Range<usize>>>,
    decoder: F,
}

/// A stream of decoded tuples using the PostgreSQL types in `R`.
pub type TypedRows<'a, R> = Rows<'a, PhantomData<fn() -> R>>;

impl<'a, F> Rows<'a, F> {
    pub(super) fn new(
        row_events_rx: mpsc::BoundedReceiver<RowStreamEvent>,
        completion_recv: oneshot::Receiver<Result<Option<u64>, RequestError>>,
        decoder: F,
    ) -> Self {
        Self {
            scope: PhantomData,
            stream: RowStream::Reading {
                row_events_rx,
                batch: None,
            },
            completion: Completion::Pending(completion_recv),
            columns: None,
            values: Vec::new(),
            decoder,
        }
    }

    /// Returns the row count from PostgreSQL if the stream completes successfully.
    ///
    /// Returns `None` while completion is pending, after failure, or if no count was reported.
    pub fn rows_affected(&self) -> Option<u64> {
        if matches!(self.stream, RowStream::Drained)
            && let Completion::Complete(affected) = self.completion
        {
            affected
        } else {
            None
        }
    }

    /// Discards unread results without decoding them and waits for the command result.
    ///
    /// Returns the row count reported by PostgreSQL, if available.
    pub async fn discard(self) -> Result<Option<u64>, RequestError> {
        drop(self.stream);
        let completion_recv = match self.completion {
            Completion::Pending(completion_recv) => completion_recv,
            Completion::Complete(affected) => return Ok(affected),
        };

        completion_recv
            .await
            .map_err(RequestError::completion_lost)?
    }

    fn poll_rows<T>(
        &mut self,
        cx: &mut Context<'_>,
        expected_oids: &[u32],
        mut decode: impl FnMut(&mut F, Row<'_>) -> Result<T, DecodeError>,
    ) -> Poll<Option<Result<T, QueryError>>> {
        if matches!(self.stream, RowStream::Failed) {
            return Poll::Ready(None);
        }
        while let RowStream::Reading {
            row_events_rx,
            batch,
        } = &mut self.stream
        {
            if let Some(current) = batch {
                let data = current.next_row();
                let row = match self.columns.as_deref() {
                    Some(columns) => Row::new(columns, data, &mut self.values),
                    None => Err(ProtocolError::new("DataRow without RowDescription")),
                };
                let decoded = match row {
                    Ok(row) => decode(&mut self.decoder, row).map_err(QueryError::Decode),
                    Err(error) => Err(QueryError::InvalidRow(error)),
                };
                if decoded.is_err() {
                    self.stream = RowStream::Failed;
                } else if current.is_empty() {
                    *batch = None;
                }
                return Poll::Ready(Some(decoded));
            }

            let Ok(event) = ready!(pin!(row_events_rx.recv()).poll(cx)) else {
                self.stream = RowStream::Drained;
                break;
            };
            let columns = match event {
                RowStreamEvent::RowDescription(columns) => Some(columns),
                RowStreamEvent::NoData => None,
                RowStreamEvent::Rows(incoming) => {
                    *batch = Some(incoming);
                    continue;
                }
            };

            if !expected_oids.is_empty()
                && let Err(error) =
                    check_compatibility(columns.as_deref().unwrap_or_default(), expected_oids)
            {
                self.stream = RowStream::IncompatibleColumns(error);
                break;
            }
            self.columns = columns;
        }

        let Completion::Pending(completion_recv) = &mut self.completion else {
            return Poll::Ready(None);
        };

        let result = ready!(Pin::new(completion_recv).poll(cx))
            .unwrap_or_else(|error| Err(RequestError::completion_lost(error)));

        let (affected, request_error) = match result {
            Ok(affected) => (affected, None),
            Err(error) => (None, Some(error)),
        };

        self.completion = Completion::Complete(affected);

        let error = match (
            request_error,
            std::mem::replace(&mut self.stream, RowStream::Drained),
        ) {
            (Some(request), RowStream::IncompatibleColumns(columns)) => {
                QueryError::RequestWithColumnError { request, columns }
            }
            (Some(request), _) => QueryError::Request(request),
            (None, RowStream::IncompatibleColumns(columns)) => QueryError::Decode(columns),
            (None, _) => return Poll::Ready(None),
        };
        self.stream = RowStream::Failed;

        Poll::Ready(Some(Err(error)))
    }
}

// The decoder is called through &mut F and is never pinned.
impl<F> Unpin for Rows<'_, F> {}

impl<T, F> Stream for Rows<'_, F>
where
    F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
{
    type Item = Result<T, QueryError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().poll_rows(cx, &[], |decode, row| decode(row))
    }
}

impl<R: RowTypes> Stream for Rows<'_, PhantomData<fn() -> R>> {
    type Item = Result<R::Values, QueryError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().poll_rows(cx, R::OIDS, |_, row| {
            R::decode(|index| row.raw_value(index))
        })
    }
}
