use std::error::Error as _;
use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;

use async_io::Async;
use fast_postgres::{ChannelBinding, Config, ConnectError, Endpoint, Tls};
use futures_executor::block_on;
use futures_rustls::{TlsAcceptor, server::TlsStream};
use futures_util::io::{AsyncReadExt, AsyncWriteExt};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};

use super::{DEADLINE, Peer, listener, startup_config, timeout};

const IDENTITY: &[u8] = include_bytes!("tls/localhost.pem");

fn tls_config(port: u16, channel_binding: ChannelBinding) -> Config {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(IDENTITY).unwrap())
        .unwrap();
    let tls = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Config {
        connect_timeout: None,
        endpoint: Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
            tls: Some(Tls {
                channel_binding,
                server_name: "localhost".try_into().unwrap(),
                config: std::sync::Arc::new(tls),
            }),
        },
        startup: startup_config(),
    }
}

#[test]
fn tls_negotiation_exposes_an_io_cause_only_after_the_server_accepts_tls() {
    block_on(timeout(DEADLINE, async {
        for response in [b'N', b'?', b'S'] {
            let (address, listener) = listener();
            let config = tls_config(address.port(), ChannelBinding::Prefer);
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

fn authentication_error(
    policy: ChannelBinding,
    server: impl AsyncFnOnce(Peer<TlsStream<Async<TcpStream>>>),
) -> ConnectError {
    let (address, listener) = listener();
    let mut config = tls_config(address.port(), policy);
    config.startup.password = Some("password".into());

    let cert = CertificateDer::from_pem_slice(IDENTITY).unwrap();
    let key = PrivateKeyDer::from_pem_slice(IDENTITY).unwrap();
    let tls = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(tls));
    block_on(timeout(DEADLINE, async {
        let (result, ()) = futures_util::join!(config.connect_smol(), async {
            let (socket, _) = listener.accept().await.unwrap();
            let mut peer = Peer(socket);
            assert_eq!(peer.read_body().await, b"\x04\xd2\x16\x2f");
            peer.0.write_all(b"S").await.unwrap();
            let mut peer = Peer(acceptor.accept(peer.0).await.unwrap());
            peer.read_body().await;
            server(peer).await;
        });
        result
            .err()
            .expect("the server never completed authentication")
    }))
    .expect("TLS authentication timed out")
}

#[test]
fn scram_plus_binds_to_the_sha384_digest_of_the_server_certificate() {
    const EXPECTED_BINDING: &[u8] = b"c=cD10bHMtc2VydmVyLWVuZC1wb2ludCwsASi9kpDy+T3MnVwVhDdoJA3mdc2CwjQ/oNxTzjNGkdevxn6KmXFG2ltxfRAw4jFx";
    for offer in [
        &b"\0\0\0\x0aSCRAM-SHA-256\0SCRAM-SHA-256-PLUS\0\0"[..],
        b"\0\0\0\x0aSCRAM-SHA-256-PLUS\0\0",
    ] {
        authentication_error(ChannelBinding::Prefer, async |mut peer| {
            peer.send(b'R', offer).await;
            let initial = peer.sasl_initial_response("SCRAM-SHA-256-PLUS").await;
            let nonce = initial
                .strip_prefix("p=tls-server-end-point,,n=,r=")
                .unwrap();
            let challenge = format!("\0\0\0\x0br={nonce}server,s=YQ==,i=1");
            peer.send(b'R', challenge.as_bytes()).await;
            let response = peer.read(b'p').await;
            assert_eq!(
                response.split(|&b| b == b',').next().unwrap(),
                EXPECTED_BINDING
            );
        });
    }
}

#[test]
fn plain_scram_distinguishes_disabled_binding_from_an_unsupported_server() {
    for (policy, offer, flag) in [
        (
            ChannelBinding::Disable,
            &b"\0\0\0\x0aSCRAM-SHA-256\0SCRAM-SHA-256-PLUS\0\0"[..],
            "n,,",
        ),
        (
            ChannelBinding::Prefer,
            b"\0\0\0\x0aSCRAM-SHA-256\0\0",
            "y,,",
        ),
    ] {
        authentication_error(policy, async |mut peer| {
            peer.send(b'R', offer).await;
            let initial = peer.sasl_initial_response("SCRAM-SHA-256").await;
            assert!(initial.starts_with(flag));
        });
    }
}

#[test]
fn required_binding_rejects_skipped_authentication_and_unbound_passwords() {
    for challenge in [
        &b"\0\0\0\0"[..],
        b"\0\0\0\x03",
        b"\0\0\0\x05salt",
        b"\0\0\0\x0aSCRAM-SHA-256\0\0",
    ] {
        let error = authentication_error(ChannelBinding::Require, async |mut peer| {
            peer.send(b'R', challenge).await;
            peer.0.flush().await.unwrap();
        });
        assert!(error.source().is_none());
    }
}
