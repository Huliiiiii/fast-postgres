use std::cell::Cell;
use std::error::Error as _;
use std::future::Future;
use std::io;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::num::{NonZeroU32, NonZeroUsize};
use std::ops::AsyncFnOnce;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use async_io::{Async, Timer};
use asyncband::mpsc::{self, UnboundedSender};
use asyncband::oneshot;
use bytes::{Buf, BufMut, BytesMut};
use fast_postgres::error::{
    DatabaseError, DispatchFailure, ExecuteError, ProtocolError, RequestError, SubmitError,
};
use fast_postgres::params::{Int4, Nullable, ParameterType, Text};
use fast_postgres::postgres_types::{Format, IsNull, Kind, Type, WasNull, WrongType};
use fast_postgres::{
    Client, ConnectError, DecodeError, DecodeErrorKind, Driver, Pool, PrepareError, QueryError,
    StartupConfig, TransactionError, blocking,
};
#[cfg(feature = "smol")]
use fast_postgres::{Config, Endpoint, Tls};
use futures_executor::block_on;
use futures_util::FutureExt;
use futures_util::future::{Either, select};
use futures_util::io::{AsyncReadExt, AsyncWriteExt};
use futures_util::stream::{StreamExt, unfold};

const DEADLINE: Duration = Duration::from_secs(5);

async fn or<T>(first: impl Future<Output = T>, second: impl Future<Output = T>) -> T {
    match select(pin!(first), pin!(second)).await {
        Either::Left((output, _)) | Either::Right((output, _)) => output,
    }
}

async fn timeout<T>(duration: Duration, future: impl Future<Output = T>) -> Option<T> {
    or(async { Some(future.await) }, async {
        Timer::after(duration).await;
        None
    })
    .await
}

fn run_with_drivers(test: impl AsyncFnOnce(UnboundedSender<Driver>)) -> Option<()> {
    let (driver_tx, driver_rx) = mpsc::unbounded();
    let drive_connections = unfold(driver_rx, |mut driver_rx| async {
        driver_rx
            .recv()
            .await
            .ok()
            .map(|driver| (driver, driver_rx))
    })
    .for_each_concurrent(None, |driver| driver);

    block_on(timeout(DEADLINE, async {
        futures_util::join!(test(driver_tx), drive_connections);
    }))
}

fn listener() -> (SocketAddr, Async<TcpListener>) {
    let listener = Async::<TcpListener>::bind(([127, 0, 0, 1], 0)).unwrap();
    (listener.get_ref().local_addr().unwrap(), listener)
}

fn startup_config() -> StartupConfig {
    StartupConfig {
        user: "user".into(),
        database: "database".into(),
        password: None,
    }
}

async fn connect(
    address: SocketAddr,
    driver_tx: &UnboundedSender<Driver>,
) -> Result<Client, ConnectError> {
    let socket = Async::<TcpStream>::connect(address).await?;
    socket.get_ref().set_nodelay(true)?;
    let (client, driver) = startup_config()
        .connect_on(socket, |deadline| async move {
            Timer::at(deadline).await;
        })
        .await?;
    assert!(driver_tx.send(driver).is_ok(), "driver receiver closed");
    Ok(client)
}

fn single_connection_pool(address: SocketAddr, driver_tx: UnboundedSender<Driver>) -> Pool {
    Pool::with_connector(NonZeroUsize::MIN, move || {
        let driver_tx = driver_tx.clone();
        async move { connect(address, &driver_tx).await }
    })
}

fn connect_blocking(address: SocketAddr) -> blocking::Client<TcpStream> {
    let socket = TcpStream::connect_timeout(&address, DEADLINE).unwrap();
    socket.set_read_timeout(Some(DEADLINE)).unwrap();
    socket.set_write_timeout(Some(DEADLINE)).unwrap();
    socket.set_nodelay(true).unwrap();
    startup_config().connect_blocking_on(socket).unwrap()
}

fn append_backend_frame(frame: &mut Vec<u8>, tag: u8, body: &[u8]) {
    frame.push(tag);
    frame.extend_from_slice(&(4 + u32::try_from(body.len()).unwrap()).to_be_bytes());
    frame.extend_from_slice(body);
}

fn int4_row(value: i32) -> [u8; 10] {
    let mut body = [0; 10];
    let mut bytes = body.as_mut_slice();
    bytes.put_u16(1);
    bytes.put_i32(4);
    bytes.put_i32(value);
    body
}

struct Peer(Async<TcpStream>);

impl Peer {
    async fn read_body(&mut self) -> Vec<u8> {
        let mut length = [0; 4];
        self.0.read_exact(&mut length).await.unwrap();
        let length = u32::from_be_bytes(length);
        assert!(
            (4..=1024).contains(&length),
            "unexpected frontend frame length {length}"
        );
        let mut body = vec![0; (length - 4) as usize];
        self.0.read_exact(&mut body).await.unwrap();
        body
    }

    async fn send(&mut self, tag: u8, body: &[u8]) {
        let mut frame = Vec::with_capacity(5 + body.len());
        append_backend_frame(&mut frame, tag, body);
        self.0.write_all(&frame).await.unwrap();
    }

    async fn accept_startup(listener: &Async<TcpListener>) -> Self {
        let (socket, _) = listener.accept().await.unwrap();
        socket.get_ref().set_nodelay(true).unwrap();
        let mut peer = Self(socket);
        let startup = peer.read_body().await;
        let mut fields = startup[4..].split(|&byte| byte == 0);
        assert!(
            std::iter::from_fn(|| Some((fields.next()?, fields.next()?)))
                .any(|(key, value)| key == b"client_encoding" && value == b"UTF8")
        );
        peer
    }

    async fn authentication_ok(&mut self) {
        self.send(b'R', &0u32.to_be_bytes()).await;
    }

    async fn accept(listener: &Async<TcpListener>) -> Self {
        let mut peer = Self::accept_startup(listener).await;
        peer.authentication_ok().await;
        peer.send(b'S', b"client_encoding\0UTF8\0").await;
        peer.send(b'Z', b"I").await;
        peer
    }

    async fn read(&mut self, expected_tag: u8) -> Vec<u8> {
        let mut tag = [0];
        self.0.read_exact(&mut tag).await.unwrap();
        assert_eq!(char::from(tag[0]), char::from(expected_tag));
        self.read_body().await
    }

    async fn simple(&mut self, sql: &[u8]) {
        assert_eq!(self.read(b'Q').await.strip_suffix(b"\0"), Some(sql));
    }

    async fn parse_and_bind(&mut self, sql: &[u8]) {
        let parse = self.read(b'P').await;
        assert_eq!(
            parse
                .strip_prefix(b"\0")
                .and_then(|body| body.strip_suffix(b"\0\0\0")),
            Some(sql)
        );
        self.read(b'B').await;
    }

    async fn execute_and_sync(&mut self) {
        self.read(b'E').await;
        assert!(self.read(b'S').await.is_empty());
    }

    async fn extended(&mut self, sql: &[u8]) {
        self.parse_and_bind(sql).await;
        self.read(b'D').await;
        self.execute_and_sync().await;
    }

    async fn prepare(&mut self, sql_and_types: &[u8]) -> Vec<u8> {
        let mut parse = self.read(b'P').await;
        let name_len = parse.iter().position(|&byte| byte == 0).unwrap() + 1;
        assert!(name_len > 1);
        assert_eq!(&parse[name_len..], sql_and_types);
        let describe = self.read(b'D').await;
        assert_eq!(describe.split_first(), Some((&b'S', &parse[..name_len])));
        assert!(self.read(b'S').await.is_empty());
        parse.truncate(name_len);
        parse
    }

    async fn execute(&mut self, sql: &[u8], tag: &[u8]) {
        self.parse_and_bind(sql).await;
        self.execute_and_sync().await;
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.command(tag, b"I").await;
    }

    async fn command(&mut self, tag: &[u8], status: &[u8]) {
        self.send(b'C', tag).await;
        self.send(b'Z', status).await;
    }

    async fn start_rows(&mut self, ty: Type, size: i16, format: i16) {
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.describe_value(ty, size, format).await;
    }

    async fn describe_value(&mut self, ty: Type, size: i16, format: i16) {
        let mut columns = BytesMut::new();
        columns.put_u16(1);
        columns.extend_from_slice(b"value\0");
        columns.put_u32(0); // table OID
        columns.put_i16(0); // attribute number
        columns.put_u32(ty.oid());
        columns.put_i16(size);
        columns.put_i32(-1); // type modifier
        columns.put_i16(format);
        self.send(b'T', &columns).await;
    }

    async fn update(&mut self, tag: &[u8]) {
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.send(b'n', b"").await;
        self.command(tag, b"I").await;
    }
}

#[test]
fn blocking_collect_all_preserves_the_decode_error_after_completion_or_disconnect() {
    const QUERY: &str = "SELECT generate_series(1, 10000)";
    const SECOND_QUERY: &str = "SELECT 1";

    let (address, listener) = listener();
    thread::scope(|scope| {
        scope.spawn(|| {
            block_on(timeout(DEADLINE, async {
                let mut peer = Peer::accept(&listener).await;
                peer.extended(QUERY.as_bytes()).await;
                peer.start_rows(Type::INT4, 4, 1).await;

                let mut response = Vec::new();
                for value in 1..=10000 {
                    append_backend_frame(&mut response, b'D', &int4_row(value));
                }
                append_backend_frame(&mut response, b'C', b"SELECT 10000\0");
                append_backend_frame(&mut response, b'Z', b"I");
                peer.0.write_all(&response).await.unwrap();

                peer.extended(SECOND_QUERY.as_bytes()).await;
                peer.start_rows(Type::INT4, 4, 1).await;
                peer.send(b'D', &int4_row(1)).await;
                // Close the connection before CommandComplete.
            }))
            .expect("the connection should drain the first result and send the second query");
        });

        let mut client = connect_blocking(address);
        for sql in [QUERY, SECOND_QUERY] {
            let error = client
                .query::<()>(sql, ())
                .decode_with(|row| row.try_get::<String>(0))
                .unwrap()
                .collect_all()
                .unwrap_err();
            assert!(
                matches!(error, QueryError::Decode(error) if error.kind() == DecodeErrorKind::TypeMismatch),
                "{sql}"
            );
        }
        assert!(client.is_closed());
    });
}

#[test]
fn a_blocking_prepared_query_reports_a_server_error_after_decoding_a_row() {
    const QUERY: &str = "SELECT 12 / value AS value FROM items";
    const NEXT_COMMAND: &str = "UPDATE items SET value = 2";

    let (address, listener) = listener();
    let (row_tx, mut row_rx) = mpsc::unbounded();
    thread::scope(|scope| {
        scope.spawn(|| {
            block_on(timeout(DEADLINE, async {
                let mut peer = Peer::accept(&listener).await;
                peer.prepare(b"SELECT 12 / value AS value FROM items\0\0\0")
                    .await;
                peer.send(b'1', b"").await;
                peer.send(b't', b"\0\0").await;
                peer.describe_value(Type::INT4, 4, 0).await;
                peer.send(b'Z', b"I").await;

                for _ in 0..2 {
                    peer.read(b'B').await;
                    peer.execute_and_sync().await;
                    peer.send(b'2', b"").await;
                    peer.send(b'D', &int4_row(12)).await;
                    row_rx.recv().await.unwrap();
                    peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                        .await;
                    peer.send(b'Z', b"I").await;
                }
                peer.execute(NEXT_COMMAND.as_bytes(), b"UPDATE 2\0").await;
            }))
            .expect("the prepared query must report the error and allow the next command");
        });

        let mut client = connect_blocking(address);
        let statement = client.prepare::<()>(QUERY).unwrap();
        let error = client
            .query_prepared(&statement, ())
            .decode_with(|row| {
                let value = row.try_get::<i32>(0)?;
                assert_eq!(value, 12);
                row_tx.send(()).unwrap();
                Ok(value)
            })
            .unwrap()
            .collect_all()
            .unwrap_err();
        assert!(
            matches!(error, QueryError::Request(RequestError::Database(error)) if error.code() == "22012")
        );

        let mut rows = client
            .query_prepared(&statement, ())
            .decode_as::<(Int4,)>()
            .unwrap();
        assert_eq!(rows.next().unwrap().unwrap(), (12,));
        row_tx.send(()).unwrap();
        assert!(matches!(
            rows.next(),
            Some(Err(QueryError::Request(RequestError::Database(error)))) if error.code() == "22012"
        ));
        assert!(rows.next().is_none());
        drop(rows);
        assert_eq!(client.execute::<()>(NEXT_COMMAND, ()).unwrap(), Some(2));
    });
}

#[cfg(feature = "smol")]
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
                    assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
                }
            };
            futures_util::join!(client, server);
        }
    }))
    .expect("the client did not reject the SSLRequest response");
}

#[cfg(feature = "smol")]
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
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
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
fn execute_binds_parameter_formats_and_values_in_placeholder_order() {
    enum TextValue<'a> {
        Text(&'a str),
        NullAfterWrite,
    }

    struct TextInput;

    impl ParameterType for TextInput {
        const OID: NonZeroU32 = Text::OID;
        const FORMAT: Format = Format::Text;
        type Value<'a> = (TextValue<'a>, &'a AtomicUsize);

        fn encode(
            (value, encode_count): &Self::Value<'_>,
            buffer: &mut BytesMut,
        ) -> Result<IsNull, Box<dyn std::error::Error + Send + Sync>> {
            encode_count.fetch_add(1, Ordering::Relaxed);
            match value {
                TextValue::Text(text) => {
                    buffer.extend_from_slice(text.as_bytes());
                    Ok(IsNull::No)
                }
                TextValue::NullAfterWrite => {
                    buffer.put_u8(b'x');
                    Ok(IsNull::Yes)
                }
            }
        }

        fn size_hint((value, _): &Self::Value<'_>) -> usize {
            match value {
                TextValue::Text(text) => text.len(),
                TextValue::NullAfterWrite => usize::MAX,
            }
        }
    }

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let encode_count = AtomicUsize::new(0);
            let text = |value| (TextValue::Text(value), &encode_count);
            client
                .execute::<(Nullable<TextInput>, Int4, TextInput)>(
                    "SELECT $1, $2, $3",
                    (
                        Some((TextValue::NullAfterWrite, &encode_count)),
                        42,
                        text("abc"),
                    ),
                )
                .await
                .unwrap();
            assert_eq!(encode_count.load(Ordering::Relaxed), 2);

            client
                .execute::<(TextInput, TextInput)>("SELECT $1, $2", (text("a"), text("bc")))
                .await
                .unwrap();
            assert_eq!(encode_count.load(Ordering::Relaxed), 4);
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            let parse = peer.read(b'P').await;
            let mut oids = parse.strip_prefix(b"\0SELECT $1, $2, $3\0").unwrap();
            assert_eq!(oids.get_u16(), 3);
            assert_eq!(
                [oids.get_u32(), oids.get_u32(), oids.get_u32()],
                [25, 23, 25]
            );
            assert!(oids.is_empty());

            let bind = peer.read(b'B').await;
            let mut bind = bind.strip_prefix(b"\0\0").unwrap();
            assert_eq!(bind.get_u16(), 3);
            assert_eq!([bind.get_i16(), bind.get_i16(), bind.get_i16()], [0, 1, 0]);
            assert_eq!(bind.get_u16(), 3);
            assert_eq!(bind.get_i32(), -1);
            assert_eq!(bind.get_i32(), 4);
            assert_eq!(bind.get_i32(), 42);
            assert_eq!(bind.get_i32(), 3);
            assert_eq!(&bind[..3], b"abc");
            assert_eq!(&bind[3..], b"\0\x01\0\x01");

            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.command(b"SELECT 1\0", b"I").await;

            peer.read(b'P').await;
            let bind = peer.read(b'B').await;
            let mut bind = bind.strip_prefix(b"\0\0").unwrap();
            let format_count = bind.get_u16();
            assert!(format_count <= 2);
            for _ in 0..format_count {
                assert_eq!(bind.get_i16(), 0);
            }
            assert_eq!(bind.get_u16(), 2);
            assert_eq!(bind.get_i32(), 1);
            assert_eq!(bind.get_u8(), b'a');
            assert_eq!(bind.get_i32(), 2);
            assert_eq!(&bind[..2], b"bc");
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.command(b"SELECT 1\0", b"I").await;
        };
        futures_util::join!(client, server);
    })
    .expect("execute should complete after sending the bound parameters");
}

#[test]
fn execute_reports_the_parameter_encoding_error_before_sending() {
    #[derive(Debug, thiserror::Error)]
    #[error("parameter cannot be encoded")]
    struct InvalidParameterValue;

    struct FailingParameter;

    impl ParameterType for FailingParameter {
        const OID: NonZeroU32 = Int4::OID;
        type Value<'a> = ();

        fn encode(
            _: &(),
            _: &mut BytesMut,
        ) -> Result<IsNull, Box<dyn std::error::Error + Send + Sync>> {
            Err(Box::new(InvalidParameterValue))
        }
    }

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let error = client
                .execute::<(Int4, FailingParameter)>("SELECT $1, $2", (42, ()))
                .await
                .unwrap_err();
            assert!(matches!(
                error,
                ExecuteError::Submission(SubmitError::Encode(_))
            ));
            assert!(error.source().unwrap().is::<InvalidParameterValue>());
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };
        futures_util::join!(client, server);
    })
    .expect("execute did not report the encoding failure before sending");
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
                .query::<()>(QUERY, ())
                .decode_with(|row| row.try_get::<String>(0))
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
                    assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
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
                assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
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
                assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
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
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (connected_tx, connected_rx) = oneshot::channel();
        let (disconnected_tx, disconnected_rx) = oneshot::channel();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            connected_tx.send(()).unwrap();
            disconnected_rx.await.unwrap();
            assert!(client.is_closed());
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            connected_rx.await.unwrap();
            peer.send(b'S', b"client_encoding\0LATIN1\0").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
            disconnected_tx.send(()).unwrap();
        };
        futures_util::join!(client, server);
    })
    .expect("idle connection remained open after client_encoding changed");
}

#[test]
fn a_non_utf8_client_encoding_report_leaves_in_flight_outcomes_unknown() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let (set_encoding, update) = futures_util::join!(
                client.execute::<()>("SET client_encoding TO 'LATIN1'", ()),
                client.execute::<()>("UPDATE items SET value = 1", ()),
            );
            for result in [set_encoding, update] {
                assert!(matches!(
                    result,
                    Err(ExecuteError::Request(RequestError::OutcomeUnknown(_)))
                ));
            }
            assert!(client.is_closed());
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.parse_and_bind(b"SET client_encoding TO 'LATIN1'")
                .await;
            peer.execute_and_sync().await;
            peer.parse_and_bind(b"UPDATE items SET value = 1").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'C', b"SET\0").await;
            peer.send(b'S', b"client_encoding\0LATIN1\0").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };
        futures_util::join!(client, server);
    })
    .expect("in-flight requests did not receive the client_encoding failure");
}

#[test]
fn managed_begin_leaves_an_open_sql_transaction_untouched() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            client.execute::<()>("BEGIN", ()).await.unwrap();
            assert!(matches!(
                client.transaction().await,
                Err(RequestError::NotDispatched(
                    DispatchFailure::UnmanagedTransactionOpen
                ))
            ));
            client.execute::<()>("SELECT 1 / 0", ()).await.unwrap_err();
            assert!(matches!(
                client.transaction().await,
                Err(RequestError::NotDispatched(
                    DispatchFailure::UnmanagedTransactionOpen
                ))
            ));
            client.execute::<()>("ROLLBACK", ()).await.unwrap();

            client
                .transaction()
                .await
                .unwrap()
                .rollback()
                .await
                .unwrap();
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.parse_and_bind(b"BEGIN").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.command(b"BEGIN\0", b"T").await;

            peer.parse_and_bind(b"SELECT 1 / 0").await;
            peer.execute_and_sync().await;
            peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                .await;
            peer.send(b'Z', b"E").await;

            peer.execute(b"ROLLBACK", b"ROLLBACK\0").await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            peer.command(b"ROLLBACK\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("managed BEGIN rejection or SQL rollback was not delivered");
}

#[test]
fn cancelled_begin_rolls_back_before_the_connection_resumes_queries() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (begin_seen_tx, begin_seen_rx) = oneshot::channel();
        let (begin_cancelled_tx, begin_cancelled_rx) = oneshot::channel();
        let (rollback_seen_tx, rollback_seen_rx) = oneshot::channel();
        let (query_queued_tx, query_queued_rx) = oneshot::channel();

        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            or(
                async {
                    let _ = client.transaction().await;
                    panic!("transaction returned before the peer confirmed BEGIN");
                },
                async { begin_seen_rx.await.unwrap() },
            )
            .await;
            begin_cancelled_tx.send(()).unwrap();

            rollback_seen_rx.await.unwrap();
            let rows = client
                .query::<()>("UPDATE items SET value = 1", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            query_queued_tx.send(()).unwrap();
            assert_eq!(rows.discard().await.unwrap(), Some(1));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            begin_seen_tx.send(()).unwrap();
            begin_cancelled_rx.await.unwrap();
            peer.command(b"BEGIN\0", b"T").await;

            peer.simple(b"ROLLBACK").await;
            rollback_seen_tx.send(()).unwrap();
            query_queued_rx.await.unwrap();
            assert!(
                timeout(Duration::from_millis(100), peer.0.peek(&mut [0]))
                    .await
                    .is_none(),
                "a query reached the peer before rollback was confirmed"
            );
            peer.command(b"ROLLBACK\0", b"I").await;

            peer.extended(b"UPDATE items SET value = 1").await;
            peer.update(b"UPDATE 1\0").await;
        };

        futures_util::join!(client, server);
    })
    .expect("BEGIN cancellation and rollback timed out");
}

#[test]
fn an_unpolled_commit_keeps_the_transaction_open_until_dropped() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (commit_created_tx, commit_created_rx) = oneshot::channel();
        let (cancel_tx, cancel_rx) = oneshot::channel();

        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            let tx = client.transaction().await.unwrap();
            let commit = tx.commit();
            commit_created_tx.send(()).unwrap();
            cancel_rx.await.unwrap();
            drop(commit);

            assert_eq!(
                client
                    .execute::<()>("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            commit_created_rx.await.unwrap();
            assert!(
                timeout(Duration::from_millis(100), peer.0.peek(&mut [0]))
                    .await
                    .is_none(),
                "the transaction ended before the commit future was polled or dropped"
            );

            cancel_tx.send(()).unwrap();
            peer.simple(b"ROLLBACK").await;
            peer.command(b"ROLLBACK\0", b"I").await;
            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        };

        futures_util::join!(client, server);
    })
    .expect("dropping the unpolled commit must roll back before the next query");
}

#[test]
fn parent_commit_is_sent_after_savepoint_creation_fails() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            let mut parent = client.transaction().await.unwrap();
            parent.execute::<()>("SELECT 1 / 0", ()).await.unwrap_err();
            assert!(matches!(
                parent.transaction().await,
                Err(RequestError::Database(error)) if error.code() == "25P02"
            ));
            assert!(matches!(
                parent.commit().await,
                Err(TransactionError::RolledBack)
            ));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.parse_and_bind(b"SELECT 1 / 0").await;
            peer.execute_and_sync().await;
            peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                .await;
            peer.send(b'Z', b"E").await;

            let savepoint = peer.read(b'Q').await;
            assert!(savepoint.starts_with(b"SAVEPOINT "));
            peer.send(b'E', b"SERROR\0C25P02\0Mcurrent transaction is aborted\0\0")
                .await;
            peer.send(b'Z', b"E").await;

            peer.simple(b"COMMIT").await;
            peer.command(b"ROLLBACK\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("parent COMMIT outcome was not delivered");
}

#[test]
fn commit_reports_the_outcome_supported_by_backend_messages() {
    enum CommitResponse {
        Missing,
        Committed,
        RolledBack,
        Rejected,
        MalformedError,
        UnexpectedTag,
        UnexpectedMessage(u8),
    }

    run_with_drivers(async |driver_tx| {
        for response in [
            CommitResponse::Missing,
            CommitResponse::Committed,
            CommitResponse::RolledBack,
            CommitResponse::Rejected,
            CommitResponse::MalformedError,
            CommitResponse::UnexpectedTag,
            CommitResponse::UnexpectedMessage(b'D'),
            CommitResponse::UnexpectedMessage(b'T'),
            CommitResponse::UnexpectedMessage(b'1'),
            CommitResponse::UnexpectedMessage(b'3'),
        ] {
            let (address, listener) = listener();
            let client = async {
                let mut client = connect(address, &driver_tx).await.unwrap();
                let result = client.transaction().await.unwrap().commit().await;
                match response {
                    CommitResponse::Missing => {
                        let error = result.unwrap_err();
                        assert!(matches!(error, TransactionError::Request(RequestError::OutcomeUnknown(end))
                            if end.source().and_then(std::error::Error::source)
                                .and_then(|source| source.downcast_ref::<io::Error>())
                                .is_some_and(|source| source.kind() == io::ErrorKind::UnexpectedEof)));
                    }
                    CommitResponse::Committed => result.unwrap(),
                    CommitResponse::RolledBack => {
                        assert!(matches!(result, Err(TransactionError::RolledBack)));
                    }
                    CommitResponse::Rejected => {
                        let error = result.unwrap_err();
                        assert!(matches!(
                            error,
                            TransactionError::Request(RequestError::Database(_))
                        ));
                        let source = error
                            .source()
                            .unwrap()
                            .downcast_ref::<DatabaseError>()
                            .unwrap();
                        assert_eq!(source.code(), "23503");
                    }
                    CommitResponse::MalformedError
                    | CommitResponse::UnexpectedTag
                    | CommitResponse::UnexpectedMessage(_) => {
                        assert!(matches!(
                            result,
                            Err(TransactionError::Request(RequestError::OutcomeUnknown(end)))
                                if end.source().is_some_and(|source| source.is::<ProtocolError>())
                        ));
                    }
                }
            };

            let server = async {
                let mut peer = Peer::accept(&listener).await;
                peer.simple(b"BEGIN").await;
                peer.command(b"BEGIN\0", b"T").await;
                peer.simple(b"COMMIT").await;
                match response {
                    CommitResponse::Missing => {}
                    CommitResponse::Committed => peer.send(b'C', b"COMMIT\0").await,
                    CommitResponse::RolledBack => peer.send(b'C', b"ROLLBACK\0").await,
                    CommitResponse::Rejected => {
                        peer.send(b'E', b"SERROR\0VERROR\0C23503\0Mforeign key violation\0\0")
                            .await
                    }
                    CommitResponse::MalformedError => {
                        peer.send(b'E', b"SERROR\0C23503\0Munterminated message").await;
                    }
                    CommitResponse::UnexpectedTag => peer.command(b"UPDATE 1\0", b"I").await,
                    CommitResponse::UnexpectedMessage(tag) => {
                        let mut response = Vec::new();
                        let body: &[u8] = match tag {
                            b'D' => &int4_row(1),
                            b'T' => &[0, 0],
                            _ => &[],
                        };
                        append_backend_frame(&mut response, tag, body);
                        append_backend_frame(&mut response, b'C', b"COMMIT\0");
                        append_backend_frame(&mut response, b'Z', b"I");
                        peer.0.write_all(&response).await.unwrap();
                    }
                }
                peer.0.get_ref().shutdown(Shutdown::Write).unwrap();
            };

            futures_util::join!(client, server);
        }
    })
    .expect("commit outcome was not delivered");
}

#[test]
fn rollback_reports_the_database_error_when_the_server_rejects_it() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            let transaction = client.transaction().await.unwrap();
            let error = transaction.rollback().await.unwrap_err();
            let RequestError::Database(error) = error else {
                panic!("expected the server's rollback error, got {error:?}");
            };
            assert_eq!(error.code(), "XX000");
            assert!(client.is_closed());
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            peer.send(b'E', b"SERROR\0CXX000\0Mrollback failure\0\0")
                .await;
            peer.send(b'Z', b"E").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("rollback error was not delivered");
}

#[test]
fn a_query_requires_command_or_empty_query_completion() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            assert_eq!(client.execute::<()>("", ()).await.unwrap(), None);
            let result = client.execute::<()>("UPDATE items SET value = 1", ()).await;
            assert!(matches!(
                result,
                Err(ExecuteError::Request(RequestError::OutcomeUnknown(end)))
                    if end.source().is_some_and(|source| source.is::<ProtocolError>())
            ));
            assert!(client.is_closed());
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.parse_and_bind(b"").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'I', b"").await;
            peer.send(b'Z', b"I").await;

            peer.parse_and_bind(b"UPDATE items SET value = 1").await;
            peer.execute_and_sync().await;
            peer.send(b'Z', b"I").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("query completion was not delivered");
}

#[test]
fn an_undispatched_query_reports_the_cleanup_error_that_retired_the_session() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (query_queued_tx, query_queued_rx) = oneshot::channel();
        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            drop(client.transaction().await.unwrap());
            let rows = client
                .query::<()>("SELECT 1", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            query_queued_tx.send(()).unwrap();
            let result = rows.discard().await;
            assert!(matches!(
                result,
                Err(RequestError::NotDispatched(
                    DispatchFailure::SessionEnded(end)
                )) if end.source().and_then(std::error::Error::source)
                        .and_then(|source| source.downcast_ref::<DatabaseError>())
                        .is_some_and(|error| error.code() == "XX000")
            ));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            query_queued_rx.await.unwrap();
            peer.send(b'E', b"SERROR\0CXX000\0Mrollback failure\0\0")
                .await;
            peer.send(b'Z', b"E").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("cleanup error was not delivered");
}

#[test]
fn queries_resume_when_a_cancelled_commit_is_rejected() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (commit_seen_tx, commit_seen_rx) = oneshot::channel();
        let (commit_cancelled_tx, commit_cancelled_rx) = oneshot::channel();

        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            let tx = client.transaction().await.unwrap();
            or(
                async {
                    let _ = tx.commit().await;
                    panic!("commit returned before the peer rejected it");
                },
                async { commit_seen_rx.await.unwrap() },
            )
            .await;
            commit_cancelled_tx.send(()).unwrap();
            assert_eq!(
                client
                    .execute::<()>("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"COMMIT").await;
            commit_seen_tx.send(()).unwrap();
            commit_cancelled_rx.await.unwrap();
            peer.send(b'E', b"SERROR\0VERROR\0C23503\0Mforeign key violation\0\0")
                .await;
            peer.send(b'Z', b"I").await;
            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        };

        futures_util::join!(client, server);
    })
    .expect("the next query must run after PostgreSQL rejects the commit");
}

#[test]
fn a_later_query_can_read_a_large_row_and_discard_the_rest_while_an_earlier_result_is_unread() {
    const FIRST: &str = "SELECT value FROM items";
    const SECOND: &str = "UPDATE items SET value = value + 1 RETURNING payload";
    const VALUE_SIZE: usize = 32 * 1024 * 1024;

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut first = client
                .query::<()>(FIRST, ())
                .decode_with(|row| row.try_get::<i32>(0))
                .await
                .unwrap();
            let mut second = client
                .query::<()>(SECOND, ())
                .decode_with(|row| {
                    let value = row.try_get::<&str>(0)?;
                    Ok((value.len(), value.as_bytes().first().copied()))
                })
                .await
                .unwrap();

            assert_eq!(
                second.next().await.unwrap().unwrap(),
                (VALUE_SIZE, Some(b'x'))
            );
            assert_eq!(second.discard().await.unwrap(), Some(2));
            assert_eq!(first.next().await.unwrap().unwrap(), 10);
            assert!(first.next().await.is_none());
            assert_eq!(first.rows_affected(), Some(1));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(FIRST.as_bytes()).await;
            peer.extended(SECOND.as_bytes()).await;

            peer.start_rows(Type::INT4, 4, 1).await;
            peer.send(b'D', &int4_row(10)).await;
            peer.command(b"SELECT 1\0", b"I").await;

            peer.start_rows(Type::TEXT, -1, 1).await;
            let mut header = BytesMut::with_capacity(11);
            header.put_u8(b'D');
            header.put_u32((10 + VALUE_SIZE) as u32);
            header.put_u16(1);
            header.put_i32(VALUE_SIZE as i32);
            peer.0.write_all(&header).await.unwrap();
            let chunk = [b'x'; 8 * 1024];
            for _ in 0..VALUE_SIZE / chunk.len() {
                peer.0.write_all(&chunk).await.unwrap();
            }
            peer.send(b'D', b"\0\x01\0\0\0\x01x").await;
            peer.command(b"UPDATE 2\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("the second query must complete while the first still holds unread rows");
}

#[test]
fn prepared_statements_reuse_returning_columns_for_binary_rows() {
    const QUERY: &str = "UPDATE items SET name = $1 RETURNING length(name) AS value";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let statement = client.prepare::<(Text,)>(QUERY).await.unwrap();
            for (parameter, expected) in [("foo", 3), ("quux", 4)] {
                let mut rows = client
                    .query_prepared(&statement, (parameter,))
                    .decode_with(|row| {
                        assert_eq!(row.columns()[0].name(), "value");
                        row.try_get::<i32>(0)
                    })
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), expected);
                assert!(rows.next().await.is_none());
            }
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            let name = peer
                .prepare(
                    b"UPDATE items SET name = $1 RETURNING length(name) AS value\0\0\x01\0\0\0\x19",
                )
                .await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\x01\0\0\0\x19").await;
            peer.describe_value(Type::INT4, 4, 0).await;
            peer.send(b'Z', b"I").await;

            for expected in [3, 4] {
                let bind = peer.read(b'B').await;
                assert!(bind.strip_prefix(b"\0").unwrap().starts_with(&name));
                assert!(bind.ends_with(b"\0\x01\0\x01"));
                peer.execute_and_sync().await;
                peer.send(b'2', b"").await;
                peer.send(b'D', &int4_row(expected)).await;
                peer.command(b"UPDATE 1\0", b"I").await;
            }
        };

        futures_util::join!(client, server);
    })
    .expect("each execution should decode binary rows using the prepared RETURNING columns");
}

#[test]
fn prepared_selects_check_column_types_after_bind_even_without_rows() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let statement = client
                .prepare::<()>("SELECT 1 AS value WHERE false")
                .await
                .unwrap();
            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<(Text,)>()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Request(RequestError::Database(error)))) if error.code() == "57014"
            ));

            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<(Text,)>()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Decode(error)))
                    if error.kind() == DecodeErrorKind::TypeMismatch && error.column_index() == Some(0)
            ));
            assert_eq!(rows.discard().await.unwrap(), Some(0));

            let mut rows = client.query_prepared(&statement, ()).decode_as::<(Text,)>().await.unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::RequestWithColumnError {
                    request: RequestError::Database(error),
                    columns,
                })) if error.code() == "57014" && columns.kind() == DecodeErrorKind::TypeMismatch
            ));
            assert_eq!(rows.discard().await.unwrap(), None);
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"SELECT 1 AS value WHERE false\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.describe_value(Type::INT4, 4, 0).await;
            peer.send(b'Z', b"I").await;

            peer.read(b'B').await;
            peer.execute_and_sync().await;
            peer.send(b'E', b"SERROR\0C57014\0Mquery canceled\0\0").await;
            peer.send(b'Z', b"I").await;

            peer.read(b'B').await;
            peer.execute_and_sync().await;
            peer.send(b'2', b"").await;
            peer.command(b"SELECT 0\0", b"I").await;

            peer.read(b'B').await;
            peer.execute_and_sync().await;
            peer.send(b'2', b"").await;
            peer.send(b'E', b"SERROR\0C57014\0Mquery canceled\0\0").await;
            peer.send(b'Z', b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("only a successful Bind should trigger validation of prepared columns");
}

#[test]
fn prepared_selects_describe_the_portal_when_prepare_returns_no_columns() {
    for (tag, body) in [(b'n', b"".as_slice()), (b'T', b"\0\0".as_slice())] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                let client = connect(address, &driver_tx).await.unwrap();
                let statement = client.prepare::<()>("SELECT 1 AS value").await.unwrap();
                let mut rows = client
                    .query_prepared(&statement, ())
                    .decode_as::<(Int4,)>()
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (1,));
                assert!(rows.next().await.is_none());
            };

            let server = async {
                let mut peer = Peer::accept(&listener).await;
                peer.prepare(b"SELECT 1 AS value\0\0\0").await;
                peer.send(b'1', b"").await;
                peer.send(b't', b"\0\0").await;
                peer.send(tag, body).await;
                peer.send(b'Z', b"I").await;

                peer.read(b'B').await;
                assert_eq!(peer.read(b'D').await.as_slice(), b"P\0");
                peer.execute_and_sync().await;
                peer.send(b'2', b"").await;
                peer.describe_value(Type::INT4, 4, 1).await;
                peer.send(b'D', &int4_row(1)).await;
                peer.command(b"SELECT 1\0", b"I").await;
            };

            futures_util::join!(client, server);
        })
        .expect(
            "a SELECT without prepared columns should decode rows using the portal description",
        );
    }
}

#[test]
fn a_prepared_command_with_no_result_columns_returns_an_empty_stream() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let statement = client
                .prepare::<()>("UPDATE items SET value = 2")
                .await
                .unwrap();
            let mut rows = client
                .query_prepared(&statement, ())
                .decode_with::<(), _>(|_| {
                    panic!("an UPDATE without RETURNING must not decode a row")
                })
                .await
                .unwrap();
            assert!(rows.next().await.is_none());
            assert_eq!(rows.rows_affected(), Some(2));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"UPDATE items SET value = 2\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.send(b'n', b"").await;
            peer.send(b'Z', b"I").await;

            peer.read(b'B').await;
            assert_eq!(peer.read(b'D').await.as_slice(), b"P\0");
            peer.execute_and_sync().await;
            peer.send(b'2', b"").await;
            peer.send(b'n', b"").await;
            peer.command(b"UPDATE 2\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("NoData must complete prepare and allow an UPDATE to run");
}

#[test]
fn prepare_reports_a_protocol_error_when_backend_messages_arrive_out_of_order() {
    let cases: &[&[(u8, &[u8])]] = &[
        &[(b't', b"\0\0")],
        &[(b'1', b""), (b'1', b"")],
        &[(b'1', b""), (b'n', b"")],
        &[(b'1', b""), (b't', b"\0\0"), (b'Z', b"I")],
    ];
    for messages in cases {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                let client = connect(address, &driver_tx).await.unwrap();
                let result = client.prepare::<()>("SELECT 1").await;
                assert!(matches!(
                    result,
                    Err(PrepareError::Request(RequestError::OutcomeUnknown(end)))
                        if end.source().is_some_and(|source| source.is::<ProtocolError>())
                ));
            };

            let server = async {
                let mut peer = Peer::accept(&listener).await;
                peer.prepare(b"SELECT 1\0\0\0").await;
                for &(tag, body) in *messages {
                    peer.send(tag, body).await;
                }
                assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
            };

            futures_util::join!(client, server);
        })
        .unwrap_or_else(|| panic!("prepare did not reject messages {messages:?}"));
    }
}

#[test]
fn prepare_preserves_the_cause_of_a_malformed_parameter_description() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let Err(PrepareError::Request(RequestError::OutcomeUnknown(end))) =
                client.prepare::<()>("SELECT 1").await
            else {
                panic!("expected an unknown prepare outcome from a malformed ParameterDescription");
            };
            assert!(
                std::iter::successors(end.source(), |&source| source.source())
                    .any(|source| source.is::<bytes::TryGetError>())
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"SELECT 1\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0").await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("prepare did not report the malformed ParameterDescription");
}

#[test]
fn prepare_rejects_a_row_description_with_an_invalid_column_format() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let Err(PrepareError::Request(RequestError::OutcomeUnknown(end))) =
                client.prepare::<()>("SELECT 1").await
            else {
                panic!("expected an unknown prepare outcome from a malformed RowDescription");
            };
            assert!(
                end.source()
                    .is_some_and(|source| source.is::<ProtocolError>())
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"SELECT 1\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.describe_value(Type::INT4, 4, 2).await;
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("prepare did not report the malformed RowDescription");
}

#[test]
fn row_stream_delivers_complete_rows_as_a_fragmented_response_arrives() {
    const QUERY: &str = "SELECT 12 / value AS value FROM items";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (first_row_received_tx, first_row_received_rx) = oneshot::channel();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query::<()>(QUERY, ())
                .decode_with(|row| row.try_get::<i32>(0))
                .await
                .unwrap();
            assert_eq!(rows.next().await.unwrap().unwrap(), 12);
            first_row_received_tx.send(()).unwrap();

            assert_eq!(rows.next().await.unwrap().unwrap(), 6);
            let error = rows.next().await.unwrap().unwrap_err();
            assert!(
                matches!(error, QueryError::Request(RequestError::Database(error))
                if error.code() == "22012")
            );
            assert!(rows.next().await.is_none());
            assert_eq!(rows.discard().await.unwrap(), None);
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;

            let mut response = Vec::new();
            append_backend_frame(&mut response, b'D', &int4_row(12));
            let second_start = response.len();
            append_backend_frame(&mut response, b'D', &int4_row(6));
            let mut tail = response.split_off(second_start + 5);
            peer.0.write_all(&response).await.unwrap();
            first_row_received_rx.await.unwrap();

            append_backend_frame(&mut tail, b'E', b"SERROR\0C22012\0Mdivision by zero\0\0");
            append_backend_frame(&mut tail, b'Z', b"I");
            peer.0.write_all(&tail).await.unwrap();
        };

        futures_util::join!(client, server);
    })
    .expect("the first row must reach the client before the rest of the response is sent");
}

#[test]
fn prepared_rows_arrive_before_the_next_frame_is_complete() {
    const QUERY: &str = "SELECT value FROM items";
    let mut response = Vec::new();
    append_backend_frame(&mut response, b'2', b"");
    append_backend_frame(&mut response, b'D', &int4_row(12));
    let second_row = response.len();
    append_backend_frame(&mut response, b'D', &int4_row(6));
    let command = response.len();
    append_backend_frame(&mut response, b'C', b"SELECT 2\0");
    let ready = response.len();
    append_backend_frame(&mut response, b'Z', b"I");

    let splits = [second_row, second_row + 5, command + 6, ready + 3];
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (row_tx, mut row_rx) = mpsc::unbounded();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let statement = client.prepare::<()>(QUERY).await.unwrap();
            for split in splits {
                let mut rows = client
                    .query_prepared(&statement, ())
                    .decode_as::<(Int4,)>()
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (12,));
                assert_eq!(rows.rows_affected(), None);
                row_tx.send(()).unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (6,));
                assert!(rows.next().await.is_none(), "split at {split}");
                assert_eq!(rows.rows_affected(), Some(2));
            }
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"SELECT value FROM items\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.describe_value(Type::INT4, 4, 0).await;
            peer.send(b'Z', b"I").await;
            for split in splits {
                peer.read(b'B').await;
                peer.execute_and_sync().await;
                peer.0.write_all(&response[..split]).await.unwrap();
                row_rx.recv().await.unwrap();
                peer.0.write_all(&response[split..]).await.unwrap();
            }
        };

        futures_util::join!(client, server);
    })
    .expect("a prepared query must deliver complete rows before reading more bytes");
}

#[test]
fn query_decoding_reports_the_reason_a_column_could_not_be_decoded() {
    const WITHOUT_COLUMN: &str = "SELECT FROM items";
    const WITH_COLUMN: &str = "SELECT value FROM items";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            for (query, expected) in [
                (WITHOUT_COLUMN, DecodeErrorKind::ColumnNotFound),
                (WITH_COLUMN, DecodeErrorKind::TypeMismatch),
                (WITH_COLUMN, DecodeErrorKind::UnsupportedFormat),
                (WITH_COLUMN, DecodeErrorKind::UnknownType),
                (WITH_COLUMN, DecodeErrorKind::ValueDecode),
            ] {
                let mut rows = client
                    .query::<()>(query, ())
                    .decode_with(|row| {
                        if expected == DecodeErrorKind::ValueDecode {
                            assert_eq!(row.try_get::<Option<String>>(0).unwrap(), None);
                        }
                        row.try_get::<String>(0)
                    })
                    .await
                    .unwrap();
                let error = rows.next().await.unwrap().unwrap_err();
                let QueryError::Decode(error) = error else {
                    panic!("expected a decoding error, got {error:?}");
                };
                assert_eq!(error.column_index(), Some(0));
                assert_eq!(error.kind(), expected);
                if expected == DecodeErrorKind::TypeMismatch {
                    assert!(
                        error
                            .source()
                            .is_some_and(|source| source.is::<WrongType>())
                    );
                }
                if expected == DecodeErrorKind::ValueDecode {
                    assert!(error.source().is_some_and(|source| source.is::<WasNull>()));
                }
                rows.discard().await.unwrap();
            }
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(WITHOUT_COLUMN.as_bytes()).await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'T', b"\0\0").await;
            peer.send(b'D', b"\0\0").await;
            peer.command(b"SELECT 1\0", b"I").await;

            let int4 = int4_row(1);
            let null = b"\0\x01\xff\xff\xff\xff";
            let user_type = Type::new("item".into(), 42_424, Kind::Simple, "public".into());
            for (ty, size, format, value) in [
                (Type::INT4, 4, 1, int4.as_slice()),
                (Type::TEXT, -1, 0, null.as_slice()),
                (user_type, -1, 1, null.as_slice()),
                (Type::TEXT, -1, 1, null.as_slice()),
            ] {
                peer.extended(WITH_COLUMN.as_bytes()).await;
                peer.start_rows(ty, size, format).await;
                peer.send(b'D', value).await;
                peer.command(b"SELECT 1\0", b"I").await;
            }
        };

        futures_util::join!(client, server);
    })
    .expect("each query must report its column decoding error");
}

#[test]
fn typed_queries_report_column_mismatches_even_without_rows() {
    const SELECT: &str = "SELECT (1 / value)::text FROM items";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query::<()>(SELECT, ())
                .decode_as::<(Text,)>()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Decode(error)))
                    if error.kind() == DecodeErrorKind::UnsupportedFormat && error.column_index() == Some(0)
            ));

            let mut rows = client
                .query::<()>(SELECT, ())
                .decode_as::<(Text,)>()
                .await
                .unwrap();
            let error = rows.next().await.unwrap().unwrap_err();
            let source = error
                .source()
                .and_then(|source| source.downcast_ref::<RequestError>());
            assert!(matches!(
                source,
                Some(RequestError::Database(error)) if error.code() == "22012"
            ));
            assert!(matches!(
                error,
                QueryError::RequestWithColumnError {
                    request: RequestError::Database(_),
                    columns,
                } if columns.kind() == DecodeErrorKind::TypeMismatch && columns.column_index() == Some(0)
            ));
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(SELECT.as_bytes()).await;
            peer.start_rows(Type::TEXT, -1, 0).await;
            peer.command(b"SELECT 0\0", b"I").await;

            peer.extended(SELECT.as_bytes()).await;
            peer.start_rows(Type::VARCHAR, -1, 1).await;
            peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                .await;
            peer.send(b'Z', b"I").await;
        };
        futures_util::join!(client, server);
    })
    .expect("the typed query should report incompatible columns and any command error");
}

#[test]
fn typed_queries_report_missing_columns_when_the_server_sends_no_data() {
    const UPDATE: &str = "UPDATE items SET value = 1";
    const INVALID: &str = "SELECT FROM";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let rows = client
                .query::<()>(UPDATE, ())
                .decode_as::<(Int4,)>()
                .await
                .unwrap();
            assert_eq!(rows.discard().await.unwrap(), Some(1));

            let mut rows = client
                .query::<()>(UPDATE, ())
                .decode_as::<(Int4,)>()
                .await
                .unwrap();
            let error = rows.next().await.unwrap().unwrap_err();
            assert!(matches!(
                error,
                QueryError::Decode(error) if error.kind() == DecodeErrorKind::ColumnCountMismatch
            ));
            assert_eq!(rows.rows_affected(), None);
            assert_eq!(rows.discard().await.unwrap(), Some(1));

            let mut rows = client
                .query::<()>(UPDATE, ())
                .decode_as::<()>()
                .await
                .unwrap();
            assert!(rows.next().await.is_none());
            assert_eq!(rows.rows_affected(), Some(1));

            let rows = client
                .query::<()>(UPDATE, ())
                .decode_as::<(Int4,)>()
                .await
                .unwrap();
            let error = rows.collect_all().await.unwrap_err();
            assert!(matches!(
                error,
                QueryError::RequestWithColumnError {
                    request: RequestError::Database(error),
                    columns,
                } if error.code() == "22012" && columns.kind() == DecodeErrorKind::ColumnCountMismatch
            ));

            let mut rows = client
                .query::<()>(INVALID, ())
                .decode_as::<(Int4,)>()
                .await
                .unwrap();
            let error = rows.next().await.unwrap().unwrap_err();
            assert!(matches!(
                error,
                QueryError::Request(RequestError::Database(error)) if error.code() == "42601"
            ));
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            for _ in 0..3 {
                peer.extended(UPDATE.as_bytes()).await;
                peer.update(b"UPDATE 1\0").await;
            }
            peer.extended(UPDATE.as_bytes()).await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'n', b"").await;
            peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                .await;
            peer.send(b'Z', b"I").await;

            peer.extended(INVALID.as_bytes()).await;
            peer.send(b'E', b"SERROR\0C42601\0Msyntax error\0\0").await;
            peer.send(b'Z', b"I").await;
        };
        futures_util::join!(client, server);
    })
    .expect("missing columns should be reported only after the server describes the result");
}

#[test]
fn mapper_error_stops_decoding_and_allows_a_followup_query() {
    const QUERY: &str = "SELECT value FROM items";

    #[derive(Debug, thiserror::Error)]
    #[error("mapper rejected the row")]
    struct RejectedRow;

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query::<()>(QUERY, ())
                .decode_with(|row| {
                    let value = row.try_get::<i32>(0)?;
                    match value {
                        2 => Err(DecodeError::custom(RejectedRow)),
                        3 => panic!("the mapper must stop after rejecting the preceding row"),
                        _ => Ok(value),
                    }
                })
                .await
                .unwrap();
            assert_eq!(rows.next().await.unwrap().unwrap(), 1);
            let error = rows.next().await.unwrap().unwrap_err();
            assert!(matches!(
                error,
                QueryError::Decode(error) if error.kind() == DecodeErrorKind::Custom
                    && error.source().is_some_and(|source| source.is::<RejectedRow>())
            ));
            assert!(rows.next().await.is_none());

            assert_eq!(
                client
                    .execute::<()>("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;
            let mut response = Vec::new();
            for value in [1, 2, 3] {
                append_backend_frame(&mut response, b'D', &int4_row(value));
            }
            append_backend_frame(&mut response, b'C', b"SELECT 3\0");
            append_backend_frame(&mut response, b'Z', b"I");
            peer.0.write_all(&response).await.unwrap();

            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        };

        futures_util::join!(client, server);
    })
    .expect("the connection must continue after the mapper rejects a row");
}

#[test]
fn discard_skips_unread_returning_rows_and_waits_for_the_affected_count() {
    const QUERY: &str = "UPDATE items SET value = value + 1 RETURNING value";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (discard_pending_tx, discard_pending_rx) = oneshot::channel();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query::<()>(QUERY, ())
                .decode_with(|row| {
                    let value = row.try_get::<i32>(0)?;
                    assert_ne!(value, 2, "discard must skip the unread row");
                    Ok(value)
                })
                .await
                .unwrap();
            assert_eq!(rows.next().await.unwrap().unwrap(), 1);

            let mut discard = pin!(rows.discard());
            assert!(futures_util::poll!(discard.as_mut()).is_pending());
            discard_pending_tx.send(()).unwrap();

            assert_eq!(discard.await.unwrap(), Some(2));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;
            peer.send(b'D', &int4_row(1)).await;
            discard_pending_rx.await.unwrap();

            peer.send(b'D', &int4_row(2)).await;
            peer.command(b"UPDATE 2\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("discard must receive the command result after skipping unread rows");
}

#[test]
fn discard_reports_the_update_outcome_after_a_mapper_error() {
    const QUERY: &str = "UPDATE items SET value = value + 1 RETURNING value";

    enum UpdateResponse {
        Succeeded,
        Rejected,
        Disconnected,
    }

    run_with_drivers(async |driver_tx| {
        for response in [
            UpdateResponse::Succeeded,
            UpdateResponse::Rejected,
            UpdateResponse::Disconnected,
        ] {
            let (address, listener) = listener();
            let (stream_ended_tx, stream_ended_rx) = oneshot::channel();
            let client = async {
                let client = connect(address, &driver_tx).await.unwrap();
                let mut rows = client
                    .query::<()>(QUERY, ())
                    .decode_with(|row| {
                        let value = row.try_get::<i32>(0)?;
                        if value == 2 {
                            return Err(DecodeError::custom("mapper rejected the row"));
                        }
                        Ok(value)
                    })
                    .await
                    .unwrap();
                rows.next().await.unwrap().unwrap();
                assert!(matches!(
                    rows.next().await,
                    Some(Err(QueryError::Decode(_)))
                ));
                assert!(matches!(rows.next().now_or_never(), Some(None)));
                stream_ended_tx.send(()).unwrap();

                let result = rows.discard().await;
                match response {
                    UpdateResponse::Succeeded => assert_eq!(result.unwrap(), Some(3)),
                    UpdateResponse::Rejected => assert!(matches!(
                        result,
                        Err(RequestError::Database(error))
                            if error.code() == "22012"
                    )),
                    UpdateResponse::Disconnected => assert!(matches!(
                        result,
                        Err(RequestError::OutcomeUnknown(end))
                            if end.source().and_then(std::error::Error::source)
                                .and_then(|source| source.downcast_ref::<io::Error>())
                                .is_some_and(|source| source.kind() == io::ErrorKind::UnexpectedEof)
                    )),
                }
            };

            let server = async {
                let mut peer = Peer::accept(&listener).await;
                peer.extended(QUERY.as_bytes()).await;
                peer.start_rows(Type::INT4, 4, 1).await;
                peer.send(b'D', &int4_row(1)).await;
                peer.send(b'D', &int4_row(2)).await;
                stream_ended_rx.await.unwrap();

                peer.send(b'D', &int4_row(3)).await;
                match response {
                    UpdateResponse::Succeeded => peer.command(b"UPDATE 3\0", b"I").await,
                    UpdateResponse::Rejected => {
                        peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                            .await;
                        peer.send(b'Z', b"I").await;
                    }
                    UpdateResponse::Disconnected => {
                        peer.0.get_ref().shutdown(Shutdown::Write).unwrap();
                    }
                }
            };

            futures_util::join!(client, server);
        }
    })
    .expect("update completion was not delivered after the mapper error");
}

#[test]
fn an_invalid_row_is_reported_without_calling_the_mapper() {
    const QUERY: &str = "SELECT 1";

    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let mut rows = client
                .query::<()>(QUERY, ())
                .decode_with::<(), _>(|_| panic!("mapper received an invalid row"))
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::InvalidRow(_)))
            ));
            assert!(rows.next().await.is_none());
            assert_eq!(rows.discard().await.unwrap(), Some(1));
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;
            peer.send(b'D', b"\0\0").await;
            peer.command(b"SELECT 1\0", b"I").await;
        };

        futures_util::join!(client, server);
    })
    .expect("invalid row or query completion was not delivered");
}

#[test]
fn dropping_execute_arms_cleanup_while_the_server_is_silent() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (execute_seen_tx, execute_seen_rx) = oneshot::channel();
        let (timer_started_tx, timer_started_rx) = oneshot::channel();

        let client = async {
            let socket = Async::<TcpStream>::connect(address).await.unwrap();
            socket.get_ref().set_nodelay(true).unwrap();
            let timer_started = Cell::new(Some(timer_started_tx));
            let (client, driver) = startup_config()
                .connect_on(socket, move |_| {
                    let timer_started_tx = timer_started.take().unwrap();
                    async move {
                        timer_started_tx.send(()).unwrap();
                    }
                })
                .await
                .unwrap();
            assert!(driver_tx.send(driver).is_ok(), "driver receiver closed");

            let mut timer_started = pin!(async { timer_started_rx.await.unwrap() });
            {
                let mut execution = pin!(client.execute::<()>("UPDATE items SET value = 1", ()));
                assert!(futures_util::poll!(execution.as_mut()).is_pending());
                execute_seen_rx.await.unwrap();
                assert!(futures_util::poll!(timer_started.as_mut()).is_pending());
            }
            timer_started.await;
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.parse_and_bind(b"UPDATE items SET value = 1").await;
            peer.execute_and_sync().await;
            execute_seen_tx.send(()).unwrap();
            assert_eq!(peer.0.read(&mut [0; 1]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("dropping execute must wake cleanup without a server response");
}

#[test]
fn dropping_a_queued_query_keeps_its_sql_off_the_socket() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (rollback_seen_tx, rollback_seen_rx) = oneshot::channel();
        let (sentinel_queued_tx, sentinel_queued_rx) = oneshot::channel();

        let client = async {
            let mut client = connect(address, &driver_tx).await.unwrap();
            drop(client.transaction().await.unwrap());
            rollback_seen_rx.await.unwrap();

            let cancelled = client
                .query::<()>("UPDATE items SET value = 99", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            drop(cancelled);
            let sentinel = client
                .query::<()>("UPDATE items SET value = 2", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            sentinel_queued_tx.send(()).unwrap();

            assert_eq!(sentinel.discard().await.unwrap(), Some(2));
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            rollback_seen_tx.send(()).unwrap();
            sentinel_queued_rx.await.unwrap();

            peer.command(b"ROLLBACK\0", b"I").await;
            peer.extended(b"UPDATE items SET value = 2").await;
            peer.update(b"UPDATE 2\0").await;
        };

        futures_util::join!(client, server);
    })
    .expect("only the remaining query must reach the peer after rollback");
}

#[test]
fn returning_a_lease_with_an_open_sql_transaction_closes_the_connection_without_sending_sql() {
    const FAILING_SQL: &str = "SELECT 1 / value FROM items";

    for failed in [false, true] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let client = async {
                let pool = single_connection_pool(address, driver_tx);
                let lease = pool.acquire().await.unwrap();
                lease.execute::<()>("BEGIN", ()).await.unwrap();
                if failed {
                    lease.execute::<()>(FAILING_SQL, ()).await.unwrap_err();
                }
                drop(lease);

                let fresh = pool.acquire().await.unwrap();
                assert_eq!(
                    fresh
                        .execute::<()>("UPDATE items SET value = 1", ())
                        .await
                        .unwrap(),
                    Some(1)
                );
            };
            let server = async {
                let mut old = Peer::accept(&listener).await;
                old.parse_and_bind(b"BEGIN").await;
                old.execute_and_sync().await;
                old.send(b'1', b"").await;
                old.send(b'2', b"").await;
                old.command(b"BEGIN\0", b"T").await;
                if failed {
                    old.parse_and_bind(FAILING_SQL.as_bytes()).await;
                    old.execute_and_sync().await;
                    old.send(b'1', b"").await;
                    old.send(b'2', b"").await;
                    old.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                        .await;
                    old.send(b'Z', b"E").await;
                }

                assert_eq!(old.0.read(&mut [0]).await.unwrap(), 0);

                let mut fresh = Peer::accept(&listener).await;
                fresh
                    .execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                    .await;
            };
            futures_util::join!(client, server);
        })
        .expect("returning an open SQL transaction should close and free the connection slot");
    }
}

#[test]
fn returning_a_lease_while_sql_commit_is_in_flight_resets_and_reuses_the_connection() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (commit_seen_tx, commit_seen_rx) = oneshot::channel();
        let (lease_returned_tx, lease_returned_rx) = oneshot::channel();

        let client = async {
            let pool = single_connection_pool(address, driver_tx);
            let lease = pool.acquire().await.unwrap();
            lease.execute::<()>("BEGIN", ()).await.unwrap();
            let commit = lease
                .query::<()>("COMMIT", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            commit_seen_rx.await.unwrap();
            drop(commit);
            drop(lease);
            lease_returned_tx.send(()).unwrap();

            let lease = pool.acquire().await.unwrap();
            assert_eq!(
                lease
                    .execute::<()>("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        };
        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.parse_and_bind(b"BEGIN").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.command(b"BEGIN\0", b"T").await;

            peer.extended(b"COMMIT").await;
            commit_seen_tx.send(()).unwrap();
            lease_returned_rx.await.unwrap();
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'n', b"").await;
            peer.command(b"COMMIT\0", b"I").await;

            peer.simple(b"DISCARD ALL").await;
            peer.command(b"DISCARD ALL\0", b"I").await;
            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        };
        futures_util::join!(client, server);
    })
    .expect("a completed SQL commit should leave the returned connection reusable");
}

#[test]
fn a_failed_pool_reset_releases_capacity_for_a_fresh_connection() {
    let responses: &[&[(u8, &[u8])]] = &[
        &[
            (b'E', b"SERROR\0VERROR\0C42501\0Mreset denied\0\0"),
            (b'Z', b"I"),
        ],
        &[(b'C', b"UPDATE 1\0"), (b'Z', b"I")],
        &[(b'C', b"DISCARD ALL\0"), (b'Z', b"T")],
        &[
            (b'C', b"DISCARD ALL\0"),
            (b'S', b"client_encoding\0LATIN1\0"),
            (b'Z', b"I"),
        ],
    ];
    for messages in responses {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let (reset_seen_tx, reset_seen_rx) = oneshot::channel();
            let (acquire_pending_tx, acquire_pending_rx) = oneshot::channel();

            let client = async {
                let pool = single_connection_pool(address, driver_tx);
                let lease = pool.acquire().await.unwrap();
                drop(lease);
                reset_seen_rx.await.unwrap();

                let mut fresh = pin!(pool.acquire());
                assert!(
                    futures_util::poll!(fresh.as_mut()).is_pending(),
                    "pool lent the connection before reset completed"
                );
                acquire_pending_tx.send(()).unwrap();

                let fresh = fresh.await.unwrap();
                assert_eq!(
                    fresh
                        .execute::<()>("UPDATE items SET value = 1", ())
                        .await
                        .unwrap(),
                    Some(1)
                );
            };

            let server = async {
                let mut old = Peer::accept(&listener).await;
                old.simple(b"DISCARD ALL").await;
                reset_seen_tx.send(()).unwrap();
                acquire_pending_rx.await.unwrap();
                let mut response = Vec::new();
                for &(tag, body) in *messages {
                    append_backend_frame(&mut response, tag, body);
                }
                old.0.write_all(&response).await.unwrap();
                assert_eq!(old.0.read(&mut [0]).await.unwrap(), 0);

                let mut fresh = Peer::accept(&listener).await;
                fresh
                    .execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                    .await;
            };

            futures_util::join!(client, server);
        })
        .unwrap_or_else(|| {
            panic!("pool failed to replace a connection after reset sent {messages:?}")
        });
    }
}

#[test]
fn an_invalid_frame_length_retires_the_connection_and_reports_unknown_outcomes() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let select = client
                .query::<()>("SELECT value FROM items", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();
            let update = client
                .query::<()>("UPDATE items SET value = 1", ())
                .decode_with(|_| Ok(()))
                .await
                .unwrap();

            for result in [select.discard().await, update.discard().await] {
                let error = result.unwrap_err();
                assert!(matches!(
                    error,
                    RequestError::OutcomeUnknown(end)
                        if end.source().and_then(|source| source.downcast_ref::<ProtocolError>())
                            .and_then(std::error::Error::source)
                            .and_then(|source| source.downcast_ref::<io::Error>())
                            .is_some_and(|source| source.kind() == io::ErrorKind::InvalidData)
                ));
            }
            assert!(client.is_closed());
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.extended(b"SELECT value FROM items").await;
            peer.extended(b"UPDATE items SET value = 1").await;
            peer.start_rows(Type::TEXT, -1, 1).await;

            let mut header = BytesMut::new();
            header.put_u8(b'D');
            header.put_i32(3);
            peer.0.write_all(&header).await.unwrap();
            assert_eq!(peer.0.read(&mut [0]).await.unwrap(), 0);
        };

        futures_util::join!(client, server);
    })
    .expect("an invalid frame length must be rejected as soon as its header arrives");
}

#[test]
fn a_parse_error_during_prepare_leaves_the_connection_usable() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let result = client.prepare::<()>("SELECT FROM").await;
            assert!(matches!(
                result,
                Err(PrepareError::Request(RequestError::Database(error)))
                    if error.code() == "42601"
            ));
            assert_eq!(
                client
                    .execute::<()>("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            peer.prepare(b"SELECT FROM\0\0\0").await;
            peer.send(b'E', b"SERROR\0C42601\0Msyntax error\0\0").await;
            peer.send(b'Z', b"I").await;
            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        };

        futures_util::join!(client, server);
    })
    .expect("a parse error must be delivered and allow the next query");
}

#[test]
fn dropped_statements_close_in_a_pipeline_with_separate_syncs() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (closes_seen_tx, closes_seen_rx) = oneshot::channel();
        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            let first = client
                .prepare::<()>("UPDATE items SET value = 0")
                .await
                .unwrap();
            let second = client
                .prepare::<()>("UPDATE items SET value = 0")
                .await
                .unwrap();
            drop((first, second));

            closes_seen_rx.await.unwrap();
            assert_eq!(
                client
                    .execute::<()>("UPDATE items SET value = 3", ())
                    .await
                    .unwrap(),
                Some(3)
            );
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            let mut names = std::collections::HashSet::new();
            for _ in 0..2 {
                assert!(names.insert(peer.prepare(b"UPDATE items SET value = 0\0\0\0").await));
                peer.send(b'1', b"").await;
                peer.send(b't', b"\0\0").await;
                peer.send(b'n', b"").await;
                peer.send(b'Z', b"I").await;
            }

            while !names.is_empty() {
                let close = peer.read(b'C').await;
                assert!(names.remove(close.strip_prefix(b"S").unwrap()));
                assert!(peer.read(b'S').await.is_empty());
            }
            closes_seen_tx.send(()).unwrap();
            peer.send(b'E', b"SERROR\0CXX000\0Mresource cleanup failed\0\0")
                .await;
            peer.send(b'Z', b"I").await;
            peer.send(b'3', b"").await;
            peer.send(b'Z', b"I").await;
            peer.execute(b"UPDATE items SET value = 3", b"UPDATE 3\0")
                .await;
        };

        futures_util::join!(client, server);
    })
    .expect("both statement closes must reach the peer before either receives a response");
}

#[test]
fn dropping_prepare_before_parse_complete_closes_the_statement() {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        let (prepare_seen_tx, prepare_seen_rx) = oneshot::channel();
        let (prepare_cancelled_tx, prepare_cancelled_rx) = oneshot::channel();
        let (statement_closed_tx, statement_closed_rx) = oneshot::channel();

        let client = async {
            let client = connect(address, &driver_tx).await.unwrap();
            or(
                async {
                    let _ = client.prepare::<()>("SELECT 1").await;
                    panic!("prepare returned before ParseComplete");
                },
                async { prepare_seen_rx.await.unwrap() },
            )
            .await;
            prepare_cancelled_tx.send(()).unwrap();
            statement_closed_rx.await.unwrap();
        };

        let server = async {
            let mut peer = Peer::accept(&listener).await;
            let name = peer.prepare(b"SELECT 1\0\0\0").await;
            // The peer has read Parse, Describe, and Sync, but has not sent ParseComplete.
            prepare_seen_tx.send(()).unwrap();
            prepare_cancelled_rx.await.unwrap();
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.describe_value(Type::INT4, 4, 0).await;
            peer.send(b'Z', b"I").await;

            assert_eq!(
                peer.read(b'C').await.strip_prefix(b"S"),
                Some(name.as_slice())
            );
            assert!(peer.read(b'S').await.is_empty());
            peer.send(b'3', b"").await;
            peer.send(b'Z', b"I").await;
            statement_closed_tx.send(()).unwrap();
        };

        futures_util::join!(client, server);
    })
    .expect("the driver must close a statement prepared after cancellation");
}

#[test]
fn prepare_reports_parameter_mismatches_unless_the_server_reports_an_error() {
    for server_error in [false, true] {
        run_with_drivers(async |driver_tx| {
            let (address, listener) = listener();
            let (statement_closed_tx, statement_closed_rx) = oneshot::channel();
            let client = async {
                let client = connect(address, &driver_tx).await.unwrap();
                let result = client.prepare::<(Text,)>("SELECT $1").await;
                if server_error {
                    assert!(matches!(
                        result,
                        Err(PrepareError::Request(RequestError::Database(error)))
                            if error.code() == "42601"
                    ));
                } else {
                    assert!(matches!(
                        result,
                        Err(PrepareError::ParameterTypeMismatch { expected: [25], actual })
                            if actual == [23]
                    ));
                }
                statement_closed_rx.await.unwrap();
            };

            let server = async {
                let mut peer = Peer::accept(&listener).await;
                let name = peer.prepare(b"SELECT $1\0\0\x01\0\0\0\x19").await;
                peer.send(b'1', b"").await;
                peer.send(b't', b"\0\x01\0\0\0\x17").await;
                if server_error {
                    peer.send(b'E', b"SERROR\0C42601\0Msyntax error\0\0").await;
                } else {
                    peer.send(b'n', b"").await;
                }
                peer.send(b'Z', b"I").await;

                assert_eq!(
                    peer.read(b'C').await.strip_prefix(b"S"),
                    Some(name.as_slice())
                );
                assert!(peer.read(b'S').await.is_empty());
                peer.send(b'3', b"").await;
                peer.send(b'Z', b"I").await;
                statement_closed_tx.send(()).unwrap();
            };

            futures_util::join!(client, server);
        })
        .expect("a rejected prepare must close the statement after synchronization");
    }
}
