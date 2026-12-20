mod database;
mod diesel_driver;
mod fixtures;
mod latency;
#[cfg(feature = "diesel-sync")]
mod libpq;
#[cfg(feature = "diesel-sync")]
mod libpq_queries;
mod reads;
#[cfg(feature = "diesel-sync")]
mod synchronous;

use std::env;
use std::future::IntoFuture;
use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::measurement::WallTime;
use criterion::{
    Bencher, BenchmarkGroup, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main,
};
use fast_postgres::params::{Bool, Int4, ParameterTypes};
use futures_util::{StreamExt, TryStreamExt};
use mimalloc::MiMalloc;
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::{ConnectOptions, Executor, Statement as _};
use tokio::runtime::{Builder, Runtime};
use xitca_postgres::Execute;
use xitca_postgres::iter::AsyncLendingIterator;

use database::Database;
use latency::AsyncBatches;
use reads::{CatalogNarrow, CatalogWide, ReadQuery, RentalHistory, WideText};

#[global_allocator]
static GLOBAL_ALLOCATOR: MiMalloc = MiMalloc;

const CHECK_TRANSPORT: &str = "SELECT inet_client_addr() IS NULL AS unix_socket";

fn assert_transport(database: &Database, driver: &str, unix_socket: bool) {
    assert_eq!(
        unix_socket,
        database.socket_directory.is_some(),
        "{driver} did not use the selected transport",
    );
}

async fn prepare_fast_postgres<P: ParameterTypes>(
    database: &Database,
    sql: &str,
    setup: &[&str],
) -> (fast_postgres::Client, fast_postgres::Statement<P>) {
    let client = database.connect_fast().await.unwrap();
    let mut rows = client
        .query::<()>(CHECK_TRANSPORT, ())
        .decode_as::<(Bool,)>()
        .await
        .unwrap();
    let (unix_socket,) = rows.try_next().await.unwrap().unwrap();
    rows.discard().await.unwrap();
    assert_transport(database, "fast-postgres", unix_socket);
    for &command in setup {
        client.execute::<()>(command, ()).await.unwrap();
    }
    let statement = client.prepare::<P>(sql).await.unwrap();
    (client, statement)
}

async fn prepare_tokio_postgres(
    database: &Database,
    sql: &str,
    setup: &[&str],
    parameter_type: tokio_postgres::types::Type,
) -> (tokio_postgres::Client, tokio_postgres::Statement) {
    let client = database.connect_tokio().await.unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).await.unwrap();
    assert_transport(database, "tokio-postgres", row.get(0));
    for &command in setup {
        client.batch_execute(command).await.unwrap();
    }
    let statement = client.prepare_typed(sql, &[parameter_type]).await.unwrap();
    (client, statement)
}

async fn connect_xitca_postgres(database: &Database, setup: &[&str]) -> xitca_postgres::Client {
    let mut config = xitca_postgres::Config::new();
    if let Some(path) = database.socket_path() {
        config.host_path(path);
    } else {
        config.host(&database.host);
    }
    config
        .port(database.port)
        .user(&database.user)
        .dbname(&database.name);
    if let Some(password) = &database.password {
        config.password(password);
    }
    let (client, driver) = xitca_postgres::Postgres::new(config)
        .connect()
        .await
        .unwrap();
    tokio::spawn(driver.into_future());
    {
        let mut rows = CHECK_TRANSPORT.query(&client).await.unwrap();
        let row = rows.try_next().await.unwrap().unwrap();
        let unix_socket = match row.try_get(0).unwrap() {
            Some("t") => true,
            Some("f") => false,
            value => panic!("expected a PostgreSQL boolean, got {value:?}"),
        };
        assert_transport(database, "xitca-postgres", unix_socket);
        assert!(rows.try_next().await.unwrap().is_none());
    }
    for &sql in setup {
        sql.execute(&client).await.unwrap();
    }
    client
}

async fn prepare_xitca_postgres<'a>(
    client: &'a xitca_postgres::Client,
    sql: &str,
    parameter_type: xitca_postgres::types::Type,
) -> xitca_postgres::statement::StatementGuarded<'a, xitca_postgres::Client> {
    xitca_postgres::Statement::named(sql, &[parameter_type])
        .execute(client)
        .await
        .unwrap()
}

async fn prepare_zero_postgres(
    database: &Database,
    sql: &str,
    setup: &[&str],
) -> (zero_postgres::tokio::Conn, zero_postgres::PreparedStatement) {
    let mut client = database.connect_zero().await.unwrap();
    let (unix_socket,) = client.query_first(CHECK_TRANSPORT).await.unwrap().unwrap();
    assert_transport(database, "zero-postgres", unix_socket);
    for &command in setup {
        client.query_drop(command).await.unwrap();
    }
    let statement = client.prepare(sql).await.unwrap();
    (client, statement)
}

async fn connect_sqlx(database: &Database, driver: &str) -> sqlx::PgConnection {
    let mut options = PgConnectOptions::new_without_pgpass()
        .port(database.port)
        .username(&database.user)
        .database(&database.name)
        .ssl_mode(PgSslMode::Disable);
    options = if let Some(directory) = &database.socket_directory {
        options.socket(directory)
    } else {
        options.host(&database.host)
    };
    if let Some(password) = &database.password {
        options = options.password(password);
    }
    let mut client = options.connect().await.unwrap();
    let unix_socket = sqlx::query_scalar(CHECK_TRANSPORT)
        .persistent(false)
        .fetch_one(&mut client)
        .await
        .unwrap();
    assert_transport(database, driver, unix_socket);
    client
}

async fn prepare_sqlx<Q: ReadQuery>(
    database: &Database,
    driver: &str,
) -> (sqlx::PgConnection, sqlx::postgres::PgStatement) {
    let mut client = connect_sqlx(database, driver).await;
    for &sql in Q::fixture() {
        client.execute(sql).await.unwrap();
    }
    let statement = client
        .prepare(sqlx::SqlStr::from_static(Q::SQL))
        .await
        .unwrap();
    (client, statement)
}

macro_rules! measure_reads {
    ($query_type:ty, $batches:expr, $row_count:expr, async |$parameter:ident| $query:block) => {{
        let mut batches = $batches;
        let row_count = $row_count;
        let expected: Vec<_> = (1..=row_count).map(<$query_type>::expected_row).collect();
        let query = &mut async |$parameter| -> Vec<<$query_type as ReadQuery>::Row> { $query };
        assert_eq!(
            query(row_count).await,
            expected,
            "{} with {row_count} rows",
            <$query_type>::NAME,
        );
        drop(expected);

        let measure_query = &mut async || {
            let start = Instant::now();
            let rows = black_box(query(black_box(row_count)).await);
            let elapsed = start.elapsed();
            drop(rows);
            elapsed
        };

        latency::record_async_samples!(batches, measure_query().await);
        while let Some((iterations, result)) = batches.iterations.recv().await {
            let mut elapsed = Duration::ZERO;
            for _ in 0..iterations {
                elapsed += measure_query().await;
            }
            result.send(elapsed).unwrap();
        }
    }};
}

fn benchmark_client(
    group: &mut BenchmarkGroup<'_, WallTime>,
    client: &str,
    row_counts: &[i32],
    mut benchmark: impl FnMut(&mut Bencher<'_>, i32),
) {
    for &row_count in row_counts {
        group.bench_with_input(
            BenchmarkId::new(client, row_count),
            &row_count,
            |bencher, &row_count| benchmark(bencher, row_count),
        );
    }
}

fn benchmark_async_client<Q: ReadQuery, F>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    runtime: &Runtime,
    database: &Database,
    driver: &str,
    mut benchmark: impl FnMut(Database, AsyncBatches, i32) -> F,
) where
    F: Future<Output = ()> + Send + 'static,
{
    benchmark_client(group, driver, Q::ROW_COUNTS, |bencher, row_count| {
        latency::benchmark_async(bencher, runtime, Q::NAME, driver, row_count, |batches| {
            benchmark(database.clone(), batches, row_count)
        });
    });
}

#[cfg(feature = "diesel-async")]
fn benchmark_diesel<Q: ReadQuery>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    runtime: &Runtime,
    database: &Database,
) {
    benchmark_async_client::<Q, _>(
        group,
        runtime,
        database,
        "diesel-async",
        |database, batches, row_count| async move {
            let mut connection = diesel_driver::connect(&database, Q::fixture()).await;
            Q::load_diesel_async(&mut connection, row_count).await;
            diesel_driver::assert_cached_statement(&mut connection, Q::SQL, "integer").await;

            measure_reads!(Q, batches, row_count, async |parameter| {
                Q::load_diesel_async(&mut connection, parameter).await
            });
        },
    );
}

fn benchmark_fast_result<Q: ReadQuery>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    database: &Database,
    runtime: &Runtime,
) {
    benchmark_async_client::<Q, _>(
        group,
        runtime,
        database,
        "fast-postgres",
        |database, batches, row_count| async move {
            let (client, statement) =
                prepare_fast_postgres::<(Int4,)>(&database, Q::SQL, Q::fixture()).await;
            measure_reads!(Q, batches, row_count, async |parameter| {
                client
                    .query_prepared(&statement, (parameter,))
                    .decode_as::<Q::FastTypes>()
                    .await
                    .unwrap()
                    .try_collect()
                    .await
                    .unwrap()
            });
        },
    );
}

fn benchmark_sqlx_result<Q: ReadQuery>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    database: &Database,
    runtime: &Runtime,
) {
    let driver = "sqlx";
    benchmark_async_client::<Q, _>(
        group,
        runtime,
        database,
        driver,
        |database, batches, row_count| async move {
            let (mut client, statement) = prepare_sqlx::<Q>(&database, driver).await;
            measure_reads!(Q, batches, row_count, async |parameter| {
                statement
                    .query()
                    .bind(parameter)
                    .fetch(&mut client)
                    .map(|row| row.and_then(Q::decode_sqlx))
                    .try_collect()
                    .await
                    .unwrap()
            });
        },
    );
}

fn benchmark_workload<Q: ReadQuery>(
    criterion: &mut Criterion,
    database: &Database,
    runtime: &Runtime,
) {
    let mut group = criterion.benchmark_group(Q::NAME);
    group.throughput(Throughput::Elements(1));

    benchmark_fast_result::<Q>(&mut group, database, runtime);

    benchmark_async_client::<Q, _>(
        &mut group,
        runtime,
        database,
        "tokio-postgres",
        |database, batches, row_count| async move {
            let (client, statement) = prepare_tokio_postgres(
                &database,
                Q::SQL,
                Q::fixture(),
                tokio_postgres::types::Type::INT4,
            )
            .await;

            measure_reads!(Q, batches, row_count, async |parameter| {
                client
                    .query_raw(&statement, [parameter])
                    .await
                    .unwrap()
                    .map_ok(Q::decode_postgres)
                    .try_collect()
                    .await
                    .unwrap()
            });
        },
    );

    benchmark_async_client::<Q, _>(
        &mut group,
        runtime,
        database,
        "xitca-postgres",
        |database, batches, row_count| async move {
            let client = connect_xitca_postgres(&database, Q::fixture()).await;
            let statement =
                prepare_xitca_postgres(&client, Q::SQL, xitca_postgres::types::Type::INT4).await;

            measure_reads!(Q, batches, row_count, async |parameter| {
                let mut rows = statement.bind([parameter]).query(&client).await.unwrap();
                let mut result = Vec::new();
                while let Some(row) = rows.try_next().await.unwrap() {
                    result.push(Q::decode_xitca(row));
                }
                result
            });
        },
    );

    benchmark_async_client::<Q, _>(
        &mut group,
        runtime,
        database,
        "zero-postgres",
        |database, batches, row_count| async move {
            let (mut client, statement) =
                prepare_zero_postgres(&database, Q::SQL, Q::fixture()).await;

            measure_reads!(Q, batches, row_count, async |parameter| {
                client.exec_collect(&statement, (parameter,)).await.unwrap()
            });
        },
    );

    benchmark_sqlx_result::<Q>(&mut group, database, runtime);

    #[cfg(feature = "diesel-async")]
    benchmark_diesel::<Q>(&mut group, runtime, database);

    group.finish();
}

fn bench_postgres(criterion: &mut Criterion) {
    latency::check_mode();
    let database = Database::from_env().unwrap();
    let server_metadata = env::var_os("FAST_POSTGRES_BENCH_SERVER_METADATA").is_some();
    #[cfg(feature = "diesel-sync")]
    if !server_metadata && env::var_os("FAST_POSTGRES_BENCH_SYNC").is_some() {
        synchronous::benchmark(criterion, &database);
        return;
    }
    let runtime = Builder::new_multi_thread()
        .worker_threads(8)
        .enable_all()
        .build()
        .unwrap();
    if server_metadata {
        runtime.block_on(async {
            let client = database.connect_tokio().await.unwrap();
            client
                .batch_execute(fixtures::FORCE_GENERIC_PLAN)
                .await
                .unwrap();
            let rows = client
                .query(
                    "SELECT name, setting FROM pg_settings WHERE name IN (
                         'server_version', 'shared_buffers', 'jit', 'plan_cache_mode',
                         'fsync', 'synchronous_commit', 'checkpoint_timeout', 'max_wal_size'
                     ) ORDER BY name",
                    &[],
                )
                .await
                .unwrap();
            for row in rows {
                let name: &str = row.get(0);
                let value: &str = row.get(1);
                println!("server_setting,{name},{value}");
            }
        });
        return;
    }
    benchmark_workload::<RentalHistory>(criterion, &database, &runtime);
    benchmark_workload::<CatalogNarrow>(criterion, &database, &runtime);
    benchmark_workload::<CatalogWide>(criterion, &database, &runtime);
    benchmark_workload::<WideText>(criterion, &database, &runtime);
}

criterion_group!(benches, bench_postgres);
criterion_main!(benches);
