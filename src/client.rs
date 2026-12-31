mod query;
mod rows;
mod scope;
mod statement;
mod transaction;

pub use query::Query;
pub(crate) use rows::TypedDecoder;
pub use rows::{QueryError, RowDecoder, Rows, TypedRows};
pub(crate) use statement::{NamedStatement, ParsedStatement, StatementHandle};
pub use statement::{PrepareError, Statement};
pub use transaction::{Transaction, TransactionError};

use std::future::Future;

use crate::driver;
use crate::error::{ExecuteError, RequestError};
use crate::params::{ParameterTypes, Params};

use self::scope::{QueryStatement, RequestScope};

/// A handle for running commands on a single PostgreSQL connection.
pub struct Client {
    handle: driver::DriverHandle,
    lease_generation: u64,
}

impl Client {
    pub(crate) fn new(handle: driver::DriverHandle, lease_generation: u64) -> Self {
        Self {
            handle,
            lease_generation,
        }
    }

    #[inline]
    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    /// Requests a session reset when a lease ends.
    ///
    /// After a successful reset, the pool uses `callback` to put the client back on its idle list.
    /// If the reset fails, the pool frees the slot for another connection.
    pub(crate) fn reset(mut self, callback: impl FnOnce(Self) + Send + 'static) {
        let control_tx = self.handle.control_tx.clone();
        let _ = control_tx.send(driver::ControlMessage::ReturnLease {
            lease_generation: self.lease_generation,
            on_return: Box::new(move |lease_generation| {
                self.lease_generation = lease_generation;
                callback(self);
            }),
        });
    }

    fn scope(&self) -> RequestScope<'_> {
        RequestScope::new(&self.handle, self.lease_generation)
    }

    /// Begins a transaction on this connection.
    ///
    /// # Errors
    ///
    /// If a transaction started by SQL is still open, returns [`RequestError::NotDispatched`]
    /// with [`DispatchFailure::UnmanagedTransactionOpen`](crate::error::DispatchFailure::UnmanagedTransactionOpen).
    pub fn transaction(&mut self) -> impl Future<Output = Result<Transaction<'_>, RequestError>> {
        self.scope().begin()
    }

    /// Builds a query.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, QueryError};
    ///
    /// async fn query(client: &Client) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query("SELECT repeat($1, $2)", ("ab", 3))
    ///         .decode_as::<(String,)>()
    ///         .await?
    ///         .collect_all()
    ///         .await?;
    ///     assert_eq!(rows, [(String::from("ababab"),)]);
    ///     Ok(())
    /// }
    /// ```
    pub fn query<'sql, 'params, P: Params<'params>>(
        &self,
        sql: &'sql str,
        params: P,
    ) -> Query<'_, 'sql, 'params, P::Types> {
        self.query_typed::<P::Types>(sql, params.into_values())
    }

    /// Builds a query.
    ///
    /// ```no_run
    /// use fast_postgres::params::{Int8, Nullable};
    /// use fast_postgres::{Client, QueryError};
    ///
    /// async fn query(client: &Client) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query_typed::<(Nullable<Int8>, Int8)>("SELECT COALESCE($1, $2)", (None, 42))
    ///         .decode_as::<(i64,)>()
    ///         .await?
    ///         .collect_all()
    ///         .await?;
    ///     assert_eq!(rows, [(42,)]);
    ///     Ok(())
    /// }
    /// ```
    pub fn query_typed<'sql, 'params, P: ParameterTypes>(
        &self,
        sql: &'sql str,
        params: P::Values<'params>,
    ) -> Query<'_, 'sql, 'params, P> {
        Query::new(self.scope(), QueryStatement::Text(sql), params)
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
        self.scope().execute::<P>(sql, params)
    }

    /// Prepares a statement for reuse.
    pub fn prepare<P: ParameterTypes>(
        &self,
        sql: &str,
    ) -> impl Future<Output = Result<Statement<P>, PrepareError>> {
        self.scope().prepare::<P>(sql)
    }

    /// Builds a query from a prepared statement.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, params::{Int4, Nullable, Text}};
    /// use futures_util::TryStreamExt;
    ///
    /// async fn query(client: &Client) -> Result<(), Box<dyn std::error::Error>> {
    ///     let stmt = client.prepare::<(Int4, Nullable<Text>)>("SELECT $1, $2").await?;
    ///     let rows = {
    ///         let name = String::from("Grace");
    ///         client.query_prepared(&stmt, (42, Some(name.as_str())))
    ///             .decode_as::<(Int4, Nullable<Text>)>()
    ///             .await?
    ///     };
    ///     assert_eq!(
    ///         rows.try_collect::<Vec<_>>().await?,
    ///         [(42, Some(String::from("Grace")))]
    ///     );
    ///     Ok(())
    /// }
    /// ```
    pub fn query_prepared<'stmt, 'params, P: ParameterTypes>(
        &self,
        statement: &'stmt Statement<P>,
        values: P::Values<'params>,
    ) -> Query<'_, 'stmt, 'params, P> {
        Query::new(
            self.scope(),
            QueryStatement::Prepared(&statement.handle),
            values,
        )
    }

    /// Executes a typed prepared statement.
    ///
    /// Returns the row count from PostgreSQL, or `None` if no count was reported.
    pub fn execute_prepared<P: ParameterTypes>(
        &self,
        statement: &Statement<P>,
        values: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.scope().execute_prepared(statement, values)
    }
}
