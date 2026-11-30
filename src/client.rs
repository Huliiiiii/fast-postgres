mod query;
mod rows;
mod scope;
mod statement;
mod transaction;

pub use query::Query;
pub use rows::{QueryError, Rows};
pub(crate) use statement::{NamedStatement, ParsedStatement, StatementHandle};
pub use statement::{PrepareError, Statement};
pub use transaction::{Transaction, TransactionError};

use std::future::Future;

use crate::driver::{ControlMessage, DriverHandle};
use crate::error::{ExecuteError, RequestError, SubmitError};
use crate::params::ParameterTypes;
use crate::wire::{DecodeError, Row};

use self::scope::RequestScope;

/// A handle for running commands on a single PostgreSQL connection.
pub struct Client {
    handle: DriverHandle,
    lease_generation: u64,
}

impl Client {
    pub(crate) fn new(handle: DriverHandle, lease_generation: u64) -> Self {
        Self {
            handle,
            lease_generation,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    /// Requests a session reset when a lease ends.
    ///
    /// After a successful reset, the pool uses `callback` to put the client back on its idle list.
    /// If the reset fails, the pool frees the slot for another connection.
    pub(crate) fn reset(mut self, callback: impl FnOnce(Self) + Send + 'static) {
        let control_tx = self.handle.control_tx.clone();
        let _ = control_tx.send(ControlMessage::ReturnLease {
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

    /// Builds a query with explicitly typed parameters.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, QueryError, params::Int4};
    /// use futures_util::TryStreamExt;
    ///
    /// async fn query(client: &Client) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query::<(Int4,)>("SELECT $1", (42,))
    ///         .decode(|row| row.try_get::<i32>(0))
    ///         .await?;
    ///     assert_eq!(rows.try_collect::<Vec<_>>().await?, [42]);
    ///     Ok(())
    /// }
    /// ```
    pub fn query<'client, 'sql, 'params, P: ParameterTypes>(
        &'client self,
        sql: &'sql str,
        params: P::Values<'params>,
    ) -> Query<'client, 'sql, 'params, P> {
        Query::new(self.scope(), sql, params)
    }

    /// Executes SQL with the specified parameter types.
    ///
    /// Returns the row count from PostgreSQL, or `None` if no count was reported.
    pub fn execute<P: ParameterTypes>(
        &self,
        sql: &str,
        params: P::Values<'_>,
    ) -> impl Future<Output = Result<Option<u64>, ExecuteError>> {
        self.scope().execute::<P>(sql, params)
    }

    /// Prepares SQL with the PostgreSQL types specified by `P`.
    ///
    /// ```no_run
    /// use fast_postgres::{Client, params::{Int4, Nullable, Text}};
    /// use futures_util::TryStreamExt;
    ///
    /// async fn query(client: &Client) -> Result<(), Box<dyn std::error::Error>> {
    ///     let stmt = client.prepare::<(Int4, Nullable<Text>)>("SELECT $1, $2").await?;
    ///     let rows = {
    ///         let name = String::from("Grace");
    ///         client
    ///             .query_prepared(&stmt, (42, Some(name.as_str())), |row| {
    ///                 Ok((row.try_get::<i32>(0)?, row.try_get::<Option<String>>(1)?))
    ///             })
    ///             .await?
    ///     };
    ///     assert_eq!(
    ///         rows.try_collect::<Vec<_>>().await?,
    ///         [(42, Some(String::from("Grace")))]
    ///     );
    ///     Ok(())
    /// }
    /// ```
    pub fn prepare<P: ParameterTypes>(
        &self,
        sql: &str,
    ) -> impl Future<Output = Result<Statement<P>, PrepareError>> {
        self.scope().prepare::<P>(sql)
    }

    /// Submits a typed prepared statement.
    pub fn query_prepared<P: ParameterTypes, T, F>(
        &self,
        statement: &Statement<P>,
        values: P::Values<'_>,
        decode: F,
    ) -> impl Future<Output = Result<Rows<'_, F>, SubmitError>>
    where
        F: for<'row> FnMut(Row<'row>) -> Result<T, DecodeError>,
    {
        self.scope().query_prepared(statement, values, decode)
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
