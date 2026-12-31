use std::error::Error as _;
use std::io;
use std::net::{Shutdown, SocketAddr};
use std::num::NonZeroUsize;
use std::pin::pin;
use std::time::Duration;

use asyncband::mpsc::UnboundedSender;
use asyncband::oneshot;
use fast_postgres::error::{DatabaseError, DispatchFailure, ProtocolError, RequestError};
use fast_postgres::{Driver, Pool, TransactionError};
use futures_util::io::AsyncWriteExt;

use super::{
    Peer, append_backend_frame, connect, int4_row, listener, or, run_with_drivers, run_with_peer,
    timeout,
};

#[test]
fn managed_begin_leaves_an_open_sql_transaction_untouched() {
    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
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
        },
    )
    .expect("managed BEGIN rejection or SQL rollback was not delivered");
}

#[test]
fn cancelled_begin_rolls_back_before_the_connection_resumes_queries() {
    let (begin_seen_tx, begin_seen_rx) = oneshot::channel();
    let (begin_cancelled_tx, begin_cancelled_rx) = oneshot::channel();
    let (rollback_seen_tx, rollback_seen_rx) = oneshot::channel();
    let (query_queued_tx, query_queued_rx) = oneshot::channel();

    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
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
        },
    )
    .expect("BEGIN cancellation and rollback timed out");
}

#[test]
fn an_unpolled_commit_keeps_the_transaction_open_until_dropped() {
    let (commit_created_tx, commit_created_rx) = oneshot::channel();
    let (cancel_tx, cancel_rx) = oneshot::channel();

    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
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
        },
    )
    .expect("dropping the unpolled commit must roll back before the next query");
}

#[test]
fn parent_commit_is_sent_after_savepoint_creation_fails() {
    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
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
        },
    )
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
    run_with_peer(
        async |mut client| {
            let transaction = client.transaction().await.unwrap();
            let error = transaction.rollback().await.unwrap_err();
            let RequestError::Database(error) = error else {
                panic!("expected the server's rollback error, got {error:?}");
            };
            assert_eq!(error.code(), "XX000");
            assert!(client.is_closed());
        },
        async |mut peer| {
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            peer.send(b'E', b"SERROR\0CXX000\0Mrollback failure\0\0")
                .await;
            peer.send(b'Z', b"E").await;
            peer.expect_closed().await;
        },
    )
    .expect("rollback error was not delivered");
}

#[test]
fn an_undispatched_query_reports_the_cleanup_error_that_retired_the_session() {
    let (query_queued_tx, query_queued_rx) = oneshot::channel();

    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
            peer.simple(b"BEGIN").await;
            peer.command(b"BEGIN\0", b"T").await;
            peer.simple(b"ROLLBACK").await;
            query_queued_rx.await.unwrap();
            peer.send(b'E', b"SERROR\0CXX000\0Mrollback failure\0\0")
                .await;
            peer.send(b'Z', b"E").await;
            peer.expect_closed().await;
        },
    )
    .expect("cleanup error was not delivered");
}

#[test]
fn queries_resume_when_a_cancelled_commit_is_rejected() {
    let (commit_seen_tx, commit_seen_rx) = oneshot::channel();
    let (commit_cancelled_tx, commit_cancelled_rx) = oneshot::channel();

    run_with_peer(
        async |mut client| {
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
        },
        async |mut peer| {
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
        },
    )
    .expect("the next query must run after PostgreSQL rejects the commit");
}

fn single_connection_pool(address: SocketAddr, driver_tx: UnboundedSender<Driver>) -> Pool {
    Pool::with_connector(NonZeroUsize::MIN, move || {
        let driver_tx = driver_tx.clone();
        async move { connect(address, &driver_tx).await }
    })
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

                old.expect_closed().await;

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
                old.expect_closed().await;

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
