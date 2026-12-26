use std::str;

use pq_sys::ExecStatusType::{PGRES_COMMAND_OK, PGRES_TUPLES_OK};
use tokio_postgres::types::{FromSql, Type};

use crate::latency::Workload;
use crate::libpq::{Connection, DRIVER};
use crate::reads::ReadQuery;
use crate::synchronous::{measure_collect_all, measure_stream};
use crate::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};

pub(super) fn connect(database: &Database) -> Connection {
    let mut connection = Connection::connect(database).unwrap();
    let result = connection.exec(CHECK_TRANSPORT, PGRES_TUPLES_OK).unwrap();
    let mut rows = result.rows::<1>();
    let unix_socket = match rows.next() {
        Some([Some(b"t")]) => true,
        Some([Some(b"f")]) => false,
        value => panic!("libpq transport check should return one boolean, got {value:?}"),
    };
    assert!(rows.next().is_none());
    assert_transport(database, DRIVER, unix_socket);

    connection
        .exec(FORCE_GENERIC_PLAN, PGRES_COMMAND_OK)
        .unwrap();
    connection
}

pub(super) fn decode_int4(value: Option<&[u8]>) -> i32 {
    Option::<i32>::decode(value).expect("the benchmark integer column is non-NULL")
}

fn decode_text(value: &[u8]) -> String {
    str::from_utf8(value)
        .expect("the benchmark fixture text is UTF-8")
        .to_owned()
}

pub(super) trait DecodeField {
    fn decode(value: Option<&[u8]>) -> Self;
}

impl DecodeField for i32 {
    fn decode(value: Option<&[u8]>) -> Self {
        decode_int4(value)
    }
}

impl DecodeField for Option<i32> {
    fn decode(value: Option<&[u8]>) -> Self {
        value.map(|bytes| {
            i32::from_be_bytes(
                bytes
                    .try_into()
                    .expect("a binary PostgreSQL int4 column has four bytes"),
            )
        })
    }
}

impl DecodeField for String {
    fn decode(value: Option<&[u8]>) -> Self {
        decode_text(value.expect("the benchmark text column is non-NULL"))
    }
}

impl DecodeField for Option<String> {
    fn decode(value: Option<&[u8]>) -> Self {
        value.map(decode_text)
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
    bool => BOOL,
    i16 => INT2,
    Option<i64> => INT8,
    jiff::civil::Date => DATE,
    jiff::Timestamp => TIMESTAMPTZ,
}

pub(super) fn benchmark<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let statement = c"bench_query";
    let prepare = || {
        let mut connection = connect(database);
        connection
            .prepare(statement, Q::SQL, &[Type::INT4.oid()])
            .unwrap();
        connection
    };
    workload.case("stream/libpq", |row_count, count| {
        let mut connection = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            connection
                .stream_prepared(statement, [&parameter.to_be_bytes()], |result| {
                    for row in Q::libpq_rows(result) {
                        consume(row);
                    }
                })
                .unwrap();
        })
    });
    workload.case("collect/libpq", |row_count, count| {
        let mut connection = prepare();
        measure_collect_all::<Q>(count, row_count, |parameter| {
            let result = connection
                .exec_prepared(statement, [&parameter.to_be_bytes()], PGRES_TUPLES_OK)
                .unwrap();
            Q::libpq_rows(&result).collect()
        })
    });
}
