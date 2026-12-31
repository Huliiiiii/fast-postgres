use std::error::Error as _;
use std::future::pending;
use std::num::NonZeroU32;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::task::{Wake, Waker};

use postgres_types::IsNull;

use crate::Client;
use crate::error::{ExecuteError, OperationError, OutcomeUnknownCause, SubmitError};
use crate::params::ParameterType;

use super::*;

fn client_and_driver() -> (Client, SessionDriver) {
    let (handle, lease, driver) = SessionDriver::new();
    (Client::new(handle, lease), driver)
}

#[derive(Default)]
struct Notified(AtomicBool);

impl Wake for Notified {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct FailingParameter;

impl ParameterType for FailingParameter {
    const OID: NonZeroU32 = NonZeroU32::new(23).unwrap();
    type Value<'a> = ();

    fn encode(
        _: &Self::Value<'_>,
        _: &mut bytes::BytesMut,
    ) -> Result<IsNull, Box<dyn std::error::Error + Send + Sync>> {
        Err("test parameter cannot be encoded".into())
    }
}

#[test]
fn a_full_request_queue_defers_encoding_until_admission() {
    let (client, driver) = client_and_driver();
    let notified = Arc::new(Notified::default());
    let waker = Waker::from(Arc::clone(&notified));
    let mut cx = Context::from_waker(&waker);

    for _ in 0..MAX_QUEUED {
        assert!(matches!(
            pin!(client.query("SELECT 1", ()).decode_as::<(i32,)>().submit()).poll(&mut cx),
            Poll::Ready(Ok(_))
        ));
    }

    let mut waiting = pin!(client.execute_typed::<(FailingParameter,)>("SELECT $1", ((),)));
    assert!(waiting.as_mut().poll(&mut cx).is_pending());

    notified.0.store(false, Ordering::Relaxed);
    drop(driver);
    assert!(notified.0.load(Ordering::Relaxed));
    assert!(matches!(
        waiting.poll(&mut cx),
        Poll::Ready(Err(ExecuteError::Submission(SubmitError::Closed)))
    ));
    assert!(matches!(
        pin!(
            client
                .query_typed::<(FailingParameter,)>("SELECT $1", ((),))
                .decode_as::<(i32,)>()
                .submit()
        )
        .poll(&mut cx),
        Poll::Ready(Err(SubmitError::Closed))
    ));
}

#[test]
fn encoding_failure_releases_request_admission_capacity() {
    let (client, _driver) = client_and_driver();
    let mut cx = Context::from_waker(Waker::noop());

    for _ in 0..MAX_QUEUED {
        assert!(matches!(
            pin!(client.execute_typed::<(FailingParameter,)>("SELECT $1", ((),))).poll(&mut cx),
            Poll::Ready(Err(ExecuteError::Submission(SubmitError::Encode(_))))
        ));
    }

    assert!(matches!(
        pin!(client.query("SELECT 1", ()).decode_as::<(i32,)>().submit()).poll(&mut cx),
        Poll::Ready(Ok(_))
    ));
}

#[test]
fn execute_preserves_the_channel_error_when_completion_is_lost() {
    let (client, mut driver) = client_and_driver();
    let mut cx = Context::from_waker(Waker::noop());
    let mut execute = pin!(client.execute("SELECT 1", ()));
    assert!(execute.as_mut().poll(&mut cx).is_pending());
    drop(driver.request_rx.try_recv().unwrap());

    let Poll::Ready(Err(error)) = execute.poll(&mut cx) else {
        panic!("the request should fail when its completion sender disconnects");
    };
    assert!(matches!(
        error,
        ExecuteError::Request(RequestError::OutcomeUnknown(_))
    ));
    let cause = error
        .source()
        .unwrap()
        .downcast_ref::<OutcomeUnknownCause>()
        .unwrap();
    assert!(
        cause
            .source()
            .is_some_and(|source| source.is::<oneshot::Canceled>())
    );
}

#[test]
fn transport_errors_preserve_the_io_cause() {
    struct FailingTransport {
        read_error: Option<io::ErrorKind>,
        write_error: Option<io::ErrorKind>,
        flush_error: Option<io::ErrorKind>,
        wrote: bool,
    }

    impl AsyncRead for FailingTransport {
        fn poll_read(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &mut [u8],
        ) -> Poll<io::Result<usize>> {
            if self.wrote
                && let Some(error) = self.read_error
            {
                return Poll::Ready(Err(error.into()));
            }
            Poll::Pending
        }
    }

    impl AsyncWrite for FailingTransport {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            if let Some(error) = self.write_error {
                return Poll::Ready(Err(error.into()));
            }
            self.wrote = true;
            Poll::Ready(Ok(bytes.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            if let Some(error) = self.flush_error {
                return Poll::Ready(Err(error.into()));
            }
            Poll::Ready(Ok(()))
        }

        fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    let mut cx = Context::from_waker(Waker::noop());
    for (read_error, write_error, flush_error) in [
        (Some(io::ErrorKind::ConnectionReset), None, None),
        (None, Some(io::ErrorKind::BrokenPipe), None),
        (None, None, Some(io::ErrorKind::ConnectionAborted)),
    ] {
        let expected = read_error.or(write_error).or(flush_error).unwrap();
        let io = FailingTransport {
            read_error,
            write_error,
            flush_error,
            wrote: false,
        };
        let (handle, lease, mut driver) = attach(io, |_| pending());
        let client = Client::new(handle, lease);
        let mut execute = pin!(client.execute("SELECT 1", ()));
        assert!(execute.as_mut().poll(&mut cx).is_pending());
        assert!(Pin::new(&mut driver).poll(&mut cx).is_ready());
        let Poll::Ready(Err(error)) = execute.poll(&mut cx) else {
            panic!("expected a transport error with an unknown request outcome");
        };
        assert!(matches!(
            error,
            ExecuteError::Request(RequestError::OutcomeUnknown(_))
        ));
        let end = error
            .source()
            .unwrap()
            .downcast_ref::<SessionEnd>()
            .unwrap();
        let failure = end
            .source()
            .unwrap()
            .downcast_ref::<OperationError>()
            .unwrap();
        let source = failure
            .source()
            .unwrap()
            .downcast_ref::<io::Error>()
            .unwrap();
        assert_eq!(source.kind(), expected);
    }
}

#[test]
fn a_queued_request_is_written_while_notices_keep_arriving() {
    #[derive(Default)]
    struct NoticeStream {
        remaining: Option<usize>,
        wrote: bool,
    }

    impl AsyncRead for NoticeStream {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buffer: &mut [u8],
        ) -> Poll<io::Result<usize>> {
            let Some(remaining) = self.remaining else {
                // Only the request can wake the idle driver.
                self.remaining = Some(16);
                return Poll::Pending;
            };
            if remaining == 0 {
                return Poll::Pending;
            }

            self.remaining = Some(remaining - 1);
            let notice = b"N\0\0\0\x1aSNOTICE\0C00000\0Mtest\0\0";
            buffer[..notice.len()].copy_from_slice(notice);
            Poll::Ready(Ok(notice.len()))
        }
    }

    impl AsyncWrite for NoticeStream {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            assert_ne!(self.remaining, Some(0));
            self.wrote = true;
            Poll::Ready(Ok(bytes.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    let (client, mut driver) = client_and_driver();
    let notified = Arc::new(Notified::default());
    let waker = Waker::from(Arc::clone(&notified));
    let mut cx = Context::from_waker(&waker);
    let mut io = NoticeStream::default();
    {
        let mut run = pin!(driver.run(&mut io, |_| pending()));
        assert!(run.as_mut().poll(&mut cx).is_pending());
        assert!(!notified.0.load(Ordering::Relaxed));

        let mut execute = pin!(client.execute("SELECT 1", ()));
        let mut client_cx = Context::from_waker(Waker::noop());
        assert!(execute.as_mut().poll(&mut client_cx).is_pending());
        assert!(notified.0.load(Ordering::Relaxed));
        assert!(run.poll(&mut cx).is_pending());
    }
    assert!(io.wrote);
}

#[test]
fn canceling_a_blocked_request_prevents_its_write_when_transport_becomes_writable() {
    struct WriteState {
        writable: bool,
        blocked: bool,
        written: Vec<u8>,
    }

    struct BlockedWrite {
        state: Arc<Mutex<WriteState>>,
    }

    impl AsyncRead for BlockedWrite {
        fn poll_read(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &mut [u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Pending
        }
    }

    impl AsyncWrite for BlockedWrite {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            let mut state = self.state.lock().unwrap();
            if state.writable {
                state.written.extend_from_slice(bytes);
                Poll::Ready(Ok(bytes.len()))
            } else {
                state.blocked = true;
                Poll::Pending
            }
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    let state = Arc::new(Mutex::new(WriteState {
        writable: true,
        blocked: false,
        written: Vec::new(),
    }));
    let io = BlockedWrite {
        state: Arc::clone(&state),
    };
    let (handle, lease, mut driver) = attach(io, |_| pending());
    let client = Client::new(handle, lease);
    let mut cx = Context::from_waker(Waker::noop());

    let mut first = pin!(client.execute("SELECT 1", ()));
    assert!(first.as_mut().poll(&mut cx).is_pending());
    assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
    let first_request = {
        let mut state = state.lock().unwrap();
        assert!(!state.written.is_empty());
        state.writable = false;
        state.written.clone()
    };

    {
        let mut second = pin!(client.execute("SELECT 2", ()));
        assert!(second.as_mut().poll(&mut cx).is_pending());
        assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
        assert!(state.lock().unwrap().blocked);
    }

    state.lock().unwrap().writable = true;
    assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
    assert_eq!(state.lock().unwrap().written, first_request);
}

#[test]
fn a_blocked_write_can_be_canceled_after_the_previous_response_completes() {
    #[derive(Default)]
    struct BlockedWrite {
        wrote_first: bool,
        later_write_pending: bool,
        received: usize,
    }

    impl AsyncRead for BlockedWrite {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buffer: &mut [u8],
        ) -> Poll<io::Result<usize>> {
            let frame: &[u8] = match (self.later_write_pending, self.received) {
                (true, 0) => b"C\0\0\0\rUPDATE 1\0",
                (true, 1) => b"Z\0\0\0\x05I",
                _ => return Poll::Pending,
            };
            self.received += 1;
            buffer[..frame.len()].copy_from_slice(frame);
            Poll::Ready(Ok(frame.len()))
        }
    }

    impl AsyncWrite for BlockedWrite {
        fn poll_write(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            if !self.wrote_first {
                assert_eq!(bytes, b"first");
                self.wrote_first = true;
                return Poll::Ready(Ok(bytes.len()));
            }
            assert_eq!(bytes, b"second");
            if !std::mem::replace(&mut self.later_write_pending, true) {
                cx.waker().wake_by_ref();
            }
            Poll::Pending
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    let (handle, lease, mut driver) = attach(BlockedWrite::default(), |_| pending());
    let submit = |bytes| {
        let (completion_tx, completion_rx) = oneshot::channel();
        assert!(
            handle
                .request_tx
                .try_send(Request {
                    lease_generation: lease,
                    scope_id: 0,
                    bytes: Bytes::from_static(bytes),
                    command: RequestCommand::Query {
                        named_statement: None,
                        output: QueryOutput::Streaming {
                            row_events_tx: None,
                            completion_tx,
                        },
                    },
                })
                .is_ok()
        );
        completion_rx
    };
    let mut first_completion_rx = submit(b"first");
    let mut second_completion_rx = submit(b"second");

    let notified = Arc::new(Notified::default());
    let waker = Waker::from(Arc::clone(&notified));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
    assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
    assert_eq!(
        first_completion_rx.try_recv().unwrap().unwrap().unwrap(),
        Some(1)
    );
    assert!(matches!(second_completion_rx.try_recv(), Ok(None)));

    notified.0.store(false, Ordering::Relaxed);
    drop(second_completion_rx);
    assert!(notified.0.load(Ordering::Relaxed));

    drop(handle);
    assert!(Pin::new(&mut driver).poll(&mut cx).is_ready());
}
