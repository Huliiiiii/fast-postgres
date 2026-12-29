use std::future::poll_fn;
use std::marker::PhantomData;
use std::ops::Range;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, ready};

use asyncband::mpsc;
use futures_channel::oneshot;
use futures_util::Stream;

use crate::RowTypes;
use crate::driver;
use crate::error::{ProtocolError, RequestError, SubmitError};
use crate::wire;

#[cfg(test)]
mod tests;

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
    Decode(wire::DecodeError),
    /// The request failed and its result columns were incompatible with the typed decoder.
    #[error("{request} ({columns})")]
    RequestWithColumnError {
        #[source]
        request: RequestError,
        columns: wire::DecodeError,
    },
}

enum RowStream {
    Reading {
        row_events_rx: mpsc::BoundedReceiver<driver::RowStreamEvent>,
        batch: Option<wire::RowFrames>,
    },
    Drained,
    IncompatibleColumns(wire::DecodeError),
    Failed,
}

enum Completion {
    Pending(oneshot::Receiver<Result<Option<u64>, RequestError>>),
    Complete(Option<u64>),
}

pub trait RowDecoder {
    type Output;

    const OIDS: &'static [u32];

    fn decode(&mut self, row: wire::Row<'_>) -> Result<Self::Output, wire::DecodeError>;
}

impl<T, F> RowDecoder for F
where
    F: FnMut(wire::Row<'_>) -> Result<T, wire::DecodeError>,
{
    type Output = T;

    const OIDS: &'static [u32] = &[];

    #[inline]
    fn decode(&mut self, row: wire::Row<'_>) -> Result<T, wire::DecodeError> {
        self(row)
    }
}

pub(crate) type TypedDecoder<R> = PhantomData<fn() -> R>;

impl<R: RowTypes> RowDecoder for TypedDecoder<R> {
    type Output = R::Values;

    const OIDS: &'static [u32] = R::OIDS;

    #[inline]
    fn decode(&mut self, row: wire::Row<'_>) -> Result<R::Values, wire::DecodeError> {
        R::decode(row)
    }
}

/// A stream of decoded query rows.
///
/// A result validation or decoding error ends iteration.
pub struct Rows<'a, D> {
    scope: PhantomData<&'a ()>,
    stream: RowStream,
    completion: Completion,
    columns: Option<driver::RowColumns>,
    value_ranges: Vec<Option<Range<usize>>>,
    decoder: D,
}

/// A stream of decoded tuples using the PostgreSQL types in `R`.
pub type TypedRows<'a, R> = Rows<'a, TypedDecoder<R>>;

impl<'a, D> Rows<'a, D> {
    pub(super) fn new(
        row_events_rx: mpsc::BoundedReceiver<driver::RowStreamEvent>,
        completion_recv: oneshot::Receiver<Result<Option<u64>, RequestError>>,
        decoder: D,
    ) -> Self {
        Self {
            scope: PhantomData,
            stream: RowStream::Reading {
                row_events_rx,
                batch: None,
            },
            completion: Completion::Pending(completion_recv),
            columns: None,
            value_ranges: Vec::new(),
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
}

impl<D: RowDecoder> Rows<'_, D> {
    fn poll_fill_batch(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), QueryError>> {
        if matches!(self.stream, RowStream::Failed) {
            return Poll::Ready(Ok(()));
        }
        while let RowStream::Reading {
            row_events_rx,
            batch,
        } = &mut self.stream
        {
            if batch.is_some() {
                return Poll::Ready(Ok(()));
            }

            let Ok(event) = ready!(pin!(row_events_rx.recv()).poll(cx)) else {
                self.stream = RowStream::Drained;
                break;
            };
            let columns = match event {
                driver::RowStreamEvent::Columns(columns) => Some(columns),
                driver::RowStreamEvent::NoData => None,
                driver::RowStreamEvent::Rows(incoming) => {
                    *batch = Some(incoming);
                    return Poll::Ready(Ok(()));
                }
            };

            if !D::OIDS.is_empty()
                && let Err(error) =
                    wire::check_compatibility(columns.as_deref().unwrap_or_default(), D::OIDS)
            {
                self.stream = RowStream::IncompatibleColumns(error);
                break;
            }
            self.columns = columns;
        }

        let Completion::Pending(completion_recv) = &mut self.completion else {
            return Poll::Ready(Ok(()));
        };

        let result = ready!(Pin::new(completion_recv).poll(cx))
            .unwrap_or_else(|error| Err(RequestError::completion_lost(error)));

        Poll::Ready({
            let affected = result.as_ref().copied().unwrap_or(None);
            self.completion = Completion::Complete(affected);

            let stream = std::mem::replace(&mut self.stream, RowStream::Drained);
            let outcome = match (result, stream) {
                (Ok(_), RowStream::IncompatibleColumns(columns)) => {
                    Err(QueryError::Decode(columns))
                }
                (Ok(_), _) => Ok(()),
                (Err(request), RowStream::IncompatibleColumns(columns)) => {
                    Err(QueryError::RequestWithColumnError { request, columns })
                }
                (Err(request), _) => Err(QueryError::Request(request)),
            };
            if outcome.is_err() {
                self.stream = RowStream::Failed;
            }
            outcome
        })
    }

    /// Collects all remaining rows in order.
    pub async fn collect_all(mut self) -> Result<Vec<D::Output>, QueryError> {
        self.collect_remaining().await
    }

    pub(crate) async fn collect_remaining(&mut self) -> Result<Vec<D::Output>, QueryError> {
        let mut rows = Vec::new();
        loop {
            poll_fn(|cx| self.poll_fill_batch(cx)).await?;
            let RowStream::Reading { batch, .. } = &mut self.stream else {
                return Ok(rows);
            };

            let Some(mut frames) = batch.take() else {
                unreachable!("poll_fill_batch returned without filling the current batch");
            };
            let columns = self.columns.as_deref();
            while !frames.is_empty() {
                rows.push(decode_next(
                    &mut frames,
                    columns,
                    &mut self.value_ranges,
                    &mut self.decoder,
                )?);
            }
        }
    }
}

// The decoder is called through &mut D and is never pinned.
impl<D> Unpin for Rows<'_, D> {}

impl<D: RowDecoder> Stream for Rows<'_, D> {
    type Item = Result<D::Output, QueryError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        ready!(this.poll_fill_batch(cx))?;
        let RowStream::Reading { batch, .. } = &mut this.stream else {
            return Poll::Ready(None);
        };

        let frames = batch
            .as_mut()
            .expect("a readable stream should have a batch");
        let result = decode_next(
            frames,
            this.columns.as_deref(),
            &mut this.value_ranges,
            &mut this.decoder,
        );
        if result.is_err() {
            this.stream = RowStream::Failed;
        } else if frames.is_empty() {
            *batch = None;
        }
        Poll::Ready(Some(result))
    }
}

#[inline]
fn decode_next<D: RowDecoder>(
    frames: &mut wire::RowFrames,
    columns: Option<&[wire::ColumnMeta]>,
    value_ranges: &mut Vec<Option<Range<usize>>>,
    decoder: &mut D,
) -> Result<D::Output, QueryError> {
    let columns = columns.ok_or_else(|| {
        QueryError::InvalidRow(ProtocolError::new("DataRow without RowDescription"))
    })?;
    let row =
        wire::Row::new(columns, frames.next_row(), value_ranges).map_err(QueryError::InvalidRow)?;
    decoder.decode(row).map_err(QueryError::Decode)
}
