// Expand the consumer at the call site so timed streams have no validation branch.
macro_rules! check_stream {
    ($query_type:ty, $row_count:expr, |$parameter:ident, $consume:ident| $stream:block) => {{
        let $parameter = $row_count;
        let mut position = 0;
        {
            let $consume = &mut |row: <$query_type as ReadQuery>::Row| {
                position += 1;
                assert_eq!(row, <$query_type>::expected_row(position), "row {position}");
            };
            $stream
        }
        assert_eq!(position, $row_count, "streamed row count");
    }};
}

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
use std::num::NonZeroUsize;

use fast_postgres::params::{Bool, Int4};
use futures_util::TryStreamExt;
use mimalloc::MiMalloc;
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::{ConnectOptions, Executor, Statement as _};
use tokio::runtime::Builder;
use xitca_postgres::Execute;
use xitca_postgres::iter::AsyncLendingIterator;

use database::Database;
use latency::{Action, Timings, Workload, measure_queries};
use reads::{CatalogNarrow, CatalogWide, ReadQuery, RentalHistory, WideText};

#[global_allocator]
static GLOBAL_ALLOCATOR: MiMalloc = MiMalloc;

const FORCE_GENERIC_PLAN: &str = "SET plan_cache_mode = force_generic_plan";
const CHECK_TRANSPORT: &str = "SELECT inet_client_addr() IS NULL AS unix_socket";

fn assert_transport(database: &Database, driver: &str, unix_socket: bool) {
    assert_eq!(
        unix_socket,
        database.socket_directory.is_some(),
        "{driver} did not use the selected transport",
    );
}

async fn prepare_fast_postgres<Q: ReadQuery>(
    database: &Database,
) -> (fast_postgres::Client, fast_postgres::Statement<(Int4,)>) {
    let client = database.connect_fast().await.unwrap();
    let mut rows = client
        .query::<()>(CHECK_TRANSPORT, ())
        .decode_as::<(Bool,)>()
        .await
        .unwrap();
    let (unix_socket,) = rows.try_next().await.unwrap().unwrap();
    rows.discard().await.unwrap();
    assert_transport(database, "fast-postgres", unix_socket);
    client.execute::<()>(FORCE_GENERIC_PLAN, ()).await.unwrap();
    let statement = client.prepare::<(Int4,)>(Q::SQL).await.unwrap();
    (client, statement)
}

async fn prepare_tokio_postgres<Q: ReadQuery>(
    database: &Database,
) -> (tokio_postgres::Client, tokio_postgres::Statement) {
    let client = database.connect_tokio().await.unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).await.unwrap();
    assert_transport(database, "tokio-postgres", row.get(0));
    client.batch_execute(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client
        .prepare_typed(Q::SQL, &[tokio_postgres::types::Type::INT4])
        .await
        .unwrap();
    (client, statement)
}

async fn connect_xitca_postgres(database: &Database) -> xitca_postgres::Client {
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
    FORCE_GENERIC_PLAN.execute(&client).await.unwrap();
    client
}

async fn prepare_xitca_postgres<Q: ReadQuery>(
    client: &xitca_postgres::Client,
) -> xitca_postgres::statement::StatementGuarded<'_, xitca_postgres::Client> {
    xitca_postgres::Statement::named(Q::SQL, &[xitca_postgres::types::Type::INT4])
        .execute(client)
        .await
        .unwrap()
}

async fn prepare_zero_postgres<Q: ReadQuery>(
    database: &Database,
) -> (zero_postgres::tokio::Conn, zero_postgres::PreparedStatement) {
    let mut client = database.connect_zero().await.unwrap();
    let (unix_socket,) = client.query_first(CHECK_TRANSPORT).await.unwrap().unwrap();
    assert_transport(database, "zero-postgres", unix_socket);
    client.query_drop(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client.prepare(Q::SQL).await.unwrap();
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
    client.execute(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client
        .prepare(sqlx::SqlStr::from_static(Q::SQL))
        .await
        .unwrap();
    (client, statement)
}

#[cfg(feature = "diesel-async")]
async fn prepare_diesel<Q: ReadQuery>(database: &Database) -> diesel_async::AsyncPgConnection {
    let mut connection = diesel_driver::connect(database).await;
    Q::load_diesel_async(&mut connection, 0).await;
    diesel_driver::assert_cached_statement(&mut connection, Q::SQL, "integer").await;
    connection
}

macro_rules! measure_stream {
    ($query_type:ty, $count:ident, $row_count:ident,
     async |$parameter:ident, $consume:ident| $stream:block) => {{
        check_stream!($query_type, $row_count, |$parameter, $consume| $stream);
        let query = &mut async |$parameter: i32| {
            let $consume = &mut |row: <$query_type as ReadQuery>::Row| {
                black_box(row);
            };
            $stream
        };
        measure_queries!($count, query(black_box($row_count)).await)
    }};
}

macro_rules! measure_collect_all {
    ($query_type:ty, $count:ident, $row_count:ident, async |$parameter:ident| $collect:block) => {{
        let query =
            &mut async |$parameter: i32| -> Vec<<$query_type as ReadQuery>::Row> { $collect };
        assert_eq!(
            query($row_count).await,
            (1..=$row_count)
                .map(<$query_type>::expected_row)
                .collect::<Vec<_>>(),
            "{} with {} rows",
            <$query_type>::NAME,
            $row_count,
        );
        measure_queries!($count, query(black_box($row_count)).await)
    }};
}

async fn stream_decode_as<Q: ReadQuery>(
    database: Database,
    row_count: i32,
    count: usize,
) -> Timings {
    let (client, statement) = prepare_fast_postgres::<Q>(&database).await;
    measure_stream!(Q, count, row_count, async |parameter, consume| {
        let mut rows = client
            .query_prepared(&statement, (parameter,))
            .decode_as::<Q::FastTypes>()
            .await
            .unwrap();
        while let Some(row) = rows.try_next().await.unwrap() {
            consume(row);
        }
    })
}

async fn collect_decode_as<Q: ReadQuery>(
    database: Database,
    row_count: i32,
    count: usize,
) -> Timings {
    let (client, statement) = prepare_fast_postgres::<Q>(&database).await;
    measure_collect_all!(Q, count, row_count, async |parameter| {
        client
            .query_prepared(&statement, (parameter,))
            .decode_as::<Q::FastTypes>()
            .await
            .unwrap()
            .collect_all()
            .await
            .unwrap()
    })
}

fn benchmark_workload<Q: ReadQuery>(
    action: &mut Action,
    database: &Database,
    suite: &str,
) -> database::BenchResult<()> {
    match suite {
        "queries" => {}
        #[cfg(feature = "diesel-sync")]
        "sync" => {
            let mut workload = Workload {
                name: Q::SYNC_NAME,
                rows: Q::ROW_COUNTS,
                action,
            };
            synchronous::benchmark::<Q>(&mut workload, database);
            return Ok(());
        }
        _ => return Err(format!("unavailable benchmark suite {suite}").into()),
    }

    let mut workload = Workload {
        name: Q::NAME,
        rows: Q::ROW_COUNTS,
        action,
    };
    workload.async_case(database, "stream/fast-postgres", stream_decode_as::<Q>);
    workload.async_case(database, "collect/fast-postgres", collect_decode_as::<Q>);

    workload.async_case(
        database,
        "stream/tokio-postgres",
        |database, row_count, count| async move {
            let (client, statement) = prepare_tokio_postgres::<Q>(&database).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let rows = client.query_raw(&statement, [parameter]).await.unwrap();
                let mut rows = std::pin::pin!(rows);
                while let Some(row) = rows.try_next().await.unwrap() {
                    consume(Q::decode_postgres(row));
                }
            })
        },
    );
    workload.async_case(
        database,
        "collect/tokio-postgres",
        |database, row_count, count| async move {
            let (client, statement) = prepare_tokio_postgres::<Q>(&database).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                client
                    .query(&statement, &[&parameter])
                    .await
                    .unwrap()
                    .into_iter()
                    .map(Q::decode_postgres)
                    .collect()
            })
        },
    );

    workload.async_case(
        database,
        "stream/xitca-postgres",
        |database, row_count, count| async move {
            let client = connect_xitca_postgres(&database).await;
            let statement = prepare_xitca_postgres::<Q>(&client).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let mut rows = statement.bind([parameter]).query(&client).await.unwrap();
                while let Some(row) = rows.try_next().await.unwrap() {
                    consume(Q::decode_xitca(row));
                }
            })
        },
    );
    workload.async_case(
        database,
        "collect/xitca-postgres",
        |database, row_count, count| async move {
            let client = connect_xitca_postgres(&database).await;
            let statement = prepare_xitca_postgres::<Q>(&client).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                let mut rows = statement.bind([parameter]).query(&client).await.unwrap();
                let mut result = Vec::new();
                while let Some(row) = rows.try_next().await.unwrap() {
                    result.push(Q::decode_xitca(row));
                }
                result
            })
        },
    );

    workload.async_case(
        database,
        "stream/zero-postgres",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare_zero_postgres::<Q>(&database).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                client
                    .exec_foreach(&statement, (parameter,), |row| {
                        consume(row);
                        Ok(())
                    })
                    .await
                    .unwrap();
            })
        },
    );
    workload.async_case(
        database,
        "collect/zero-postgres",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare_zero_postgres::<Q>(&database).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                client.exec_collect(&statement, (parameter,)).await.unwrap()
            })
        },
    );

    workload.async_case(
        database,
        "stream/sqlx",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare_sqlx::<Q>(&database, "sqlx").await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let mut rows = statement
                    .query()
                    .bind(parameter)
                    .try_map(Q::decode_sqlx)
                    .fetch(&mut client);
                while let Some(row) = rows.try_next().await.unwrap() {
                    consume(row);
                }
            })
        },
    );
    workload.async_case(
        database,
        "collect/sqlx",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare_sqlx::<Q>(&database, "sqlx").await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                statement
                    .query()
                    .bind(parameter)
                    .try_map(Q::decode_sqlx)
                    .fetch_all(&mut client)
                    .await
                    .unwrap()
            })
        },
    );

    #[cfg(feature = "diesel-async")]
    {
        workload.async_case(
            database,
            "stream/diesel-async",
            |database, row_count, count| async move {
                let mut connection = prepare_diesel::<Q>(&database).await;
                measure_stream!(Q, count, row_count, async |parameter, consume| {
                    Q::stream_diesel_async(&mut connection, parameter, consume).await;
                })
            },
        );
        workload.async_case(
            database,
            "collect/diesel-async",
            |database, row_count, count| async move {
                let mut connection = prepare_diesel::<Q>(&database).await;
                measure_collect_all!(Q, count, row_count, async |parameter| {
                    Q::load_diesel_async(&mut connection, parameter).await
                })
            },
        );
    }
    Ok(())
}

async fn print_server_settings(client: &tokio_postgres::Client) {
    client.batch_execute(FORCE_GENERIC_PLAN).await.unwrap();
    let rows = client
        .query(
            "SELECT name, setting FROM pg_catalog.pg_settings WHERE name IN (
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
        println!("{name},{value}");
    }
}

fn main() -> database::BenchResult<()> {
    let database = Database::from_env()?;
    let args: Vec<_> = env::args().skip(1).collect();
    let (suite, mut action) = match args.as_slice() {
        [command] if command == "prepare" => {
            return Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async {
                    let mut client = database.connect_tokio().await?;
                    fixtures::prepare(&mut client).await?;
                    print_server_settings(&client).await;
                    Ok(())
                });
        }
        [command, suite] if command == "list" => (suite, Action::List),
        [command, suite, name, count] if command == "sample" => (
            suite,
            Action::Sample {
                name: name.clone(),
                count: count.parse::<NonZeroUsize>()?.get(),
                timings: None,
            },
        ),
        _ => return Err("run benchmarks with cargo x bench".into()),
    };

    benchmark_workload::<RentalHistory>(&mut action, &database, suite)?;
    benchmark_workload::<CatalogNarrow>(&mut action, &database, suite)?;
    benchmark_workload::<CatalogWide>(&mut action, &database, suite)?;
    benchmark_workload::<WideText>(&mut action, &database, suite)?;
    action.write_samples();
    Ok(())
}
