use std::net::TcpStream;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::thread;

use async_io::{Async, Timer};
#[cfg(feature = "tokio")]
use fast_postgres::{Config, Endpoint, Tls};
use fast_postgres::{Pool, StartupConfig};
use futures_executor::block_on;
use futures_util::TryStreamExt;

fn startup_config() -> StartupConfig {
    StartupConfig {
        user: "fixture_user".into(),
        database: "fixture_db".into(),
        password: None,
    }
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn host_driven_connections_roll_back_and_return_to_the_pool() {
    let port = std::env::var("FAST_POSTGRES_TEST_PORT")
        .expect("set FAST_POSTGRES_TEST_PORT to the PostgreSQL fixture")
        .parse()
        .unwrap();
    let address = ([127, 0, 0, 1], port);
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
fn fixture_tls_config() -> Result<Arc<rustls::ClientConfig>, Box<dyn std::error::Error>> {
    use rustls::pki_types::CertificateDer;
    use rustls::{ClientConfig, RootCertStore};

    let ca = std::env::var_os("FAST_POSTGRES_TEST_CA_DER")
        .expect("set FAST_POSTGRES_TEST_CA_DER to the PostgreSQL fixture's CA certificate");
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(std::fs::read(ca)?))?;
    let tls = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(tls))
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
    let port = std::env::var("FAST_POSTGRES_TEST_PORT")?.parse()?;
    let config = Config {
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
            tls: None,
        },
        startup: startup_config(),
    };
    assert_tokio_transport(config, (false, false))?;
    #[cfg(unix)]
    if let Some(dir) = std::env::var_os("FAST_POSTGRES_TEST_UNIX") {
        let config = Config {
            endpoint: Endpoint::Unix {
                directory: dir.into(),
                port,
            },
            startup: startup_config(),
        };
        assert_tokio_transport(config, (true, false))?;
    }
    Ok(())
}

#[cfg(feature = "tokio")]
#[test]
#[ignore = "requires a PostgreSQL fixture with TLS enabled"]
fn tokio_connections_run_queries_over_tls() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("FAST_POSTGRES_TEST_PORT")?.parse()?;
    let config = Config {
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
            tls: Some(Tls {
                server_name: "localhost".into(),
                config: fixture_tls_config()?,
            }),
        },
        startup: startup_config(),
    };
    assert_tokio_transport(config, (false, true))
}
