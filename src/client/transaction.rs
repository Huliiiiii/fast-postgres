use std::future::Future;

use bytes::Bytes;
use futures_channel::oneshot;

use crate::driver;
use crate::error::{DatabaseError, ExecuteError, RequestError};
use crate::params::{ParameterTypes, Params};

use super::scope::QueryStatement;
use super::{PrepareError, Query, RequestScope, Statement};

/// Why committing a transaction or releasing a savepoint failed.
#[derive(Debug, thiserror::Error)]
pub enum TransactionError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("PostgreSQL transaction rolled back instead of committing")]
    RolledBack,
}

impl TransactionError {
    #[must_use]
    pub fn as_database_error(&self) -> Option<&DatabaseError> {
        match self {
            Self::Request(error) => error.as_database_error(),
            Self::RolledBack => None,
        }
    }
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
    pub fn commit(self) -> impl Future<Output = Result<(), TransactionError>> {
        self.finish(driver::TransactionFinishRequest::Commit)
    }

    /// Rolls back this transaction or savepoint and waits for cleanup.
    pub fn rollback(self) -> impl Future<Output = Result<(), RequestError>> {
        self.finish(driver::TransactionFinishRequest::Rollback)
    }

    #[inline]
    fn finish<E: From<RequestError>>(
        self,
        request: impl FnOnce(oneshot::Sender<Result<(), E>>) -> driver::TransactionFinishRequest,
    ) -> impl Future<Output = Result<(), E>> {
        async move {
            let mut transaction = self;
            let slot = transaction
                .scope
                .reserve_slot()
                .await
                .map_err(RequestError::from)?;
            let completion_rx = transaction
                .scope
                .enqueue(
                    slot,
                    |completion_tx| driver::RequestCommand::Finish(request(completion_tx)),
                    Bytes::new(),
                )
                .map_err(RequestError::from)?;

            let response = completion_rx.await;
            transaction.active = false;
            response.unwrap_or_else(|error| Err(RequestError::completion_lost(error).into()))
        }
    }

    /// Opens a savepoint in this transaction.
    pub fn transaction(&mut self) -> impl Future<Output = Result<Transaction<'_>, RequestError>> {
        self.scope.begin()
    }

    /// Builds a query.
    pub fn query<'sql, 'params, P: Params<'params>>(
        &self,
        sql: &'sql str,
        params: P,
    ) -> Query<'_, 'sql, 'params, P::Types> {
        self.query_typed::<P::Types>(sql, params.into_values())
    }

    /// Builds a query.
    pub fn query_typed<'sql, 'params, P: ParameterTypes>(
        &self,
        sql: &'sql str,
        params: P::Values<'params>,
    ) -> Query<'_, 'sql, 'params, P> {
        Query::new(self.scope, QueryStatement::Text(sql), params)
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute<'params, P: Params<'params>>(
        &self,
        sql: &str,
        params: P,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.execute_typed::<P::Types>(sql, params.into_values())
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute_typed<P: ParameterTypes>(
        &self,
        sql: &str,
        params: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.scope.execute::<P>(sql, params)
    }

    /// Prepares a statement for reuse.
    pub fn prepare<P: ParameterTypes>(
        &self,
        sql: &str,
    ) -> impl Future<Output = Result<Statement<P>, PrepareError>> {
        self.scope.prepare::<P>(sql)
    }

    /// Builds a query from a prepared statement.
    pub fn query_prepared<'stmt, 'params, P: ParameterTypes>(
        &self,
        statement: &'stmt Statement<P>,
        values: P::Values<'params>,
    ) -> Query<'_, 'stmt, 'params, P> {
        Query::new(
            self.scope,
            QueryStatement::Prepared(&statement.handle),
            values,
        )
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
