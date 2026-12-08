use std::future::Future;
use std::io::{Read, Write};

use futures_util::{StreamExt, TryStreamExt};

use crate::client::{Client, PrepareError, Query, QueryError, Rows, Statement};
use crate::driver::BlockingDriver;
use crate::error::{ExecuteError, SubmitError};
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

async fn collect_rows<'a, T, F>(
    query: impl Future<Output = Result<Rows<'a, F>, SubmitError>>,
) -> Result<Vec<T>, QueryError>
where
    F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError> + 'a,
{
    let mut rows = query.await?;
    let result = rows.by_ref().try_collect().await;
    if result.is_err() {
        // A row error can arrive before command completion.
        // Wait for the command to finish before returning the error.
        let _ = rows.discard().await;
    }
    result
}

/// A PostgreSQL client that runs one command at a time on a blocking transport.
pub struct BlockingClient<S> {
    client: Client,
    driver: BlockingDriver<S>,
}

impl<S: Read + Write> BlockingClient<S> {
    pub(crate) fn attach(transport: S) -> Self {
        let (handle, lease_generation, driver) = BlockingDriver::attach(transport);
        let client = Client::new(handle, lease_generation);
        Self { client, driver }
    }

    /// Returns whether the connection has closed.
    pub fn is_closed(&self) -> bool {
        self.client.is_closed()
    }

    /// Returns a prepared statement with the PostgreSQL parameter types specified by `P`.
    pub fn prepare<P: ParameterTypes>(&mut self, sql: &str) -> Result<Statement<P>, PrepareError> {
        self.driver.run(self.client.prepare::<P>(sql))
    }

    /// Executes SQL and returns the row count from PostgreSQL, if reported.
    pub fn execute<P: ParameterTypes>(
        &mut self,
        sql: &str,
        values: P::Values<'_>,
    ) -> Result<Option<u64>, ExecuteError> {
        self.driver.run(self.client.execute::<P>(sql, values))
    }

    /// Executes a prepared statement and returns the row count from PostgreSQL, if reported.
    pub fn execute_prepared<P: ParameterTypes>(
        &mut self,
        statement: &Statement<P>,
        values: P::Values<'_>,
    ) -> Result<Option<u64>, ExecuteError> {
        self.driver
            .run(self.client.execute_prepared(statement, values))
    }

    /// Builds a query with explicitly typed parameters.
    pub fn query<'client, 'sql, 'params, P: ParameterTypes>(
        &'client mut self,
        sql: &'sql str,
        values: P::Values<'params>,
    ) -> BlockingQuery<'client, 'sql, 'params, S, P> {
        BlockingQuery {
            driver: &mut self.driver,
            query: self.client.query::<P>(sql, values),
        }
    }

    /// Builds a query from a prepared statement.
    pub fn query_prepared<'client, 'statement, 'params, P: ParameterTypes>(
        &'client mut self,
        statement: &'statement Statement<P>,
        values: P::Values<'params>,
    ) -> BlockingQuery<'client, 'statement, 'params, S, P> {
        BlockingQuery {
            driver: &mut self.driver,
            query: self.client.query_prepared(statement, values),
        }
    }
}

/// A query with typed parameters on a blocking client.
#[must_use = "call decode to execute the query"]
pub struct BlockingQuery<'client, 'statement, 'params, S, P: ParameterTypes> {
    driver: &'client mut BlockingDriver<S>,
    query: Query<'client, 'statement, 'params, P>,
}

impl<S: Read + Write, P: ParameterTypes> BlockingQuery<'_, '_, '_, S, P> {
    /// Executes the query and returns the decoded rows after command completion.
    pub fn decode<T, F>(self, decode: F) -> Result<Vec<T>, QueryError>
    where
        F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
    {
        self.driver.run(collect_rows(self.query.decode(decode)))
    }
}
