use bytes::{BufMut, BytesMut};
use futures_executor::block_on;
use futures_util::{StreamExt, poll};
use postgres_types::Type;

use super::*;
use crate::error::DatabaseError;
use crate::params::Int4;

fn int4_batch(values: &[i32]) -> driver::RowStreamEvent {
    let mut frames = BytesMut::new();
    for &value in values {
        frames.put_u8(b'D');
        frames.put_i32(14);
        frames.put_i16(1);
        frames.put_i32(4);
        frames.put_i32(value);
    }
    driver::RowStreamEvent::Rows(wire::RowFrames::shared(frames.freeze()))
}

fn row_events(batches: &[&[i32]]) -> mpsc::BoundedReceiver<driver::RowStreamEvent> {
    let (tx, rx) = mpsc::bounded(1 + batches.len());
    let columns =
        driver::RowColumns::Portal(Box::new([wire::ColumnMeta::binary("value", &Type::INT4)]));
    tx.try_send(driver::RowStreamEvent::Columns(columns))
        .unwrap();
    for batch in batches {
        tx.try_send(int4_batch(batch)).unwrap();
    }
    rx
}

#[test]
fn collect_all_resumes_from_the_current_batch() {
    block_on(async {
        let (tx, rx) = oneshot::channel();
        let events = row_events(&[&[12, 6], &[4]]);
        let mut rows = TypedRows::<(Int4,)>::new(events, rx, PhantomData);
        tx.send(Ok(Some(3))).unwrap();

        assert_eq!(rows.next().await.unwrap().unwrap(), (12,));
        assert_eq!(rows.collect_all().await.unwrap(), [(6,), (4,)]);
    });
}

#[test]
fn collect_all_waits_for_the_query_result() {
    block_on(async {
        let (tx, rx) = oneshot::channel();
        let rows = Rows::new(row_events(&[&[12, 6]]), rx, |row: wire::Row<'_>| {
            row.try_get::<i32>(0)
        });
        let mut collect = pin!(rows.collect_all());
        assert!(poll!(&mut collect).is_pending());

        let error = DatabaseError::new(b"22012", b"division by zero").unwrap();
        tx.send(Err(error.into())).unwrap();
        assert!(matches!(
            collect.await,
            Err(QueryError::Request(RequestError::Database(error))) if error.code() == "22012"
        ));
    });
}
