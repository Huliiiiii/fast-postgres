use jiff::{Timestamp, civil::Date};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use tokio_postgres::{Transaction, binary_copy::BinaryCopyInWriter, types::Type};

use crate::reads::{DoubleMixedRow, MixedRow, WideTextRow};

pub(super) const ROW_COUNT: i32 = 20_000;
const SEED: u64 = 0x5047_0003_0000_0000;

pub(super) fn windows(rows: i32, count: usize) -> Vec<[i32; 2]> {
    let mut rng = StdRng::seed_from_u64(SEED);
    (0..count)
        .map(|_| {
            let start = rng.random_range(1..=ROW_COUNT - rows + 1);
            [start, start + rows - 1]
        })
        .collect()
}

pub(super) async fn prepare(
    client: &mut tokio_postgres::Client,
) -> crate::database::BenchResult<()> {
    let transaction = client.transaction().await?;
    transaction
        .batch_execute("SET LOCAL search_path = pg_catalog")
        .await?;
    let exists = transaction
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = 'fast_postgres_bench')",
            &[],
        )
        .await?
        .get::<_, bool>(0);

    if !exists {
        transaction
            .batch_execute(include_str!("fixtures.sql"))
            .await?;
        populate(&transaction).await?;
        transaction
            .batch_execute(
                "ANALYZE fast_postgres_bench.mixed; ANALYZE fast_postgres_bench.wide_text",
            )
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn populate(transaction: &Transaction<'_>) -> crate::database::BenchResult<()> {
    let sink = transaction
        .copy_in("COPY fast_postgres_bench.mixed FROM STDIN BINARY")
        .await?;
    let group = [
        Type::INT4,
        Type::TEXT,
        Type::DATE,
        Type::INT2,
        Type::INT8,
        Type::TIMESTAMPTZ,
        Type::BOOL,
        Type::FLOAT8,
        Type::BYTEA,
    ];
    let types = [vec![Type::INT4], group.to_vec(), group.to_vec()].concat();
    let mut writer = std::pin::pin!(BinaryCopyInWriter::new(sink, &types));
    for position in 1..=ROW_COUNT {
        let row = double_mixed_row(position);
        writer
            .as_mut()
            .write(&[
                &position, &row.0, &row.1, &row.2, &row.3, &row.4, &row.5, &row.6, &row.7, &row.8,
                &row.9, &row.10, &row.11, &row.12, &row.13, &row.14, &row.15, &row.16, &row.17,
            ])
            .await?;
    }
    writer.finish().await?;

    let sink = transaction
        .copy_in("COPY fast_postgres_bench.wide_text FROM STDIN BINARY")
        .await?;
    let mut writer = std::pin::pin!(BinaryCopyInWriter::new(sink, &[Type::INT4, Type::TEXT]));
    for position in 1..=ROW_COUNT {
        let (text,) = wide_text_row(position);
        writer.as_mut().write(&[&position, &text]).await?;
    }
    writer.finish().await?;
    Ok(())
}

fn random_text(rng: &mut StdRng, bytes: usize) -> String {
    let mut text = String::with_capacity(bytes);
    let multibyte = rng.random::<bool>();
    while text.len() < bytes {
        let remaining = bytes - text.len();
        let ch = if multibyte && remaining >= 3 && rng.random_ratio(1, 4) {
            rng.random_range('一'..='鿿')
        } else {
            rng.random_range(' '..='~')
        };
        text.push(ch);
    }
    text
}

fn mixed_group(position: i32, group: u64) -> MixedRow {
    // The second group permutes the first group's widths and NULLs across the full table.
    let shape_position = if group == 1 {
        position
    } else {
        (position * 7_919) % ROW_COUNT + 1
    };
    let mut shape = StdRng::seed_from_u64(SEED + shape_position as u64);
    let text_bytes = shape.random_range(8..=128);
    let binary_bytes = shape.random_range(8..=64);
    let present = shape.random_ratio(2, 3);
    let mut rng = StdRng::seed_from_u64(SEED + group * ROW_COUNT as u64 + position as u64);
    let date = Date::new(
        rng.random_range(1980..=2030),
        rng.random_range(1..=12),
        rng.random_range(1..=28),
    )
    .unwrap();
    let timestamp =
        Timestamp::from_microsecond(rng.random_range(0..2_000_000_000_000_000)).unwrap();
    let mut bytes = vec![0; binary_bytes];
    rng.fill(&mut bytes[..]);
    (
        rng.random(),
        random_text(&mut rng, text_bytes),
        date,
        rng.random(),
        present.then(|| rng.random()),
        timestamp,
        rng.random(),
        rng.random_range(-1_000.0..1_000.0),
        bytes,
    )
}

pub(super) fn mixed_row(position: i32) -> MixedRow {
    mixed_group(position, 1)
}

pub(super) fn double_mixed_row(position: i32) -> DoubleMixedRow {
    let a = mixed_row(position);
    let b = mixed_group(position, 2);
    (
        a.0, a.1, a.2, a.3, a.4, a.5, a.6, a.7, a.8, b.0, b.1, b.2, b.3, b.4, b.5, b.6, b.7, b.8,
    )
}

pub(super) fn wide_text_row(position: i32) -> WideTextRow {
    let mut rng = StdRng::seed_from_u64(SEED + 3 * ROW_COUNT as u64 + position as u64);
    (random_text(&mut rng, 4_096),)
}
