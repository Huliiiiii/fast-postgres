use asyncband::mpsc;
use bytes::{Buf, BytesMut};
use futures_channel::oneshot;
use postgres_protocol::message::backend::DATA_ROW_TAG;

use crate::driver;
use crate::error::{ProtocolError, SessionEnd};
use crate::wire;

/// Maximum receive buffer capacity to retain for the next borrower.
const MAX_IDLE_BUFFER_BYTES: usize = 8 * 1024 * 1024;
/// Maximum length of a byte slice.
const MAX_BUFFER_BYTES: usize = isize::MAX as usize;

/// A row event waiting for a free slot in its query's channel.
struct PendingRowDelivery {
    row_events_tx: mpsc::BoundedSender<driver::RowStreamEvent>,
    event: driver::RowStreamEvent,
}

/// The receiver for PostgreSQL backend messages.
pub(in crate::driver) struct BackendReceiver {
    buffer: BytesMut,
    /// Capacity of the entire backing allocation.
    backing_capacity: usize,
    /// A temporary store for a row event when the query's row channel is full.
    pending_delivery: Option<PendingRowDelivery>,
    batch_pool: wire::BatchBufferPool,
}

impl BackendReceiver {
    pub(super) fn new() -> Self {
        Self {
            buffer: BytesMut::new(),
            backing_capacity: 0,
            pending_delivery: None,
            batch_pool: wire::BatchBufferPool::default(),
        }
    }

    pub(in crate::driver) fn can_read(&self) -> bool {
        self.pending_delivery.is_none()
    }

    /// Returns the sender for the pending row event.
    pub(in crate::driver) fn delivery_target(
        &self,
    ) -> Option<mpsc::BoundedSender<driver::RowStreamEvent>> {
        self.pending_delivery
            .as_ref()
            .map(|item| item.row_events_tx.clone())
    }

    /// Peeks at the first frame in the receive buffer.
    /// Returns its tag and total size once the header and body are both available.
    pub(super) fn peek_complete_frame(&self) -> Result<Option<(u8, usize)>, SessionEnd> {
        let Some((tag, length)) =
            wire::parse_frame_header(&self.buffer).map_err(SessionEnd::protocol)?
        else {
            return Ok(None);
        };
        if length > MAX_BUFFER_BYTES {
            Err(SessionEnd::response_too_large())
        } else if self.buffer.len() < length {
            Ok(None)
        } else {
            Ok(Some((tag, length)))
        }
    }

    /// Decodes the first frame in the receive buffer.
    pub(super) fn decode(
        &self,
        tag: u8,
        length: usize,
    ) -> Result<wire::BackendMessage<'_>, wire::BackendDecodeError> {
        wire::BackendMessage::decode(tag, &self.buffer[wire::HEADER_LEN..length])
    }

    pub(super) fn consume_frame(&mut self, length: usize) {
        self.buffer.advance(length);
    }

    /// Consumes a ParameterDescription frame and returns the server's OIDs only if they differ from `expected`.
    pub(super) fn check_parameter_oids(
        &mut self,
        length: usize,
        expected: &'static [u32],
    ) -> Result<Option<Vec<u32>>, ProtocolError> {
        let mismatch = {
            let oids = wire::parse_parameter_oids(&self.buffer[wire::HEADER_LEN..length])?;
            if oids.clone().eq(expected.iter().copied()) {
                None
            } else {
                Some(oids.collect())
            }
        };
        self.buffer.advance(length);
        Ok(mismatch)
    }

    pub(super) fn release_batch_buffers(&mut self) {
        self.batch_pool = wire::BatchBufferPool::default();
    }

    /// Releases excess receive buffer capacity after a session reset.
    pub(super) fn release_large_buffer(&mut self) {
        if self.backing_capacity > MAX_IDLE_BUFFER_BYTES {
            self.buffer = BytesMut::from(self.buffer.as_ref());
            self.backing_capacity = self.buffer.capacity();
        }
    }

    pub(super) fn discard_delivery(&mut self) {
        self.pending_delivery = None;
    }

    pub(super) fn discard_disconnected_delivery(&mut self) {
        if self
            .pending_delivery
            .as_ref()
            .is_some_and(|item| item.row_events_tx.is_disconnected())
        {
            self.pending_delivery = None;
        }
    }

    pub(super) fn append(&mut self, bytes: &[u8]) -> Result<(), SessionEnd> {
        let needed = self.buffer.len() + bytes.len();
        if needed > MAX_BUFFER_BYTES {
            return Err(SessionEnd::response_too_large());
        }
        // Try to reclaim the consumed prefix when the receive buffer is empty.
        // A shared row batch can still be using that prefix.
        let reclaimed = self.buffer.is_empty()
            && self
                .buffer
                .try_reclaim(self.backing_capacity.max(bytes.len()));
        if !reclaimed && !self.buffer.try_reclaim(bytes.len()) {
            let mut capacity = needed
                .max(wire::HEADER_LEN)
                .next_power_of_two()
                .min(MAX_BUFFER_BYTES);
            if needed > driver::READ_CHUNK_SIZE
                && let Ok(Some((_, frame_bytes))) = wire::parse_frame_header(&self.buffer)
            {
                // Allow up to one extra chunk of capacity because a socket read can cross the frame boundary.
                let frame_with_read_ahead = frame_bytes + driver::READ_CHUNK_SIZE;
                capacity = capacity.min(frame_with_read_ahead.max(needed));
            }
            debug_assert!(needed <= capacity);
            let mut buffer = BytesMut::with_capacity(capacity);
            buffer.extend_from_slice(&self.buffer);
            self.backing_capacity = buffer.capacity();
            self.buffer = buffer;
        }
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }

    /// Queues the pending event, or drops it if the row receiver closed while the driver waited.
    pub(super) fn complete_row_delivery(
        &mut self,
        permit: Option<mpsc::Permit<'_, driver::RowStreamEvent>>,
    ) {
        let item = self
            .pending_delivery
            .take()
            .expect("completing row delivery requires a pending event");
        if let Some(permit) = permit {
            let _ = permit.send(item.event);
        }
    }

    /// Queues an event immediately if possible. Otherwise it occupies the pending delivery slot.
    pub(super) fn deliver_row_event(
        &mut self,
        row_events_tx: &mpsc::BoundedSender<driver::RowStreamEvent>,
        event: driver::RowStreamEvent,
    ) {
        assert!(
            self.pending_delivery.is_none(),
            "a pending row event must be handled first"
        );
        let event = match row_events_tx.try_send(event) {
            Ok(()) | Err(mpsc::TrySendError::Disconnected(_)) => return,
            Err(mpsc::TrySendError::Full(event)) => event,
        };
        self.pending_delivery = Some(PendingRowDelivery {
            row_events_tx: row_events_tx.clone(),
            event,
        });
    }

    /// Retries sending the pending row event without waiting.
    pub(super) fn retry_row_delivery(&mut self) {
        let item = self
            .pending_delivery
            .take()
            .expect("retrying row delivery requires a pending event");
        self.deliver_row_event(&item.row_events_tx, item.event);
        assert!(
            self.pending_delivery.is_none(),
            "the blocking consumer has freed a channel slot before waiting for another event"
        );
    }

    /// Takes consecutive complete `DataRow` frames, skipping storage for discarded rows.
    pub(super) fn take_rows(
        &mut self,
        first_frame_bytes: usize,
        wants_rows: bool,
    ) -> Option<wire::RowFrames> {
        assert!(
            (wire::HEADER_LEN..=self.buffer.len()).contains(&first_frame_bytes),
            "the first row frame length must include its header and fit in the receive buffer"
        );
        let mut batch_bytes = first_frame_bytes;
        let batch_limit = self.buffer.len().min(wire::TARGET_ROW_BATCH_BYTES);
        while batch_bytes < batch_limit && self.buffer[batch_bytes] == DATA_ROW_TAG {
            let Ok(Some((_, next_len))) = wire::parse_frame_header(&self.buffer[batch_bytes..])
            else {
                // Leave the header in the buffer for the session's next frame check.
                break;
            };
            if next_len > batch_limit - batch_bytes {
                break;
            }
            batch_bytes += next_len;
        }

        if !wants_rows {
            self.buffer.advance(batch_bytes);
            return None;
        }
        let frames = if batch_bytes >= self.backing_capacity.div_ceil(2) {
            wire::RowFrames::shared(self.buffer.split_to(batch_bytes).freeze())
        } else {
            let frames = self.batch_pool.copy_from_slice(&self.buffer[..batch_bytes]);
            self.buffer.advance(batch_bytes);
            frames
        };
        Some(frames)
    }
}

impl driver::QueryOutput {
    pub(super) fn has_batch(&self) -> bool {
        matches!(self, Self::Initial { rows: Some(rows), .. } if rows.batch.is_some())
    }

    pub(super) fn deliver(
        &mut self,
        receiver: &mut BackendReceiver,
        event: driver::RowStreamEvent,
    ) {
        if let Self::Initial { rows, .. } = self {
            let Some(rows) = rows else { return };
            match event {
                driver::RowStreamEvent::Columns(columns)
                    if rows.columns.is_none() && rows.batch.is_none() =>
                {
                    rows.columns = Some(columns);
                    return;
                }
                driver::RowStreamEvent::Rows(batch) if rows.batch.is_none() => {
                    rows.batch = Some(batch);
                    return;
                }
                _ => self.start_streaming(receiver),
            }
        }

        if let Self::Streaming {
            row_events_tx: Some(tx),
            ..
        } = self
        {
            receiver.deliver_row_event(tx, event);
        }
    }

    pub(super) fn start_streaming(&mut self, receiver: &mut BackendReceiver) {
        if self.is_canceled() {
            self.discard_rows();
            return;
        }

        let (row_events_tx, row_events_rx) = mpsc::bounded(driver::RESULT_QUEUE_CAPACITY);
        if let Self::Initial {
            rows: Some(rows), ..
        } = self
        {
            if let Some(columns) = rows.columns.take() {
                receiver
                    .deliver_row_event(&row_events_tx, driver::RowStreamEvent::Columns(columns));
            }
            if let Some(batch) = rows.batch.take() {
                receiver.deliver_row_event(&row_events_tx, driver::RowStreamEvent::Rows(batch));
            }
        }

        let (completion_tx, completion_rx) = oneshot::channel();
        let streaming = Self::Streaming {
            row_events_tx: Some(row_events_tx),
            completion_tx,
        };
        let Self::Initial { response_tx, .. } = std::mem::replace(self, streaming) else {
            unreachable!("only a query awaiting its first response can switch to streaming");
        };
        let _ = response_tx.send(driver::QueryResponse::Stream {
            row_events_rx,
            completion_rx,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releasing_large_receive_storage_preserves_an_incomplete_frame() {
        let mut backend_receiver = BackendReceiver::new();
        let row_length = 2 * MAX_IDLE_BUFFER_BYTES + 11;
        let mut header = [0; wire::HEADER_LEN];
        header[0] = b'D';
        header[1..].copy_from_slice(&u32::try_from(row_length - 1).unwrap().to_be_bytes());
        backend_receiver.append(&header).unwrap();

        let mut remaining = row_length - wire::HEADER_LEN;
        let mut chunk = [0; driver::READ_CHUNK_SIZE];
        while remaining >= chunk.len() {
            backend_receiver.append(&chunk).unwrap();
            remaining -= chunk.len();
        }
        chunk[remaining] = b'Z';
        backend_receiver.append(&chunk[..=remaining]).unwrap();

        backend_receiver.take_rows(row_length, false);
        backend_receiver.release_large_buffer();

        backend_receiver.append(b"\0\0\0\x05I").unwrap();
        let (tag, length) = backend_receiver.peek_complete_frame().unwrap().unwrap();
        assert!(matches!(
            backend_receiver.decode(tag, length).unwrap(),
            wire::BackendMessage::Ready(wire::TransactionStatus::Idle)
        ));
    }
}
