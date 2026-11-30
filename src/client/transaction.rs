use std::future::Future;

use crate::driver::{RequestCommand, TransactionFinishRequest};
use crate::error::{ExecuteError, RequestError, SubmitError};
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

use super::{PrepareError, Query, RequestScope, Rows, Statement};

/// Why committing a transaction or releasing a savepoint failed.
#[derive(Debug, thiserror::Error)]
pub enum TransactionError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("PostgreSQL transaction rolled back instead of committing")]
    RolledBack,
}

/// A borrowed PostgreSQL transaction or nested savepoint.
pub struct Transaction<'a> {
    scope: RequestScope<'a>,
    active: bool,
}

impl<'a> Transaction<'a> {
    pub(super) fn new(scope: RequestScope<'a>) -> Self {
        Self {
            scope,
            active: true,
        }
    }

    /// Commits this transaction or releases this savepoint.
    pub async fn commit(mut self) -> Result<(), TransactionError> {
        let completion_recv = self
            .scope
            .send_transaction_request(|completion_tx| {
                RequestCommand::Finish(TransactionFinishRequest::Commit(completion_tx))
            })
            .await
            .map_err(RequestError::from)?;
        let result = completion_recv
            .await
            .unwrap_or_else(|error| Err(RequestError::completion_lost(error).into()));
        self.active = false;
        result
    }

    /// Rolls back this transaction or savepoint and waits for cleanup.
    pub async fn rollback(mut self) -> Result<(), RequestError> {
        let completion_recv = self
            .scope
            .send_transaction_request(|completion_tx| {
                RequestCommand::Finish(TransactionFinishRequest::Rollback(completion_tx))
            })
            .await?;
        let result = completion_recv
            .await
            .unwrap_or_else(|error| Err(RequestError::completion_lost(error)));
        self.active = false;
        result
    }

    /// Opens a savepoint in this transaction.
    pub fn transaction(&mut self) -> impl Future<Output = Result<Transaction<'_>, RequestError>> {
        self.scope.begin()
    }

    /// Builds a query with typed parameters.
    pub fn query<'transaction, 'sql, 'params, P: ParameterTypes>(
        &'transaction self,
        sql: &'sql str,
        params: P::Values<'params>,
    ) -> Query<'transaction, 'sql, 'params, P> {
        Query::new(self.scope, sql, params)
    }

    /// Executes SQL with the specified parameter types.
    ///
    /// Returns the row count from PostgreSQL, or `None` if no count was reported.
    pub fn execute<P: ParameterTypes>(
        &self,
        sql: &str,
        params: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.scope.execute::<P>(sql, params)
    }

    /// Prepares a statement with typed parameters and returns a handle to it.
    pub fn prepare<P: ParameterTypes>(
        &self,
        sql: &str,
    ) -> impl Future<Output = Result<Statement<P>, PrepareError>> {
        self.scope.prepare::<P>(sql)
    }

    pub fn query_prepared<P: ParameterTypes, T, F>(
        &self,
        statement: &Statement<P>,
        values: P::Values<'_>,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'_, F>, SubmitError>>
    where
        F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
    {
        self.scope.query_prepared(statement, values, decode)
    }

    /// Executes a prepared statement.
    ///
    /// Returns the row count from PostgreSQL, or `None` if no count was reported.
    pub fn execute_prepared<P: ParameterTypes>(
        &self,
        statement: &Statement<P>,
        values: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.scope.execute_prepared(statement, values)
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if self.active {
            self.scope.abort();
        }
    }
}
