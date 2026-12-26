use jiff::{
    SignedDuration,
    civil::{Date, datetime},
    tz::Offset,
};

use crate::reads::{CatalogNarrowRow, CatalogWideRow, RentalHistoryRow, WideTextRow};

pub(super) const FILM_COUNT: i32 = 10_000;
const WIDE_TEXT_BYTES: usize = 4_096;

pub(super) async fn prepare(
    client: &mut tokio_postgres::Client,
) -> crate::database::BenchResult<()> {
    let transaction = client.transaction().await?;
    transaction
        .batch_execute("SET LOCAL search_path = pg_catalog")
        .await?;
    let schema = transaction
        .query_opt(
            "SELECT obj_description(oid, 'pg_namespace') FROM pg_namespace
         WHERE nspname = 'fast_postgres_bench'",
            &[],
        )
        .await?;

    if let Some(schema) = schema {
        if schema.get::<_, Option<&str>>(0) != Some("fast-postgres benchmark fixtures v2") {
            return Err(
                "incompatible fast_postgres_bench fixtures, use a fresh benchmark database".into(),
            );
        }
        let row = transaction
            .query_one(
                "SELECT (SELECT count(*) FROM fast_postgres_bench.catalog) = $1
                AND (SELECT count(*) FROM fast_postgres_bench.rental_history) = $1
                AND (SELECT count(*) FROM fast_postgres_bench.wide_text) = $1
                AND (SELECT count(*) = 3 FROM pg_class
                     WHERE relnamespace = 'fast_postgres_bench'::regnamespace
                       AND relname IN ('catalog', 'rental_history', 'wide_text')
                       AND relkind = 'r' AND relpersistence = 'p')
                AND (SELECT attstorage = 'p' FROM pg_attribute
                     WHERE attrelid = 'fast_postgres_bench.wide_text'::regclass
                       AND attname = 'description')",
                &[&i64::from(FILM_COUNT)],
            )
            .await?;
        if row.get::<_, Option<bool>>(0) != Some(true) {
            return Err(
                "unexpected table persistence, row counts or text storage in fast_postgres_bench"
                    .into(),
            );
        }
    } else {
        transaction
            .batch_execute(include_str!("fixtures.sql"))
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

fn film_title(film_id: i32) -> String {
    format!("The Projectionist's Journal {film_id:04}")
}

pub(super) fn rental_history_row(position: i32) -> RentalHistoryRow {
    let film_id = FILM_COUNT + 1 - position;
    let return_date = if film_id % 3 == 1 {
        None
    } else {
        let day = 1 + film_id % 28;
        Some(format!("2024-01-{day:02}"))
    };
    (FILM_COUNT + 2 * film_id, film_title(film_id), return_date)
}

pub(super) fn catalog_narrow_row(position: i32) -> CatalogNarrowRow {
    let (
        id,
        title,
        _,
        release_date,
        latest_open_rental_id,
        _,
        _,
        length,
        _,
        _,
        last_update,
        is_available,
    ) = catalog_wide_row(position);
    (
        id,
        title,
        release_date,
        length,
        latest_open_rental_id,
        last_update,
        is_available,
    )
}

pub(super) fn catalog_wide_row(position: i32) -> CatalogWideRow {
    let description =
        format!("Film {position:04} follows a projectionist preparing for the last screening.");
    let latest_open_rental_id = if position % 3 == 1 {
        Some(5_000 + i64::from(position))
    } else {
        None
    };
    let rating = ["G", "PG", "PG-13", "R"][(position as usize - 1) % 4];
    let release_date = Date::new(
        (1980 + position % 40) as i16,
        (1 + position % 12) as i8,
        (1 + position % 28) as i8,
    )
    .expect("catalog fixture release dates use valid years, months, and days");
    let start = Offset::UTC
        .to_timestamp(datetime(2024, 1, 1, 0, 0, 0, 0))
        .expect("the start of 2024 is a valid UTC timestamp");
    let interval = SignedDuration::from_mins(1) + SignedDuration::from_micros(1);
    let last_update = start + position * interval;

    (
        position,
        film_title(position),
        description,
        release_date,
        latest_open_rental_id,
        3 + position % 7,
        99 + position % 5 * 100,
        (60 + position % 120) as i16,
        999 + position % 31 * 100,
        rating.to_owned(),
        last_update,
        latest_open_rental_id.is_none(),
    )
}

pub(super) fn wide_text_row(position: i32) -> WideTextRow {
    let seed = "The booth clock ticks as the projectionist rewinds the last reel. ";
    let mut description = format!("[{position:03}]\n");
    let body_bytes = WIDE_TEXT_BYTES - description.len();
    let body = seed.repeat(body_bytes.div_ceil(seed.len()));
    description.push_str(&body[..body_bytes]);
    (description,)
}
