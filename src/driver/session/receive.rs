use std::num::NonZeroUsize;

use asyncband::mpsc;
use bytes::{Buf, BytesMut};
use postgres_protocol::message::backend::DATA_ROW_TAG;

use crate::driver::{READ_CHUNK_SIZE, RowStreamEvent};
use crate::error::{ProtocolError, SessionEnd};
use crate::wire::{
    self, BackendDecodeError, BackendMessage, BatchBufferPool, HEADER_LEN, RowFrames,
    TARGET_ROW_BATCH_BYTES,
};

/// Minimum size of the first `DataRow` frame for sharing the receive buffer.
const MIN_FIRST_ROW_BYTES_FOR_SHARING: usize = 4 * 1024;
/// Maximum backing capacity of a shareable receive buffer.
const MAX_SHARED_BUFFER_BYTES: usize = 2 * TARGET_ROW_BATCH_BYTES;
/// Maximum receive buffer capacity to retain for the next borrower.
const MAX_IDLE_BUFFER_BYTES: usize = 8 * 1024 * 1024;
/// Maximum length of a byte slice.
const MAX_BUFFER_BYTES: usize = isize::MAX as usize;

/// A row event waiting for a free slot in its query's channel.
struct PendingRowDelivery {
    row_events_tx: mpsc::BoundedSender<RowStreamEvent>,
    event: RowStreamEvent,
}

/// Tracks the capacity of the allocation behind the receive buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReceiveCapacity {
    /// The driver known the capacity of the buffer. So we don't need to track it.
    Untracked,
    /// On the next read, the driver moves unread bytes into a new buffer of known capacity.
    TrackOnNextRead,
    Tracked(NonZeroUsize),
}

impl ReceiveCapacity {
    fn backing_capacity(self) -> Option<NonZeroUsize> {
        match self {
            Self::Tracked(capacity) => Some(capacity),
            Self::Untracked | Self::TrackOnNextRead => None,
        }
    }
}

/// Takes a batch of complete `DataRow` frames from the front of `buffer`.
/// `batch_bytes` is the total size of the frame headers and bodies.
fn take_row_frames(
    buffer: &mut BytesMut,
    pool: &mut BatchBufferPool,
    batch_bytes: usize,
    capacity: Option<NonZeroUsize>,
) -> RowFrames {
    if let Some(capacity) = capacity.map(NonZeroUsize::get)
        && capacity <= MAX_SHARED_BUFFER_BYTES
        && batch_bytes >= capacity.div_ceil(2)
    {
        RowFrames::shared(buffer.split_to(batch_bytes).freeze())
    } else {
        let batch = pool.copy_from_slice(&buffer[..batch_bytes]);
        buffer.advance(batch_bytes);
        batch
    }
}

/// The receiver for PostgreSQL backend messages.
pub(in crate::driver) struct BackendReceiver {
    buffer: BytesMut,
    receive_capacity: ReceiveCapacity,
    /// A temporary store for a row event when the query's row channel is full.
    pending_delivery: Option<PendingRowDelivery>,
    batch_pool: BatchBufferPool,
}

impl BackendReceiver {
    pub(super) fn new() -> Self {
        Self {
            buffer: BytesMut::new(),
            receive_capacity: ReceiveCapacity::Untracked,
            pending_delivery: None,
            batch_pool: BatchBufferPool::default(),
        }
    }

    pub(in crate::driver) fn can_read(&self) -> bool {
        self.pending_delivery.is_none()
    }

    /// Returns the sender for the pending row event.
    pub(in crate::driver) fn delivery_target(&self) -> Option<mpsc::BoundedSender<RowStreamEvent>> {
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

    /// Decodes the first message in the receive buffer and consumes its frame on success.
    pub(super) fn decode(
        &mut self,
        tag: u8,
        length: usize,
    ) -> Result<BackendMessage, BackendDecodeError> {
        let message = BackendMessage::decode(tag, &self.buffer[HEADER_LEN..length])?;
        self.buffer.advance(length);
        Ok(message)
    }

    pub(super) fn validate_row_description(&mut self, length: usize) -> Result<(), ProtocolError> {
        wire::validate_row_description(&self.buffer[HEADER_LEN..length])?;
        self.buffer.advance(length);
        Ok(())
    }

    /// Consumes a ParameterDescription frame and returns the server's OIDs only if they differ from `expected`.
    pub(super) fn check_parameter_oids(
        &mut self,
        length: usize,
        expected: &'static [u32],
    ) -> Result<Option<Vec<u32>>, ProtocolError> {
        let mismatch = {
            let oids = wire::parse_parameter_oids(&self.buffer[HEADER_LEN..length])?;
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
        self.batch_pool = BatchBufferPool::default();
    }

    /// Releases excess receive buffer capacity after a session reset.
    pub(super) fn release_large_buffer(&mut self) {
        if self
            .receive_capacity
            .backing_capacity()
            .is_some_and(|capacity| capacity.get() > MAX_IDLE_BUFFER_BYTES)
        {
            self.buffer = BytesMut::from(self.buffer.as_ref());
            self.receive_capacity = ReceiveCapacity::Untracked;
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
        let replace = match self.receive_capacity {
            ReceiveCapacity::Untracked => needed > MAX_SHARED_BUFFER_BYTES,
            ReceiveCapacity::TrackOnNextRead => true,
            ReceiveCapacity::Tracked(_) => !self.buffer.try_reclaim(bytes.len()),
        };
        if replace {
            let capacity = if needed <= MAX_SHARED_BUFFER_BYTES {
                needed
            } else {
                let mut capacity = needed.next_power_of_two().min(MAX_BUFFER_BYTES);
                if let Ok(Some((_, frame_bytes))) = wire::parse_frame_header(&self.buffer) {
                    // Allow up to one extra chunk of capacity because a socket read can cross the frame boundary.
                    let frame_with_read_ahead = frame_bytes + READ_CHUNK_SIZE;
                    capacity = capacity.min(frame_with_read_ahead.max(needed));
                }
                capacity
            };
            debug_assert!(needed <= capacity);
            let mut buffer = BytesMut::with_capacity(capacity);
            buffer.extend_from_slice(&self.buffer);
            self.receive_capacity = ReceiveCapacity::Tracked(
                NonZeroUsize::new(buffer.capacity()).expect("nonempty read allocation"),
            );
            self.buffer = buffer;
        }
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }

    /// Queues the pending event, or drops it if the row receiver closed while the driver waited.
    pub(super) fn complete_row_delivery(
        &mut self,
        permit: Option<mpsc::Permit<'_, RowStreamEvent>>,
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
        row_events_tx: &mpsc::BoundedSender<RowStreamEvent>,
        event: RowStreamEvent,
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

    /// Groups consecutive complete `DataRow` frames into one event for the query's row stream.
    /// If `row_events_tx` is `None`, it will skips the frames without building an event.
    pub(super) fn deliver_rows(
        &mut self,
        row_events_tx: Option<&mpsc::BoundedSender<RowStreamEvent>>,
        first_frame_bytes: usize,
    ) {
        assert!(
            (HEADER_LEN..=self.buffer.len()).contains(&first_frame_bytes),
            "the first row frame length must include its header and fit in the receive buffer"
        );
        let mut batch_bytes = first_frame_bytes;
        let batch_limit = self.buffer.len().min(TARGET_ROW_BATCH_BYTES);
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

        let Some(row_events_tx) = row_events_tx else {
            self.buffer.advance(batch_bytes);
            return;
        };
        let capacity = if first_frame_bytes >= MIN_FIRST_ROW_BYTES_FOR_SHARING {
            if self.receive_capacity == ReceiveCapacity::Untracked {
                self.receive_capacity = ReceiveCapacity::TrackOnNextRead;
            }
            self.receive_capacity.backing_capacity()
        } else {
            None
        };
        let frames = take_row_frames(
            &mut self.buffer,
            &mut self.batch_pool,
            batch_bytes,
            capacity,
        );
        self.deliver_row_event(row_events_tx, RowStreamEvent::Rows(frames));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releasing_large_receive_storage_preserves_an_incomplete_frame() {
        let mut backend_receiver = BackendReceiver::new();
        let row_length = 2 * MAX_IDLE_BUFFER_BYTES + 11;
        let mut header = [0; HEADER_LEN];
        header[0] = b'D';
        header[1..].copy_from_slice(&u32::try_from(row_length - 1).unwrap().to_be_bytes());
        backend_receiver.append(&header).unwrap();

        let mut remaining = row_length - HEADER_LEN;
        let mut chunk = [0; READ_CHUNK_SIZE];
        while remaining >= chunk.len() {
            backend_receiver.append(&chunk).unwrap();
            remaining -= chunk.len();
        }
        chunk[remaining] = b'Z';
        backend_receiver.append(&chunk[..=remaining]).unwrap();

        backend_receiver.deliver_rows(None, row_length);
        backend_receiver.release_large_buffer();

        backend_receiver.append(b"\0\0\0\x05I").unwrap();
        let (tag, length) = backend_receiver.peek_complete_frame().unwrap().unwrap();
        assert!(matches!(
            backend_receiver.decode(tag, length).unwrap(),
            BackendMessage::Ready(wire::TransactionStatus::Idle)
        ));
    }
}
