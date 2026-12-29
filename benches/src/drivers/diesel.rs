use std::marker::PhantomData;

use diesel::QueryResult;
use diesel::pg::Pg;
use diesel::query_builder::{AstPass, Query, QueryFragment, QueryId};
use diesel::sql_types::{BigInt, Bool, Integer};

use crate::reads::ReadQuery;

pub(crate) struct PreparedQuery<Q> {
    parameter: [i32; 2],
    query: PhantomData<fn() -> Q>,
}

impl<Q> PreparedQuery<Q> {
    pub(crate) fn new(parameter: [i32; 2]) -> Self {
        Self {
            parameter,
            query: PhantomData,
        }
    }
}

impl<Q: ReadQuery> Query for PreparedQuery<Q> {
    type SqlType = Q::SqlType;
}

impl<Q: ReadQuery> QueryId for PreparedQuery<Q> {
    type QueryId = Self;
}

impl<Q: ReadQuery> QueryFragment<Pg> for PreparedQuery<Q> {
    fn walk_ast<'b>(&'b self, mut pass: AstPass<'_, 'b, Pg>) -> QueryResult<()> {
        pass.push_sql(Q::SQL_PREFIX);
        pass.push_bind_param::<Integer, _>(&self.parameter[0])?;
        pass.push_sql(" AND ");
        pass.push_bind_param::<Integer, _>(&self.parameter[1])?;
        pass.push_sql(" ORDER BY position");
        Ok(())
    }
}

#[derive(diesel::QueryableByName)]
struct Transport {
    #[diesel(sql_type = Bool)]
    unix_socket: bool,
}

const CHECK_PREPARED: &str = "SELECT count(*) AS count FROM pg_prepared_statements
         WHERE statement = $1 AND parameter_types = ARRAY[CAST($2 AS regtype), CAST($2 AS regtype)]";

#[derive(diesel::QueryableByName)]
struct PreparedCount {
    #[diesel(sql_type = BigInt)]
    count: i64,
}

// Diesel infers the loaded tuple from the concrete columns of each read query.
macro_rules! diesel_query_methods {
    (@decode $row:ident, $($column:tt => $sql_type:ident),+) => {{
        let $row: ($(diesel_query_methods!(@type $sql_type),)+) = $row;
        ($(diesel_query_methods!(@value $row.$column, $sql_type),)+)
    }};
    (@type Date) => { jiff_diesel::Date };
    (@type Timestamptz) => { jiff_diesel::Timestamp };
    (@type $sql_type:ident) => { _ };
    (@value $field:expr, Date) => { $field.to_jiff() };
    (@value $field:expr, Timestamptz) => { $field.to_jiff() };
    (@value $field:expr, $sql_type:ident) => { $field };

    ($($column:tt => $sql_type:ident),+) => {
        #[cfg(feature = "diesel-async")]
        async fn stream_diesel_async(
            connection: &mut diesel_async::AsyncPgConnection,
            parameter: [i32; 2],
            mut consume: impl FnMut(Self::Row) + Send,
        ) {
            use diesel_async::RunQueryDsl;
            use futures_util::TryStreamExt;

            let rows = crate::drivers::diesel::PreparedQuery::<Self>::new(parameter)
                .load_stream(connection)
                .await
                .unwrap();
            let mut rows = std::pin::pin!(rows);
            while let Some(row) = rows.try_next().await.unwrap() {
                consume(diesel_query_methods!(@decode row, $($column => $sql_type),+));
            }
        }

        #[cfg(feature = "diesel-async")]
        async fn load_diesel_async(
            connection: &mut diesel_async::AsyncPgConnection,
            parameter: [i32; 2],
        ) -> Vec<Self::Row> {
            use diesel_async::RunQueryDsl;

            crate::drivers::diesel::PreparedQuery::<Self>::new(parameter)
                .load(connection)
                .await
                .unwrap()
                .into_iter()
                .map(|row| diesel_query_methods!(@decode row, $($column => $sql_type),+))
                .collect()
        }

        #[cfg(feature = "diesel-sync")]
        fn stream_diesel(
            connection: &mut diesel::PgConnection,
            parameter: [i32; 2],
            mut consume: impl FnMut(Self::Row),
        ) {
            use diesel::RunQueryDsl;
            use diesel::pg::PgRowByRowLoadingMode;

            let rows = crate::drivers::diesel::PreparedQuery::<Self>::new(parameter)
                .load_iter::<_, PgRowByRowLoadingMode>(connection)
                .unwrap();
            for row in rows {
                let row = row.unwrap();
                consume(diesel_query_methods!(@decode row, $($column => $sql_type),+));
            }
        }

        #[cfg(feature = "diesel-sync")]
        fn load_diesel(
            connection: &mut diesel::PgConnection,
            parameter: [i32; 2],
        ) -> Vec<Self::Row> {
            use diesel::RunQueryDsl;

            crate::drivers::diesel::PreparedQuery::<Self>::new(parameter)
                .load(connection)
                .unwrap()
                .into_iter()
                .map(|row| diesel_query_methods!(@decode row, $($column => $sql_type),+))
                .collect()
        }
    };
}
pub(crate) use diesel_query_methods;

#[cfg(feature = "diesel-async")]
mod asynchronous {
    use diesel::sql_types::Text;
    use diesel_async::{AsyncPgConnection, RunQueryDsl, SimpleAsyncConnection};

    use super::{CHECK_PREPARED, PreparedCount, PreparedQuery, Transport};
    use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
    use crate::harness::{Workload, measure_collect_all, measure_stream};
    use crate::reads::ReadQuery;

    impl<Q: ReadQuery> RunQueryDsl<AsyncPgConnection> for PreparedQuery<Q> {}

    async fn connect(database: &Database) -> AsyncPgConnection {
        let client = database.connect_tokio().await.unwrap();
        let mut connection = AsyncPgConnection::try_from(client).await.unwrap();
        let transport = diesel::sql_query(CHECK_TRANSPORT)
            .get_result::<Transport>(&mut connection)
            .await
            .unwrap();
        assert_transport(database, "diesel-async", transport.unix_socket);
        connection.batch_execute(FORCE_GENERIC_PLAN).await.unwrap();
        connection
    }

    async fn assert_cached_statement(
        connection: &mut AsyncPgConnection,
        sql: &str,
        parameter_type: &str,
    ) {
        let prepared = diesel::sql_query(CHECK_PREPARED)
            .bind::<Text, _>(sql)
            .bind::<Text, _>(parameter_type)
            .get_result::<PreparedCount>(connection)
            .await
            .unwrap();
        assert_eq!(prepared.count, 1, "expected a cached statement for {sql}");
    }

    async fn prepare<Q: ReadQuery>(database: &Database) -> AsyncPgConnection {
        let mut connection = connect(database).await;
        Q::load_diesel_async(&mut connection, [1, 0]).await;
        assert_cached_statement(&mut connection, Q::SQL, "integer").await;
        connection
    }

    pub(crate) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
        workload.async_case(
            database,
            "stream/diesel-async",
            |database, row_count, count| async move {
                let mut connection = prepare::<Q>(&database).await;
                measure_stream!(Q, count, row_count, async |parameter, consume| {
                    Q::stream_diesel_async(&mut connection, parameter, consume).await;
                })
            },
        );
        workload.async_case(
            database,
            "collect/diesel-async",
            |database, row_count, count| async move {
                let mut connection = prepare::<Q>(&database).await;
                measure_collect_all!(Q, count, row_count, async |parameter| {
                    Q::load_diesel_async(&mut connection, parameter).await
                })
            },
        );
    }
}

#[cfg(feature = "diesel-async")]
pub(super) use asynchronous::benchmark_async;

#[cfg(feature = "diesel-sync")]
mod synchronous {
    use diesel::connection::SimpleConnection;
    use diesel::pg::PgConnection;
    use diesel::sql_types::Text;
    use diesel::{Connection, RunQueryDsl};

    use super::{CHECK_PREPARED, PreparedCount, PreparedQuery, Transport};
    use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
    use crate::harness::{Workload, measure_collect_all_sync, measure_stream};
    use crate::reads::ReadQuery;

    impl<Q: ReadQuery> RunQueryDsl<PgConnection> for PreparedQuery<Q> {}

    fn connect(database: &Database) -> PgConnection {
        let mut connection = PgConnection::establish(&database.libpq_conninfo().unwrap()).unwrap();
        let transport = diesel::sql_query(CHECK_TRANSPORT)
            .get_result::<Transport>(&mut connection)
            .unwrap();
        assert_transport(database, "diesel", transport.unix_socket);
        connection.batch_execute(FORCE_GENERIC_PLAN).unwrap();
        connection
    }

    fn assert_cached_statement(connection: &mut PgConnection, sql: &str, parameter_type: &str) {
        let prepared = diesel::sql_query(CHECK_PREPARED)
            .bind::<Text, _>(sql)
            .bind::<Text, _>(parameter_type)
            .get_result::<PreparedCount>(connection)
            .unwrap();
        assert_eq!(prepared.count, 1, "expected a cached statement for {sql}");
    }

    pub(crate) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
        let prepare = || {
            let mut connection = connect(database);
            Q::load_diesel(&mut connection, [1, 0]);
            assert_cached_statement(&mut connection, Q::SQL, "integer");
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
            measure_collect_all_sync::<Q, Q::Row>(count, row_count, |parameter| {
                Q::load_diesel(&mut connection, parameter)
            })
        });
    }
}

#[cfg(feature = "diesel-sync")]
pub(super) use synchronous::benchmark_sync;
