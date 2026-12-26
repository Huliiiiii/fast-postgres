#[path = "xitca_sync.rs"]
mod xitca_sync;

use std::hint::black_box;
use std::io::{Read, Write};
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;

use diesel::RunQueryDsl;
use diesel::connection::SimpleConnection;
use diesel::pg::PgConnection;
use diesel::sql_types::Text;
use fast_postgres::params::{Bool, Int4};
use fast_postgres::{StartupConfig, blocking};
use postgres::fallible_iterator::FallibleIterator;
use postgres::types::Type;
use xitca_postgres::{ExecuteBlocking, Statement};
use zero_postgres::sync::Conn;

use crate::diesel_driver::{CHECK_PREPARED, PreparedCount, Transport};
use crate::latency::{Timings, Workload};
use crate::reads::ReadQuery;
use crate::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport, libpq_queries};

const FAST_DRIVER: &str = "fast-postgres-blocking";
const ZERO_DRIVER: &str = "zero-postgres-sync";
const POSTGRES_DRIVER: &str = "postgres";
const DIESEL_DRIVER: &str = "diesel";

macro_rules! measure_stream {
    ($query_type:ty, $count:expr, $row_count:expr,
     |$parameter:ident, $consume:ident| $stream:block) => {{
        check_stream!($query_type, $row_count, |$parameter, $consume| $stream);
        let query = &mut |$parameter: i32| {
            let $consume = &mut |row: <$query_type as ReadQuery>::Row| {
                std::hint::black_box(row);
            };
            $stream
        };
        $crate::latency::measure_queries!($count, query(std::hint::black_box($row_count)))
    }};
}
pub(super) use measure_stream;

pub(super) fn measure_collect_all<Q: ReadQuery>(
    count: usize,
    row_count: i32,
    mut query: impl FnMut(i32) -> Vec<Q::Row>,
) -> Timings {
    assert_eq!(
        query(row_count),
        (1..=row_count).map(Q::expected_row).collect::<Vec<_>>(),
        "{} with {row_count} rows",
        Q::SYNC_NAME,
    );
    crate::latency::measure_queries!(count, query(black_box(row_count)))
}

fn connect_fast_postgres_on<S: Read + Write>(
    database: &Database,
    socket: S,
) -> blocking::Client<S> {
    let config = StartupConfig {
        user: database.user.clone(),
        database: database.name.clone(),
        password: database.password.clone(),
    };
    let mut client = config.connect_blocking_on(socket).unwrap();
    let unix_socket = client
        .query::<()>(CHECK_TRANSPORT, ())
        .decode_as::<(Bool,)>()
        .unwrap()
        .collect_all()
        .unwrap();
    assert_transport(database, FAST_DRIVER, unix_socket[0].0);
    client.execute::<()>(FORCE_GENERIC_PLAN, ()).unwrap();
    client
}

fn bench_fast_postgres_on<Q: ReadQuery, S: Read + Write>(
    workload: &mut Workload<'_>,
    database: &Database,
    connect: impl Fn() -> S,
) {
    let prepare = || {
        let mut client = connect_fast_postgres_on(database, connect());
        let statement = client.prepare::<(Int4,)>(Q::SQL).unwrap();
        (client, statement)
    };
    workload.case("stream/fast-postgres-blocking", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            let rows = client
                .query_prepared(&statement, (parameter,))
                .decode_as::<Q::FastTypes>()
                .unwrap();
            for row in rows {
                consume(row.unwrap());
            }
        })
    });
    workload.case("collect/fast-postgres-blocking", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all::<Q>(count, row_count, |parameter| {
            client
                .query_prepared(&statement, (parameter,))
                .decode_as::<Q::FastTypes>()
                .unwrap()
                .collect_all()
                .unwrap()
        })
    });
}

fn bench_fast_postgres<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    #[cfg(unix)]
    if let Some(path) = database.socket_path() {
        bench_fast_postgres_on::<Q, _>(workload, database, || UnixStream::connect(path).unwrap());
        return;
    }

    bench_fast_postgres_on::<Q, _>(workload, database, || {
        let socket = TcpStream::connect((database.host.as_str(), database.port)).unwrap();
        socket.set_nodelay(true).unwrap();
        socket
    });
}

fn connect_zero_postgres(database: &Database) -> Conn {
    let mut client = Conn::new(database.zero_options()).unwrap();
    let (unix_socket,) = client
        .query_first(CHECK_TRANSPORT)
        .unwrap()
        .expect("the transport check returns a value");
    assert_transport(database, ZERO_DRIVER, unix_socket);
    client.query_drop(FORCE_GENERIC_PLAN).unwrap();
    client
}

fn bench_zero_postgres<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let prepare = || {
        let mut client = connect_zero_postgres(database);
        let statement = client.prepare(Q::SQL).unwrap();
        (client, statement)
    };
    workload.case("stream/zero-postgres-sync", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            client
                .exec_foreach(&statement, (parameter,), |row| {
                    consume(row);
                    Ok(())
                })
                .unwrap();
        })
    });
    workload.case("collect/zero-postgres-sync", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all::<Q>(count, row_count, |parameter| {
            client.exec_collect(&statement, (parameter,)).unwrap()
        })
    });
}

fn connect_postgres(database: &Database) -> postgres::Client {
    let mut client = database.connect_postgres().unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).unwrap();
    assert_transport(database, POSTGRES_DRIVER, row.try_get(0).unwrap());
    client.batch_execute(FORCE_GENERIC_PLAN).unwrap();
    client
}

fn bench_postgres<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let prepare = || {
        let mut client = connect_postgres(database);
        let statement = client.prepare_typed(Q::SQL, &[Type::INT4]).unwrap();
        (client, statement)
    };
    workload.case("stream/postgres", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            let mut rows = client.query_raw(&statement, [parameter]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                consume(Q::decode_postgres(row));
            }
        })
    });
    workload.case("collect/postgres", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all::<Q>(count, row_count, |parameter| {
            client
                .query(&statement, &[&parameter])
                .unwrap()
                .into_iter()
                .map(Q::decode_postgres)
                .collect()
        })
    });
}

fn connect_xitca(database: &Database) -> xitca_postgres::Client {
    let client = xitca_sync::connect(database).unwrap();
    {
        let statement = Statement::named(CHECK_TRANSPORT, &[])
            .execute_blocking(&client)
            .unwrap();
        let mut rows = statement.query_blocking(&client).unwrap().into_iter();
        let row = rows
            .next()
            .expect("the transport check returns a row")
            .unwrap();
        assert_transport(database, xitca_sync::DRIVER, row.try_get(0).unwrap());
        assert!(rows.next().is_none());
    }
    FORCE_GENERIC_PLAN.execute_blocking(&client).unwrap();
    client
}

fn bench_xitca<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    fn prepare<Q: ReadQuery>(
        client: &xitca_postgres::Client,
    ) -> xitca_postgres::statement::StatementGuarded<'_, xitca_postgres::Client> {
        Statement::named(Q::SQL, &[Type::INT4])
            .execute_blocking(client)
            .unwrap()
    }

    let query = |client: &xitca_postgres::Client, statement: &Statement, parameter| {
        statement
            .bind([parameter])
            .into_owned()
            .query_blocking(client)
            .unwrap()
            .map(|row| Q::decode_xitca_owned(row.unwrap()))
    };

    workload.case("stream/xitca-postgres-sync", |row_count, count| {
        let client = connect_xitca(database);
        let statement = prepare::<Q>(&client);
        measure_stream!(Q, count, row_count, |parameter, consume| {
            for row in query(&client, &statement, parameter) {
                consume(row);
            }
        })
    });
    workload.case("collect/xitca-postgres-sync", |row_count, count| {
        let client = connect_xitca(database);
        let statement = prepare::<Q>(&client);
        measure_collect_all::<Q>(count, row_count, |parameter| {
            query(&client, &statement, parameter).collect()
        })
    });
}

fn connect_diesel(database: &Database) -> PgConnection {
    let mut connection = database.connect_diesel().unwrap();
    let transport = diesel::sql_query(CHECK_TRANSPORT)
        .get_result::<Transport>(&mut connection)
        .unwrap();
    assert_transport(database, DIESEL_DRIVER, transport.unix_socket);
    connection.batch_execute(FORCE_GENERIC_PLAN).unwrap();
    connection
}

fn assert_diesel_cached_sql(connection: &mut PgConnection, sql: &str, parameter_type: &str) {
    let prepared = diesel::sql_query(CHECK_PREPARED)
        .bind::<Text, _>(sql)
        .bind::<Text, _>(parameter_type)
        .get_result::<PreparedCount>(connection)
        .unwrap();
    assert_eq!(prepared.count, 1, "expected a cached statement for {sql}");
}

fn bench_diesel<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let prepare = || {
        let mut connection = connect_diesel(database);
        Q::load_diesel(&mut connection, 0);
        assert_diesel_cached_sql(&mut connection, Q::SQL, "integer");
        connection
    };
    workload.case("stream/diesel", |row_count, count| {
        let mut connection = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            Q::stream_diesel(&mut connection, parameter, consume);
        })
    });
    workload.case("collect/diesel", |row_count, count| {
        let mut connection = prepare();
        measure_collect_all::<Q>(count, row_count, |parameter| {
            Q::load_diesel(&mut connection, parameter)
        })
    });
}

pub(super) fn benchmark<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    bench_fast_postgres::<Q>(workload, database);
    bench_zero_postgres::<Q>(workload, database);
    bench_postgres::<Q>(workload, database);
    bench_xitca::<Q>(workload, database);
    bench_diesel::<Q>(workload, database);
    libpq_queries::benchmark::<Q>(workload, database);
}
