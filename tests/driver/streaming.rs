use std::cell::Cell;
use std::error::Error as _;
use std::io;
use std::net::{Shutdown, TcpStream};
use std::pin::pin;

use async_io::Async;
use asyncband::{mpsc, oneshot};
use bytes::{BufMut, BytesMut};
use fast_postgres::error::RequestError;
use fast_postgres::params::Int4;
use fast_postgres::postgres_types::Type;
use fast_postgres::{DecodeError, QueryError};
use futures_util::FutureExt;
use futures_util::io::AsyncWriteExt;
use futures_util::stream::StreamExt;

use super::{
    Peer, append_backend_frame, connect, int4_row, listener, run_with_drivers, run_with_peer,
    startup_config,
};

#[test]
fn a_later_query_can_read_a_large_row_and_discard_the_rest_while_an_earlier_result_is_unread() {
    const FIRST: &str = "SELECT value FROM items";
    const SECOND: &str = "UPDATE items SET value = value + 1 RETURNING payload";
    const VALUE_SIZE: usize = 32 * 1024 * 1024;

    run_with_peer(
        async |client| {
            let first = client
                .query(FIRST, ())
                .decode_as::<(i32,)>()
                .submit()
                .await
                .unwrap();
            let mut second = client
                .query(SECOND, ())
                .decode_with(|row| {
                    let value = row.try_get::<&str>(0)?;
                    Ok((value.len(), value.as_bytes().first().copied()))
                })
                .submit()
                .await
                .unwrap();

            assert_eq!(
                second.next().await.unwrap().unwrap(),
                (VALUE_SIZE, Some(b'x'))
            );
            assert_eq!(second.discard().await.unwrap(), Some(2));
            let mut first = first.map(|(value,)| value);
            assert_eq!(first.next().await.unwrap().unwrap(), 10);
            assert!(first.next().await.is_none());
            assert_eq!(first.rows_affected(), Some(1));
        },
        async |mut peer| {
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
        },
    )
    .expect("the second query must complete while the first still holds unread rows");
}

#[test]
fn row_stream_delivers_complete_rows_as_a_fragmented_response_arrives() {
    const QUERY: &str = "SELECT 12 / value AS value FROM items";

    let (first_row_received_tx, first_row_received_rx) = oneshot::channel();

    run_with_peer(
        async |client| {
            let mut rows = client
                .query(QUERY, ())
                .decode_with(|row| row.try_get::<i32>(0))
                .submit()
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
        },
        async |mut peer| {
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
        },
    )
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
    let (row_tx, mut row_rx) = mpsc::unbounded();

    run_with_peer(
        async |client| {
            let statement = client.prepare::<()>(QUERY).await.unwrap();
            for split in splits {
                let mut rows = client
                    .query_prepared(&statement, ())
                    .decode_as::<(Int4,)>()
                    .submit()
                    .await
                    .unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (12,));
                assert_eq!(rows.rows_affected(), None);
                row_tx.send(()).unwrap();
                assert_eq!(rows.next().await.unwrap().unwrap(), (6,));
                assert!(rows.next().await.is_none(), "split at {split}");
                assert_eq!(rows.rows_affected(), Some(2));
            }
        },
        async |mut peer| {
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
        },
    )
    .expect("a prepared query must deliver complete rows before reading more bytes");
}

#[test]
fn discard_skips_unread_returning_rows_and_waits_for_the_affected_count() {
    const QUERY: &str = "UPDATE items SET value = value + 1 RETURNING value";

    let (discard_pending_tx, discard_pending_rx) = oneshot::channel();

    run_with_peer(
        async |client| {
            let mut rows = client
                .query(QUERY, ())
                .decode_with(|row| row.try_get::<i32>(0))
                .submit()
                .await
                .unwrap()
                .map(|value| {
                    assert_ne!(value, 2, "discard must skip the unread row");
                    value
                });
            assert_eq!(rows.next().await.unwrap().unwrap(), 1);

            let mut discard = pin!(rows.discard());
            assert!(futures_util::poll!(discard.as_mut()).is_pending());
            discard_pending_tx.send(()).unwrap();

            assert_eq!(discard.await.unwrap(), Some(2));
        },
        async |mut peer| {
            peer.extended(QUERY.as_bytes()).await;
            peer.start_rows(Type::INT4, 4, 1).await;
            peer.send(b'D', &int4_row(1)).await;
            discard_pending_rx.await.unwrap();

            peer.send(b'D', &int4_row(2)).await;
            peer.command(b"UPDATE 2\0", b"I").await;
        },
    )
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
                    .query(QUERY, ())
                    .decode_with(|row| {
                        let value = row.try_get::<i32>(0)?;
                        if value == 2 {
                            return Err(DecodeError::custom("mapper rejected the row"));
                        }
                        Ok(value)
                    })
                    .submit()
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
                let mut execution = pin!(client.execute("UPDATE items SET value = 1", ()));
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
            peer.expect_closed().await;
        };

        futures_util::join!(client, server);
    })
    .expect("dropping execute must wake cleanup without a server response");
}

#[test]
fn dropping_a_queued_query_keeps_its_sql_off_the_socket() {
    let (rollback_seen_tx, rollback_seen_rx) = oneshot::channel();
    let (sentinel_queued_tx, sentinel_queued_rx) = oneshot::channel();

    run_with_peer(
        async |mut client| {
            drop(client.transaction().await.unwrap());
            rollback_seen_rx.await.unwrap();

            let cancelled = client
                .query("UPDATE items SET value = 99", ())
                .decode_as::<()>()
                .submit()
                .await
                .unwrap();
            drop(cancelled);
            let sentinel = client
                .query("UPDATE items SET value = 2", ())
                .decode_as::<()>()
                .submit()
                .await
                .unwrap();
            sentinel_queued_tx.send(()).unwrap();

            assert_eq!(sentinel.discard().await.unwrap(), Some(2));
        },
        async |mut peer| {
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            rollback_seen_tx.send(()).unwrap();
            sentinel_queued_rx.await.unwrap();

            peer.command(b"ROLLBACK\0", b"I").await;
            peer.extended(b"UPDATE items SET value = 2").await;
            peer.update(b"UPDATE 2\0").await;
        },
    )
    .expect("only the remaining query must reach the peer after rollback");
}
