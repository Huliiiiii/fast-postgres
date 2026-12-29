#[cfg(feature = "diesel-sync")]
use std::io::{Read, Write};
use std::time::Instant;

use fast_postgres::StartupConfig;
#[cfg(feature = "diesel-sync")]
use fast_postgres::blocking;
use fast_postgres::params::{Bool, Int4};
use futures_util::TryStreamExt;
use tokio::net::TcpStream;
#[cfg(unix)]
use tokio::net::UnixStream;
use tokio_util::compat::TokioAsyncReadCompatExt;

use crate::database::{
    BenchResult, CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport,
};
#[cfg(feature = "diesel-sync")]
use crate::harness::measure_collect_all_sync;
use crate::harness::{Measurement, Workload, measure_collect_all, measure_stream};
use crate::reads::ReadQuery;

fn startup_config(database: &Database) -> StartupConfig {
    StartupConfig {
        user: database.user.clone(),
        database: database.name.clone(),
        password: database.password.clone(),
    }
}

async fn connect(database: &Database) -> BenchResult<fast_postgres::Client> {
    let config = startup_config(database);
    let sleep_until = |deadline: Instant| tokio::time::sleep_until(deadline.into());

    #[cfg(unix)]
    if let Some(path) = database.socket_path() {
        let socket = UnixStream::connect(path).await?;
        let (client, driver) = config.connect_on(socket.compat(), sleep_until).await?;
        tokio::spawn(driver);
        return Ok(client);
    }

    let socket = TcpStream::connect((database.host.as_str(), database.port)).await?;
    socket.set_nodelay(true)?;
    let (client, driver) = config.connect_on(socket.compat(), sleep_until).await?;
    tokio::spawn(driver);
    Ok(client)
}

async fn prepare<Q: ReadQuery>(
    database: &Database,
) -> (
    fast_postgres::Client,
    fast_postgres::Statement<(Int4, Int4)>,
) {
    let client = connect(database).await.unwrap();
    let mut rows = client
        .query::<()>(CHECK_TRANSPORT, ())
        .decode_as::<(Bool,)>()
        .await
        .unwrap();
    let (unix_socket,) = rows.try_next().await.unwrap().unwrap();
    rows.discard().await.unwrap();
    assert_transport(database, "fast-postgres", unix_socket);
    client.execute::<()>(FORCE_GENERIC_PLAN, ()).await.unwrap();
    let statement = client.prepare::<(Int4, Int4)>(Q::SQL).await.unwrap();
    (client, statement)
}

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    workload.async_case(database, "stream/fast-postgres", stream_decode_as::<Q>);
    workload.async_case(database, "collect/fast-postgres", collect_decode_as::<Q>);
}

async fn stream_decode_as<Q: ReadQuery>(
    database: Database,
    row_count: i32,
    count: usize,
) -> Measurement {
    let (client, statement) = prepare::<Q>(&database).await;
    measure_stream!(Q, count, row_count, async |parameter, consume| {
        let mut rows = client
            .query_prepared(&statement, (parameter[0], parameter[1]))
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
) -> Measurement {
    let (client, statement) = prepare::<Q>(&database).await;
    measure_collect_all!(Q, count, row_count, async |parameter| {
        client
            .query_prepared(&statement, (parameter[0], parameter[1]))
            .decode_as::<Q::FastTypes>()
            .await
            .unwrap()
            .collect_all()
            .await
            .unwrap()
    })
}

#[cfg(feature = "diesel-sync")]
fn connect_blocking_on<S: Read + Write>(database: &Database, socket: S) -> blocking::Client<S> {
    let config = startup_config(database);
    let mut client = config.connect_blocking_on(socket).unwrap();
    let unix_socket = client
        .query::<()>(CHECK_TRANSPORT, ())
        .decode_as::<(Bool,)>()
        .unwrap()
        .collect_all()
        .unwrap();
    assert_transport(database, "fast-postgres-blocking", unix_socket[0].0);
    client.execute::<()>(FORCE_GENERIC_PLAN, ()).unwrap();
    client
}

#[cfg(feature = "diesel-sync")]
fn benchmark_sync_on<Q: ReadQuery, S: Read + Write>(
    workload: &mut Workload<'_>,
    database: &Database,
    connect: impl Fn() -> S,
) {
    let prepare = || {
        let mut client = connect_blocking_on(database, connect());
        let statement = client.prepare::<(Int4, Int4)>(Q::SQL).unwrap();
        (client, statement)
    };
    workload.case("stream/fast-postgres-blocking", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            let rows = client
                .query_prepared(&statement, (parameter[0], parameter[1]))
                .decode_as::<Q::FastTypes>()
                .unwrap();
            for row in rows {
                consume(row.unwrap());
            }
        })
    });
    workload.case("collect/fast-postgres-blocking", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all_sync::<Q, Q::Row>(count, row_count, |parameter| {
            client
                .query_prepared(&statement, (parameter[0], parameter[1]))
                .decode_as::<Q::FastTypes>()
                .unwrap()
                .collect_all()
                .unwrap()
        })
    });
}

#[cfg(feature = "diesel-sync")]
pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    #[cfg(unix)]
    if let Some(path) = database.socket_path() {
        benchmark_sync_on::<Q, _>(workload, database, || {
            std::os::unix::net::UnixStream::connect(path).unwrap()
        });
        return;
    }

    benchmark_sync_on::<Q, _>(workload, database, || {
        let socket = std::net::TcpStream::connect((database.host.as_str(), database.port)).unwrap();
        socket.set_nodelay(true).unwrap();
        socket
    });
}
