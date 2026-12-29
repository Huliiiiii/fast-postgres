use bytes::{BufMut, BytesMut};
use futures_executor::block_on;
use futures_util::{StreamExt, poll};
use postgres_types::Type;

use super::*;
use crate::error::DatabaseError;
use crate::params::{Int4, Text};

fn int4_batch(values: &[i32]) -> wire::RowFrames {
    let mut frames = BytesMut::new();
    for &value in values {
        frames.put_u8(b'D');
        frames.put_i32(14);
        frames.put_i16(1);
        frames.put_i32(4);
        frames.put_i32(value);
    }
    wire::RowFrames::shared(frames.freeze())
}

fn streaming(
    batches: &[&[i32]],
    completion_rx: oneshot::Receiver<driver::CommandResult>,
) -> oneshot::Receiver<driver::QueryResponse> {
    let (tx, rx) = mpsc::bounded(1 + batches.len());
    let columns =
        driver::RowColumns::Portal(Box::new([wire::ColumnMeta::binary("value", &Type::INT4)]));
    tx.try_send(driver::RowStreamEvent::Columns(columns))
        .unwrap();
    for batch in batches {
        tx.try_send(driver::RowStreamEvent::Rows(int4_batch(batch)))
            .unwrap();
    }
    let (response_tx, response_rx) = oneshot::channel();
    assert!(
        response_tx
            .send(driver::QueryResponse::Stream {
                row_events_rx: rx,
                completion_rx,
            })
            .is_ok()
    );
    response_rx
}

#[test]
fn collect_all_resumes_from_the_current_batch() {
    block_on(async {
        let (tx, rx) = oneshot::channel();
        let response_rx = streaming(&[&[12, 6], &[4]], rx);
        let mut rows = TypedRows::<(Int4,)>::new(response_rx, PhantomData);
        tx.send(Ok(Some(3))).unwrap();

        assert_eq!(rows.next().await.unwrap().unwrap(), (12,));
        assert_eq!(rows.collect_all().await.unwrap(), [(6,), (4,)]);
    });
}

#[test]
fn for_each_row_reports_a_query_error_after_delivering_rows() {
    block_on(async {
        let (tx, rx) = oneshot::channel();
        let rows = Rows::new(streaming(&[&[12, 6]], rx), |row: wire::Row<'_>| {
            row.try_get::<i32>(0)
        });
        let mut seen = Vec::new();
        let result = {
            let mut consume = pin!(rows.for_each_row(|value| seen.push(value)));
            assert!(poll!(&mut consume).is_pending());

            let error = DatabaseError::new(b"22012", b"division by zero").unwrap();
            tx.send(Err(error.into())).unwrap();
            consume.await
        };

        assert_eq!(seen, [12, 6]);
        assert!(matches!(
            result,
            Err(QueryError::Request(RequestError::Database(error))) if error.code() == "22012"
        ));
    });
}

#[test]
fn for_each_row_releases_the_receiver_and_consumer_on_decode_error() {
    block_on(async {
        let (completion_tx, completion_rx) = oneshot::channel();
        let rows = Rows::new(streaming(&[&[12]], completion_rx), |row: wire::Row<'_>| {
            row.try_get::<String>(0)
        });
        let (values_tx, values_rx) = mpsc::bounded(1);
        let mut consume = pin!(rows.for_each_row(move |value| values_tx.try_send(value).unwrap()));

        assert!(matches!(
            poll!(&mut consume),
            Poll::Ready(Err(QueryError::Decode(error))) if error.kind() == wire::DecodeErrorKind::TypeMismatch
        ));
        assert!(completion_tx.is_canceled());
        assert!(values_rx.is_disconnected());
    });
}

#[test]
fn typed_rows_wait_for_completion_before_reporting_a_column_mismatch() {
    block_on(async {
        let (completion_tx, completion_rx) = oneshot::channel();
        let mut rows = TypedRows::<(Text,)>::new(streaming(&[], completion_rx), PhantomData);

        assert!(poll!(rows.next()).is_pending());
        completion_tx.send(Ok(Some(0))).unwrap();
        assert!(matches!(
            rows.next().await,
            Some(Err(QueryError::Decode(error)))
                if error.kind() == wire::DecodeErrorKind::TypeMismatch && error.column_index() == Some(0)
        ));
    });
}

#[test]
fn discard_preserves_a_buffered_request_error_after_decoding_fails() {
    block_on(async {
        let (tx, rx) = oneshot::channel();
        let mut rows = Rows::new(rx, |row: wire::Row<'_>| row.try_get::<String>(0));
        let error = DatabaseError::new(b"22012", b"division by zero").unwrap();
        assert!(
            tx.send(driver::QueryResponse::Complete {
                rows: driver::FirstRows {
                    columns: Some(driver::RowColumns::Portal(Box::new([
                        wire::ColumnMeta::binary("value", &Type::INT4)
                    ]))),
                    batch: Some(int4_batch(&[12])),
                },
                result: Err(error.into()),
            })
            .is_ok()
        );

        assert!(matches!(
            rows.next().await,
            Some(Err(QueryError::Decode(error))) if error.kind() == wire::DecodeErrorKind::TypeMismatch
        ));
        assert!(rows.next().await.is_none());
        assert!(
            matches!(rows.discard().await, Err(RequestError::Database(error)) if error.code() == "22012")
        );
    });
}

#[test]
fn discard_releases_a_late_row_stream_before_waiting_for_completion() {
    block_on(async {
        let (response_tx, response_rx) = oneshot::channel();
        let rows = TypedRows::<(Int4,)>::new(response_rx, PhantomData);
        let mut discard = pin!(rows.discard());
        assert!(poll!(&mut discard).is_pending());

        let (row_events_tx, row_events_rx) = mpsc::bounded(1);
        let (completion_tx, completion_rx) = oneshot::channel();
        assert!(
            response_tx
                .send(driver::QueryResponse::Stream {
                    row_events_rx,
                    completion_rx
                })
                .is_ok()
        );
        assert!(poll!(&mut discard).is_pending());
        assert!(row_events_tx.is_disconnected());

        completion_tx.send(Ok(Some(2))).unwrap();
        assert_eq!(discard.await.unwrap(), Some(2));
    });
}
