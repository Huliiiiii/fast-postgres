use std::future::Future;
use std::marker::PhantomData;

use crate::RowTypes;
use crate::error::SubmitError;
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

use super::scope::QueryStatement;
use super::{RequestScope, Rows, TypedRows};

#[must_use = "call decode or decode_as and await the returned future to submit the query"]
pub struct Query<'client, 'statement, 'params, P: ParameterTypes> {
    scope: RequestScope<'client>,
    statement: QueryStatement<'statement>,
    params: P::Values<'params>,
}

impl<'client, 'statement, 'params, P: ParameterTypes> Query<'client, 'statement, 'params, P> {
    pub(super) fn new(
        scope: RequestScope<'client>,
        statement: QueryStatement<'statement>,
        params: P::Values<'params>,
    ) -> Self {
        Self {
            scope,
            statement,
            params,
        }
    }

    /// Submits the query and yields a stream of decoded rows.
    pub fn decode<T, F>(
        self,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'client, F>, SubmitError>>
    where
        F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
    {
        self.scope
            .query::<P, _>(self.statement, self.params, decode)
    }

    /// Submits the query and yields a stream of decoded rows.
    ///
    /// Decodes each row into the owned tuple described by [`R`](RowTypes).
    /// The markers in `R` must match the PostgreSQL types of the leading result columns in order.
    /// Any remaining columns are ignored.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, QueryError, params::Int4};
    /// use futures_util::TryStreamExt;
    ///
    /// async fn query(client: &Client) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query::<(Int4,)>("SELECT $1, NULL::text", (42,))
    ///         .decode_as::<(Int4,)>()
    ///         .await?;
    ///     assert_eq!(rows.try_collect::<Vec<_>>().await?, [(42,)]);
    ///     Ok(())
    /// }
    /// ```
    pub fn decode_as<R: RowTypes>(
        self,
    ) -> impl Future<Output = Result<TypedRows<'client, R>, SubmitError>> {
        self.scope
            .query::<P, _>(self.statement, self.params, PhantomData)
    }
}
