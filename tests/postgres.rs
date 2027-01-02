#![cfg(feature = "smol")]

mod fixtures;
#[path = "fixtures/transport.rs"]
mod transport;

use std::future::Future;
use std::net::TcpStream;
use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Duration;

use bytes::BytesMut;
use futures_util::TryStreamExt;
use smol::future::or;
use smol::{Timer, block_on};
#[cfg(feature = "tls")]
use tinypg::Config;
use tinypg::error::{DispatchFailure, ExecuteError, RequestError, SubmitError};
use tinypg::params::{Array, Bytea, Int4, Nullable, ParameterType, Text};
use tinypg::postgres_types::{Format, IsNull};
use tinypg::{DecodeErrorKind, PrepareError, QueryError, TransactionError, blocking};

use fixtures::{fixture_port, startup_config};
use transport::config;

async fn timeout<T>(duration: Duration, future: impl Future<Output = T>) -> Option<T> {
    or(async { Some(future.await) }, async {
        Timer::after(duration).await;
        None
    })
    .await
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn optional_returns_only_the_first_row() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        let query = |sql| {
            client
                .query(sql, ())
                .decode_as::<(Option<i32>,)>()
                .optional()
        };

        assert_eq!(query("SELECT 1 WHERE false").await?, None);
        assert_eq!(query("SELECT NULL::int4").await?, Some((None,)));
        assert_eq!(query("VALUES (1), (2) ORDER BY 1").await?, Some((Some(1),)));
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn optional_reports_errors_after_the_first_row() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = connect_blocking()?;
    let mut decoded = 0;
    let error = client
        .query("SELECT 1 / (3 - n) FROM generate_series(1, 3) AS n", ())
        .decode_with(|row| {
            decoded += 1;
            row.try_get::<i32>(0)
        })
        .optional()
        .unwrap_err();

    assert_eq!(decoded, 1);
    assert_eq!(error.as_database_error().unwrap().code(), "22012");
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn unix_tls_and_scram_connections_work() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        #[cfg(unix)]
        {
            let client = transport::unix_config().connect_smol().await?;
            assert_eq!(
                client
                    .query("SELECT 1::int4", ())
                    .decode_with(|row| row.try_get::<i32>(0))
                    .collect_all()
                    .await?,
                [1]
            );
        }
        #[cfg(feature = "tls")]
        {
            let client = transport::tls_config()?.connect_smol().await?;
            assert_eq!(
                client
                    .query(
                        "SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
                        (),
                    )
                    .decode_with(|row| row.try_get::<bool>(0))
                    .collect_all()
                    .await?,
                [true]
            );
        }

        let mut config = transport::config();
        config.startup.user = "fixture_scram".into();
        config.startup.password = Some("fixture-password".into());
        let client = config.connect_smol().await?;
        assert_eq!(
            client
                .query("SELECT current_user", ())
                .decode_with(|row| row.try_get::<String>(0))
                .collect_all()
                .await?,
            ["fixture_scram"]
        );
        Ok(())
    })
}

#[cfg(feature = "tls")]
#[test]
#[ignore = "requires a PostgreSQL fixture with TLS and SCRAM"]
fn required_channel_binding_accepts_scram_plus_and_rejects_trust()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let port = fixture_port();
        let ca = transport::CA_CERT;
        let url = |credentials: &str| {
            Config::from_url(&format!(
                "postgres://{credentials}@127.0.0.1:{port}/fixture_db?sslrootcert={ca}&channel_binding=require"
            ))
        };
        let client = url("fixture_scram:fixture-password")?
            .connect_smol()
            .await?;
        let rows = client
            .query("SELECT $1::varchar", ("Grace",))
            .decode_as::<(String,)>()
            .collect_all()
            .await?;
        assert_eq!(rows, [(String::from("Grace"),)]);

        let Err(error) = url("fixture_user")?.connect_smol().await else {
            panic!("trust authentication bypassed required channel binding");
        };
        assert!(std::error::Error::source(&error).is_none());
        Ok(())
    })
}

struct DecimalInt4;

impl ParameterType for DecimalInt4 {
    const OID: NonZeroU32 = Int4::OID;
    const FORMAT: Format = Format::Text;
    type Value<'a> = &'a str;

    fn encode(
        value: &Self::Value<'_>,
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn std::error::Error + Send + Sync>> {
        buffer.extend_from_slice(value.as_bytes());
        Ok(IsNull::No)
    }
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn queries_and_prepared_statements_return_typed_values() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        let rows = client
            .query(
                "SELECT $1, $2, $3, $4, $5, true, NULL::text",
                (
                    DecimalInt4::bind("123"),
                    Nullable::<Int4>::bind(None),
                    Array::<Int4>::bind(&[1, 2, 3]),
                    &[Some("value"), None][..],
                    None::<&[i32]>,
                ),
            )
            .decode_as::<(
                Int4,
                Nullable<Int4>,
                Array<Int4>,
                Array<Nullable<Text>>,
                Nullable<Array<Int4>>,
            )>()
            .collect_all()
            .await?;
        insta::assert_compact_debug_snapshot!(
            rows,
            @r#"[(123, None, [1, 2, 3], [Some("value"), None], None)]"#
        );

        let rows = {
            let statement = client
                .prepare::<(Int4, Text)>("SELECT $1 + n, CASE WHEN n = 1 THEN $2 END, true FROM generate_series(1, 2) n ORDER BY n")
                .await?;
            let text = String::from("value");
            client
                .query_prepared(&statement, (41, &text))
                .decode_as::<(Int4, Nullable<Text>)>()
                .submit()
                .await?
        };
        let rows = rows.collect_all().await?;
        insta::assert_compact_debug_snapshot!(rows, @r#"[(42, Some("value")), (43, None)]"#);

        let rows = client
            .query("SELECT n, NULL::text FROM generate_series(1, 2) n", ())
            .decode_as::<()>()
            .collect_all()
            .await?;
        assert_eq!(rows, [(), ()]);
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn fetch_uses_the_current_columns_when_prepared_before_the_cursor_exists()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut client = config().connect_smol().await?;
        let tx = client.transaction().await?;
        let statement = tx.prepare::<()>("FETCH ALL FROM c").await?;

        tx.execute("DECLARE c CURSOR FOR SELECT 2 AS value", ())
            .await?;
        let rows = tx
            .query_prepared(&statement, ())
            .decode_with(|row| {
                assert_eq!(row.columns()[0].name(), "value");
                row.try_get::<i32>(0)
            })
            .collect_all()
            .await?;
        assert_eq!(rows, [2]);

        tx.execute("CLOSE c", ()).await?;
        tx.execute(
            "DECLARE c CURSOR FOR SELECT n AS original_number, n + 10 AS increased_number FROM generate_series(3, 4) n ORDER BY n",
            (),
        )
        .await?;
        let rows = tx
            .query_prepared(&statement, ())
            .decode_with(|row| {
                assert_eq!(row.columns().len(), 2);
                assert_eq!(row.columns()[0].name(), "original_number");
                assert_eq!(row.columns()[1].name(), "increased_number");
                Ok((row.try_get::<i32>(0)?, row.try_get::<i32>(1)?))
            })
            .collect_all()
            .await?;
        assert_eq!(rows, [(3, 13), (4, 14)]);

        let mut rows = tx
            .query_prepared(&statement, ())
            .decode_as::<(Int4, Int4)>()
            .submit()
            .await?;
        assert!(rows.try_next().await?.is_none());
        assert_eq!(rows.rows_affected(), Some(0));
        drop(rows);

        let mut rows = tx
            .query_prepared(&statement, ())
            .decode_as::<(Int4, Int4, Int4)>()
            .submit()
            .await?;
        assert!(matches!(
            rows.try_next().await,
            Err(QueryError::Decode(error)) if error.kind() == DecodeErrorKind::ColumnCountMismatch
        ));
        assert_eq!(rows.discard().await?, Some(0));
        tx.commit().await?;
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn prepare_rejects_undeclared_parameters_and_the_connection_remains_usable()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        let result = client.prepare::<()>("SELECT $1::int4").await;
        assert!(matches!(
            result,
            Err(PrepareError::ParameterTypeMismatch { expected, actual })
                if expected.is_empty() && actual == [23]
        ));

        let statement = client.prepare::<(Int4,)>("SELECT $1::int4").await?;
        let rows = client
            .query_prepared(&statement, (42,))
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [42]);
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn query_and_execute_preserve_optional_row_counts() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        for (sql, expected) in [
            ("SET application_name = 'row_count_test'", None),
            ("SELECT 1 WHERE false", Some(0)),
            ("SELECT generate_series(1, 3)", Some(3)),
        ] {
            assert_eq!(client.execute(sql, ()).await?, expected, "{sql}");

            let statement = client.prepare::<()>(sql).await?;
            assert_eq!(
                client.execute_prepared(&statement, ()).await?,
                expected,
                "{sql}"
            );

            assert_eq!(client.query(sql, ()).discard().await?, expected, "{sql}");

            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<()>()
                .submit()
                .await?;
            while rows.try_next().await?.is_some() {}
            assert_eq!(rows.rows_affected(), expected, "{sql}");
        }
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn queries_accept_large_bytea_parameters_and_deliver_the_following_row()
-> Result<(), Box<dyn std::error::Error>> {
    let large_payload: Vec<_> = (0..64 * 1024 * 1024)
        .map(|index| u8::try_from(index % 251).unwrap())
        .collect();
    block_on(timeout(Duration::from_secs(15), async {
        let client = config().connect_smol().await?;
        let statement = client
            .prepare::<(Bytea,)>("SELECT octet_length($1::bytea)")
            .await?;
        let payload = vec![0xa5; 10 * 1024 * 1024];
        let rows = client
            .query_prepared(&statement, (&payload,))
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [i32::try_from(payload.len())?]);

        let sql = "SELECT CASE i WHEN 1 THEN $1::bytea ELSE decode('01', 'hex') END \
                   FROM generate_series(1, 2) AS i ORDER BY i";
        let rows = client
            .query_typed::<(Bytea,)>(sql, (&large_payload,))
            .decode_with(|row| row.try_get::<&[u8]>(0).map(<[u8]>::to_vec))
            .collect_all()
            .await?;
        assert!(rows == [large_payload, vec![1]]);
        Ok(())
    }))
    .expect("large rows and their successors must be delivered within the deadline")
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn the_connection_remains_usable_after_large_diagnostics() -> Result<(), Box<dyn std::error::Error>>
{
    block_on(timeout(Duration::from_secs(15), async {
        let client = config().connect_smol().await?;
        client
            .execute("SET client_min_messages TO NOTICE", ())
            .await?;
        client
            .execute(
                "DO $$ BEGIN RAISE NOTICE '%', repeat('n', 9 * 1024 * 1024); END $$",
                (),
            )
            .await?;

        let error = client
            .execute(
                "DO $$ BEGIN RAISE EXCEPTION '%', repeat('e', 9 * 1024 * 1024); END $$",
                (),
            )
            .await
            .unwrap_err();
        let ExecuteError::Request(RequestError::Database(error)) = error else {
            panic!("expected a PostgreSQL error");
        };
        assert_eq!(error.code(), "P0001");

        client.execute("SELECT 1", ()).await?;
        Ok(())
    }))
    .expect("large diagnostics must be handled within the deadline")
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn a_dropped_stream_allows_a_followup_query() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        let mut rows = client
            .query("SELECT generate_series(1, 100)::int4", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .submit()
            .await?;
        assert!(rows.try_next().await?.is_some());
        drop(rows);
        let rows = timeout(Duration::from_secs(5), async {
            client
                .query("SELECT 43::int4", ())
                .decode_with(|row| row.try_get::<i32>(0))
                .collect_all()
                .await
        })
        .await
        .unwrap()?;
        assert_eq!(rows, [43]);
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn a_client_can_roll_back_a_failed_sql_transaction_and_continue_querying()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let client = config().connect_smol().await?;
        client.execute("BEGIN", ()).await?;
        let statement = client.prepare::<()>("SELECT 42::int4").await?;
        let rows = client
            .query_prepared(&statement, ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [42]);
        drop(statement);

        let error = client.execute("SELECT 1 / 0", ()).await;
        assert!(matches!(
            error,
            Err(ExecuteError::Request(RequestError::Database(error))) if error.code() == "22012"
        ));
        let error = client.prepare::<()>("SELECT 1").await;
        assert!(matches!(
            error,
            Err(PrepareError::Request(RequestError::Database(error))) if error.code() == "25P02"
        ));

        client.execute("ROLLBACK", ()).await?;
        let rows = client
            .query("SELECT 43::int4", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [43]);
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn nested_rollback_preserves_outer_transaction_and_failed_commit_is_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut client = config().connect_smol().await?;
        client
            .execute("CREATE TEMP TABLE txn_test (value int4)", ())
            .await?;
        let mut tx = client.transaction().await?;
        tx.execute("INSERT INTO txn_test VALUES (1)", ()).await?;
        let nested = tx.transaction().await?;
        nested
            .execute("INSERT INTO txn_test VALUES (2)", ())
            .await?;
        nested.rollback().await?;
        tx.commit().await?;
        let rows = client
            .query("SELECT value FROM txn_test", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [1]);
        let mut tx = client.transaction().await?;
        assert!(matches!(
            tx.execute("SELECT 1 / 0", ()).await,
            Err(ExecuteError::Request(RequestError::Database(_)))
        ));
        assert!(matches!(
            tx.transaction().await,
            Err(RequestError::Database(error)) if error.code() == "25P02"
        ));
        assert!(matches!(
            tx.commit().await,
            Err(TransactionError::RolledBack)
        ));
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn failed_child_commit_releases_locks_and_parent_remains_usable()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let config = config();
        let mut client = config.connect_smol().await?;
        let observer = config.connect_smol().await?;
        let mut parent = client.transaction().await?;
        let child = parent.transaction().await?;
        child
            .execute("SELECT pg_advisory_xact_lock(712346)", ())
            .await?;
        assert!(matches!(
            child.execute("SELECT 1 / 0", ()).await,
            Err(ExecuteError::Request(RequestError::Database(_)))
        ));
        let error = child.commit().await.unwrap_err();
        assert!(matches!(
            error,
            TransactionError::Request(RequestError::NotDispatched(DispatchFailure::RollbackOnly))
        ));
        timeout(Duration::from_secs(5), async {
            loop {
                let rows = observer
                    .query("SELECT pg_try_advisory_lock(712346)", ())
                    .decode_with(|row| row.try_get::<bool>(0))
                    .collect_all()
                    .await?;
                if rows[0] {
                    return Ok::<(), QueryError>(());
                }
                Timer::after(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap()?;
        observer
            .execute("SELECT pg_advisory_unlock(712346)", ())
            .await?;
        assert_eq!(
            parent
                .query("SELECT 1::int4", ())
                .decode_with(|row| row.try_get::<i32>(0))
                .collect_all()
                .await?,
            [1]
        );
        parent.commit().await?;
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn deferred_constraint_errors_are_reported_at_commit_and_connection_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut client = config().connect_smol().await?;
        client
            .execute("CREATE TEMP TABLE parent_fk (id int4 PRIMARY KEY)", ())
            .await?;
        client.execute("CREATE TEMP TABLE child_fk (id int4 REFERENCES parent_fk(id) DEFERRABLE INITIALLY DEFERRED)", ()).await?;
        let error = client.execute("INSERT INTO child_fk VALUES (1)", ()).await;
        assert!(
            matches!(error, Err(ExecuteError::Request(RequestError::Database(error))) if error.code() == "23503")
        );
        let tx = client.transaction().await?;
        tx.execute("INSERT INTO child_fk VALUES (2)", ()).await?;
        let error = tx.commit().await;
        assert!(
            matches!(error, Err(TransactionError::Request(RequestError::Database(error))) if error.code() == "23503")
        );
        assert_eq!(
            client
                .query("SELECT count(*)::int4 FROM child_fk", ())
                .decode_with(|row| row.try_get::<i32>(0))
                .collect_all()
                .await?,
            [0]
        );
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn concurrent_inserts_preserve_results_and_transaction_semantics()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut client = config().connect_smol().await?;
        client
            .execute(
                "CREATE TEMP TABLE concurrent_inserts (value int4 CONSTRAINT unique_value UNIQUE)",
                (),
            )
            .await?;
        let (a, b, c) = futures_util::join!(
            client.execute("INSERT INTO concurrent_inserts VALUES (1)", ()),
            client.execute("INSERT INTO concurrent_inserts VALUES (1)", ()),
            client.execute("INSERT INTO concurrent_inserts VALUES (2)", ())
        );
        assert_eq!(a?, Some(1));
        let error = b.unwrap_err();
        let database = error.as_database_error().unwrap();
        assert_eq!(database.code(), "23505");
        assert_eq!(database.table(), Some("concurrent_inserts"));
        assert_eq!(database.constraint(), Some("unique_value"));
        assert_eq!(c?, Some(1));
        let tx = client.transaction().await?;
        let (a, b, c) = futures_util::join!(
            tx.execute("INSERT INTO concurrent_inserts VALUES (3)", ()),
            tx.execute("INSERT INTO concurrent_inserts VALUES (3)", ()),
            tx.execute("INSERT INTO concurrent_inserts VALUES (4)", ())
        );
        assert_eq!(a?, Some(1));
        assert!(
            matches!(b, Err(ExecuteError::Request(RequestError::Database(error))) if error.code() == "23505")
        );
        assert!(
            matches!(c, Err(ExecuteError::Request(RequestError::Database(error))) if error.code() == "25P02")
        );
        assert!(matches!(
            tx.commit().await,
            Err(TransactionError::RolledBack)
        ));
        let rows = client
            .query("SELECT value FROM concurrent_inserts ORDER BY value", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_eq!(rows, [1, 2]);
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn pool_return_cleans_session_before_reuse() -> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut config = config();
        config.startup.application_name = Some("pool-test".into());
        let pool = config.pool_smol(NonZeroUsize::MIN);
        let lease = pool.acquire().await?;
        let pids = lease
            .query("SELECT pg_backend_pid()", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        let pid = pids[0];
        lease
            .execute("CREATE TEMP TABLE pool_temp (value int4)", ())
            .await?;
        lease.execute("SET application_name = 'dirty'", ()).await?;
        lease.execute("SELECT pg_advisory_lock(712345)", ()).await?;
        let statement = lease.prepare::<()>("SELECT 1::int4").await?;
        drop(lease);
        let lease = timeout(Duration::from_secs(5), pool.acquire())
            .await
            .unwrap()?;
        let rows = lease
            .query(
                "SELECT pg_backend_pid(), current_setting('application_name'), to_regclass('pg_temp.pool_temp') IS NULL, NOT EXISTS (SELECT 1 FROM pg_prepared_statements), NOT EXISTS (SELECT 1 FROM pg_locks WHERE pid = pg_backend_pid() AND locktype = 'advisory')",
                (),
            )
            .decode_with(|row| {
                Ok((
                    row.try_get::<i32>(0)?,
                    row.try_get::<String>(1)?,
                    [row.try_get::<bool>(2)?, row.try_get::<bool>(3)?, row.try_get::<bool>(4)?],
                ))
            })
            .collect_all()
            .await?;
        let (reused_pid, application_name, clean) = &rows[0];
        assert_eq!(*reused_pid, pid);
        assert_eq!(application_name, "pool-test");
        assert_eq!(*clean, [true; 3]);
        assert!(matches!(
            lease.execute_prepared(&statement, ()).await,
            Err(ExecuteError::Submission(SubmitError::StatementOutsideLease))
        ));
        Ok(())
    })
}

#[test]
#[ignore = "requires a PostgreSQL fixture with the fixture_latin1 database"]
fn a_latin1_database_uses_utf8_and_the_pool_replaces_a_session_that_switches_encoding()
-> Result<(), Box<dyn std::error::Error>> {
    block_on(async {
        let mut config = config();
        config.startup.database = "fixture_latin1".into();
        let pool = config.pool_smol(NonZeroUsize::MIN);
        let lease = pool.acquire().await?;
        let rows = lease
            .query(
                "SELECT pg_backend_pid(), current_setting('server_encoding'), current_setting('client_encoding'), 'é' AS \"café\"",
                (),
            )
            .decode_with(|row| {
                assert_eq!(row.columns()[3].name(), "café");
                Ok((
                    row.try_get::<i32>(0)?,
                    row.try_get::<String>(1)?,
                    row.try_get::<String>(2)?,
                    row.try_get::<String>(3)?,
                ))
            })
            .collect_all()
            .await?;
        let (old_pid, server_encoding, client_encoding, text) = &rows[0];
        assert_eq!(server_encoding, "LATIN1");
        assert_eq!(client_encoding, "UTF8");
        assert_eq!(text, "é");

        let result = lease.execute("SET client_encoding TO 'LATIN1'", ()).await;
        assert!(matches!(
            result,
            Err(ExecuteError::Request(RequestError::OutcomeUnknown(_)))
        ));
        drop(lease);

        let fresh = timeout(Duration::from_secs(5), pool.acquire())
            .await
            .unwrap()?;
        let rows = fresh
            .query("SELECT pg_backend_pid()", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .collect_all()
            .await?;
        assert_ne!(rows[0], *old_pid);
        Ok(())
    })
}

fn connect_blocking() -> Result<blocking::Client<TcpStream>, Box<dyn std::error::Error>> {
    let socket = TcpStream::connect(("127.0.0.1", fixture_port()))?;
    Ok(startup_config().connect_blocking_on(socket)?)
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn a_blocking_client_can_reuse_a_statement_after_dropping_or_discarding_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let mut client = connect_blocking()?;
    let statement = client.prepare::<(Int4,)>("SELECT generate_series(1, $1)")?;

    let mut rows = client
        .query_prepared(&statement, (10000,))
        .decode_as::<(Int4,)>()
        .submit()?;
    assert_eq!(rows.next().transpose()?, Some((1,)));
    drop(rows);

    let mut rows = client
        .query_prepared(&statement, (2000,))
        .decode_with(|row| row.try_get::<String>(0))
        .submit()?;
    assert!(
        matches!(rows.next(), Some(Err(QueryError::Decode(error))) if error.kind() == DecodeErrorKind::TypeMismatch)
    );
    assert!(rows.next().is_none());
    assert_eq!(rows.discard()?, Some(2000));

    let mut rows = client
        .query_prepared(&statement, (3,))
        .decode_with(|row| row.try_get::<i32>(0))
        .submit()?;
    assert_eq!(rows.by_ref().collect::<Result<Vec<_>, _>>()?, [1, 2, 3]);
    assert_eq!(rows.rows_affected(), Some(3));
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn a_blocking_client_can_roll_back_a_failed_sql_transaction_and_continue_querying()
-> Result<(), Box<dyn std::error::Error>> {
    let mut client = connect_blocking()?;
    client.execute("BEGIN", ())?;
    let statement = client.prepare::<()>("SELECT 42::int4, NULL::text")?;
    let rows = client
        .query_prepared(&statement, ())
        .decode_as::<(Int4,)>()
        .collect_all()?;
    assert_eq!(rows, [(42,)]);
    drop(statement);

    let error = client.execute("SELECT 1 / 0", ());
    assert!(matches!(
        error,
        Err(ExecuteError::Request(RequestError::Database(error))) if error.code() == "22012"
    ));
    let error = client.prepare::<()>("SELECT 1");
    assert!(matches!(
        error,
        Err(PrepareError::Request(RequestError::Database(error))) if error.code() == "25P02"
    ));

    client.execute("ROLLBACK", ())?;
    let rows = client
        .query("SELECT 43::int4, NULL::text", ())
        .decode_as::<(Int4,)>()
        .collect_all()?;
    assert_eq!(rows, [(43,)]);
    Ok(())
}
