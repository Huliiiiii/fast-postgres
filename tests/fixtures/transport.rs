#[cfg(feature = "tls")]
use rustls::pki_types::{CertificateDer, pem::PemObject};
use tinypg::{Config, Endpoint};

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
pub fn unix_config() -> Config {
    let directory = std::env::var_os("TINYPG_TEST_UNIX").expect("TINYPG_TEST_UNIX is required");
    Config {
        connect_timeout: None,
        endpoint: Endpoint::Unix {
            directory: directory.into(),
            port: fixture_port(),
        },
        startup: startup_config(),
    }
}

#[cfg(feature = "tls")]
pub const CA_CERT: &str = "tests/fixtures/tls/ca.crt";

#[cfg(feature = "tls")]
pub fn tls_config() -> Result<Config, Box<dyn std::error::Error>> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(CA_CERT)?)?;
    let tls = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Config {
        connect_timeout: None,
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port: fixture_port(),
            tls: Some(tinypg::Tls {
                channel_binding: tinypg::ChannelBinding::Prefer,
                server_name: "localhost".try_into()?,
                config: tls.into(),
            }),
        },
        startup: startup_config(),
    })
}
