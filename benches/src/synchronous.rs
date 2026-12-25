#[path = "xitca_sync.rs"]
mod xitca_sync;

use std::hint::black_box;
use std::io::{Read, Write};
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use criterion::measurement::WallTime;
use criterion::{Bencher, BenchmarkGroup, Criterion, Throughput};
use diesel::RunQueryDsl;
use diesel::connection::SimpleConnection;
use diesel::pg::PgConnection;
use diesel::sql_types::Text;
use fast_postgres::params::{Bool, Int4};
use fast_postgres::{StartupConfig, blocking};
use postgres::types::Type;
use xitca_postgres::{ExecuteBlocking, Statement};
use zero_postgres::sync::Conn;

use crate::diesel_driver::{CHECK_PREPARED, PreparedCount, Transport};
use crate::reads::{CatalogNarrow, CatalogWide, ReadQuery, RentalHistory, WideText};
use crate::{
    CHECK_TRANSPORT, Database, assert_transport, benchmark_client, latency, libpq_queries,
};

const FAST_DRIVER: &str = "fast-postgres-blocking";
const ZERO_DRIVER: &str = "zero-postgres-sync";
const POSTGRES_DRIVER: &str = "postgres";
const DIESEL_DRIVER: &str = "diesel";

pub(super) fn measure_rows<Q: ReadQuery>(
    bencher: &mut Bencher<'_>,
    driver: &str,
    row_count: i32,
    mut query: impl FnMut(i32) -> Vec<Q::Row>,
) {
    let expected: Vec<_> = (1..=row_count).map(Q::expected_row).collect();
    assert_eq!(
        query(black_box(row_count)),
        expected,
        "{} with {row_count} rows",
        Q::SYNC_NAME,
    );
    drop(expected);

    let mut measure_query = || {
        let start = Instant::now();
        let rows = black_box(query(black_box(row_count)));
        let elapsed = start.elapsed();
        drop(rows);
        elapsed
    };

    if latency::run_sync(Q::SYNC_NAME, driver, row_count, &mut measure_query) {
        bencher.iter_custom(|_| Duration::ZERO);
        return;
    }

    bencher.iter_custom(|iterations| {
        let mut elapsed = Duration::ZERO;
        for _ in 0..iterations {
            elapsed += measure_query();
        }
        elapsed
    });
}

fn connect_fast_postgres_on<S: Read + Write>(
    database: &Database,
    socket: S,
    fixture: &[&str],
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
    for sql in fixture {
        client.execute::<()>(sql, ()).unwrap();
    }
    client
}

fn bench_fast_postgres_on<Q: ReadQuery>(
    bencher: &mut Bencher<'_>,
    row_count: i32,
    mut client: blocking::Client<impl Read + Write>,
) {
    let statement = client.prepare::<(Int4,)>(Q::SQL).unwrap();

    measure_rows::<Q>(bencher, FAST_DRIVER, row_count, |parameter| {
        client
            .query_prepared(&statement, (parameter,))
            .decode_as::<Q::FastTypes>()
            .unwrap()
            .collect_all()
            .unwrap()
    });
}

fn bench_fast_postgres<Q: ReadQuery>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    database: &Database,
) {
    benchmark_client(group, FAST_DRIVER, Q::ROW_COUNTS, |bencher, row_count| {
        #[cfg(unix)]
        if let Some(path) = database.socket_path() {
            let socket = UnixStream::connect(path).unwrap();
            let client = connect_fast_postgres_on(database, socket, Q::fixture());
            bench_fast_postgres_on::<Q>(bencher, row_count, client);
            return;
        }

        let socket = TcpStream::connect((database.host.as_str(), database.port)).unwrap();
        socket.set_nodelay(true).unwrap();
        let client = connect_fast_postgres_on(database, socket, Q::fixture());
        bench_fast_postgres_on::<Q>(bencher, row_count, client);
    });
}

fn connect_zero_postgres(database: &Database, fixture: &[&str]) -> Conn {
    let mut client = Conn::new(database.zero_options()).unwrap();
    let (unix_socket,) = client
        .query_first(CHECK_TRANSPORT)
        .unwrap()
        .expect("the transport check returns a value");
    assert_transport(database, ZERO_DRIVER, unix_socket);
    for sql in fixture {
        client.query_drop(sql).unwrap();
    }
    client
}

fn bench_zero_postgres<Q: ReadQuery>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    database: &Database,
) {
    benchmark_client(group, ZERO_DRIVER, Q::ROW_COUNTS, |bencher, row_count| {
        let mut client = connect_zero_postgres(database, Q::fixture());
        let statement = client.prepare(Q::SQL).unwrap();
        measure_rows::<Q>(bencher, ZERO_DRIVER, row_count, |parameter| {
            client.exec_collect(&statement, (parameter,)).unwrap()
        });
    });
}

fn connect_postgres(database: &Database, fixture: &[&str]) -> postgres::Client {
    let mut client = database.connect_postgres().unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).unwrap();
    assert_transport(database, POSTGRES_DRIVER, row.try_get(0).unwrap());
    for sql in fixture {
        client.batch_execute(sql).unwrap();
    }
    client
}

fn bench_postgres<Q: ReadQuery>(group: &mut BenchmarkGroup<'_, WallTime>, database: &Database) {
    benchmark_client(
        group,
        POSTGRES_DRIVER,
        Q::ROW_COUNTS,
        |bencher, row_count| {
            let mut client = connect_postgres(database, Q::fixture());
            let statement = client.prepare_typed(Q::SQL, &[Type::INT4]).unwrap();
            measure_rows::<Q>(bencher, POSTGRES_DRIVER, row_count, |parameter| {
                client
                    .query(&statement, &[&parameter])
                    .unwrap()
                    .into_iter()
                    .map(Q::decode_postgres)
                    .collect()
            });
        },
    );
}

fn connect_xitca(database: &Database, fixture: &[&str]) -> xitca_postgres::Client {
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
    for &sql in fixture {
        sql.execute_blocking(&client).unwrap();
    }
    client
}

fn bench_xitca<Q: ReadQuery>(group: &mut BenchmarkGroup<'_, WallTime>, database: &Database) {
    benchmark_client(
        group,
        xitca_sync::DRIVER,
        Q::ROW_COUNTS,
        |bencher, row_count| {
            let client = connect_xitca(database, Q::fixture());
            let statement = Statement::named(Q::SQL, &[Type::INT4])
                .execute_blocking(&client)
                .unwrap();
            let query = |parameter| {
                statement
                    .bind([parameter])
                    .into_owned()
                    .query_blocking(&client)
                    .unwrap()
                    .map(|row| Q::decode_xitca_owned(row.unwrap()))
            };
            measure_rows::<Q>(bencher, xitca_sync::DRIVER, row_count, |parameter| {
                query(parameter).collect()
            });
        },
    );
}

fn connect_diesel(database: &Database, fixture: &[&str]) -> PgConnection {
    let mut connection = database.connect_diesel().unwrap();
    let transport = diesel::sql_query(CHECK_TRANSPORT)
        .get_result::<Transport>(&mut connection)
        .unwrap();
    assert_transport(database, DIESEL_DRIVER, transport.unix_socket);
    for sql in fixture {
        connection.batch_execute(sql).unwrap();
    }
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

fn bench_diesel<Q: ReadQuery>(group: &mut BenchmarkGroup<'_, WallTime>, database: &Database) {
    benchmark_client(group, DIESEL_DRIVER, Q::ROW_COUNTS, |bencher, row_count| {
        let mut connection = connect_diesel(database, Q::fixture());
        Q::load_diesel(&mut connection, row_count);
        assert_diesel_cached_sql(&mut connection, Q::SQL, "integer");

        measure_rows::<Q>(bencher, DIESEL_DRIVER, row_count, |parameter| {
            Q::load_diesel(&mut connection, parameter)
        });
    });
}

fn benchmark_workload<Q: ReadQuery>(criterion: &mut Criterion, database: &Database) {
    let mut group = criterion.benchmark_group(Q::SYNC_NAME);
    group.throughput(Throughput::Elements(1));
    bench_fast_postgres::<Q>(&mut group, database);
    bench_zero_postgres::<Q>(&mut group, database);
    bench_postgres::<Q>(&mut group, database);
    bench_xitca::<Q>(&mut group, database);
    bench_diesel::<Q>(&mut group, database);
    libpq_queries::benchmark::<Q>(&mut group, database);
    group.finish();
}

pub(super) fn benchmark(criterion: &mut Criterion, database: &Database) {
    benchmark_workload::<RentalHistory>(criterion, database);
    benchmark_workload::<CatalogNarrow>(criterion, database);
    benchmark_workload::<CatalogWide>(criterion, database);
    benchmark_workload::<WideText>(criterion, database);
}
