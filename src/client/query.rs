use std::future::Future;

use crate::error::SubmitError;
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

use super::scope::QueryStatement;
use super::{RequestScope, Rows};

#[must_use = "call decode and await the returned future to submit the query"]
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
}
