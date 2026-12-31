use std::future::Future;
use std::marker::PhantomData;

use crate::DecodeRow;
use crate::error::SubmitError;
use crate::params::ParameterTypes;
use crate::wire;

use super::scope::QueryStatement;
use super::{RequestScope, Rows, TypedRows};

#[must_use = "unused queries are never submitted"]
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
    pub fn decode_with<T, F>(
        self,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'client, F>, SubmitError>>
    where
        F: for<'row> FnMut(wire::Row<'row>) -> Result<T, wire::DecodeError>,
    {
        self.scope
            .query::<P, _>(self.statement, self.params, decode)
    }

    /// Submits the query and yields a stream of decoded rows.
    ///
    /// Decode each row as the type specified by [`R`](trait@DecodeRow).
    ///
    /// Ignores the rest of the columns.
    /// The column types must match even if the query returns no rows.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, QueryError, params::Int4};
    /// use futures_util::TryStreamExt;
    ///
    /// async fn query(client: &Client) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query_typed::<(Int4,)>("SELECT $1, NULL::text", (42,))
    ///         .decode_as::<(Int4,)>()
    ///         .await?;
    ///     assert_eq!(rows.try_collect::<Vec<_>>().await?, [(42,)]);
    ///     Ok(())
    /// }
    /// ```
    pub fn decode_as<R: DecodeRow>(
        self,
    ) -> impl Future<Output = Result<TypedRows<'client, R>, SubmitError>> {
        self.scope
            .query::<P, _>(self.statement, self.params, PhantomData)
    }
}
