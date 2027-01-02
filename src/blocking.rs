use std::io::{self, Read, Write};
use std::time::Instant;

use futures_util::StreamExt;

use crate::client::{PrepareError, QueryError, RowDecoder, Statement, TypedDecoder};
#[cfg(feature = "blocking")]
pub use crate::connect::Stream;
use crate::driver;
use crate::error::{ExecuteError, RequestError, SubmitError};
use crate::params::{ParameterTypes, Params};
use crate::wire;
use crate::{DecodeRow, TransactionError};

pub(crate) type SetDeadline<S> = fn(&mut S, Option<Instant>) -> io::Result<()>;

/// A PostgreSQL client that runs one command at a time on a blocking transport.
pub struct Client<S> {
    client: crate::Client,
    driver: driver::BlockingDriver<S>,
}

impl<S: Read + Write> Client<S> {
    pub(crate) fn attach(transport: S, set_deadline: Option<SetDeadline<S>>) -> Self {
        let (handle, lease_generation, driver) =
            driver::BlockingDriver::attach(transport, set_deadline);
        let client = crate::Client::new(handle, lease_generation);
        Self { client, driver }
    }

    /// Returns whether the connection has closed.
    #[inline]
    pub fn is_closed(&self) -> bool {
        self.client.is_closed()
    }

    /// Begins a transaction on this connection.
    ///
    /// If a transaction started with SQL is still open, this returns [`RequestError::NotDispatched`].
    pub fn transaction(&mut self) -> Result<Transaction<'_, S>, RequestError> {
        let inner = self.driver.run(self.client.transaction())?;
        Ok(Transaction {
            inner: Some(inner),
            driver: &mut self.driver,
        })
    }

    /// Prepares a statement for reuse on this connection.
    pub fn prepare<P: ParameterTypes>(&mut self, sql: &str) -> Result<Statement<P>, PrepareError> {
        self.driver.run(self.client.prepare::<P>(sql))
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute<'params, P: Params<'params>>(
        &mut self,
        sql: &str,
        values: P,
    ) -> Result<Option<u64>, ExecuteError> {
        self.execute_typed::<P::Types>(sql, values.into_values())
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute_typed<P: ParameterTypes>(
        &mut self,
        sql: &str,
        values: P::Values<'_>,
    ) -> Result<Option<u64>, ExecuteError> {
        self.driver.run(self.client.execute_typed::<P>(sql, values))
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

    /// Builds a query.
    pub fn query<'sql, 'params, P: Params<'params>>(
        &mut self,
        sql: &'sql str,
        values: P,
    ) -> Query<'_, 'sql, 'params, S, P::Types> {
        self.query_typed::<P::Types>(sql, values.into_values())
    }

    /// Builds a query.
    pub fn query_typed<'sql, 'params, P: ParameterTypes>(
        &mut self,
        sql: &'sql str,
        values: P::Values<'params>,
    ) -> Query<'_, 'sql, 'params, S, P> {
        Query {
            query: self.client.query_typed::<P>(sql, values),
            driver: &mut self.driver,
        }
    }

    /// Builds a query from a prepared statement.
    pub fn query_prepared<'stmt, 'params, P: ParameterTypes>(
        &mut self,
        statement: &'stmt Statement<P>,
        values: P::Values<'params>,
    ) -> Query<'_, 'stmt, 'params, S, P> {
        Query {
            driver: &mut self.driver,
            query: self.client.query_prepared(statement, values),
        }
    }
}

/// A blocking PostgreSQL transaction or nested savepoint.
///
/// On drop, the client attempts a rollback, which can block the calling thread.
pub struct Transaction<'a, S: Read + Write> {
    inner: Option<crate::Transaction<'a>>,
    driver: &'a mut driver::BlockingDriver<S>,
}

impl<'a, S: Read + Write> Transaction<'a, S> {
    const fn parts(&mut self) -> (&mut crate::Transaction<'a>, &mut driver::BlockingDriver<S>) {
        let inner = self
            .inner
            .as_mut()
            .expect("only consuming methods take the transaction");
        (inner, self.driver)
    }

    const fn take_inner(&mut self) -> crate::Transaction<'a> {
        self.inner
            .take()
            .expect("only consuming methods take the transaction")
    }

    /// Commits this transaction or releases this savepoint.
    pub fn commit(mut self) -> Result<(), TransactionError> {
        let inner = self.take_inner();
        self.driver.run(inner.commit())
    }

    /// Rolls back this transaction or savepoint and waits for PostgreSQL's response.
    pub fn rollback(mut self) -> Result<(), RequestError> {
        let inner = self.take_inner();
        self.driver.run(inner.rollback())
    }

    /// Opens a savepoint in this transaction.
    pub fn transaction(&mut self) -> Result<Transaction<'_, S>, RequestError> {
        let (parent, driver) = self.parts();
        let inner = driver.run(parent.transaction())?;
        Ok(Transaction {
            inner: Some(inner),
            driver,
        })
    }

    /// Prepares a statement for reuse on this connection.
    pub fn prepare<P: ParameterTypes>(&mut self, sql: &str) -> Result<Statement<P>, PrepareError> {
        let (inner, driver) = self.parts();
        driver.run(inner.prepare::<P>(sql))
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute<'params, P: Params<'params>>(
        &mut self,
        sql: &str,
        values: P,
    ) -> Result<Option<u64>, ExecuteError> {
        self.execute_typed::<P::Types>(sql, values.into_values())
    }

    /// Executes SQL and returns the row count if PostgreSQL reports one.
    pub fn execute_typed<P: ParameterTypes>(
        &mut self,
        sql: &str,
        values: P::Values<'_>,
    ) -> Result<Option<u64>, ExecuteError> {
        let (inner, driver) = self.parts();
        driver.run(inner.execute_typed::<P>(sql, values))
    }

    /// Executes a prepared statement and returns the row count if PostgreSQL reports one.
    pub fn execute_prepared<P: ParameterTypes>(
        &mut self,
        statement: &Statement<P>,
        values: P::Values<'_>,
    ) -> Result<Option<u64>, ExecuteError> {
        let (inner, driver) = self.parts();
        driver.run(inner.execute_prepared(statement, values))
    }

    /// Builds a query.
    pub fn query<'sql, 'params, P: Params<'params>>(
        &mut self,
        sql: &'sql str,
        values: P,
    ) -> Query<'_, 'sql, 'params, S, P::Types> {
        self.query_typed::<P::Types>(sql, values.into_values())
    }

    /// Builds a query.
    pub fn query_typed<'sql, 'params, P: ParameterTypes>(
        &mut self,
        sql: &'sql str,
        values: P::Values<'params>,
    ) -> Query<'_, 'sql, 'params, S, P> {
        let (inner, driver) = self.parts();
        Query {
            query: inner.query_typed::<P>(sql, values),
            driver,
        }
    }

    /// Builds a query from a prepared statement.
    pub fn query_prepared<'stmt, 'params, P: ParameterTypes>(
        &mut self,
        statement: &'stmt Statement<P>,
        values: P::Values<'params>,
    ) -> Query<'_, 'stmt, 'params, S, P> {
        let (inner, driver) = self.parts();
        Query {
            driver,
            query: inner.query_prepared(statement, values),
        }
    }
}

impl<S: Read + Write> Drop for Transaction<'_, S> {
    fn drop(&mut self) {
        drop(self.inner.take());
        // If committing a savepoint fails, the driver may still need to roll it back.
        self.driver.finish_cleanup();
    }
}

/// A blocking query.
#[must_use]
pub struct Query<'client, 'stmt, 'params, S, P: ParameterTypes, D = ()> {
    query: crate::Query<'client, 'stmt, 'params, P, D>,
    driver: &'client mut driver::BlockingDriver<S>,
}

pub type TypedQuery<'client, 'stmt, 'params, S, P, R> =
    Query<'client, 'stmt, 'params, S, P, TypedDecoder<R>>;

impl<'client, 'stmt, 'params, S: Read + Write, P: ParameterTypes>
    Query<'client, 'stmt, 'params, S, P>
{
    /// Decode each row as the type specified by [`R`](trait@DecodeRow).
    ///
    /// Ignores the rest of the columns.
    /// The column types must match even if the query returns no rows.
    pub fn decode_as<R: DecodeRow>(self) -> TypedQuery<'client, 'stmt, 'params, S, P, R> {
        Query {
            query: self.query.decode_as::<R>(),
            driver: self.driver,
        }
    }

    /// Sets the closure used to decode each row.
    pub fn decode_with<T, F>(self, decode: F) -> Query<'client, 'stmt, 'params, S, P, F>
    where
        F: for<'row> FnMut(wire::Row<'row>) -> Result<T, wire::DecodeError>,
    {
        Query {
            query: self.query.decode_with(decode),
            driver: self.driver,
        }
    }

    /// Runs the query without decoding rows and returns the row count if reported.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The client cannot queue the query or send it to PostgreSQL.
    /// - PostgreSQL reports an error.
    /// - The client does not receive the final result.
    pub fn discard(self) -> Result<Option<u64>, QueryError> {
        self.driver.run(self.query.discard())
    }
}

impl<'client, S: Read + Write, P: ParameterTypes, D: RowDecoder> Query<'client, '_, '_, S, P, D> {
    /// Enqueues the query and returns an iterator that borrows the client.
    ///
    /// The driver sends the query when you start reading rows or call [`Rows::discard`].
    /// Dropping the iterator before then leaves the query unsent.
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
    pub fn submit(self) -> Result<Rows<'client, S, D>, SubmitError> {
        let rows = self.driver.run(self.query.submit())?;
        Ok(Rows {
            rows,
            driver: DriverGuard(self.driver),
        })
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
    pub fn optional(self) -> Result<Option<D::Output>, QueryError> {
        self.driver.run(self.query.optional())
    }

    /// Runs the query and collects all decoded rows in order.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The client cannot queue the query or send it to PostgreSQL.
    /// - PostgreSQL reports an error.
    /// - The client does not receive the final result.
    /// - The result columns do not match the decoder, or a row cannot be decoded.
    pub fn collect_all(self) -> Result<Vec<D::Output>, QueryError> {
        self.submit()?.collect_all()
    }
}

struct DriverGuard<'client, S>(&'client mut driver::BlockingDriver<S>);

// Keep the client borrowed until the row receiver is dropped.
impl<S> Drop for DriverGuard<'_, S> {
    fn drop(&mut self) {}
}

/// A blocking iterator over decoded rows.
///
/// Dropping the iterator before the first `next` leaves the query unsent.
/// Iteration stops at the first error.
/// If you stop early or decoding fails, call [`discard`](Self::discard) to check the command result.
///
/// The iterator borrows the client until it is consumed or dropped.
///
/// ```compile_fail,E0499
/// use tinypg::{blocking::Client, params::Int4};
///
/// fn query(client: &mut Client<std::net::TcpStream>) {
///     let mut rows = client.query("SELECT 1", ()).decode_as::<(Int4,)>().submit().unwrap();
///     let _ = rows.next();
///     client.execute("SELECT 2", ()).unwrap();
/// }
/// ```
#[must_use = "consume or discard the rows to run the query"]
pub struct Rows<'client, S, D> {
    rows: crate::Rows<'client, D>,
    driver: DriverGuard<'client, S>,
}

pub type TypedRows<'client, S, R> = Rows<'client, S, TypedDecoder<R>>;

impl<S: Read + Write, D> Rows<'_, S, D> {
    /// Returns the row count after successful iteration.
    ///
    /// Returns `None` before completion, after an error, or if PostgreSQL reports no count.
    pub fn rows_affected(&self) -> Option<u64> {
        self.rows.rows_affected()
    }

    /// Discards unread rows without decoding them and waits for the command result.
    ///
    /// Returns the row count, if reported.
    /// An error already returned by `next` is not repeated.
    pub fn discard(self) -> Result<Option<u64>, RequestError> {
        self.driver.0.run(self.rows.discard())
    }
}

impl<'client, S: Read + Write, D: RowDecoder> Rows<'client, S, D> {
    /// Applies `f` to each successfully decoded row.
    pub fn map<T>(
        self,
        f: impl FnMut(D::Output) -> T,
    ) -> Rows<'client, S, impl RowDecoder<Output = T>> {
        Rows {
            rows: self.rows.map(f),
            driver: self.driver,
        }
    }

    /// Collects all remaining rows in order.
    ///
    /// If decoding fails, this discards remaining rows, waits for the command result, and returns the decoding error.
    pub fn collect_all(mut self) -> Result<Vec<D::Output>, QueryError> {
        let mut rows = Vec::new();
        let collect = self.rows.for_each_row(|row| rows.push(row));
        if let Err(error) = self.driver.0.run(collect) {
            let _ = self.discard();
            return Err(error);
        }
        Ok(rows)
    }
}

impl<S: Read + Write, D: RowDecoder> Iterator for Rows<'_, S, D> {
    type Item = Result<D::Output, QueryError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.driver.0.run(self.rows.next())
    }
}
