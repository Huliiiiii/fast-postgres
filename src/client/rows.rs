use std::marker::PhantomData;
use std::ops::Range;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, ready};

use asyncband::mpsc;
use futures_channel::oneshot;
use futures_util::Stream;

use crate::DecodeError;
use crate::driver::RowStreamEvent;
use crate::error::{ProtocolError, RequestError, SubmitError};
use crate::wire::{ColumnMeta, Row, RowFrames};

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error(transparent)]
    Submission(#[from] SubmitError),
    #[error(transparent)]
    Request(#[from] RequestError),
    /// PostgreSQL sent a malformed row.
    #[error("invalid PostgreSQL query row")]
    InvalidRow(#[source] ProtocolError),
    /// Decoding a row failed.
    #[error(transparent)]
    Decode(DecodeError),
}

enum RowStream {
    Reading {
        row_events_rx: mpsc::BoundedReceiver<RowStreamEvent>,
        batch: Option<RowFrames>,
    },
    Drained,
    Stopped,
}

enum Completion {
    Pending(oneshot::Receiver<Result<Option<u64>, RequestError>>),
    Complete(Option<u64>),
}

/// A stream of decoded query rows.
///
/// A row validation or decoding error ends iteration.
/// Call [`Self::discard`] to obtain the command result, including after a row error.
pub struct Rows<'a, F> {
    scope: PhantomData<&'a ()>,
    stream: RowStream,
    completion: Completion,
    columns: Option<Box<[ColumnMeta]>>,
    values: Vec<Option<Range<usize>>>,
    decode: F,
}

impl<'a, F> Rows<'a, F> {
    pub(super) fn new(
        row_events_rx: mpsc::BoundedReceiver<RowStreamEvent>,
        completion_recv: oneshot::Receiver<Result<Option<u64>, RequestError>>,
        decode: F,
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
            decode,
        }
    }

    /// Returns the row count from PostgreSQL if the stream completes successfully.
    ///
    /// Returns `None` while completion is pending, after failure, or if no count was reported.
    pub fn rows_affected(&self) -> Option<u64> {
        if let Completion::Complete(affected) = self.completion {
            affected
        } else {
            None
        }
    }

    /// Discards unread rows and waits for the command result.
    ///
    /// Returns the row count from PostgreSQL, if available.
    /// Request errors already yielded by the stream are consumed.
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
}

// The decoder is called through &mut F and is never pinned.
impl<F> Unpin for Rows<'_, F> {}

impl<T, F> Stream for Rows<'_, F>
where
    F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
{
    type Item = Result<T, QueryError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let rows = self.get_mut();
        if matches!(rows.stream, RowStream::Stopped) {
            return Poll::Ready(None);
        }
        while let RowStream::Reading {
            row_events_rx,
            batch,
        } = &mut rows.stream
        {
            if let Some(current) = batch {
                let data = current.next_row();
                let row = match rows.columns.as_deref() {
                    Some(columns) => Row::new(columns, data, &mut rows.values),
                    None => Err(ProtocolError::new("DataRow without RowDescription")),
                };
                let decoded = match row {
                    Ok(row) => (rows.decode)(row).map_err(QueryError::Decode),
                    Err(error) => Err(QueryError::InvalidRow(error)),
                };
                if decoded.is_err() {
                    rows.stream = RowStream::Stopped;
                } else if current.is_empty() {
                    *batch = None;
                }
                return Poll::Ready(Some(decoded));
            }

            let Ok(event) = ready!(pin!(row_events_rx.recv()).poll(cx)) else {
                rows.stream = RowStream::Drained;
                break;
            };
            match event {
                RowStreamEvent::RowDescription(columns) => rows.columns = Some(columns),
                RowStreamEvent::Rows(incoming) => *batch = Some(incoming),
            }
        }

        let Completion::Pending(completion_recv) = &mut rows.completion else {
            return Poll::Ready(None);
        };
        let result = ready!(Pin::new(completion_recv).poll(cx))
            .unwrap_or_else(|error| Err(RequestError::completion_lost(error)));
        match result {
            Ok(affected) => {
                rows.completion = Completion::Complete(affected);
                Poll::Ready(None)
            }
            Err(error) => {
                rows.completion = Completion::Complete(None);
                Poll::Ready(Some(Err(QueryError::Request(error))))
            }
        }
    }
}
