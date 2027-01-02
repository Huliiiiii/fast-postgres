use std::future::Future;
use std::io::{self, Read, Write};
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Instant;

use crate::blocking::SetDeadline;
use crate::driver;
use crate::error::SessionEnd;

pub(crate) fn retry_interrupted<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match action() {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
}

fn receive_controls(driver: &mut driver::SessionDriver) {
    while let Ok(message) = driver.control_rx.try_recv() {
        driver.session.control(message, Instant::now);
    }
}

fn advance<S: Read + Write>(
    driver: &mut driver::SessionDriver,
    io: &mut S,
    set_deadline: Option<SetDeadline<S>>,
    chunk: &mut [u8],
) -> Result<(), SessionEnd> {
    receive_controls(driver);
    let had_pending_request = !driver.session.can_receive_request();

    // PostgreSQL can wait for us to read a reply before reading the next command.
    // Keep one command in flight, even for statement cleanup, to avoid blocking both sides on writes.
    let deadline = match driver.session.advance_with_flight_limit(Instant::now, 1)? {
        driver::SessionStep::Recheck => return Ok(()),
        driver::SessionStep::Finished => {
            unreachable!("the blocking client holds the request sender")
        }
        driver::SessionStep::Wait { cleanup_deadline } => cleanup_deadline,
    };
    if let Some(set_deadline) = set_deadline {
        set_deadline(io, deadline).map_err(|source| {
            SessionEnd::io("failed to set the PostgreSQL socket timeout", source)
        })?;
    }

    let action = driver.session.next_write_action();
    let result = match action {
        driver::WriteAction::Write(bytes) => {
            let result = retry_interrupted(|| io.write(bytes));
            driver.session.wrote(result)
        }
        driver::WriteAction::Flush => driver.session.flushed(retry_interrupted(|| io.flush())),
        driver::WriteAction::Discard => {
            driver.session.discard_write();
            Ok(())
        }
        driver::WriteAction::Idle => {
            if !driver.session.backend_receiver().can_read() {
                driver.session.retry_row_delivery();
                Ok(())
            } else if driver.session.is_awaiting_response() {
                let result = retry_interrupted(|| io.read(chunk));
                driver.on_read(result, chunk)
            } else if had_pending_request {
                // The session may have rejected the request locally.
                // Poll the operation again before looking for another request.
                Ok(())
            } else {
                let request = driver
                    .request_rx
                    .try_recv()
                    .expect("a pending blocking operation should have queued its request");
                driver.session.receive_request(Some(request));
                Ok(())
            }
        }
    };
    if result.is_err() && deadline.is_some_and(|deadline| Instant::now() >= deadline) {
        return Err(SessionEnd::cleanup_timeout());
    }
    result
}

/// A driver that advances the PostgreSQL session over blocking I/O.
pub(crate) struct BlockingDriver<S> {
    connection: Option<(driver::SessionDriver, S)>,
    set_deadline: Option<SetDeadline<S>>,
    chunk: Box<[u8; driver::READ_CHUNK_SIZE]>,
}

impl<S: Read + Write> BlockingDriver<S> {
    pub(crate) fn attach(
        io: S,
        set_deadline: Option<SetDeadline<S>>,
    ) -> (driver::DriverHandle, u64, Self) {
        let (handle, lease_generation, driver) = driver::SessionDriver::new();
        let blocking_driver = Self {
            connection: Some((driver, io)),
            set_deadline,
            chunk: Box::new([0; driver::READ_CHUNK_SIZE]),
        };
        (handle, lease_generation, blocking_driver)
    }

    fn advance(&mut self) {
        let (driver, io) = self
            .connection
            .as_mut()
            .expect("a closed session should have resolved the outstanding operation");
        if let Err(cause) = advance(driver, io, self.set_deadline, self.chunk.as_mut()) {
            driver.end_cause = cause;
            self.connection = None;
        }
    }

    pub(crate) fn finish_cleanup(&mut self) {
        if let Some((driver, _)) = &mut self.connection {
            receive_controls(driver);
        }
        while let Some((driver, _)) = &self.connection
            && driver.session.is_cleaning_up()
        {
            self.advance();
        }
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

            self.advance();
        }
    }
}
