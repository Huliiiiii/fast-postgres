mod fixtures;
#[cfg(feature = "tokio")]
#[path = "fixtures/transport.rs"]
mod transport;

use std::net::TcpStream;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::thread;

use async_io::{Async, Timer};
#[cfg(feature = "tokio")]
use fast_postgres::Config;
use fast_postgres::Pool;
use futures_executor::block_on;
use futures_util::TryStreamExt;

use fixtures::{fixture_port, startup_config};

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn host_driven_connections_roll_back_and_return_to_the_pool() {
    let address = ([127, 0, 0, 1], fixture_port());
    let config = startup_config();
    let drivers = Arc::new(Mutex::new(Vec::new()));
    let driver_threads = Arc::clone(&drivers);
    let pool = Pool::with_connector(NonZeroUsize::MIN, move || {
        let config = config.clone();
        let threads = Arc::clone(&driver_threads);
        async move {
            let io = Async::<TcpStream>::connect(address).await?;
            let (client, driver) = config
                .connect_on(io, |deadline| async move {
                    Timer::at(deadline).await;
                })
                .await?;
            threads
                .lock()
                .unwrap()
                .push(thread::spawn(move || block_on(driver)));
            Ok(client)
        }
    });

    block_on(async {
        let mut lease = pool.acquire().await.unwrap();
        let pids = lease
            .query::<()>("SELECT pg_backend_pid()", ())
            .decode_with(|row| row.try_get::<i32>(0))
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        let pid = pids[0];
        lease
            .execute::<()>("CREATE TEMP TABLE runtime_test (id int4)", ())
            .await
            .unwrap();
        let tx = lease.transaction().await.unwrap();
        tx.execute::<()>("INSERT INTO runtime_test VALUES (1)", ())
            .await
            .unwrap();
        drop(tx);

        let rows = lease
            .query::<()>("SELECT count(*) FROM runtime_test", ())
            .decode_with(|row| row.try_get::<i64>(0))
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(rows, [0]);
        drop(lease);

        let lease = pool.acquire().await.unwrap();
        let rows = lease
            .query::<()>(
                "SELECT pg_backend_pid(), to_regclass('pg_temp.runtime_test') IS NULL",
                (),
            )
            .decode_with(|row| Ok((row.try_get::<i32>(0)?, row.try_get::<bool>(1)?)))
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(rows, [(pid, true)]);
    });

    drop(pool);
    for driver in std::mem::take(&mut *drivers.lock().unwrap()) {
        driver.join().unwrap();
    }
}

#[cfg(feature = "tokio")]
fn assert_tokio_transport(
    config: Config,
    expected: (bool, bool),
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let client = config.connect_tokio().await?;
            let rows = client
                .query::<()>(
                    "SELECT inet_client_addr() IS NULL, ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
                    (),
                )
                .decode_with(|row| Ok((row.try_get::<bool>(0)?, row.try_get::<bool>(1)?)))
                .await?
                .try_collect::<Vec<_>>()
                .await?;
            assert_eq!(rows, [expected]);
            Ok(())
        })
        .await?
    })
}

#[cfg(feature = "tokio")]
#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn tokio_connections_run_queries_over_tcp_and_unix_sockets()
-> Result<(), Box<dyn std::error::Error>> {
    assert_tokio_transport(transport::config(), (false, false))?;
    #[cfg(unix)]
    if let Some(config) = transport::unix_config() {
        assert_tokio_transport(config, (true, false))?;
    }
    Ok(())
}

#[cfg(feature = "tokio")]
#[test]
#[ignore = "requires a PostgreSQL fixture with TLS enabled"]
fn tokio_connections_run_queries_over_tls() -> Result<(), Box<dyn std::error::Error>> {
    let ca = std::env::var_os("FAST_POSTGRES_TEST_CA_DER")
        .expect("set FAST_POSTGRES_TEST_CA_DER to the PostgreSQL fixture's CA certificate");
    assert_tokio_transport(transport::tls_config(ca)?, (false, true))
}
