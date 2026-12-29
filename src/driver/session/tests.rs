use std::error::Error;
use std::io;
use std::time::{Duration, Instant};

use asyncband::mpsc;
use bytes::Bytes;
use futures_channel::oneshot;

use crate::driver;
use crate::error::{DispatchFailure, ProtocolError, RequestError};
use crate::wire;

use super::{DEFAULT_CLEANUP_TIMEOUT, Session, SessionStep, WriteAction};

fn return_lease(session: &mut Session, now: Instant) -> oneshot::Receiver<u64> {
    let (lease_return_tx, lease_return_rx) = oneshot::channel();
    session.control(
        driver::ControlMessage::ReturnLease {
            lease_generation: 1,
            on_return: Box::new(move |generation| {
                let _ = lease_return_tx.send(generation);
            }),
        },
        || now,
    );
    lease_return_rx
}

fn stage_query(
    session: &mut Session,
    now: Instant,
) -> oneshot::Receiver<Result<Option<u64>, RequestError>> {
    let (completion_tx, completion_rx) = oneshot::channel();
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes: Bytes::from_static(b"request"),
        command: driver::RequestCommand::Query {
            named_statement: None,
            output: driver::QueryOutput::Streaming {
                row_events_tx: None,
                completion_tx,
            },
        },
    }));
    session.advance(|| now).unwrap();
    completion_rx
}

#[test]
fn ready_rejects_a_partial_query_after_completing_the_previous_query() {
    let mut session = Session::new();
    let now = Instant::now();
    let mut first_completion_rx = stage_query(&mut session, now);
    session.wrote(Ok(7)).unwrap();
    let mut second_completion_rx = stage_query(&mut session, now);
    session.wrote(Ok(1)).unwrap();

    session
        .receive_data(b"C\0\0\0\rUPDATE 7\0Z\0\0\0\x05IZ\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    assert_eq!(
        first_completion_rx.try_recv().unwrap().unwrap().unwrap(),
        Some(7)
    );
    assert!(matches!(second_completion_rx.try_recv(), Ok(None)));

    let Err(error) = session.advance(|| now) else {
        panic!("premature ReadyForQuery completed a partially written request");
    };
    assert!(
        error
            .source()
            .is_some_and(|source| source.is::<ProtocolError>())
    );
    session.close(&error);
    assert!(matches!(
        second_completion_rx.try_recv().unwrap(),
        Some(Err(RequestError::OutcomeUnknown(_)))
    ));
}

#[test]
fn cancelling_a_staged_query_preserves_the_previous_query_response() {
    let mut session = Session::new();
    let now = Instant::now();
    let mut first_completion_rx = stage_query(&mut session, now);
    session.wrote(Ok(7)).unwrap();
    let second_completion_rx = stage_query(&mut session, now);
    drop(second_completion_rx);

    assert!(matches!(session.next_write_action(), WriteAction::Discard));
    session.discard_write();
    assert!(matches!(session.next_write_action(), WriteAction::Flush));

    session
        .receive_data(b"C\0\0\0\rUPDATE 7\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    assert_eq!(
        first_completion_rx.try_recv().unwrap().unwrap().unwrap(),
        Some(7)
    );
}

#[test]
fn a_query_is_not_dispatched_when_its_first_write_returns_zero() {
    let mut session = Session::new();
    let mut completion_rx = stage_query(&mut session, Instant::now());
    let error = session.wrote(Ok(0)).unwrap_err();
    assert_eq!(
        error
            .source()
            .and_then(|source| source.source())
            .unwrap()
            .downcast_ref::<io::Error>()
            .unwrap()
            .kind(),
        io::ErrorKind::WriteZero
    );

    session.close(&error);
    assert!(matches!(
        completion_rx.try_recv().unwrap(),
        Some(Err(RequestError::NotDispatched(
            DispatchFailure::SessionEnded(_)
        )))
    ));
}

#[test]
fn malformed_messages_gain_operation_context_only_after_a_request_starts_writing() {
    for sent in [false, true] {
        let mut session = Session::new();
        let now = Instant::now();
        let (completion_tx, _completion_rx) = oneshot::channel();
        session.receive_request(Some(driver::Request {
            lease_generation: 1,
            scope_id: 0,
            bytes: Bytes::from_static(b"request"),
            command: driver::RequestCommand::Query {
                named_statement: None,
                output: driver::QueryOutput::Streaming {
                    row_events_tx: None,
                    completion_tx,
                },
            },
        }));
        session.advance(|| now).unwrap();
        if sent {
            session.wrote(Ok(1)).unwrap();
        }
        session.receive_data(b"C\0\0\0\x06\xff\0").unwrap();

        let Err(error) = session.advance(|| now) else {
            panic!("expected an invalid UTF-8 CommandComplete tag");
        };
        let cause = error
            .source()
            .unwrap()
            .downcast_ref::<ProtocolError>()
            .unwrap();
        let source = cause.source().unwrap();
        let source = if sent {
            source
                .downcast_ref::<ProtocolError>()
                .unwrap()
                .source()
                .unwrap()
        } else {
            source
        };
        assert!(source.is::<std::str::Utf8Error>());
    }
}

#[test]
fn an_older_ready_and_a_partial_request_error_reach_their_own_queries() {
    let mut session = Session::new();
    let now = Instant::now();
    let submit = |session: &mut Session| {
        let (completion_tx, completion_rx) = oneshot::channel();
        session.receive_request(Some(driver::Request {
            lease_generation: 1,
            scope_id: 0,
            bytes: Bytes::from_static(b"request"),
            command: driver::RequestCommand::Query {
                named_statement: None,
                output: driver::QueryOutput::Streaming {
                    row_events_tx: None,
                    completion_tx,
                },
            },
        }));
        session.advance(|| now).unwrap();
        completion_rx
    };
    let mut first_completion_rx = submit(&mut session);
    session.wrote(Ok(7)).unwrap();
    let mut second_completion_rx = submit(&mut session);
    session.wrote(Ok(1)).unwrap();

    session
        .receive_data(b"C\0\0\0\rUPDATE 7\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    session.advance(|| now).unwrap();
    assert_eq!(
        first_completion_rx.try_recv().unwrap().unwrap().unwrap(),
        Some(7)
    );
    assert!(matches!(second_completion_rx.try_recv(), Ok(None)));

    let body = b"SERROR\0C42601\0Msyntax error\0\0";
    let mut frame = vec![b'E'];
    frame.extend_from_slice(&((body.len() as u32) + 4).to_be_bytes());
    frame.extend_from_slice(body);
    session.receive_data(&frame).unwrap();
    session.advance(|| now).unwrap();
    assert!(matches!(second_completion_rx.try_recv(), Ok(None)));

    session.wrote(Ok(6)).unwrap();
    session.receive_data(b"Z\0\0\0\x05I").unwrap();
    session.advance(|| now).unwrap();
    assert!(matches!(
        second_completion_rx.try_recv().unwrap(),
        Some(Err(RequestError::Database(error))) if error.code() == "42601"
    ));
}

#[test]
fn lease_return_drains_partially_written_queries_before_reuse() {
    #[derive(Clone, Copy)]
    enum ScheduledEvent {
        ReturnLease,
        DropSecondCompletion,
        FinishFirstQuery,
        RejectSecondQuery,
    }
    use ScheduledEvent::{DropSecondCompletion, FinishFirstQuery, RejectSecondQuery, ReturnLease};

    let drain_grace = Duration::from_millis(500);
    let schedules: &[(&[_], _)] = &[
        (
            &[ReturnLease, FinishFirstQuery, RejectSecondQuery],
            DEFAULT_CLEANUP_TIMEOUT,
        ),
        (
            &[
                ReturnLease,
                DropSecondCompletion,
                FinishFirstQuery,
                RejectSecondQuery,
            ],
            DEFAULT_CLEANUP_TIMEOUT,
        ),
        (
            &[
                DropSecondCompletion,
                ReturnLease,
                FinishFirstQuery,
                RejectSecondQuery,
            ],
            drain_grace,
        ),
        (
            &[
                FinishFirstQuery,
                DropSecondCompletion,
                ReturnLease,
                RejectSecondQuery,
            ],
            drain_grace,
        ),
        (
            &[
                FinishFirstQuery,
                RejectSecondQuery,
                DropSecondCompletion,
                ReturnLease,
            ],
            drain_grace,
        ),
    ];
    let syntax_error = b"E\0\0\0\x21SERROR\0C42601\0Msyntax error\0\0";
    for &(schedule, expected_timeout) in schedules {
        let mut session = Session::new();
        let now = Instant::now();
        let submit = |session: &mut Session, lease, bytes: &'static [u8]| {
            let (completion_tx, completion_rx) = oneshot::channel();
            assert!(session.can_receive_request());
            session.receive_request(Some(driver::Request {
                lease_generation: lease,
                scope_id: 0,
                bytes: Bytes::from_static(bytes),
                command: driver::RequestCommand::Query {
                    named_statement: None,
                    output: driver::QueryOutput::Streaming {
                        row_events_tx: None,
                        completion_tx,
                    },
                },
            }));
            completion_rx
        };
        let receive = |session: &mut Session, frame: &[u8], now| {
            session.receive_data(frame).unwrap();
            session.advance(|| now).unwrap();
        };

        let mut first_completion_rx = submit(&mut session, 1, b"first");
        session.advance(|| now).unwrap();
        session.wrote(Ok(5)).unwrap();
        let mut second_completion_rx = Some(submit(&mut session, 1, b"second"));
        session.advance(|| now).unwrap();
        session.wrote(Ok(1)).unwrap();

        let mut lease_return_rx = None;
        for event in schedule {
            match event {
                ReturnLease => lease_return_rx = Some(return_lease(&mut session, now)),
                DropSecondCompletion => drop(second_completion_rx.take()),
                FinishFirstQuery => {
                    receive(&mut session, b"D\0\0\0\x0b\0\x01\0\0\0\x01a", now);
                    receive(&mut session, b"C\0\0\0\rUPDATE 7\0", now);
                    receive(&mut session, b"Z\0\0\0\x05I", now);
                    assert_eq!(
                        first_completion_rx.try_recv().unwrap().unwrap().unwrap(),
                        Some(7)
                    );
                }
                RejectSecondQuery => receive(&mut session, syntax_error, now),
            }
            assert!(matches!(
                session.next_write_action(),
                WriteAction::Write(b"econd")
            ));
            if let Some(second_completion_rx) = &mut second_completion_rx {
                assert!(matches!(second_completion_rx.try_recv(), Ok(None)));
            }
            if let Some(lease_return_rx) = &mut lease_return_rx {
                assert!(matches!(lease_return_rx.try_recv(), Ok(None)));
            }
        }
        let mut lease_return_rx = lease_return_rx.unwrap();

        let return_deadline = now + DEFAULT_CLEANUP_TIMEOUT;
        let drain_deadline = now + expected_timeout;
        let finish_at = if expected_timeout == DEFAULT_CLEANUP_TIMEOUT {
            now + drain_grace + Duration::from_millis(1)
        } else {
            now
        };
        assert!(matches!(
            session.advance(|| finish_at).unwrap(),
            SessionStep::Wait { cleanup_deadline: Some(time) } if time == drain_deadline
        ));
        session.wrote(Ok(5)).unwrap();
        receive(&mut session, b"Z\0\0\0\x05I", finish_at);
        if let Some(second_completion_rx) = &mut second_completion_rx {
            assert!(matches!(
                second_completion_rx.try_recv().unwrap(),
                Some(Err(RequestError::Database(error))) if error.code() == "42601"
            ));
        }

        let mut stale_completion_rx = submit(&mut session, 1, b"stale");
        session.advance(|| finish_at).unwrap();
        let WriteAction::Write(reset) = session.next_write_action() else {
            panic!("expected lease reset");
        };
        assert_eq!(reset, wire::simple("DISCARD ALL").unwrap().as_ref());
        session.wrote(Ok(reset.len())).unwrap();

        let now = now + Duration::from_millis(501);
        assert!(matches!(
            session.advance(|| now).unwrap(),
            SessionStep::Wait { cleanup_deadline: Some(time) } if time == return_deadline
        ));
        receive(&mut session, b"C\0\0\0\x10DISCARD ALL\0", now);
        assert!(matches!(lease_return_rx.try_recv(), Ok(None)));
        assert!(matches!(stale_completion_rx.try_recv(), Ok(None)));
        receive(&mut session, b"Z\0\0\0\x05I", now);
        let next_lease = lease_return_rx.try_recv().unwrap().unwrap();
        session.advance(|| now).unwrap();
        assert!(matches!(
            stale_completion_rx.try_recv().unwrap(),
            Some(Err(RequestError::NotDispatched(
                DispatchFailure::LeaseInactive
            )))
        ));

        let mut fresh_completion_rx = submit(&mut session, next_lease, b"fresh");
        session.advance(|| now).unwrap();
        assert!(matches!(
            session.next_write_action(),
            WriteAction::Write(b"fresh")
        ));
        session.wrote(Ok(5)).unwrap();
        receive(&mut session, b"C\0\0\0\rUPDATE 1\0", now);
        receive(&mut session, b"Z\0\0\0\x05I", now);
        assert_eq!(
            fresh_completion_rx.try_recv().unwrap().unwrap().unwrap(),
            Some(1)
        );
    }
}

#[test]
fn a_query_completes_with_fragmented_io() {
    let mut session = Session::new();
    let now = Instant::now();
    let bytes = wire::simple("UPDATE items SET value = 1").unwrap();
    let (completion_tx, mut completion_rx) = oneshot::channel();
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes: bytes.clone(),
        command: driver::RequestCommand::Query {
            named_statement: None,
            output: driver::QueryOutput::Streaming {
                row_events_tx: None,
                completion_tx,
            },
        },
    }));
    session.advance(|| now).unwrap();
    session.wrote(Ok(3)).unwrap();
    assert!(
        matches!(session.next_write_action(), WriteAction::Write(outgoing) if outgoing == &bytes[3..])
    );
    session.wrote(Ok(bytes.len() - 3)).unwrap();
    session.flushed(Ok(())).unwrap();

    session.receive_data(b"C\0\0").unwrap();
    session.advance(|| now).unwrap();
    assert!(matches!(completion_rx.try_recv(), Ok(None)));
    session.receive_data(b"\0\rUPDATE 7\0").unwrap();
    session.advance(|| now).unwrap();
    assert!(matches!(completion_rx.try_recv(), Ok(None)));
    session.receive_data(b"Z\0\0\0\x05I").unwrap();
    session.advance(|| now).unwrap();
    assert_eq!(completion_rx.try_recv().unwrap().unwrap().unwrap(), Some(7));
}

#[test]
fn a_query_with_a_closed_row_receiver_keeps_waiting_for_completion() {
    let mut session = Session::new();
    let now = Instant::now();
    let bytes = wire::simple("SELECT WHERE false").unwrap();
    let write_len = bytes.len();
    let (completion_tx, mut completion_rx) = oneshot::channel();
    let (row_events_tx, row_events_rx) = mpsc::bounded(driver::RESULT_QUEUE_CAPACITY);
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes,
        command: driver::RequestCommand::Query {
            named_statement: None,
            output: driver::QueryOutput::Streaming {
                row_events_tx: Some(row_events_tx),
                completion_tx,
            },
        },
    }));
    session.advance(|| now).unwrap();
    session.wrote(Ok(write_len)).unwrap();
    session.flushed(Ok(())).unwrap();

    drop(row_events_rx);
    let after_cleanup_timeout = now + DEFAULT_CLEANUP_TIMEOUT;
    session.advance(|| now).unwrap();
    session.advance(|| after_cleanup_timeout).unwrap();
    session
        .receive_data(b"T\0\0\0\x06\0\0C\0\0\0\rSELECT 0\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| after_cleanup_timeout).unwrap();

    assert_eq!(completion_rx.try_recv().unwrap().unwrap().unwrap(), Some(0));
}

#[test]
fn dropping_query_completion_lets_the_session_drain_a_blocked_row_stream() {
    let mut session = Session::new();
    let now = Instant::now();
    let bytes = wire::simple("SELECT 42").unwrap();
    let write_len = bytes.len();
    let (completion_tx, completion_rx) = oneshot::channel();
    let (row_events_tx, _row_events_rx) = mpsc::bounded(driver::RESULT_QUEUE_CAPACITY);
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes,
        command: driver::RequestCommand::Query {
            named_statement: None,
            output: driver::QueryOutput::Streaming {
                row_events_tx: Some(row_events_tx),
                completion_tx,
            },
        },
    }));
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Wait {
            cleanup_deadline: None
        }
    ));
    session.wrote(Ok(write_len)).unwrap();
    session.flushed(Ok(())).unwrap();

    let row_length = wire::TARGET_ROW_BATCH_BYTES / 2;
    let mut row = vec![0; row_length];
    row[0] = b'D';
    row[1..wire::HEADER_LEN].copy_from_slice(&((row_length - 1) as u32).to_be_bytes());
    row[6] = 1;
    row[7..11].copy_from_slice(&((row_length - 11) as u32).to_be_bytes());
    for _ in 0..=driver::RESULT_QUEUE_CAPACITY {
        session.receive_data(&row).unwrap();
        assert!(matches!(
            session.advance(|| now).unwrap(),
            SessionStep::Recheck
        ));
    }
    assert!(session.backend_receiver().delivery_target().is_some());
    assert!(!session.backend_receiver().can_read());

    drop(completion_rx);
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Wait {
            cleanup_deadline: Some(_)
        }
    ));
    assert!(session.backend_receiver().can_read());
    session.receive_data(&row).unwrap();
    session
        .receive_data(b"C\0\0\0\x0eSELECT 42\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Recheck
    ));
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Wait {
            cleanup_deadline: None
        }
    ));
}

#[test]
fn abandoned_queries_share_one_drain_deadline_from_lease_return() {
    let mut session = Session::new();
    let now = Instant::now();
    let submit = |session: &mut Session, written| {
        let (completion_tx, completion_rx) = oneshot::channel();
        session.receive_request(Some(driver::Request {
            lease_generation: 1,
            scope_id: 0,
            bytes: Bytes::from_static(b"request"),
            command: driver::RequestCommand::Query {
                named_statement: None,
                output: driver::QueryOutput::Streaming {
                    row_events_tx: None,
                    completion_tx,
                },
            },
        }));
        session.advance(|| now).unwrap();
        session.wrote(Ok(written)).unwrap();
        completion_rx
    };
    let first_completion_rx = submit(&mut session, 7);
    let second_completion_rx = submit(&mut session, 1);
    drop((first_completion_rx, second_completion_rx));

    let returned_at = now + Duration::from_secs(1);
    let mut lease_return_rx = return_lease(&mut session, returned_at);
    let deadline = returned_at + Duration::from_millis(500);
    assert!(matches!(
        session.advance(|| returned_at).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));

    let first_done_at = returned_at + Duration::from_millis(250);
    session
        .receive_data(b"C\0\0\0\rUPDATE 7\0Z\0\0\0\x05I")
        .unwrap();
    assert!(matches!(
        session.advance(|| first_done_at).unwrap(),
        SessionStep::Recheck
    ));
    assert!(matches!(
        session.next_write_action(),
        WriteAction::Write(b"equest")
    ));

    let just_before_deadline = deadline - Duration::from_millis(1);
    assert!(matches!(
        session.advance(|| just_before_deadline).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));
    let Err(error) = session.advance(|| deadline) else {
        panic!("expected the partially written query to exhaust the lease drain grace");
    };
    assert!(error.is_cleanup_timeout());
    session.close(&error);
    assert!(lease_return_rx.try_recv().is_err());
}

#[test]
fn lease_return_preserves_an_earlier_query_abandonment_deadline() {
    let mut session = Session::new();
    let now = Instant::now();
    let bytes = wire::simple("SELECT 1").unwrap();
    let write_len = bytes.len();
    let (completion_tx, completion_rx) = oneshot::channel();
    let (row_events_tx, row_events_rx) = mpsc::bounded(driver::RESULT_QUEUE_CAPACITY);
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes,
        command: driver::RequestCommand::Query {
            named_statement: None,
            output: driver::QueryOutput::Streaming {
                row_events_tx: Some(row_events_tx),
                completion_tx,
            },
        },
    }));
    session.advance(|| now).unwrap();
    session.wrote(Ok(write_len)).unwrap();

    drop(row_events_rx);
    drop(completion_rx);
    let deadline = now + DEFAULT_CLEANUP_TIMEOUT;
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));

    let returned_at = deadline - Duration::from_millis(100);
    assert!(matches!(
        session.advance(|| returned_at).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));
    let mut lease_return_rx = return_lease(&mut session, returned_at);
    assert!(matches!(
        session.advance(|| returned_at).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));

    let Err(error) = session.advance(|| deadline) else {
        panic!("expected the original query abandonment deadline to expire");
    };
    assert!(error.is_cleanup_timeout());
    session.close(&error);
    assert!(lease_return_rx.try_recv().is_err());
}

#[test]
fn lease_return_waits_for_a_sent_commit_past_the_query_drain_grace() {
    let mut session = Session::new();
    let now = Instant::now();
    let (begin_completion_tx, mut begin_completion_rx) = oneshot::channel();
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 0,
        bytes: Bytes::new(),
        command: driver::RequestCommand::Begin {
            id: 1,
            completion_tx: begin_completion_tx,
        },
    }));
    session.advance(|| now).unwrap();
    let WriteAction::Write(begin) = session.next_write_action() else {
        panic!("expected BEGIN");
    };
    session.wrote(Ok(begin.len())).unwrap();
    session
        .receive_data(b"C\0\0\0\x0aBEGIN\0Z\0\0\0\x05T")
        .unwrap();
    session.advance(|| now).unwrap();
    begin_completion_rx.try_recv().unwrap().unwrap().unwrap();

    let (commit_completion_tx, mut commit_completion_rx) = oneshot::channel();
    session.receive_request(Some(driver::Request {
        lease_generation: 1,
        scope_id: 1,
        bytes: Bytes::new(),
        command: driver::RequestCommand::Finish(driver::TransactionFinishRequest::Commit(
            commit_completion_tx,
        )),
    }));
    session.advance(|| now).unwrap();
    let WriteAction::Write(commit) = session.next_write_action() else {
        panic!("expected COMMIT");
    };
    assert_eq!(commit, wire::simple("COMMIT").unwrap().as_ref());
    session.wrote(Ok(commit.len())).unwrap();

    let mut lease_return_rx = return_lease(&mut session, now);
    let return_deadline = now + DEFAULT_CLEANUP_TIMEOUT;
    let now = now + Duration::from_millis(501);
    assert!(matches!(
        session.advance(|| now).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == return_deadline
    ));
    session
        .receive_data(b"C\0\0\0\x0bCOMMIT\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    commit_completion_rx.try_recv().unwrap().unwrap().unwrap();
    assert!(matches!(lease_return_rx.try_recv(), Ok(None)));

    session.advance(|| now).unwrap();
    let WriteAction::Write(reset) = session.next_write_action() else {
        panic!("expected lease reset after COMMIT");
    };
    assert_eq!(reset, wire::simple("DISCARD ALL").unwrap().as_ref());
    session.wrote(Ok(reset.len())).unwrap();
    session
        .receive_data(b"C\0\0\0\x10DISCARD ALL\0Z\0\0\0\x05I")
        .unwrap();
    session.advance(|| now).unwrap();
    lease_return_rx.try_recv().unwrap().unwrap();
}

#[test]
fn lease_return_expires_at_the_supplied_cleanup_deadline() {
    let mut session = Session::new();
    let now = Instant::now();
    let deadline = now + DEFAULT_CLEANUP_TIMEOUT;
    let mut lease_return_rx = return_lease(&mut session, now);

    let before_deadline = deadline - Duration::from_millis(1);
    assert!(matches!(
        session.advance(|| before_deadline).unwrap(),
        SessionStep::Wait { cleanup_deadline: Some(time) } if time == deadline
    ));
    session.wrote(Ok(1)).unwrap();
    let Err(error) = session.advance(|| deadline) else {
        panic!("lease return should time out at its cleanup deadline");
    };
    assert!(error.is_cleanup_timeout());
    session.close(&error);
    assert!(lease_return_rx.try_recv().is_err());
}
