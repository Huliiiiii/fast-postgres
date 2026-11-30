use std::future::Future;

use crate::error::SubmitError;
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

use super::{RequestScope, Rows};

#[must_use = "call decode and await the returned future to submit the query"]
pub struct Query<'client, 'sql, 'params, P: ParameterTypes> {
    scope: RequestScope<'client>,
    sql: &'sql str,
    params: P::Values<'params>,
}

impl<'client, 'sql, 'params, P: ParameterTypes> Query<'client, 'sql, 'params, P> {
    pub(super) fn new(
        scope: RequestScope<'client>,
        sql: &'sql str,
        params: P::Values<'params>,
    ) -> Self {
        Self { scope, sql, params }
    }

    /// Returns a future that submits the query and yields a stream of decoded rows.
    pub fn decode<T, F>(
        self,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'client, F>, SubmitError>>
    where
        F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
    {
        self.scope.query::<P, _>(self.sql, self.params, decode)
    }
}
