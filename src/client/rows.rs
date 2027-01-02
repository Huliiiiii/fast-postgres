use std::future::{Future, poll_fn};
use std::marker::PhantomData;
use std::ops::Range;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, ready};

use asyncband::mpsc;
use futures_channel::oneshot;
use futures_util::{Stream, TryStreamExt};

use super::scope::{QueryStatement, RequestScope};
use crate::DecodeRow;
use crate::driver;
use crate::error::{DatabaseError, ProtocolError, RequestError, SubmitError};
use crate::params::ParameterTypes;
use crate::row_types::sealed::Decode as _;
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

impl QueryError {
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        match self {
            Self::Request(request) | Self::RequestWithColumnError { request, .. } => {
                request.as_database_error()
            }
            Self::Submission(_) | Self::InvalidRow(_) | Self::Decode(_) => None,
        }
    }
}

#[must_use]
pub struct Query<'client, 'stmt, 'params, P: ParameterTypes, D = ()> {
    scope: RequestScope<'client>,
    statement: QueryStatement<'stmt>,
    values: P::Values<'params>,
    decoder: D,
}

pub type TypedQuery<'client, 'stmt, 'params, P, R> =
    Query<'client, 'stmt, 'params, P, TypedDecoder<R>>;

impl<'client, 'stmt, 'params, P: ParameterTypes> Query<'client, 'stmt, 'params, P> {
    pub(super) const fn new(
        scope: RequestScope<'client>,
        statement: QueryStatement<'stmt>,
        values: P::Values<'params>,
    ) -> Self {
        Self {
            scope,
            statement,
            values,
            decoder: (),
        }
    }

    /// Decode each row as the type specified by [`R`](trait@DecodeRow).
    ///
    /// Ignores the rest of the columns.
    /// The column types must match even if the query returns no rows.
    ///
    /// ```no_run
    /// use tinypg::{Client, QueryError};
    ///
    /// async fn user_labels(client: &Client) -> Result<Vec<String>, QueryError> {
    ///     client
    ///         .query("SELECT id, name FROM users", ())
    ///         .decode_as::<(i32, String)>()
    ///         .submit()
    ///         .await?
    ///         .map(|(id, name)| format!("{id}: {name}"))
    ///         .collect_all()
    ///         .await
    /// }
    /// ```
    pub fn decode_as<R: DecodeRow>(self) -> TypedQuery<'client, 'stmt, 'params, P, R> {
        self.with_decoder(PhantomData)
    }

    /// Sets the closure used to decode each row.
    pub fn decode_with<T, F>(self, decode: F) -> Query<'client, 'stmt, 'params, P, F>
    where
        F: for<'row> FnMut(wire::Row<'row>) -> Result<T, wire::DecodeError>,
    {
        self.with_decoder(decode)
    }

    fn with_decoder<D>(self, decoder: D) -> Query<'client, 'stmt, 'params, P, D> {
        Query {
            scope: self.scope,
            statement: self.statement,
            values: self.values,
            decoder,
        }
    }

    /// Submits the query and waits for the command result without decoding rows.
    /// Returns the row count if PostgreSQL reports one.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The client cannot queue the query or send it to PostgreSQL.
    /// - PostgreSQL reports an error.
    /// - The client does not receive the final result.
    pub fn discard(self) -> impl Future<Output = Result<Option<u64>, QueryError>> {
        let submission = self.scope.submit_query::<P>(self.statement, self.values);
        async move { Ok(discard_response(submission.await?).await?) }
    }
}

impl<'client, P: ParameterTypes, D: RowDecoder> Query<'client, '_, '_, P, D> {
    /// Queues the query and returns a stream of decoded rows.
    ///
    /// If the request queue is full, `submit` waits for space.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The connection is closed.
    /// - The prepared statement belongs to a different connection lease.
    /// - The SQL contains a NUL byte.
    /// - The client cannot encode a parameter.
    /// - A PostgreSQL protocol message exceeds the size limit.
    pub fn submit(self) -> impl Future<Output = Result<Rows<'client, D>, SubmitError>> {
        let submission = self.scope.submit_query::<P>(self.statement, self.values);
        async move { Ok(Rows::new(submission.await?, self.decoder)) }
    }

    /// Runs the query and returns the first row, or `None` if there are no rows.
    ///
    /// The client skips any remaining rows without decoding them and waits
    /// for the query to finish.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The client cannot submit the query or read the response.
    /// - PostgreSQL reports an error, even after sending the first row.
    /// - The result columns do not match the decoder, or the first row cannot be decoded.
    pub fn optional(self) -> impl Future<Output = Result<Option<D::Output>, QueryError>> {
        let submission = self.submit();
        async move {
            let mut rows = submission.await?;
            let first = rows.try_next().await;
            rows.discard().await?;
            first
        }
    }

    /// Submits the query and collects all decoded rows in order.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The client cannot queue the query or send it to PostgreSQL.
    /// - PostgreSQL reports an error.
    /// - The client does not receive the final result.
    /// - The result columns do not match the decoder, or a row cannot be decoded.
    pub fn collect_all(self) -> impl Future<Output = Result<Vec<D::Output>, QueryError>> {
        let submission = self.submit();
        async move { submission.await?.collect_all().await }
    }
}

enum RowSource {
    AwaitingResponse(oneshot::Receiver<driver::QueryResponse>),
    Streaming {
        row_events_rx: mpsc::BoundedReceiver<driver::RowStreamEvent>,
        completion_rx: oneshot::Receiver<driver::CommandResult>,
    },
}

enum Completion {
    Pending(oneshot::Receiver<driver::CommandResult>),
    Ready(driver::CommandResult),
}

impl Completion {
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<driver::CommandResult> {
        match self {
            Self::Pending(rx) => Pin::new(rx).poll(cx).map(|result| {
                result.unwrap_or_else(|error| Err(RequestError::completion_lost(error)))
            }),
            Self::Ready(result) => Poll::Ready(std::mem::replace(result, Ok(None))),
        }
    }
}

enum RowStream {
    Reading(RowSource),
    Completing {
        completion: Completion,
        column_error: Option<wire::DecodeError>,
    },
    Drained(Option<u64>),
    Failed(Completion),
}

impl RowStream {
    fn stop_reading(&mut self) -> Option<Completion> {
        // Release the row receiver so a full queue cannot block command completion.
        let stream = std::mem::replace(self, Self::Drained(None));
        match stream {
            Self::Reading(RowSource::Streaming { completion_rx, .. }) => {
                Some(Completion::Pending(completion_rx))
            }
            Self::Completing { completion, .. } => Some(completion),
            other => {
                *self = other;
                None
            }
        }
    }

    fn complete_reading(&mut self, column_error: Option<wire::DecodeError>) {
        if let Some(completion) = self.stop_reading() {
            *self = Self::Completing {
                completion,
                column_error,
            };
        }
    }

    fn poll_completion(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), QueryError>> {
        let Self::Completing {
            completion,
            column_error,
        } = self
        else {
            return Poll::Ready(Ok(()));
        };
        let result = ready!(completion.poll(cx));

        // After a column error, discard can still return the command's row count.
        // Request errors are reported only once.
        Poll::Ready(match (result, column_error.take()) {
            (Ok(affected), None) => {
                *self = Self::Drained(affected);
                Ok(())
            }
            (Ok(affected), Some(column_error)) => {
                *self = Self::Failed(Completion::Ready(Ok(affected)));
                Err(QueryError::Decode(column_error))
            }
            (Err(request_error), column_error) => {
                *self = Self::Failed(Completion::Ready(Ok(None)));
                Err(match column_error {
                    Some(column_error) => QueryError::RequestWithColumnError {
                        request: request_error,
                        columns: column_error,
                    },
                    None => QueryError::Request(request_error),
                })
            }
        })
    }
}

/// Decodes a query row into a Rust value.
pub trait RowDecoder {
    type Output;

    /// # Errors
    ///
    /// Returns an error if the column metadata alone shows that the result cannot be decoded.
    fn validate_columns(columns: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError>;

    /// # Errors
    ///
    /// Returns an error if the decoder cannot convert this row into [`Self::Output`].
    fn decode(&mut self, row: wire::Row<'_>) -> Result<Self::Output, wire::DecodeError>;
}

impl<T, F> RowDecoder for F
where
    F: FnMut(wire::Row<'_>) -> Result<T, wire::DecodeError>,
{
    type Output = T;

    fn validate_columns(_: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError> {
        Ok(())
    }

    #[inline]
    fn decode(&mut self, row: wire::Row<'_>) -> Result<T, wire::DecodeError> {
        self(row)
    }
}

pub(crate) type TypedDecoder<R> = PhantomData<fn() -> R>;

impl<R: DecodeRow> RowDecoder for TypedDecoder<R> {
    type Output = R::Output;

    /// Checks the result columns against `R::Columns`.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The result has too few columns.
    /// - A column has an unexpected type.
    /// - A column is not in binary format.
    fn validate_columns(columns: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError> {
        R::Columns::validate_columns(columns)
    }

    #[inline]
    fn decode(&mut self, row: wire::Row<'_>) -> Result<R::Output, wire::DecodeError> {
        R::Columns::decode(row).map(R::from_values)
    }
}

struct MapDecoder<D, F> {
    decoder: D,
    map: F,
}

impl<D, F, T> RowDecoder for MapDecoder<D, F>
where
    D: RowDecoder,
    F: FnMut(D::Output) -> T,
{
    type Output = T;

    fn validate_columns(columns: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError> {
        D::validate_columns(columns)
    }

    #[inline]
    fn decode(&mut self, row: wire::Row<'_>) -> Result<T, wire::DecodeError> {
        self.decoder.decode(row).map(&mut self.map)
    }
}

/// A stream of decoded query rows.
///
/// A result validation or decoding error ends iteration.
/// Dropping the stream does not guarantee cancellation.
#[must_use]
pub struct Rows<'a, D> {
    scope: PhantomData<&'a ()>,
    stream: RowStream,
    frames: Option<wire::RowFrames>,
    columns: Option<driver::RowColumns>,
    value_ranges: Vec<Option<Range<usize>>>,
    decoder: D,
}

/// A stream of decoded rows described by [`R`](trait@DecodeRow).
pub type TypedRows<'a, R> = Rows<'a, TypedDecoder<R>>;

impl<D> Rows<'_, D> {
    const fn new(response_rx: oneshot::Receiver<driver::QueryResponse>, decoder: D) -> Self {
        Self {
            scope: PhantomData,
            stream: RowStream::Reading(RowSource::AwaitingResponse(response_rx)),
            frames: None,
            columns: None,
            value_ranges: Vec::new(),
            decoder,
        }
    }

    /// Returns the row count from PostgreSQL if the stream completes successfully.
    ///
    /// Returns `None` while completion is pending, after failure, or if no count was reported.
    pub fn rows_affected(&self) -> Option<u64> {
        match self.stream {
            RowStream::Drained(affected) => affected,
            _ => None,
        }
    }

    /// Discards unread results without decoding them and waits for the command result.
    ///
    /// Returns the row count reported by PostgreSQL, if available.
    pub fn discard(self) -> impl Future<Output = Result<Option<u64>, RequestError>> {
        async move {
            let mut completion = match self.stream {
                RowStream::Reading(RowSource::AwaitingResponse(response_rx)) => {
                    return discard_response(response_rx).await;
                }
                RowStream::Reading(RowSource::Streaming {
                    row_events_rx,
                    completion_rx,
                }) => {
                    drop(row_events_rx);
                    Completion::Pending(completion_rx)
                }
                RowStream::Completing { completion, .. } | RowStream::Failed(completion) => {
                    completion
                }
                RowStream::Drained(affected) => return Ok(affected),
            };
            poll_fn(|cx| completion.poll(cx)).await
        }
    }
}

impl<'a, D: RowDecoder> Rows<'a, D> {
    /// Applies `f` to each successfully decoded row.
    pub fn map<T>(self, f: impl FnMut(D::Output) -> T) -> Rows<'a, impl RowDecoder<Output = T>> {
        Rows {
            scope: self.scope,
            stream: self.stream,
            frames: self.frames,
            columns: self.columns,
            value_ranges: self.value_ranges,
            decoder: MapDecoder {
                decoder: self.decoder,
                map: f,
            },
        }
    }

    fn poll_fill_batch(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), QueryError>> {
        // A complete response can include both rows and a command error.
        // Deliver the rows first.
        while self.frames.is_none() {
            match &mut self.stream {
                RowStream::Reading(RowSource::AwaitingResponse(response_rx)) => {
                    let response = ready!(Pin::new(response_rx).poll(cx)).map_err(|error| {
                        self.stream = RowStream::Drained(None);
                        RequestError::completion_lost(error)
                    })?;
                    self.handle_initial_response(response);
                }
                RowStream::Reading(RowSource::Streaming { row_events_rx, .. }) => {
                    let event = ready!(pin!(row_events_rx.recv()).poll(cx));
                    self.handle_row_event(event.ok());
                }
                _ => return self.stream.poll_completion(cx),
            }
        }
        Poll::Ready(Ok(()))
    }

    fn handle_initial_response(&mut self, response: driver::QueryResponse) {
        self.stream = match response {
            driver::QueryResponse::Stream {
                row_events_rx,
                completion_rx,
            } => RowStream::Reading(RowSource::Streaming {
                row_events_rx,
                completion_rx,
            }),
            driver::QueryResponse::Complete { rows, result } => {
                let column_error = rows
                    .columns
                    .as_deref()
                    .and_then(|columns| D::validate_columns(columns).err());
                if column_error.is_none() {
                    self.columns = rows.columns;
                    self.frames = rows.batch;
                }
                RowStream::Completing {
                    completion: Completion::Ready(result),
                    column_error,
                }
            }
        };
    }

    fn handle_row_event(&mut self, event: Option<driver::RowStreamEvent>) {
        let columns = match event {
            Some(driver::RowStreamEvent::Rows(frames)) => {
                self.frames = Some(frames);
                return;
            }
            Some(driver::RowStreamEvent::Columns(columns)) => Some(columns),
            Some(driver::RowStreamEvent::NoData) => None,
            None => {
                self.stream.complete_reading(None);
                return;
            }
        };
        match D::validate_columns(columns.as_deref().unwrap_or_default()) {
            Ok(()) => self.columns = columns,
            Err(error) => self.stream.complete_reading(Some(error)),
        }
    }

    /// Collects all remaining rows in order.
    pub fn collect_all(mut self) -> impl Future<Output = Result<Vec<D::Output>, QueryError>> {
        async move {
            let mut collected = Vec::new();
            self.for_each_row(|row| collected.push(row)).await?;
            Ok(collected)
        }
    }

    // The blocking iterator needs to call discard on the same Rows after a decoding error.
    pub(crate) fn for_each_row(
        &mut self,
        mut consume: impl FnMut(D::Output),
    ) -> impl Future<Output = Result<(), QueryError>> {
        async move {
            loop {
                poll_fn(|cx| self.poll_fill_batch(cx)).await?;
                let Some(mut frames) = self.frames.take() else {
                    return Ok(());
                };
                let columns = self.columns.as_deref();
                while !frames.is_empty() {
                    consume(decode_next(
                        &mut frames,
                        columns,
                        &mut self.value_ranges,
                        &mut self.decoder,
                    )?);
                }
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
        let Some(frames) = this.frames.as_mut() else {
            return Poll::Ready(None);
        };
        let result = decode_next(
            frames,
            this.columns.as_deref(),
            &mut this.value_ranges,
            &mut this.decoder,
        );
        if result.is_err() {
            this.frames = None;
            if let Some(completion) = this.stream.stop_reading() {
                this.stream = RowStream::Failed(completion);
            }
        } else if frames.is_empty() {
            this.frames = None;
        }
        Poll::Ready(Some(result))
    }
}

fn discard_response(
    response_rx: oneshot::Receiver<driver::QueryResponse>,
) -> impl Future<Output = Result<Option<u64>, RequestError>> {
    async move {
        let completion_rx = match response_rx.await.map_err(RequestError::completion_lost)? {
            driver::QueryResponse::Complete { result, .. } => return result,
            driver::QueryResponse::Stream { completion_rx, .. } => completion_rx,
        };
        completion_rx.await.map_err(RequestError::completion_lost)?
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
