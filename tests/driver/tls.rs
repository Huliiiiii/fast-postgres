use std::error::Error as _;
use std::io;
use std::net::Shutdown;

use fast_postgres::{Config, Endpoint, Tls};
use futures_executor::block_on;
use futures_util::io::{AsyncReadExt, AsyncWriteExt};

use super::{DEADLINE, Peer, listener, startup_config, timeout};

#[test]
fn tls_negotiation_exposes_an_io_cause_only_after_the_server_accepts_tls() {
    let tls = rustls::ClientConfig::builder()
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth();
    let tls = std::sync::Arc::new(tls);

    block_on(timeout(DEADLINE, async {
        for response in [b'N', b'?', b'S'] {
            let (address, listener) = listener();
            let config = Config {
                endpoint: Endpoint::Tcp {
                    host: "127.0.0.1".into(),
                    port: address.port(),
                    tls: Some(Tls {
                        server_name: "localhost".into(),
                        config: tls.clone(),
                    }),
                },
                startup: startup_config(),
            };
            let client = async {
                let Err(error) = config.connect_smol().await else {
                    panic!("connected after SSLRequest response {response:?}");
                };
                if response == b'S' {
                    let cause = error
                        .source()
                        .and_then(|source| source.downcast_ref::<io::Error>())
                        .expect("closing the connection during the TLS handshake must expose EOF");
                    assert_eq!(cause.kind(), io::ErrorKind::UnexpectedEof);
                } else {
                    assert!(
                        !error
                            .source()
                            .is_some_and(|source| source.is::<io::Error>()),
                        "SSLRequest response {response:?}"
                    );
                }
            };
            let server = async {
                let (socket, _) = listener.accept().await.unwrap();
                let mut peer = Peer(socket);
                assert_eq!(peer.read_body().await, b"\x04\xd2\x16\x2f");
                peer.0.write_all(&[response]).await.unwrap();
                if response == b'S' {
                    peer.0.read_exact(&mut [0]).await.unwrap();
                    peer.0.get_ref().shutdown(Shutdown::Write).unwrap();
                } else {
                    peer.expect_closed().await;
                }
            };
            futures_util::join!(client, server);
        }
    }))
    .expect("the client did not reject the SSLRequest response");
}

#[test]
fn an_invalid_tls_server_name_preserves_its_configuration_error_cause() {
    let tls = rustls::ClientConfig::builder()
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth();
    let config = Config {
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port: 0,
            tls: Some(Tls {
                server_name: "invalid server name".into(),
                config: std::sync::Arc::new(tls),
            }),
        },
        startup: startup_config(),
    };
    let Err(error) = block_on(config.connect_smol()) else {
        panic!("expected a configuration error for an invalid TLS server name");
    };
    assert!(
        error
            .source()
            .is_some_and(|source| source.is::<rustls::pki_types::InvalidDnsNameError>())
    );
}
