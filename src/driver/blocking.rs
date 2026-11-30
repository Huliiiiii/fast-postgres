use std::future::Future;
use std::io::{self, Read, Write};
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Instant;

use crate::error::SessionEnd;

use super::{DriverHandle, READ_CHUNK_SIZE, SessionDriver, SessionStep, WriteAction};

pub(crate) fn retry_interrupted<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match action() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
}

fn advance(
    driver: &mut SessionDriver,
    io: &mut (impl Read + Write),
    chunk: &mut [u8],
) -> Result<(), SessionEnd> {
    while let Ok(message) = driver.control_rx.try_recv() {
        driver.session.control(message, Instant::now);
    }
    // PostgreSQL can wait for us to read a reply before reading the next command.
    // Keep one command in flight, even for statement cleanup, to avoid blocking both sides on writes.
    match driver.session.advance_with_flight_limit(Instant::now, 1)? {
        SessionStep::Recheck => return Ok(()),
        SessionStep::Finished => unreachable!("the blocking client holds the request sender"),
        SessionStep::Wait { .. } => {}
    }

    let action = driver.session.next_write_action();
    match action {
        WriteAction::Write(bytes) => {
            let result = retry_interrupted(|| io.write(bytes));
            driver.session.wrote(result)
        }
        WriteAction::Flush => driver.session.flushed(retry_interrupted(|| io.flush())),
        WriteAction::Discard => {
            driver.session.discard_write();
            Ok(())
        }
        WriteAction::Idle if !driver.session.backend_receiver().can_read() => {
            driver.session.retry_row_delivery();
            Ok(())
        }
        WriteAction::Idle if driver.session.is_awaiting_response() => {
            let result = retry_interrupted(|| io.read(chunk));
            driver.on_read(result, chunk)
        }
        WriteAction::Idle => {
            let request = driver
                .request_rx
                .try_recv()
                .expect("a pending blocking operation should have queued its request");
            driver.session.receive_request(Some(request));
            Ok(())
        }
    }
}

/// A driver that advances the PostgreSQL session over blocking I/O.
pub(crate) struct BlockingDriver<S> {
    connection: Option<(SessionDriver, S)>,
    chunk: Box<[u8; READ_CHUNK_SIZE]>,
}

impl<S: Read + Write> BlockingDriver<S> {
    pub(crate) fn attach(io: S) -> (DriverHandle, u64, Self) {
        let (handle, lease_generation, driver) = SessionDriver::new();
        let blocking_driver = Self {
            connection: Some((driver, io)),
            chunk: Box::new([0; READ_CHUNK_SIZE]),
        };
        (handle, lease_generation, blocking_driver)
    }

    pub(crate) fn run<F: Future>(&mut self, operation: F) -> F::Output {
        let mut operation = pin!(operation);
        // The operation waits for the session to accept requests or deliver results.
        // Advance the session before polling the operation again. No wakeup is needed.
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let std::task::Poll::Ready(output) = operation.as_mut().poll(&mut cx) {
                return output;
            }

            let (driver, io) = self
                .connection
                .as_mut()
                .expect("a closed session should have resolved the outstanding operation");
            if let Err(cause) = advance(driver, io, self.chunk.as_mut()) {
                driver.end_cause = cause;
                self.connection = None;
            }
        }
    }
}
