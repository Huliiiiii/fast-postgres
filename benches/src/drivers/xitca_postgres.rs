use std::future::IntoFuture;

#[cfg(feature = "diesel-sync")]
use tokio::runtime::Builder;
use xitca_postgres::Execute;
use xitca_postgres::iter::AsyncLendingIterator;
#[cfg(feature = "diesel-sync")]
use xitca_postgres::types::Type;
#[cfg(feature = "diesel-sync")]
use xitca_postgres::{ExecuteBlocking, Statement};

use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
#[cfg(feature = "diesel-sync")]
use crate::harness::measure_collect_all_sync;
use crate::harness::{Workload, measure_collect_all, measure_stream};
use crate::reads::ReadQuery;

fn connection_config(database: &Database) -> xitca_postgres::Config {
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
    config
}

async fn connect(database: &Database) -> xitca_postgres::Client {
    let config = connection_config(database);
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

async fn prepare<Q: ReadQuery>(
    client: &xitca_postgres::Client,
) -> xitca_postgres::statement::StatementGuarded<'_, xitca_postgres::Client> {
    xitca_postgres::Statement::named(Q::SQL, &[xitca_postgres::types::Type::INT4; 2])
        .execute(client)
        .await
        .unwrap()
}

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    workload.async_case(
        database,
        "stream/xitca-postgres",
        |database, row_count, count| async move {
            let client = connect(&database).await;
            let statement = prepare::<Q>(&client).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                let mut rows = statement.bind(parameter).query(&client).await.unwrap();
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
            let client = connect(&database).await;
            let statement = prepare::<Q>(&client).await;
            measure_collect_all!(Q, count, row_count, async |parameter| {
                let mut rows = statement.bind(parameter).query(&client).await.unwrap();
                let mut result = Vec::new();
                while let Some(row) = rows.try_next().await.unwrap() {
                    result.push(Q::decode_xitca(row));
                }
                result
            })
        },
    );
}

#[cfg(feature = "diesel-sync")]
fn connect_blocking(database: &Database) -> crate::database::BenchResult<xitca_postgres::Client> {
    let config = connection_config(database);
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let (client, driver) = runtime.block_on(xitca_postgres::Postgres::new(config).connect())?;
    // Blocking requests wait on the I/O driver, which runs until the client drops.
    std::thread::Builder::new().spawn(move || {
        runtime
            .block_on(driver.into_future())
            .expect("the benchmark connection should remain available while in use");
    })?;
    Ok(client)
}

#[cfg(feature = "diesel-sync")]
fn connect_sync(database: &Database) -> xitca_postgres::Client {
    let client = connect_blocking(database).unwrap();
    {
        let statement = Statement::named(CHECK_TRANSPORT, &[])
            .execute_blocking(&client)
            .unwrap();
        let mut rows = statement.query_blocking(&client).unwrap().into_iter();
        let row = rows
            .next()
            .expect("the transport check returns a row")
            .unwrap();
        assert_transport(database, "xitca-postgres-sync", row.try_get(0).unwrap());
        assert!(rows.next().is_none());
    }
    FORCE_GENERIC_PLAN.execute_blocking(&client).unwrap();
    client
}

#[cfg(feature = "diesel-sync")]
pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    fn prepare<Q: ReadQuery>(
        client: &xitca_postgres::Client,
    ) -> xitca_postgres::statement::StatementGuarded<'_, xitca_postgres::Client> {
        Statement::named(Q::SQL, &[Type::INT4; 2])
            .execute_blocking(client)
            .unwrap()
    }

    let query = |client: &xitca_postgres::Client, statement: &Statement, parameter| {
        statement
            .bind(parameter)
            .into_owned()
            .query_blocking(client)
            .unwrap()
            .map(|row| Q::decode_xitca_owned(row.unwrap()))
    };

    workload.case("stream/xitca-postgres-sync", |row_count, count| {
        let client = connect_sync(database);
        let statement = prepare::<Q>(&client);
        measure_stream!(Q, count, row_count, |parameter, consume| {
            for row in query(&client, &statement, parameter) {
                consume(row);
            }
        })
    });
    workload.case("collect/xitca-postgres-sync", |row_count, count| {
        let client = connect_sync(database);
        let statement = prepare::<Q>(&client);
        measure_collect_all_sync::<Q, Q::Row>(count, row_count, |parameter| {
            query(&client, &statement, parameter).collect()
        })
    });
}
