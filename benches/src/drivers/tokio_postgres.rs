use futures_util::TryStreamExt;
#[cfg(feature = "diesel-sync")]
use postgres::fallible_iterator::FallibleIterator;
#[cfg(feature = "diesel-sync")]
use postgres::types::Type;

use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
#[cfg(feature = "diesel-sync")]
use crate::harness::measure_collect_all_sync;
use crate::harness::{Workload, measure_collect_all, measure_stream};
use crate::reads::ReadQuery;

async fn prepare<Q: ReadQuery>(
    database: &Database,
) -> (tokio_postgres::Client, tokio_postgres::Statement) {
    let client = database.connect_tokio().await.unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).await.unwrap();
    assert_transport(database, "tokio-postgres", row.get(0));
    client.batch_execute(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client
        .prepare_typed(Q::SQL, &[tokio_postgres::types::Type::INT4; 2])
        .await
        .unwrap();
    (client, statement)
}

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    workload.async_case(
        database,
        "stream/tokio-postgres",
        |database, row_count, count| async move {
            let (client, statement) = prepare::<Q>(&database).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let rows = client.query_raw(&statement, parameter).await.unwrap();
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
            let (client, statement) = prepare::<Q>(&database).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                client
                    .query(&statement, &[&parameter[0], &parameter[1]])
                    .await
                    .unwrap()
                    .into_iter()
                    .map(Q::decode_postgres)
                    .collect()
            })
        },
    );
}

#[cfg(feature = "diesel-sync")]
fn connect_sync(database: &Database) -> postgres::Client {
    let mut client = postgres::Config::from(database.tokio_config())
        .connect(postgres::NoTls)
        .unwrap();
    let row = client.query_one(CHECK_TRANSPORT, &[]).unwrap();
    assert_transport(database, "postgres", row.try_get(0).unwrap());
    client.batch_execute(FORCE_GENERIC_PLAN).unwrap();
    client
}

#[cfg(feature = "diesel-sync")]
pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let prepare = || {
        let mut client = connect_sync(database);
        let statement = client.prepare_typed(Q::SQL, &[Type::INT4; 2]).unwrap();
        (client, statement)
    };
    workload.case("stream/postgres", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            let mut rows = client.query_raw(&statement, parameter).unwrap();
            while let Some(row) = rows.next().unwrap() {
                consume(Q::decode_postgres(row));
            }
        })
    });
    workload.case("collect/postgres", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all_sync::<Q, Q::Row>(count, row_count, |parameter| {
            client
                .query(&statement, &[&parameter[0], &parameter[1]])
                .unwrap()
                .into_iter()
                .map(Q::decode_postgres)
                .collect()
        })
    });
}
