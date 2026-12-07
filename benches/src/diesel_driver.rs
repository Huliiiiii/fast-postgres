#[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
mod prepared {
    use std::marker::PhantomData;

    use diesel::QueryResult;
    use diesel::pg::Pg;
    use diesel::query_builder::{AstPass, Query, QueryFragment, QueryId};
    use diesel::sql_types::{BigInt, Bool, Integer};

    use crate::reads::ReadQuery;

    pub(crate) struct PreparedQuery<Q> {
        parameter: i32,
        query: PhantomData<fn() -> Q>,
    }

    impl<Q> PreparedQuery<Q> {
        pub(crate) fn new(parameter: i32) -> Self {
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
            let (before, after) = Q::SQL_PARTS;
            pass.push_sql(before);
            pass.push_bind_param::<Integer, _>(&self.parameter)?;
            pass.push_sql(after);
            Ok(())
        }
    }

    #[derive(diesel::QueryableByName)]
    pub(crate) struct Transport {
        #[diesel(sql_type = Bool)]
        pub(crate) unix_socket: bool,
    }

    pub(crate) const CHECK_PREPARED: &str = "SELECT count(*) AS count FROM pg_prepared_statements
             WHERE statement = $1 AND parameter_types = ARRAY[CAST($2 AS regtype)]";

    #[derive(diesel::QueryableByName)]
    pub(crate) struct PreparedCount {
        #[diesel(sql_type = BigInt)]
        pub(crate) count: i64,
    }
}

#[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
pub(crate) use prepared::PreparedQuery;
#[cfg(feature = "diesel-sync")]
pub(crate) use prepared::{CHECK_PREPARED, PreparedCount, Transport};

#[cfg(feature = "diesel-sync")]
impl<Q: crate::reads::ReadQuery> diesel::RunQueryDsl<diesel::PgConnection> for PreparedQuery<Q> {}

#[cfg(feature = "diesel-async")]
mod asynchronous {
    use diesel::sql_types::Text;
    use diesel_async::{AsyncPgConnection, RunQueryDsl, SimpleAsyncConnection};

    use super::prepared::{CHECK_PREPARED, PreparedCount, PreparedQuery, Transport};
    use crate::reads::ReadQuery;
    use crate::{CHECK_TRANSPORT, Database, assert_transport};

    impl<Q: ReadQuery> RunQueryDsl<AsyncPgConnection> for PreparedQuery<Q> {}

    pub async fn connect(database: &Database, fixture: &[&str]) -> AsyncPgConnection {
        let client = database.connect_tokio().await.unwrap();
        let mut connection = AsyncPgConnection::try_from(client).await.unwrap();
        let transport = diesel::sql_query(CHECK_TRANSPORT)
            .get_result::<Transport>(&mut connection)
            .await
            .unwrap();
        assert_transport(database, "diesel-async", transport.unix_socket);
        for query in fixture {
            connection.batch_execute(query).await.unwrap();
        }
        connection
    }

    pub async fn assert_cached_statement(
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
}

#[cfg(feature = "diesel-async")]
pub use asynchronous::{assert_cached_statement, connect};
