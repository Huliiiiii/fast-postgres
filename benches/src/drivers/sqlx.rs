use futures_util::TryStreamExt;
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::{ConnectOptions, Executor, Statement as _};

use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
use crate::harness::{Workload, measure_collect_all, measure_stream};
use crate::reads::ReadQuery;

async fn connect(database: &Database) -> sqlx::PgConnection {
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
    assert_transport(database, "sqlx", unix_socket);
    client
}

async fn prepare<Q: ReadQuery>(
    database: &Database,
) -> (sqlx::PgConnection, sqlx::postgres::PgStatement) {
    let mut client = connect(database).await;
    client.execute(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client
        .prepare(sqlx::SqlStr::from_static(Q::SQL))
        .await
        .unwrap();
    (client, statement)
}

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    workload.async_case(
        database,
        "stream/sqlx",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare::<Q>(&database).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let mut rows = statement
                    .query()
                    .bind(parameter[0])
                    .bind(parameter[1])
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
            let (mut client, statement) = prepare::<Q>(&database).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                statement
                    .query()
                    .bind(parameter[0])
                    .bind(parameter[1])
                    .try_map(Q::decode_sqlx)
                    .fetch_all(&mut client)
                    .await
                    .unwrap()
            })
        },
    );
}
