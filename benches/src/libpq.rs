use std::ffi::{CStr, CString, c_char, c_int};
use std::ptr::NonNull;
use std::slice;

use pq_sys::ExecStatusType::PGRES_COMMAND_OK;
use pq_sys::{self as pq, ExecStatusType, Oid, PGconn, PGresult};

use crate::database::{BenchResult, Database};

pub(super) const DRIVER: &str = "libpq";
const BINARY_FORMAT: c_int = 1;

struct BinaryParameters<const N: usize> {
    values: [*const c_char; N],
    lengths: [c_int; N],
    formats: [c_int; N],
}

impl<const N: usize> BinaryParameters<N> {
    fn new(parameters: &[&[u8]; N]) -> Self {
        Self {
            values: parameters.map(|value| {
                if value.is_empty() {
                    c"".as_ptr()
                } else {
                    value.as_ptr().cast()
                }
            }),
            lengths: parameters.map(|value| {
                c_int::try_from(value.len())
                    .expect("benchmark parameters fit in a libpq length word")
            }),
            formats: [BINARY_FORMAT; N],
        }
    }
}

pub(super) struct ResultSet(NonNull<PGresult>);

impl ResultSet {
    // The caller transfers the ownership of a fresh result returned by libpq.
    unsafe fn from_raw(result: *mut PGresult) -> Option<Self> {
        NonNull::new(result).map(Self)
    }

    fn status(&self) -> ExecStatusType {
        // The result is valid until its owner calls PQclear.
        unsafe { pq::PQresultStatus(self.0.as_ptr()) }
    }

    pub(super) fn expect_status(&self, expected: ExecStatusType) -> BenchResult<()> {
        let actual = self.status();
        if actual == expected {
            return Ok(());
        }

        // Libpq keeps the NUL-terminated message alive until PQclear.
        let message = unsafe { pq::PQresultErrorMessage(self.0.as_ptr()) };
        let message = NonNull::new(message)
            .map(|message| unsafe { CStr::from_ptr(message.as_ptr()) }.to_string_lossy())
            .unwrap_or_default();
        Err(format!("libpq returned {actual:?}, expected {expected:?}: {message}").into())
    }

    pub(super) fn rows<const N: usize>(&self) -> impl ExactSizeIterator<Item = [Option<&[u8]>; N]> {
        let result = self.0.as_ptr();
        // Both dimensions are fixed for the life of this result.
        let (rows, fields) = unsafe { (pq::PQntuples(result), pq::PQnfields(result)) };
        assert_eq!(fields as usize, N, "libpq result projection width");
        (0..rows).map(move |row| {
            std::array::from_fn(|column| {
                let column = column as c_int;
                // The row and column are in range and the iterator borrows the owning result.
                unsafe {
                    if pq::PQgetisnull(result, row, column) != 0 {
                        return None;
                    }
                    let value = pq::PQgetvalue(result, row, column);
                    let value = NonNull::new(value).expect("a non-NULL libpq field has storage");
                    let length = pq::PQgetlength(result, row, column);
                    let length =
                        usize::try_from(length).expect("libpq field lengths are nonnegative");
                    Some(slice::from_raw_parts(value.as_ptr().cast(), length))
                }
            })
        })
    }
}

impl Drop for ResultSet {
    fn drop(&mut self) {
        // This result is owned by this wrapper and has not been freed.
        unsafe { pq::PQclear(self.0.as_ptr()) };
    }
}

pub(super) struct Connection(NonNull<PGconn>);

impl Connection {
    pub(super) fn connect(database: &Database) -> BenchResult<Self> {
        let conninfo = CString::new(database.libpq_conninfo()?)?;
        // conninfo remains valid for the entire blocking call.
        let connection = unsafe { pq::PQconnectdb(conninfo.as_ptr()) };
        let mut connection = Self(NonNull::new(connection).ok_or("PQconnectdb returned NULL")?);
        // The connection owns this non-NULL PGconn regardless of connection status.
        if unsafe { pq::PQstatus(connection.raw()) } != pq::ConnStatusType::CONNECTION_OK {
            return Err(connection.error().into());
        }
        Ok(connection)
    }

    fn raw(&mut self) -> *mut PGconn {
        self.0.as_ptr()
    }

    fn error(&self) -> String {
        // The NUL-terminated message belongs to the connection until the next libpq call.
        let message = unsafe { pq::PQerrorMessage(self.0.as_ptr()) };
        NonNull::new(message).map_or_else(
            || "libpq returned no connection error message".into(),
            |message| {
                unsafe { CStr::from_ptr(message.as_ptr()) }
                    .to_string_lossy()
                    .into_owned()
            },
        )
    }

    pub(super) fn exec(&mut self, sql: &str, status: ExecStatusType) -> BenchResult<ResultSet> {
        let sql = CString::new(sql)?;
        // The connection and the NUL-terminated SQL are live throughout the call.
        let result = unsafe { ResultSet::from_raw(pq::PQexec(self.raw(), sql.as_ptr())) }
            .ok_or_else(|| self.error())?;
        result.expect_status(status)?;
        Ok(result)
    }

    pub(super) fn prepare(&mut self, name: &CStr, sql: &str, types: &[Oid]) -> BenchResult<()> {
        let sql = CString::new(sql)?;
        let count = c_int::try_from(types.len()).expect("benchmark statements have few parameters");
        // Both strings and the specified number of OIDs remain live throughout the call.
        let result = unsafe {
            ResultSet::from_raw(pq::PQprepare(
                self.raw(),
                name.as_ptr(),
                sql.as_ptr(),
                count,
                types.as_ptr(),
            ))
        }
        .ok_or_else(|| self.error())?;
        result.expect_status(PGRES_COMMAND_OK)
    }

    pub(super) fn stream_prepared<const N: usize>(
        &mut self,
        name: &CStr,
        parameters: [&[u8]; N],
        mut consume: impl FnMut(&ResultSet),
    ) -> BenchResult<()> {
        let parameters = BinaryParameters::new(&parameters);
        // Libpq copies the statement name and binary parameters before returning.
        let sent = unsafe {
            pq::PQsendQueryPrepared(
                self.raw(),
                name.as_ptr(),
                N as c_int,
                parameters.values.as_ptr(),
                parameters.lengths.as_ptr(),
                parameters.formats.as_ptr(),
                BINARY_FORMAT,
            )
        };
        // Single-row mode must be enabled before reading the first result.
        if sent == 0 || unsafe { pq::PQsetSingleRowMode(self.raw()) } == 0 {
            return Err(self.error().into());
        }

        loop {
            // PQgetResult transfers ownership of each non-NULL result.
            let result = unsafe { ResultSet::from_raw(pq::PQgetResult(self.raw())) }
                .ok_or_else(|| self.error())?;
            if result.status() == ExecStatusType::PGRES_SINGLE_TUPLE {
                consume(&result);
                continue;
            }
            result.expect_status(ExecStatusType::PGRES_TUPLES_OK)?;
            // Drain the terminating NULL before reusing this connection.
            assert!(unsafe { ResultSet::from_raw(pq::PQgetResult(self.raw())) }.is_none());
            return Ok(());
        }
    }

    pub(super) fn exec_prepared<const N: usize>(
        &mut self,
        name: &CStr,
        parameters: [&[u8]; N],
        status: ExecStatusType,
    ) -> BenchResult<ResultSet> {
        let parameters = BinaryParameters::new(&parameters);
        // All N binary parameters are backed by readable slices for the duration of the call.
        let result = unsafe {
            ResultSet::from_raw(pq::PQexecPrepared(
                self.raw(),
                name.as_ptr(),
                N as c_int,
                parameters.values.as_ptr(),
                parameters.lengths.as_ptr(),
                parameters.formats.as_ptr(),
                BINARY_FORMAT,
            ))
        }
        .ok_or_else(|| self.error())?;
        result.expect_status(status)?;
        Ok(result)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // This connection is owned by this wrapper and has not been closed.
        unsafe { pq::PQfinish(self.0.as_ptr()) };
    }
}
