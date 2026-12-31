use fast_postgres::{Config, Endpoint};

use crate::fixtures::{fixture_port, startup_config};

pub fn config() -> Config {
    Config {
        connect_timeout: None,
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port: fixture_port(),
            tls: None,
        },
        startup: startup_config(),
    }
}

#[cfg(unix)]
pub fn unix_config() -> Option<Config> {
    let directory = std::env::var_os("FAST_POSTGRES_TEST_UNIX")?;
    Some(Config {
        connect_timeout: None,
        endpoint: Endpoint::Unix {
            directory: directory.into(),
            port: fixture_port(),
        },
        startup: startup_config(),
    })
}

#[cfg(feature = "tls")]
pub fn tls_config(ca: impl AsRef<std::path::Path>) -> Result<Config, Box<dyn std::error::Error>> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(rustls::pki_types::CertificateDer::from(std::fs::read(ca)?))?;
    let tls = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Config {
        connect_timeout: None,
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port: fixture_port(),
            tls: Some(fast_postgres::Tls {
                channel_binding: fast_postgres::ChannelBinding::Prefer,
                server_name: "localhost".try_into()?,
                config: tls.into(),
            }),
        },
        startup: startup_config(),
    })
}
