use std::error::Error as _;
use std::net::TcpStream;
use std::{io, thread};

use async_io::Async;
use asyncband::oneshot;
use bytes::{BufMut, BytesMut};
use fast_postgres::error::{ExecuteError, ProtocolError, RequestError};
use fast_postgres::postgres_types::Type;
use fast_postgres::{ConnectError, StartupConfig};
use futures_executor::block_on;
use futures_util::io::AsyncWriteExt;
use futures_util::stream::StreamExt;

use super::{
    DEADLINE, Peer, append_backend_frame, connect, listener, run_with_drivers, run_with_peer,
    startup_config, timeout,
};

#[test]
fn a_startup_encoding_failure_preserves_the_encoding_cause() {
    let config = StartupConfig {
        user: "user\0".into(),
        ..startup_config()
    };
    let io = futures_util::io::Cursor::new(Vec::new());
    let Err(error) = block_on(config.connect_on(io, |_| async {})) else {
        panic!("expected an encoding error before writing the startup message");
    };
    let cause = error
        .source()
        .and_then(|source| source.downcast_ref::<io::Error>())
        .expect("the startup message encoder must expose its invalid input error");
    assert_eq!(cause.kind(), io::ErrorKind::InvalidInput);
}

#[cfg(feature = "smol")]
#[test]
fn startup_times_out_if_the_server_never_sends_ready_for_query() {
    let (address, listener) = listener();
    let mut config = fast_postgres::Config::from_url(&format!(
        "postgres://user@{address}/database?sslmode=disable"
    ))
    .unwrap();
    let limit = std::time::Duration::from_millis(100);
    config.connect_timeout = Some(limit);

    block_on(timeout(DEADLINE, async {
        let server = async {
            let mut peer = Peer::accept_startup(&listener).await;
            peer.authentication_ok().await;
            peer.expect_closed().await;
        };
        let started = std::time::Instant::now();
        let (result, ()) = futures_util::join!(config.connect_smol(), server);
        let error = result.err().expect("the server never sent ReadyForQuery");
        assert!(started.elapsed() >= limit);
        assert!(error.source().is_none());
    }))
    .expect("startup did not time out");
}

#[test]
fn startup_preserves_the_read_error_when_the_peer_closes_the_connection() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let Err(error) = connect(address, &driver_tx).await else {
                panic!("expected a startup I/O error after the peer closed its socket");
            };
            let cause = error
                .source()
                .and_then(|source| source.downcast_ref::<io::Error>())
                .expect("early socket closure must expose the startup read's I/O error");
            assert_eq!(cause.kind(), io::ErrorKind::UnexpectedEof);
        };
        let server = async {
            let _peer = Peer::accept_startup(&listener).await;
        };
        futures_util::join!(client, server);
    })
    .expect("startup did not report EOF");
}

#[test]
fn startup_reports_a_missing_password_as_a_local_error() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let Err(error) = connect(address, &driver_tx).await else {
                panic!("connected without a required password");
            };
            assert!(error.as_database_error().is_none());
        };
        let server = async {
            let mut peer = Peer::accept_startup(&listener).await;
            peer.send(b'R', b"\0\0\0\x03").await;
            peer.expect_closed().await;
        };
        futures_util::join!(client, server);
    })
    .expect("startup should reject a password request without credentials");
}

#[test]
fn startup_reports_a_database_error_when_the_response_exceeds_one_mebibyte() {
    let body = format!("VFATAL\0C28P01\0M{}\0\0", "x".repeat(1024 * 1024));

    for blocking in [false, true] {
        let (address, listener) = listener();
        thread::scope(|scope| {
            scope.spawn(|| {
                block_on(timeout(DEADLINE, async {
                    let mut peer = Peer::accept_startup(&listener).await;
                    peer.send(b'E', body.as_bytes()).await;
                }))
                .expect("the server should send its startup error");
            });

            let config = startup_config();
            let error = if blocking {
                let socket = TcpStream::connect_timeout(&address, DEADLINE).unwrap();
                socket.set_read_timeout(Some(DEADLINE)).unwrap();
                socket.set_write_timeout(Some(DEADLINE)).unwrap();
                config.connect_blocking_on(socket).err()
            } else {
                block_on(timeout(DEADLINE, async {
                    let socket = Async::<TcpStream>::connect(address).await.unwrap();
                    config.connect_on(socket, |_| async {}).await.err()
                }))
                .expect("startup should finish after receiving ErrorResponse")
            }
            .expect("a startup ErrorResponse should reject the connection");

            let database_error = error
                .as_database_error()
                .expect("a startup ErrorResponse should expose a database error");
            assert_eq!(database_error.code(), "28P01");
        });
    }
}

#[test]
fn startup_completes_when_a_notice_larger_than_one_mebibyte_precedes_authentication() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            connect(address, &driver_tx).await.unwrap();
        };
        let server = async {
            let mut peer = Peer::accept_startup(&listener).await;
            let notice = format!("SNOTICE\0C00000\0M{}\0\0", "x".repeat(1024 * 1024));
            let mut response = Vec::new();
            append_backend_frame(&mut response, b'N', notice.as_bytes());
            append_backend_frame(&mut response, b'R', &0u32.to_be_bytes());
            append_backend_frame(&mut response, b'Z', b"I");
            peer.0.write_all(&response).await.unwrap();
        };
        futures_util::join!(client, server);
    })
    .expect("startup should complete after a large notice followed by authentication");
}

#[test]
fn a_query_decodes_utf8_without_a_startup_client_encoding_report() {
    const QUERY: &str = "SELECT '世界'::text";
    const VALUE: &str = "世界";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query(QUERY, ())
                .decode_with(|row| row.try_get::<String>(0))
                .submit()
                .await
                .unwrap();
            assert_eq!(rows.next().await.unwrap().unwrap(), VALUE);
        };
        let server = async {
            let mut peer = Peer::accept_startup(&listener).await;
            peer.authentication_ok().await;
            peer.send(b'S', b"server_encoding\0UTF8\0").await;
            peer.send(b'Z', b"I").await;

            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::TEXT, -1, 1).await;

            let mut row = BytesMut::new();
            row.put_u16(1);
            row.put_i32(i32::try_from(VALUE.len()).unwrap());
            row.extend_from_slice(VALUE.as_bytes());
            peer.send(b'D', &row).await;
            peer.command(b"SELECT 1\0", b"I").await;
        };
        futures_util::join!(client, server);
    })
    .expect("query did not complete without a startup client_encoding report");
}

#[test]
fn an_early_utf8_report_still_requires_authentication() {
    for authenticated in [false, true] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                let result = connect(address, &driver_tx).await;
                assert_eq!(result.is_ok(), authenticated);
            };
            let server = async {
                let mut peer = Peer::accept_startup(&listener).await;
                peer.send(b'S', b"client_encoding\0UTF8\0").await;
                if authenticated {
                    peer.authentication_ok().await;
                }
                peer.send(b'Z', b"I").await;
                if !authenticated {
                    peer.expect_closed().await;
                }
            };
            futures_util::join!(client, server);
        })
        .expect("startup should finish after ReadyForQuery");
    }
}

#[test]
fn startup_distinguishes_a_malformed_ready_message_from_a_non_idle_session() {
    for (body, malformed) in [
        (b"".as_slice(), true),
        (b"II", true),
        (b"?", true),
        (b"T", false),
        (b"E", false),
    ] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                let Err(error) = connect(address, &driver_tx).await else {
                    panic!("connected after invalid ReadyForQuery body {body:?}");
                };
                assert_eq!(
                    error
                        .source()
                        .is_some_and(|source| source.is::<ProtocolError>()),
                    malformed,
                    "ReadyForQuery body {body:?}: {error:?}"
                );
            };
            let server = async {
                let mut peer = Peer::accept_startup(&listener).await;
                peer.authentication_ok().await;
                peer.send(b'Z', body).await;
                peer.expect_closed().await;
            };
            futures_util::join!(client, server);
        })
        .expect("startup did not reject ReadyForQuery");
    }
}

#[test]
fn startup_rejects_an_unsupported_client_encoding() {
    for (authenticated, reported) in [(false, "LATIN1"), (true, "SQL_ASCII")] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                assert!(connect(address, &driver_tx).await.is_err());
            };
            let server = async {
                let mut peer = Peer::accept_startup(&listener).await;
                if authenticated {
                    peer.authentication_ok().await;
                }
                peer.send(b'S', format!("client_encoding\0{reported}\0").as_bytes())
                    .await;
                peer.expect_closed().await;
            };
            futures_util::join!(client, server);
        })
        .unwrap_or_else(|| {
            panic!(
                "startup did not reject client_encoding {reported} (authenticated: {authenticated})"
            )
        });
    }
}

#[test]
fn a_non_utf8_client_encoding_report_closes_an_idle_connection() {
    let (connected_tx, connected_rx) = oneshot::channel();
    let (disconnected_tx, disconnected_rx) = oneshot::channel();

    run_with_peer(
        async |client| {
            connected_tx.send(()).unwrap();
            disconnected_rx.await.unwrap();
            assert!(client.is_closed());
        },
        async |mut peer| {
            connected_rx.await.unwrap();
            peer.send(b'S', b"client_encoding\0LATIN1\0").await;
            peer.expect_closed().await;
            disconnected_tx.send(()).unwrap();
        },
    )
    .expect("idle connection remained open after client_encoding changed");
}

#[test]
fn a_non_utf8_client_encoding_report_leaves_in_flight_outcomes_unknown() {
    run_with_peer(
        async |client| {
            let (set_encoding, update) = futures_util::join!(
                client.execute("SET client_encoding TO 'LATIN1'", ()),
                client.execute("UPDATE items SET value = 1", ()),
            );
            for result in [set_encoding, update] {
                assert!(matches!(
                    result,
                    Err(ExecuteError::Request(RequestError::OutcomeUnknown(_)))
                ));
            }
            assert!(client.is_closed());
        },
        async |mut peer| {
            peer.parse_and_bind(b"SET client_encoding TO 'LATIN1'")
                .await;
            peer.execute_and_sync().await;
            peer.parse_and_bind(b"UPDATE items SET value = 1").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'C', b"SET\0").await;
            peer.send(b'S', b"client_encoding\0LATIN1\0").await;
            peer.expect_closed().await;
        },
    )
    .expect("in-flight requests did not receive the client_encoding failure");
}

fn authenticate(server: impl AsyncFnOnce(Peer)) -> Result<(), ConnectError> {
    let config = StartupConfig {
        user: "md5_user".into(),
        password: Some("password".into()),
        ..startup_config()
    };
    let (address, listener) = listener();
    block_on(timeout(DEADLINE, async {
        let client = async {
            let socket = Async::<TcpStream>::connect(address).await?;
            config.connect_on(socket, |_| async {}).await.map(|_| ())
        };
        let (result, ()) = futures_util::join!(client, async {
            server(Peer::accept_startup(&listener).await).await;
        });
        result
    }))
    .expect("authentication timed out")
}

fn reject_scram_message(tag: u8, body: &[u8]) -> ConnectError {
    authenticate(async |mut peer| {
        peer.send(b'R', b"\0\0\0\x0aSCRAM-SHA-256\0SCRAM-SHA-256-PLUS\0\0")
            .await;
        let initial = peer.sasl_initial_response("SCRAM-SHA-256").await;
        assert!(initial.starts_with("n,,"));
        peer.send(tag, body).await;
    })
    .unwrap_err()
}

#[test]
fn scram_rejects_unusable_mechanisms_without_sending_credentials() {
    for offer in [
        &b"\0\0\0\x0aSCRAM-SHA-256-PLUS\0\0"[..],
        b"\0\0\0\x0aOTHER\0\0",
    ] {
        let error = authenticate(async |mut peer| {
            peer.send(b'R', offer).await;
            peer.expect_closed().await;
        })
        .unwrap_err();
        assert!(error.source().is_none());
    }
}

#[test]
fn scram_start_distinguishes_malformed_authentication_from_wrong_phase() {
    for body in [&b"\0\0\0"[..], b"\0\0\0\x05\x2a\x3d\x8f"] {
        let error = reject_scram_message(b'R', body);
        assert!(
            error
                .source()
                .is_some_and(|cause| cause.is::<ProtocolError>())
        );
    }
    for (tag, body) in [(b'R', &b"\0\0\0\x05\x2a\x3d\x8f\xe0"[..]), (b'Z', b"I")] {
        assert!(reject_scram_message(tag, body).source().is_none());
    }
}

#[test]
fn invalid_scram_challenge_retains_the_authentication_cause() {
    let error = reject_scram_message(b'R', b"\0\0\0\x0b\xff");
    let cause = error
        .source()
        .and_then(|source| source.downcast_ref::<io::Error>())
        .unwrap();
    assert_eq!(cause.kind(), io::ErrorKind::InvalidInput);
    assert!(cause.get_ref().unwrap().is::<std::str::Utf8Error>());
}

#[test]
fn password_authentication_sends_the_requested_response_and_waits_for_ready() {
    let cases: [(&[u8], &[u8]); 2] = [
        (b"\0\0\0\x03", b"password\0"),
        // MD5 vector from postgres-protocol's authentication tests.
        (
            b"\0\0\0\x05\x2a\x3d\x8f\xe0",
            b"md562af4dd09bbb41884907a838a3233294\0",
        ),
    ];
    for (challenge, expected) in cases {
        for authenticated in [false, true] {
            let result = authenticate(async |mut peer| {
                peer.send(b'R', challenge).await;
                assert_eq!(peer.read(b'p').await, expected);
                if authenticated {
                    peer.authentication_ok().await;
                }
                peer.send(b'Z', b"I").await;
            });
            if authenticated {
                result.unwrap();
            } else {
                assert!(result.unwrap_err().source().is_none());
            }
        }
    }
}
