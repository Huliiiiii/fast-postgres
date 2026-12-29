use std::io::{Read, Write};

use futures_util::StreamExt;

use crate::RowTypes;
use crate::client::{PrepareError, QueryError, RowDecoder, Statement, TypedDecoder};
use crate::driver;
use crate::error::{ExecuteError, RequestError, SubmitError};
use crate::params::ParameterTypes;
use crate::wire;

/// A PostgreSQL client that runs one command at a time on a blocking transport.
pub struct Client<S> {
    client: crate::Client,
    driver: driver::BlockingDriver<S>,
}

impl<S: Read + Write> Client<S> {
    pub(crate) fn attach(transport: S) -> Self {
        let (handle, lease_generation, driver) = driver::BlockingDriver::attach(transport);
        let client = crate::Client::new(handle, lease_generation);
        Self { client, driver }
    }

    /// Returns whether the connection has closed.
    #[inline]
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
    ) -> Query<'client, 'sql, 'params, S, P> {
        Query {
            driver: &mut self.driver,
            query: self.client.query::<P>(sql, values),
        }
    }

    /// Builds a query from a prepared statement.
    pub fn query_prepared<'client, 'statement, 'params, P: ParameterTypes>(
        &'client mut self,
        statement: &'statement Statement<P>,
        values: P::Values<'params>,
    ) -> Query<'client, 'statement, 'params, S, P> {
        Query {
            driver: &mut self.driver,
            query: self.client.query_prepared(statement, values),
        }
    }
}

/// A query with typed parameters on a blocking client.
#[must_use = "unused queries are never submitted"]
pub struct Query<'client, 'statement, 'params, S, P: ParameterTypes> {
    driver: &'client mut driver::BlockingDriver<S>,
    query: crate::Query<'client, 'statement, 'params, P>,
}

impl<'client, S: Read + Write, P: ParameterTypes> Query<'client, '_, '_, S, P> {
    /// Queues the query and returns an iterator that calls `decode` for each row.
    pub fn decode_with<T, F>(self, decode: F) -> Result<Rows<'client, S, F>, SubmitError>
    where
        F: for<'row> FnMut(wire::Row<'row>) -> Result<T, wire::DecodeError>,
    {
        let rows = self.driver.run(self.query.decode_with(decode))?;
        Ok(Rows {
            rows,
            driver: DriverGuard(self.driver),
        })
    }

    /// Queues the query and returns an iterator of owned tuples.
    ///
    /// The types in `R` must match the leading result columns in order.
    /// The iterator checks these types even for empty results and ignores any extra columns.
    ///
    /// ```no_run
    /// use std::io::{Read, Write};
    ///
    /// use fast_postgres::{QueryError, blocking::Client, params::Int4};
    ///
    /// fn query<S: Read + Write>(client: &mut Client<S>) -> Result<(), QueryError> {
    ///     let rows = client
    ///         .query::<(Int4,)>("SELECT $1, NULL::text", (42,))
    ///         .decode_as::<(Int4,)>()?;
    ///     assert_eq!(rows.collect_all()?, [(42,)]);
    ///     Ok(())
    /// }
    /// ```
    pub fn decode_as<R: RowTypes>(self) -> Result<TypedRows<'client, S, R>, SubmitError> {
        let rows = self.driver.run(self.query.decode_as::<R>())?;
        Ok(Rows {
            rows,
            driver: DriverGuard(self.driver),
        })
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
/// use fast_postgres::{blocking::Client, params::Int4};
///
/// fn query(client: &mut Client<std::net::TcpStream>) {
///     let mut rows = client.query::<()>("SELECT 1", ()).decode_as::<(Int4,)>().unwrap();
///     let _ = rows.next();
///     client.execute::<()>("SELECT 2", ()).unwrap();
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

impl<S: Read + Write, D: RowDecoder> Rows<'_, S, D> {
    /// Collects all remaining rows in order.
    ///
    /// If decoding fails, this discards remaining rows, waits for the command result, and returns the decoding error.
    pub fn collect_all(self) -> Result<Vec<D::Output>, QueryError> {
        let mut rows = Vec::new();
        self.for_each_row(|row| rows.push(row))?;
        Ok(rows)
    }

    /// Calls `consume` for each remaining row in order.
    ///
    /// If decoding fails, the driver discards unread rows and waits for the command to finish.
    /// This returns the decoding error even if the command also fails.
    ///
    /// If `next` already returned a decoding error on this iterator, this returns `Ok(())` immediately.
    /// To wait for the command result in that case, call [`discard`](Self::discard).
    pub fn for_each_row(mut self, consume: impl FnMut(D::Output)) -> Result<(), QueryError> {
        let result = self.driver.0.run(self.rows.for_each_remaining(consume));
        if result.is_err() {
            let _ = self.discard();
        }
        result
    }
}

impl<S: Read + Write, D: RowDecoder> Iterator for Rows<'_, S, D> {
    type Item = Result<D::Output, QueryError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.driver.0.run(self.rows.next())
    }
}
