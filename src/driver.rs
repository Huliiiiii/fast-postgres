mod blocking;
mod session;

use std::future::{Future, poll_fn};
use std::io;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Instant;

use asyncband::mpsc;
use bytes::Bytes;
use futures_channel::oneshot;
use futures_util::io::{AsyncRead, AsyncWrite};

use crate::client::{NamedStatement, PrepareError, StatementHandle, TransactionError};
use crate::error::{DispatchFailure, RequestError, SessionEnd};
use crate::wire;

pub(crate) use self::blocking::{BlockingDriver, retry_interrupted};
use self::session::{Session, SessionStep, WriteAction};

/// Maximum number of row events queued per query.
pub(crate) const RESULT_QUEUE_CAPACITY: usize = 16;
/// Maximum number of requests in one connection's input queue.
const MAX_QUEUED: usize = 32;
/// Chunk size for blocking reads and receive buffer growth.
const READ_CHUNK_SIZE: usize = 8 * 1024;

pub(crate) enum RowColumns {
    Portal(Box<[wire::ColumnMeta]>),
    Prepared(Arc<[wire::ColumnMeta]>),
}

impl std::ops::Deref for RowColumns {
    type Target = [wire::ColumnMeta];

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Portal(columns) => columns,
            Self::Prepared(columns) => columns,
        }
    }
}

pub(crate) enum RowStreamEvent {
    Columns(RowColumns),
    NoData,
    Rows(wire::RowFrames),
}

pub(crate) type CommandResult = Result<Option<u64>, RequestError>;

#[derive(Default)]
pub(crate) struct FirstRows {
    pub(crate) columns: Option<RowColumns>,
    pub(crate) batch: Option<wire::RowFrames>,
}

pub(crate) enum QueryResponse {
    Complete {
        rows: FirstRows,
        result: CommandResult,
    },
    Stream {
        row_events_rx: mpsc::BoundedReceiver<RowStreamEvent>,
        completion_rx: oneshot::Receiver<CommandResult>,
    },
}

pub(crate) enum QueryOutput {
    Initial {
        response_tx: oneshot::Sender<QueryResponse>,
        rows: Option<FirstRows>,
    },
    Streaming {
        row_events_tx: Option<mpsc::BoundedSender<RowStreamEvent>>,
        completion_tx: oneshot::Sender<CommandResult>,
    },
}

impl QueryOutput {
    fn is_canceled(&self) -> bool {
        match self {
            Self::Initial { response_tx, .. } => response_tx.is_canceled(),
            Self::Streaming { completion_tx, .. } => completion_tx.is_canceled(),
        }
    }

    fn poll_canceled(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        match self {
            Self::Initial { response_tx, .. } => response_tx.poll_canceled(cx),
            Self::Streaming { completion_tx, .. } => completion_tx.poll_canceled(cx),
        }
    }

    fn discard_rows(&mut self) {
        match self {
            Self::Initial { rows, .. } => *rows = None,
            Self::Streaming { row_events_tx, .. } => *row_events_tx = None,
        }
    }

    fn wants_rows(&self) -> bool {
        match self {
            Self::Initial { rows, response_tx } => rows.is_some() && !response_tx.is_canceled(),
            Self::Streaming {
                row_events_tx,
                completion_tx,
            } => row_events_tx
                .as_ref()
                .is_some_and(|tx| !completion_tx.is_canceled() && !tx.is_disconnected()),
        }
    }

    fn finish(self, result: CommandResult) {
        match self {
            Self::Initial { response_tx, rows } => {
                let _ = response_tx.send(QueryResponse::Complete {
                    rows: rows.unwrap_or_default(),
                    result,
                });
            }
            Self::Streaming { completion_tx, .. } => {
                let _ = completion_tx.send(result);
            }
        }
    }
}

pub(crate) enum TransactionFinishRequest {
    Commit(oneshot::Sender<Result<(), TransactionError>>),
    Rollback(oneshot::Sender<Result<(), RequestError>>),
}

impl TransactionFinishRequest {
    fn is_disconnected(&self) -> bool {
        match self {
            Self::Commit(completion_tx) => completion_tx.is_canceled(),
            Self::Rollback(completion_tx) => completion_tx.is_canceled(),
        }
    }

    fn send_error(self, error: RequestError) {
        match self {
            Self::Commit(completion_tx) => {
                let _ = completion_tx.send(Err(TransactionError::Request(error)));
            }
            Self::Rollback(completion_tx) => {
                let _ = completion_tx.send(Err(error));
            }
        }
    }
}

pub(crate) enum RequestCommand {
    Query {
        /// The handle of a prepared statement to keep the statement alive.
        /// Direct SQL queries use `None`.
        named_statement: Option<StatementHandle>,
        output: QueryOutput,
    },
    Prepare {
        statement: NamedStatement,
        oids: &'static [u32],
        completion_tx: oneshot::Sender<Result<StatementHandle, PrepareError>>,
    },
    Begin {
        id: u64,
        completion_tx: oneshot::Sender<Result<(), RequestError>>,
    },
    Finish(TransactionFinishRequest),
}

impl RequestCommand {
    fn is_disconnected(&self) -> bool {
        match self {
            Self::Query { output, .. } => output.is_canceled(),
            Self::Prepare { completion_tx, .. } => completion_tx.is_canceled(),
            Self::Begin { completion_tx, .. } => completion_tx.is_canceled(),
            Self::Finish(action) => action.is_disconnected(),
        }
    }

    fn reject(self, failure: DispatchFailure) {
        let error = failure.into();
        match self {
            Self::Query { output, .. } => output.finish(Err(error)),
            Self::Prepare { completion_tx, .. } => {
                let _ = completion_tx.send(Err(PrepareError::Request(error)));
            }
            Self::Begin { completion_tx, .. } => {
                let _ = completion_tx.send(Err(error));
            }
            Self::Finish(action) => action.send_error(error),
        }
    }
}

pub(crate) struct Request {
    pub(crate) lease_generation: u64,
    pub(crate) scope_id: u64,
    pub(crate) bytes: Bytes,
    pub(crate) command: RequestCommand,
}

type LeaseReturnCallback = Box<dyn FnOnce(u64) + Send>;

/// Control messages that clients send to the driver.
pub(crate) enum ControlMessage {
    AbortScope {
        lease_generation: u64,
        scope_id: u64,
    },
    CloseStatement {
        lease_generation: u64,
        name: String,
    },
    ReturnLease {
        lease_generation: u64,
        on_return: LeaseReturnCallback,
    },
}

pub(crate) struct ConnectionState {
    closed: AtomicBool,
    next_id: AtomicU64,
}

/// A handle to the driver, which can be used to send requests and control messages.
#[derive(Clone)]
pub(crate) struct DriverHandle {
    pub(crate) request_tx: mpsc::BoundedSender<Request>,
    pub(crate) control_tx: mpsc::UnboundedSender<ControlMessage>,
    pub(crate) connection_state: Arc<ConnectionState>,
}

impl DriverHandle {
    #[inline]
    pub(crate) fn is_closed(&self) -> bool {
        self.connection_state.closed.load(Ordering::Relaxed)
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.connection_state
            .next_id
            .fetch_add(1, Ordering::Relaxed)
    }
}

enum DriverEvent<'a> {
    /// `None` means the request channel has closed.
    Request(Option<Request>),
    /// `None` means the control channel has closed.
    Control(Option<ControlMessage>),
    /// Discard a staged request before writing any bytes.
    /// It may happen when its caller stopped waiting or the session is cleaning up.
    DiscardStagedWrite,
    Written(io::Result<usize>),
    Flushed(io::Result<()>),
    Read(io::Result<usize>),
    /// A reserved slot for the pending row event, or `None` if its receiver closed.
    DeliveryReady(Option<mpsc::Permit<'a, RowStreamEvent>>),
    QueryAbandoned,
    CleanupTimedOut,
}

struct SessionDriver {
    connection_state: Arc<ConnectionState>,
    request_rx: mpsc::BoundedReceiver<Request>,
    control_rx: mpsc::UnboundedReceiver<ControlMessage>,
    session: Session,
    end_cause: SessionEnd,
}

impl SessionDriver {
    fn new() -> (DriverHandle, u64, Self) {
        let (request_tx, request_rx) = mpsc::bounded(MAX_QUEUED);
        let (control_tx, control_rx) = mpsc::unbounded();
        let connection_state = Arc::new(ConnectionState {
            closed: AtomicBool::new(false),
            next_id: AtomicU64::new(1),
        });
        let handle = DriverHandle {
            request_tx,
            control_tx,
            connection_state: Arc::clone(&connection_state),
        };

        let session = Session::new();
        let lease = session.lease_generation();
        let driver = Self {
            connection_state,
            request_rx,
            control_rx,
            session,
            end_cause: SessionEnd::closed(),
        };
        (handle, lease, driver)
    }

    fn on_read(&mut self, result: io::Result<usize>, chunk: &[u8]) -> Result<(), SessionEnd> {
        let result = match result {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            result => result,
        };
        let count = result.map_err(|source| {
            SessionEnd::io("failed to read from the PostgreSQL transport", source)
        })?;
        self.session.receive_data(&chunk[..count])
    }

    fn run<F>(
        &mut self,
        mut io: impl AsyncRead + AsyncWrite + Unpin,
        make_timer: impl Fn(Instant) -> F,
    ) -> impl Future<Output = Result<(), SessionEnd>>
    where
        F: Future<Output = ()>,
    {
        async move {
            // Limit the number of I/O events that can delay a queued request.
            const IO_BUDGET: u8 = 8;
            let mut io_budget = IO_BUDGET;
            // The extra byte lets Tokio recognize an 8 KiB read as a short read on Linux.
            let mut chunk = [0; READ_CHUNK_SIZE + 1];
            let mut read_first = false;
            let mut controls_open = true;
            let mut timer_deadline = None;
            let mut timer = pin!(None);

            loop {
                while let Ok(message) = self.control_rx.try_recv() {
                    self.session.control(message, Instant::now);
                }
                let cleanup_deadline = match self.session.advance(Instant::now)? {
                    SessionStep::Recheck => continue,
                    SessionStep::Finished => return Ok(()),
                    SessionStep::Wait { cleanup_deadline } => cleanup_deadline,
                };
                // Keep polling the same timer across unrelated events.
                if cleanup_deadline != timer_deadline {
                    timer_deadline = cleanup_deadline;
                    timer.set(cleanup_deadline.map(&make_timer));
                }

                let backend_receiver = self.session.backend_receiver();
                let can_read = backend_receiver.can_read();
                let delivery = backend_receiver.delivery_target();
                let can_receive_request = self.session.can_receive_request();

                let event = {
                    let mut poll_io = |cx: &mut Context<'_>, session: &mut Session| {
                        if session.has_abandoned_query() {
                            return Poll::Ready(DriverEvent::QueryAbandoned);
                        }

                        if read_first && can_read {
                            let read = Pin::new(&mut io)
                                .poll_read(cx, &mut chunk)
                                .map(DriverEvent::Read);
                            if read.is_ready() {
                                return read;
                            }
                        }

                        let poll_result = match session.next_write_action() {
                            WriteAction::Write(bytes) => Pin::new(&mut io)
                                .poll_write(cx, bytes)
                                .map(DriverEvent::Written),
                            WriteAction::Discard => Poll::Ready(DriverEvent::DiscardStagedWrite),
                            WriteAction::Flush => {
                                Pin::new(&mut io).poll_flush(cx).map(DriverEvent::Flushed)
                            }
                            WriteAction::Idle => Poll::Pending,
                        };
                        if poll_result.is_ready() {
                            return poll_result;
                        }

                        if !read_first && can_read {
                            let read = Pin::new(&mut io)
                                .poll_read(cx, &mut chunk)
                                .map(DriverEvent::Read);
                            if read.is_ready() {
                                return read;
                            }
                        }

                        Poll::Pending
                    };

                    let mut receive_control = pin!(controls_open.then(|| self.control_rx.recv()));
                    let mut receive_request =
                        pin!(can_receive_request.then(|| self.request_rx.recv()));
                    let mut reserve_delivery =
                        pin!(delivery.as_ref().map(mpsc::BoundedSender::reserve));

                    poll_fn(|cx| {
                        if let Some(timer) = timer.as_mut().as_pin_mut()
                            && timer.poll(cx).is_ready()
                        {
                            return Poll::Ready(DriverEvent::CleanupTimedOut);
                        }

                        if let Some(reserve) = reserve_delivery.as_mut().as_pin_mut()
                            && let Poll::Ready(permit) = reserve.poll(cx)
                        {
                            return Poll::Ready(DriverEvent::DeliveryReady(permit.ok()));
                        }

                        let io_first = io_budget > 0;
                        if io_first && let Poll::Ready(event) = poll_io(cx, &mut self.session) {
                            io_budget -= 1;
                            return Poll::Ready(event);
                        }

                        io_budget = IO_BUDGET;
                        if let Some(control) = receive_control.as_mut().as_pin_mut()
                            && let Poll::Ready(message) = control.poll(cx)
                        {
                            return Poll::Ready(DriverEvent::Control(message.ok()));
                        }

                        if let Some(request) = receive_request.as_mut().as_pin_mut()
                            && let Poll::Ready(request) = request.poll(cx)
                        {
                            return Poll::Ready(DriverEvent::Request(request.ok()));
                        }

                        if !io_first && let Poll::Ready(event) = poll_io(cx, &mut self.session) {
                            io_budget -= 1;
                            return Poll::Ready(event);
                        }

                        // The caller may have dropped the query while we were polling.
                        self.session
                            .poll_query_abandonment(cx)
                            .map(|()| DriverEvent::QueryAbandoned)
                    })
                    .await
                };

                match event {
                    DriverEvent::Control(Some(control)) => {
                        self.session.control(control, Instant::now)
                    }
                    DriverEvent::Control(None) => controls_open = false,
                    DriverEvent::Request(request) => self.session.receive_request(request),
                    DriverEvent::DiscardStagedWrite => self.session.discard_write(),
                    DriverEvent::Written(result) => {
                        self.session.wrote(result)?;
                        read_first = true;
                    }
                    DriverEvent::Flushed(result) => {
                        self.session.flushed(result)?;
                        read_first = true;
                    }
                    DriverEvent::Read(result) => {
                        self.on_read(result, &chunk)?;
                        read_first = false;
                    }
                    DriverEvent::DeliveryReady(permit) => {
                        self.session.complete_row_delivery(permit)
                    }
                    DriverEvent::QueryAbandoned => {
                        if matches!(self.session.next_write_action(), WriteAction::Discard) {
                            self.session.discard_write();
                        }
                    }
                    DriverEvent::CleanupTimedOut => return Err(SessionEnd::cleanup_timeout()),
                }
            }
        }
    }
}

impl Drop for SessionDriver {
    fn drop(&mut self) {
        self.connection_state.closed.store(true, Ordering::Relaxed);
        self.session.close(&self.end_cause);

        while let Ok(request) = self.request_rx.try_recv() {
            request
                .command
                .reject(DispatchFailure::SessionEnded(self.end_cause.clone()));
        }
    }
}

/// Drives a PostgreSQL session until it ends.
///
/// Dropping the driver closes the connection.
#[must_use = "dropping the driver closes the connection"]
pub struct Driver(Pin<Box<dyn Future<Output = ()> + Send>>);

impl Future for Driver {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        self.get_mut().0.as_mut().poll(cx)
    }
}

pub(crate) fn attach<F>(
    io: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    timer: impl Fn(Instant) -> F + Send + 'static,
) -> (DriverHandle, u64, Driver)
where
    F: Future<Output = ()> + Send + 'static,
{
    let (handle, lease, mut session_driver) = SessionDriver::new();
    let driver = Driver(Box::pin(async move {
        if let Err(cause) = session_driver.run(io, timer).await {
            session_driver.end_cause = cause;
        }
        drop(session_driver);
    }));

    (handle, lease, driver)
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::future::pending;
    use std::num::NonZeroU32;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    use std::task::{Wake, Waker};

    use futures_util::io::Cursor;
    use postgres_types::IsNull;

    use crate::Client;
    use crate::error::{ExecuteError, OperationError, OutcomeUnknownCause, SubmitError};
    use crate::params::ParameterType;

    use super::*;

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
        let (handle, lease, driver) = attach(Cursor::new(Vec::new()), |_| pending());
        let client = Client::new(handle, lease);
        let notified = Arc::new(Notified::default());
        let waker = Waker::from(Arc::clone(&notified));
        let mut cx = Context::from_waker(&waker);

        for _ in 0..MAX_QUEUED {
            assert!(matches!(
                pin!(client.query::<()>("SELECT 1", ()).decode_with(|_| Ok(()))).poll(&mut cx),
                Poll::Ready(Ok(_))
            ));
        }

        let mut waiting = pin!(client.execute::<(FailingParameter,)>("SELECT $1", ((),)));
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
                    .query::<(FailingParameter,)>("SELECT $1", ((),))
                    .decode_with(|_| Ok(()))
            )
            .poll(&mut cx),
            Poll::Ready(Err(SubmitError::Closed))
        ));
    }

    #[test]
    fn encoding_failure_releases_request_admission_capacity() {
        let (handle, lease, _driver) = attach(Cursor::new(Vec::new()), |_| pending());
        let client = Client::new(handle, lease);
        let mut cx = Context::from_waker(Waker::noop());

        for _ in 0..MAX_QUEUED {
            assert!(matches!(
                pin!(client.execute::<(FailingParameter,)>("SELECT $1", ((),))).poll(&mut cx),
                Poll::Ready(Err(ExecuteError::Submission(SubmitError::Encode(_))))
            ));
        }

        assert!(matches!(
            pin!(client.query::<()>("SELECT 1", ()).decode_with(|_| Ok(()))).poll(&mut cx),
            Poll::Ready(Ok(_))
        ));
    }

    #[test]
    fn execute_preserves_the_channel_error_when_completion_is_lost() {
        let (request_tx, mut request_rx) = mpsc::bounded(1);
        let (control_tx, _control_rx) = mpsc::unbounded();
        let handle = DriverHandle {
            request_tx,
            control_tx,
            connection_state: Arc::new(ConnectionState {
                closed: AtomicBool::new(false),
                next_id: AtomicU64::new(1),
            }),
        };
        let client = Client::new(handle, 1);
        let mut cx = Context::from_waker(Waker::noop());
        let mut execute = pin!(client.execute::<()>("SELECT 1", ()));
        assert!(execute.as_mut().poll(&mut cx).is_pending());
        drop(request_rx.try_recv().unwrap());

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
            let mut execute = pin!(client.execute::<()>("SELECT 1", ()));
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

        let (handle, lease, mut driver) = SessionDriver::new();
        let client = Client::new(handle, lease);
        let notified = Arc::new(Notified::default());
        let waker = Waker::from(Arc::clone(&notified));
        let mut cx = Context::from_waker(&waker);
        let mut io = NoticeStream::default();
        {
            let mut run = pin!(driver.run(&mut io, |_| pending()));
            assert!(run.as_mut().poll(&mut cx).is_pending());
            assert!(!notified.0.load(Ordering::Relaxed));

            let mut execute = pin!(client.execute::<()>("SELECT 1", ()));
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

        let mut first = pin!(client.execute::<()>("SELECT 1", ()));
        assert!(first.as_mut().poll(&mut cx).is_pending());
        assert!(Pin::new(&mut driver).poll(&mut cx).is_pending());
        let first_request = {
            let mut state = state.lock().unwrap();
            assert!(!state.written.is_empty());
            state.writable = false;
            state.written.clone()
        };

        {
            let mut second = pin!(client.execute::<()>("SELECT 2", ()));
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
}
