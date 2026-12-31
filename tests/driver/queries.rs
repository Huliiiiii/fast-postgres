use std::error::Error as _;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use asyncband::mpsc;
use bytes::{Buf, BufMut, BytesMut};
use fast_postgres::error::{ExecuteError, ProtocolError, RequestError, SubmitError};
use fast_postgres::params::{Int4, Nullable, ParameterType, Text};
use fast_postgres::postgres_types::{Format, IsNull, Kind, Type, WasNull, WrongType};
use fast_postgres::{DecodeError, DecodeErrorKind, QueryError, blocking};
use futures_executor::block_on;
use futures_util::io::AsyncWriteExt;
use futures_util::stream::StreamExt;

use super::{
    DEADLINE, Peer, append_backend_frame, int4_row, listener, run_with_peer, startup_config,
    timeout,
};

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

    run_with_peer(
        async |client| {
            let encode_count = AtomicUsize::new(0);
            let text = |value| (TextValue::Text(value), &encode_count);
            let null = (TextValue::NullAfterWrite, &encode_count);
            client
                .execute(
                    "SELECT $1, $2, $3",
                    (
                        Nullable::<TextInput>::bind(Some(null)),
                        42,
                        TextInput::bind(text("abc")),
                    ),
                )
                .await
                .unwrap();
            assert_eq!(encode_count.load(Ordering::Relaxed), 2);

            client
                .execute_typed::<(TextInput, TextInput)>("SELECT $1, $2", (text("a"), text("bc")))
                .await
                .unwrap();
            assert_eq!(encode_count.load(Ordering::Relaxed), 4);
        },
        async |mut peer| {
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
        },
    )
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

    run_with_peer(
        async |client| {
            let error = client
                .execute_typed::<(Int4, FailingParameter)>("SELECT $1, $2", (42, ()))
                .await
                .unwrap_err();
            assert!(matches!(
                error,
                ExecuteError::Submission(SubmitError::Encode(_))
            ));
            assert!(error.source().unwrap().is::<InvalidParameterValue>());
        },
        async |mut peer| {
            peer.expect_closed().await;
        },
    )
    .expect("execute did not report the encoding failure before sending");
}

#[test]
fn query_decoding_reports_the_reason_a_column_could_not_be_decoded() {
    const WITHOUT_COLUMN: &str = "SELECT FROM items";
    const WITH_COLUMN: &str = "SELECT value FROM items";

    run_with_peer(
        async |client| {
            for (query, expected) in [
                (WITHOUT_COLUMN, DecodeErrorKind::ColumnNotFound),
                (WITH_COLUMN, DecodeErrorKind::TypeMismatch),
                (WITH_COLUMN, DecodeErrorKind::UnsupportedFormat),
                (WITH_COLUMN, DecodeErrorKind::UnknownType),
                (WITH_COLUMN, DecodeErrorKind::ValueDecode),
            ] {
                let mut rows = client
                    .query(query, ())
                    .decode_with(|row| {
                        if expected == DecodeErrorKind::ValueDecode {
                            assert_eq!(row.try_get::<Option<String>>(0).unwrap(), None);
                        }
                        row.try_get::<String>(0)
                    })
                    .submit()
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
        },
        async |mut peer| {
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
        },
    )
    .expect("each query must report its column decoding error");
}

#[test]
fn typed_queries_report_column_mismatches_even_without_rows() {
    const SELECT: &str = "SELECT (1 / value)::text FROM items";

    run_with_peer(
async |client| {
            let mut rows = client
                .query(SELECT, ())
                .decode_as::<(Text,)>()
                .submit()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Decode(error)))
                    if error.kind() == DecodeErrorKind::UnsupportedFormat && error.column_index() == Some(0)
            ));

            let mut rows = client
                .query(SELECT, ())
                .decode_as::<(Text,)>()
                .submit()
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
},
async |mut peer| {
            peer.extended(SELECT.as_bytes()).await;
            peer.start_rows(Type::TEXT, -1, 0).await;
            peer.command(b"SELECT 0\0", b"I").await;

            peer.extended(SELECT.as_bytes()).await;
            peer.start_rows(Type::VARCHAR, -1, 1).await;
            peer.send(b'E', b"SERROR\0C22012\0Mdivision by zero\0\0")
                .await;
            peer.send(b'Z', b"I").await;
},
)
    .expect("the typed query should report incompatible columns and any command error");
}

#[test]
fn typed_queries_report_missing_columns_when_the_server_sends_no_data() {
    const UPDATE: &str = "UPDATE items SET value = 1";
    const INVALID: &str = "SELECT FROM";

    run_with_peer(
async |client| {
            let rows = client
                .query(UPDATE, ())
                .decode_as::<(Int4,)>()
                .submit()
                .await
                .unwrap();
            assert_eq!(rows.discard().await.unwrap(), Some(1));

            let mut rows = client
                .query(UPDATE, ())
                .decode_as::<(Int4,)>()
                .submit()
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
                .query(UPDATE, ())
                .decode_as::<()>()
                .submit()
                .await
                .unwrap();
            assert!(rows.next().await.is_none());
            assert_eq!(rows.rows_affected(), Some(1));

            let error = client
                .query(UPDATE, ())
                .decode_as::<(Int4,)>()
                .collect_all()
                .await
                .unwrap_err();
            assert!(matches!(
                error,
                QueryError::RequestWithColumnError {
                    request: RequestError::Database(error),
                    columns,
                } if error.code() == "22012" && columns.kind() == DecodeErrorKind::ColumnCountMismatch
            ));

            let mut rows = client
                .query(INVALID, ())
                .decode_as::<(Int4,)>()
                .submit()
                .await
                .unwrap();
            let error = rows.next().await.unwrap().unwrap_err();
            assert!(matches!(
                error,
                QueryError::Request(RequestError::Database(error)) if error.code() == "42601"
            ));
},
async |mut peer| {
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
},
)
    .expect("missing columns should be reported only after the server describes the result");
}

#[test]
fn mapper_error_stops_decoding_and_allows_a_followup_query() {
    const QUERY: &str = "SELECT value FROM items";

    #[derive(Debug, thiserror::Error)]
    #[error("mapper rejected the row")]
    struct RejectedRow;

    run_with_peer(
        async |client| {
            let mut rows = client
                .query(QUERY, ())
                .decode_with(|row| {
                    let value = row.try_get::<i32>(0)?;
                    match value {
                        2 => Err(DecodeError::custom(RejectedRow)),
                        3 => panic!("the mapper must stop after rejecting the preceding row"),
                        _ => Ok(value),
                    }
                })
                .submit()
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
                    .execute("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        },
        async |mut peer| {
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
        },
    )
    .expect("the connection must continue after the mapper rejects a row");
}

#[test]
fn an_invalid_row_is_reported_without_calling_the_mapper() {
    const QUERY: &str = "SELECT 1";

    run_with_peer(
        async |client| {
            let mut rows = client
                .query(QUERY, ())
                .decode_with::<(), _>(|_| panic!("mapper received an invalid row"))
                .submit()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::InvalidRow(_)))
            ));
            assert!(rows.next().await.is_none());
            assert_eq!(rows.discard().await.unwrap(), Some(1));
        },
        async |mut peer| {
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;
            peer.send(b'D', b"\0\0").await;
            peer.command(b"SELECT 1\0", b"I").await;
        },
    )
    .expect("invalid row or query completion was not delivered");
}

#[test]
fn a_query_requires_command_or_empty_query_completion() {
    run_with_peer(
        async |client| {
            assert_eq!(client.execute("", ()).await.unwrap(), None);
            let result = client.execute("UPDATE items SET value = 1", ()).await;
            assert!(matches!(
                result,
                Err(ExecuteError::Request(RequestError::OutcomeUnknown(end)))
                    if end.source().is_some_and(|source| source.is::<ProtocolError>())
            ));
            assert!(client.is_closed());
        },
        async |mut peer| {
            peer.parse_and_bind(b"").await;
            peer.execute_and_sync().await;
            peer.send(b'1', b"").await;
            peer.send(b'2', b"").await;
            peer.send(b'I', b"").await;
            peer.send(b'Z', b"I").await;

            peer.parse_and_bind(b"UPDATE items SET value = 1").await;
            peer.execute_and_sync().await;
            peer.send(b'Z', b"I").await;
            peer.expect_closed().await;
        },
    )
    .expect("query completion was not delivered");
}

#[test]
fn an_invalid_frame_length_retires_the_connection_and_reports_unknown_outcomes() {
    run_with_peer(
        async |client| {
            let select = client
                .query("SELECT value FROM items", ())
                .decode_as::<()>()
                .submit()
                .await
                .unwrap();
            let update = client
                .query("UPDATE items SET value = 1", ())
                .decode_as::<()>()
                .submit()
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
        },
        async |mut peer| {
            peer.extended(b"SELECT value FROM items").await;
            peer.extended(b"UPDATE items SET value = 1").await;
            peer.start_rows(Type::TEXT, -1, 1).await;

            let mut header = BytesMut::new();
            header.put_u8(b'D');
            header.put_i32(3);
            peer.0.write_all(&header).await.unwrap();
            peer.expect_closed().await;
        },
    )
    .expect("an invalid frame length must be rejected as soon as its header arrives");
}

fn connect_blocking(address: SocketAddr) -> blocking::Client<TcpStream> {
    let socket = TcpStream::connect_timeout(&address, DEADLINE).unwrap();
    socket.set_read_timeout(Some(DEADLINE)).unwrap();
    socket.set_write_timeout(Some(DEADLINE)).unwrap();
    socket.set_nodelay(true).unwrap();
    startup_config().connect_blocking_on(socket).unwrap()
}

#[test]
fn dropping_unread_blocking_rows_skips_the_query_but_discard_runs_it() {
    let (address, listener) = listener();
    thread::scope(|scope| {
        scope.spawn(|| {
            block_on(timeout(DEADLINE, async {
                let mut peer = Peer::accept(&listener).await;
                peer.extended(b"UPDATE items SET value = 2").await;
                peer.update(b"UPDATE 2\0").await;
            }))
            .expect("only the discarded query should reach the peer");
        });

        let mut client = connect_blocking(address);
        drop(
            client
                .query("UPDATE items SET value = 1", ())
                .decode_as::<()>()
                .submit()
                .unwrap(),
        );
        let affected = client
            .query("UPDATE items SET value = 2", ())
            .discard()
            .unwrap();
        assert_eq!(affected, Some(2));
    });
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
                .query(sql, ())
                .decode_with(|row| row.try_get::<String>(0))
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
            .collect_all()
            .unwrap_err();
        assert!(
            matches!(error, QueryError::Request(RequestError::Database(error)) if error.code() == "22012")
        );

        let mut rows = client
            .query_prepared(&statement, ())
            .decode_as::<(Int4,)>()
            .submit()
            .unwrap()
            .map(|(value,)| value);
        assert_eq!(rows.next().unwrap().unwrap(), 12);
        row_tx.send(()).unwrap();
        assert!(matches!(
            rows.next(),
            Some(Err(QueryError::Request(RequestError::Database(error)))) if error.code() == "22012"
        ));
        assert!(rows.next().is_none());
        drop(rows);
        assert_eq!(client.execute(NEXT_COMMAND, ()).unwrap(), Some(2));
    });
}
