mod ffi;

use std::str;

use pq_sys::ExecStatusType::{PGRES_COMMAND_OK, PGRES_TUPLES_OK};
use tokio_postgres::types::{FromSql, Type};

use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
use crate::harness::{Workload, measure_collect_all_sync, measure_stream};
use crate::reads::ReadQuery;
use ffi::Connection;
pub(crate) use ffi::ResultSet;

fn connect(database: &Database) -> Connection {
    let mut connection = Connection::connect(database).unwrap();
    let result = connection.exec(CHECK_TRANSPORT, PGRES_TUPLES_OK).unwrap();
    let mut rows = result.rows::<1>();
    let unix_socket = match rows.next() {
        Some([Some(b"t")]) => true,
        Some([Some(b"f")]) => false,
        value => panic!("libpq transport check should return one boolean, got {value:?}"),
    };
    assert!(rows.next().is_none());
    assert_transport(database, "libpq", unix_socket);

    connection
        .exec(FORCE_GENERIC_PLAN, PGRES_COMMAND_OK)
        .unwrap();
    connection
}

pub(crate) trait DecodeField {
    fn decode(value: Option<&[u8]>) -> Self;
}

impl DecodeField for String {
    fn decode(value: Option<&[u8]>) -> Self {
        str::from_utf8(value.expect("the benchmark text column is non-NULL"))
            .unwrap()
            .to_owned()
    }
}

macro_rules! decode_binary_fields {
    ($($rust_type:ty => $postgres_type:ident),+ $(,)?) => {
        $(
            impl DecodeField for $rust_type {
                fn decode(value: Option<&[u8]>) -> Self {
                    Self::from_sql_nullable(&Type::$postgres_type, value)
                        .expect("the fixture column matches the benchmark's PostgreSQL type")
                }
            }
        )+
    };
}

decode_binary_fields! {
    i32 => INT4,
    bool => BOOL,
    f64 => FLOAT8,
    Vec<u8> => BYTEA,
    i16 => INT2,
    Option<i64> => INT8,
    jiff::civil::Date => DATE,
    jiff::Timestamp => TIMESTAMPTZ,
}

pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let statement = c"bench_query";
    let prepare = || {
        let mut connection = connect(database);
        connection
            .prepare(statement, Q::SQL, &[Type::INT4.oid(); 2])
            .unwrap();
        connection
    };
    workload.case("stream/libpq", |row_count, count| {
        let mut connection = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            connection
                .stream_prepared(
                    statement,
                    [&parameter[0].to_be_bytes(), &parameter[1].to_be_bytes()],
                    |result| {
                        for row in Q::libpq_rows(result) {
                            consume(row);
                        }
                    },
                )
                .unwrap();
        })
    });
    workload.case("collect/libpq", |row_count, count| {
        let mut connection = prepare();
        measure_collect_all_sync::<Q, Q::Row>(count, row_count, |parameter| {
            let result = connection
                .exec_prepared(
                    statement,
                    [&parameter[0].to_be_bytes(), &parameter[1].to_be_bytes()],
                    PGRES_TUPLES_OK,
                )
                .unwrap();
            Q::libpq_rows(&result).collect()
        })
    });
}
