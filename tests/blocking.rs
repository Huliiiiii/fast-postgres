#![cfg(feature = "blocking")]

#[path = "fixtures/blocking.rs"]
mod blocking;
mod fixtures;
#[path = "fixtures/transport.rs"]
mod transport;

use std::error::Error;
use std::time::Duration;

use tinypg::TransactionError;
use tinypg::error::{DispatchFailure, RequestError};
use tinypg::params::Int4;

#[test]
fn blocking_connect_times_out_while_waiting_for_startup() {
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let mut config =
        tinypg::Config::from_url(&format!("postgres://app@{address}/db?sslmode=disable")).unwrap();
    config.connect_timeout = Some(Duration::from_millis(100));

    let (result_tx, result_rx) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || {
            let _ = result_tx.send(config.connect_blocking().err());
        });
        let result = result_rx.recv_timeout(Duration::from_secs(5));
        drop(listener);
        let error = result
            .expect("startup should time out even if the server never replies")
            .expect("startup requires a server response");
        assert!(error.source().is_none());
    });
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn connect_timeout_does_not_limit_queries() -> Result<(), Box<dyn Error>> {
    let mut config = transport::config();
    config.connect_timeout = Some(Duration::from_secs(1));
    let mut client = config.connect_blocking()?;
    client.execute("SELECT pg_sleep(1.1)", ())?;
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn managed_begin_rejects_an_open_sql_transaction() -> Result<(), Box<dyn Error>> {
    let mut client = blocking::connect()?;
    client.execute("BEGIN", ())?;
    assert!(matches!(
        client.transaction(),
        Err(RequestError::NotDispatched(
            DispatchFailure::UnmanagedTransactionOpen
        ))
    ));
    client.execute("ROLLBACK", ())?;
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn transactions_and_savepoints_preserve_only_committed_changes() -> Result<(), Box<dyn Error>> {
    let mut client = blocking::connect()?;
    client.execute("CREATE TEMP TABLE values_test (id int4)", ())?;
    let mut tx = client.transaction()?;
    let insert = tx.prepare::<(Int4,)>("INSERT INTO values_test VALUES ($1)")?;
    tx.execute_prepared(&insert, (1,))?;
    let mut child = tx.transaction()?;
    child.execute_prepared(&insert, (2,))?;
    child.rollback()?;
    let mut child = tx.transaction()?;
    child.execute_prepared(&insert, (3,))?;
    child.commit()?;

    let select = tx.prepare::<()>("SELECT id FROM values_test ORDER BY id")?;
    tx.commit()?;

    let mut tx = client.transaction()?;
    tx.execute_prepared(&insert, (4,))?;
    tx.rollback()?;

    let mut tx = client.transaction()?;
    tx.execute("DELETE FROM values_test", ())?;
    drop(tx);

    let mut tx = client.transaction()?;
    let rows = tx
        .query_prepared(&select, ())
        .decode_as::<(Int4,)>()
        .collect_all()?;
    assert_eq!(rows, [(1,), (3,)]);
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn savepoint_drop_releases_locks_and_clears_the_timeout() -> Result<(), Box<dyn Error>> {
    let mut client = transport::config().connect_blocking()?;
    let mut observer = transport::config().connect_blocking()?;
    let mut tx = client.transaction()?;
    let (pid,) = tx
        .query("SELECT pg_backend_pid()", ())
        .decode_as::<(Int4,)>()
        .optional()?
        .unwrap();
    let mut child = tx.transaction()?;
    child.execute("SELECT pg_advisory_xact_lock(1, $1)", (pid,))?;
    drop(child);

    let released = observer
        .query("SELECT pg_try_advisory_xact_lock(1, $1)", (pid,))
        .decode_as::<(bool,)>()
        .optional()?;
    assert_eq!(released, Some((true,)));
    tx.execute("SELECT pg_sleep(5.5)", ())?;
    tx.commit()?;
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn failed_savepoint_commit_leaves_the_parent_committable() -> Result<(), Box<dyn Error>> {
    let mut client = transport::config().connect_blocking()?;
    let mut tx = client.transaction()?;
    let mut child = tx.transaction()?;
    let error = child.execute("SELECT 1 / 0", ()).unwrap_err();
    assert_eq!(error.as_database_error().unwrap().code(), "22012");
    assert!(matches!(
        child.commit(),
        Err(TransactionError::Request(RequestError::NotDispatched(
            DispatchFailure::RollbackOnly
        )))
    ));
    tx.commit()?;
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn transaction_drop_closes_the_connection_if_unread_rows_stall() -> Result<(), Box<dyn Error>> {
    let config = transport::config();
    let mut client = config.connect_blocking()?;
    let mut blocker = config.connect_blocking()?;
    let (pid,) = client
        .query("SELECT pg_backend_pid()", ())
        .decode_as::<(Int4,)>()
        .optional()?
        .unwrap();
    blocker.execute("SELECT pg_advisory_lock(2, $1)", (pid,))?;
    let mut tx = client.transaction()?;
    tx.execute("SET LOCAL lock_timeout = '15s'", ())?;
    let mut rows = tx
        .query(
            "SELECT n, repeat('x', 256), CASE WHEN n = 1000 THEN pg_advisory_xact_lock(2, $1) END
             FROM generate_series(1, 1000) n",
            (pid,),
        )
        .decode_as::<(Int4,)>()
        .submit()?;
    assert_eq!(rows.next().transpose()?, Some((1,)));
    drop(rows);
    let started = std::time::Instant::now();
    drop(tx);
    assert!(client.is_closed());
    assert!((Duration::from_secs(4)..Duration::from_secs(12)).contains(&started.elapsed()));
    Ok(())
}

#[cfg(unix)]
#[test]
#[ignore = "requires a PostgreSQL fixture with a Unix socket"]
fn unix_endpoint_connects_over_a_local_socket() -> Result<(), Box<dyn Error>> {
    let mut config = transport::unix_config();
    config.connect_timeout = Some(Duration::from_secs(5));
    let mut client = config.connect_blocking()?;
    let local = client
        .query("SELECT inet_client_addr() IS NULL", ())
        .decode_as::<(bool,)>()
        .optional()?;
    assert_eq!(local, Some((true,)));
    Ok(())
}

#[cfg(feature = "tls")]
#[test]
#[ignore = "requires a PostgreSQL fixture with TLS and SCRAM"]
fn required_channel_binding_accepts_scram_plus_and_rejects_trust() -> Result<(), Box<dyn Error>> {
    let mut config = transport::tls_config()?;
    let tinypg::Endpoint::Tcp { tls: Some(tls), .. } = &mut config.endpoint else {
        panic!("the TLS fixture requires a secured TCP endpoint");
    };
    tls.channel_binding = tinypg::ChannelBinding::Require;
    let Err(error) = config.connect_blocking() else {
        panic!("trust authentication cannot satisfy required channel binding");
    };
    assert!(error.source().is_none());

    let ca = transport::CA_CERT;
    let config = tinypg::Config::from_url(&format!(
        "postgres://fixture_scram:fixture-password@127.0.0.1:{}/fixture_db?sslrootcert={ca}&channel_binding=require&connect_timeout=5",
        fixtures::fixture_port(),
    ))?;
    let mut client = config.connect_blocking()?;
    let ssl = client
        .query(
            "SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
            (),
        )
        .decode_as::<(bool,)>()
        .optional()?;
    assert_eq!(ssl, Some((true,)));
    Ok(())
}
