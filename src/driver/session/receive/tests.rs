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
