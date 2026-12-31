use std::error::Error as _;

use asyncband::oneshot;
use fast_postgres::error::{ProtocolError, RequestError};
use fast_postgres::params::{Int4, Text};
use fast_postgres::postgres_types::Type;
use fast_postgres::{DecodeErrorKind, PrepareError, QueryError};
use futures_util::stream::StreamExt;

use super::{int4_row, or, run_with_peer};

#[test]
fn prepared_statements_reuse_returning_columns_for_binary_rows() {
    const QUERY: &str = "UPDATE items SET name = $1 RETURNING length(name) AS value";

    run_with_peer(
        async |client| {
            let statement = client.prepare::<(Text,)>(QUERY).await.unwrap();
            for (parameter, expected) in [("foo", 3), ("quux", 4)] {
                let mut rows = client
                    .query_prepared(&statement, (parameter,))
                    .decode_with(|row| {
                        assert_eq!(row.columns()[0].name(), "value");
                        row.try_get::<i32>(0)
                    })
                    .submit()
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), expected);
                assert!(rows.next().await.is_none());
            }
        },
        async |mut peer| {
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
        },
    )
    .expect("each execution should decode binary rows using the prepared RETURNING columns");
}

#[test]
fn prepared_selects_check_column_types_after_bind_even_without_rows() {
    run_with_peer(
async |client| {
            let statement = client
                .prepare::<()>("SELECT 1 AS value WHERE false")
                .await
                .unwrap();
            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<(Text,)>()
                .submit()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Request(RequestError::Database(error)))) if error.code() == "57014"
            ));

            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<(Text,)>()
                .submit()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::Decode(error)))
                    if error.kind() == DecodeErrorKind::TypeMismatch && error.column_index() == Some(0)
            ));
            assert_eq!(rows.discard().await.unwrap(), Some(0));

            let mut rows = client
                .query_prepared(&statement, ())
                .decode_as::<(Text,)>()
                .submit()
                .await
                .unwrap();
            assert!(matches!(
                rows.next().await,
                Some(Err(QueryError::RequestWithColumnError {
                    request: RequestError::Database(error),
                    columns,
                })) if error.code() == "57014" && columns.kind() == DecodeErrorKind::TypeMismatch
            ));
            assert_eq!(rows.discard().await.unwrap(), None);
},
async |mut peer| {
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
},
)
    .expect("only a successful Bind should trigger validation of prepared columns");
}

#[test]
fn prepared_selects_describe_the_portal_when_prepare_returns_no_columns() {
    for (tag, body) in [(b'n', b"".as_slice()), (b'T', b"\0\0".as_slice())] {
        run_with_peer(
            async |client| {
                let statement = client.prepare::<()>("SELECT 1 AS value").await.unwrap();
                let mut rows = client
                    .query_prepared(&statement, ())
                    .decode_as::<(Int4,)>()
                    .submit()
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (1,));
                assert!(rows.next().await.is_none());
            },
            async |mut peer| {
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
            },
        )
        .expect(
            "a SELECT without prepared columns should decode rows using the portal description",
        );
    }
}

#[test]
fn a_prepared_command_with_no_result_columns_returns_an_empty_stream() {
    run_with_peer(
        async |client| {
            let statement = client
                .prepare::<()>("UPDATE items SET value = 2")
                .await
                .unwrap();
            let mut rows = client
                .query_prepared(&statement, ())
                .decode_with::<(), _>(|_| {
                    panic!("an UPDATE without RETURNING must not decode a row")
                })
                .submit()
                .await
                .unwrap();
            assert!(rows.next().await.is_none());
            assert_eq!(rows.rows_affected(), Some(2));
        },
        async |mut peer| {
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
        },
    )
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
        run_with_peer(
            async |client| {
                let result = client.prepare::<()>("SELECT 1").await;
                assert!(matches!(
                    result,
                    Err(PrepareError::Request(RequestError::OutcomeUnknown(end)))
                        if end.source().is_some_and(|source| source.is::<ProtocolError>())
                ));
            },
            async |mut peer| {
                peer.prepare(b"SELECT 1\0\0\0").await;
                for &(tag, body) in *messages {
                    peer.send(tag, body).await;
                }
                peer.expect_closed().await;
            },
        )
        .unwrap_or_else(|| panic!("prepare did not reject messages {messages:?}"));
    }
}

#[test]
fn prepare_preserves_the_cause_of_a_malformed_parameter_description() {
    run_with_peer(
        async |client| {
            let Err(PrepareError::Request(RequestError::OutcomeUnknown(end))) =
                client.prepare::<()>("SELECT 1").await
            else {
                panic!("expected an unknown prepare outcome from a malformed ParameterDescription");
            };
            assert!(
                std::iter::successors(end.source(), |&source| source.source())
                    .any(|source| source.is::<bytes::TryGetError>())
            );
        },
        async |mut peer| {
            peer.prepare(b"SELECT 1\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0").await;
            peer.expect_closed().await;
        },
    )
    .expect("prepare did not report the malformed ParameterDescription");
}

#[test]
fn prepare_rejects_a_row_description_with_an_invalid_column_format() {
    run_with_peer(
        async |client| {
            let Err(PrepareError::Request(RequestError::OutcomeUnknown(end))) =
                client.prepare::<()>("SELECT 1").await
            else {
                panic!("expected an unknown prepare outcome from a malformed RowDescription");
            };
            assert!(
                end.source()
                    .is_some_and(|source| source.is::<ProtocolError>())
            );
        },
        async |mut peer| {
            peer.prepare(b"SELECT 1\0\0\0").await;
            peer.send(b'1', b"").await;
            peer.send(b't', b"\0\0").await;
            peer.describe_value(Type::INT4, 4, 2).await;
            peer.expect_closed().await;
        },
    )
    .expect("prepare did not report the malformed RowDescription");
}

#[test]
fn a_parse_error_during_prepare_leaves_the_connection_usable() {
    run_with_peer(
        async |client| {
            let result = client.prepare::<()>("SELECT FROM").await;
            assert!(matches!(
                result,
                Err(PrepareError::Request(RequestError::Database(error)))
                    if error.code() == "42601"
            ));
            assert_eq!(
                client
                    .execute("UPDATE items SET value = 1", ())
                    .await
                    .unwrap(),
                Some(1)
            );
        },
        async |mut peer| {
            peer.prepare(b"SELECT FROM\0\0\0").await;
            peer.send(b'E', b"SERROR\0C42601\0Msyntax error\0\0").await;
            peer.send(b'Z', b"I").await;
            peer.execute(b"UPDATE items SET value = 1", b"UPDATE 1\0")
                .await;
        },
    )
    .expect("a parse error must be delivered and allow the next query");
}

#[test]
fn dropped_statements_close_in_a_pipeline_with_separate_syncs() {
    let (closes_seen_tx, closes_seen_rx) = oneshot::channel();

    run_with_peer(
        async |client| {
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
                    .execute("UPDATE items SET value = 3", ())
                    .await
                    .unwrap(),
                Some(3)
            );
        },
        async |mut peer| {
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
        },
    )
    .expect("both statement closes must reach the peer before either receives a response");
}

#[test]
fn dropping_prepare_before_parse_complete_closes_the_statement() {
    let (prepare_seen_tx, prepare_seen_rx) = oneshot::channel();
    let (prepare_cancelled_tx, prepare_cancelled_rx) = oneshot::channel();
    let (statement_closed_tx, statement_closed_rx) = oneshot::channel();

    run_with_peer(
        async |client| {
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
        },
        async |mut peer| {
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
        },
    )
    .expect("the driver must close a statement prepared after cancellation");
}

#[test]
fn prepare_reports_parameter_mismatches_unless_the_server_reports_an_error() {
    for server_error in [false, true] {
        let (statement_closed_tx, statement_closed_rx) = oneshot::channel();

        run_with_peer(
            async |client| {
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
            },
            async |mut peer| {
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
            },
        )
        .expect("a rejected prepare must close the statement after synchronization");
    }
}
