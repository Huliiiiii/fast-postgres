use jiff::{
    civil::{Date, datetime},
    tz::Offset,
};

use crate::reads::{CatalogNarrowRow, CatalogWideRow, RentalHistoryRow, WideTextRow};

const FILM_COUNT: i32 = 1_000;
const WIDE_TEXT_BYTES: usize = 4_096;

pub(super) const FORCE_GENERIC_PLAN: &str = "SET plan_cache_mode = force_generic_plan";

pub(super) fn rental_history_fixture() -> &'static [&'static str] {
    &[
        "CREATE TEMP TABLE bench_pagila_film (film_id integer PRIMARY KEY, title text NOT NULL)",
        "CREATE TEMP TABLE bench_pagila_inventory (
            inventory_id integer PRIMARY KEY, film_id integer NOT NULL, store_id integer NOT NULL
        )",
        "CREATE TEMP TABLE bench_pagila_rental (
            rental_id integer PRIMARY KEY, inventory_id integer NOT NULL, return_date date
        )",
        "INSERT INTO pg_temp.bench_pagila_film
         SELECT film_id, 'The Projectionist''s Journal ' || lpad(film_id::text, 4, '0')
         FROM generate_series(1, 1000) AS films(film_id)",
        "INSERT INTO pg_temp.bench_pagila_inventory
         SELECT 2 * film_id + store_id - 1, film_id, store_id
         FROM pg_temp.bench_pagila_film
         CROSS JOIN generate_series(1, 2) AS stores(store_id)",
        "INSERT INTO pg_temp.bench_pagila_rental
         SELECT 1000 + inventory_id, inventory_id,
                CASE WHEN store_id = 1 AND film_id % 3 <> 1
                     THEN DATE '2024-01-01' + film_id % 28 END
         FROM pg_temp.bench_pagila_inventory",
        "CREATE TEMP TABLE bench_pagila_rental_history AS
         SELECT r.rental_id, f.title, to_char(r.return_date, 'YYYY-MM-DD') AS return_date
         FROM pg_temp.bench_pagila_rental AS r
         JOIN pg_temp.bench_pagila_inventory AS i USING (inventory_id)
         JOIN pg_temp.bench_pagila_film AS f USING (film_id)
         WHERE i.store_id = 1",
        "CREATE INDEX ON pg_temp.bench_pagila_rental_history (rental_id)",
        "ANALYZE pg_temp.bench_pagila_rental_history",
        FORCE_GENERIC_PLAN,
    ]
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

pub(super) fn catalog_fixture() -> &'static [&'static str] {
    &[
        "CREATE TEMP TABLE bench_pagila_catalog (
            film_id integer PRIMARY KEY,
            title text NOT NULL,
            description text NOT NULL,
            release_date date NOT NULL,
            latest_open_rental_id bigint,
            rental_duration integer NOT NULL,
            rental_rate_cents integer NOT NULL,
            length smallint NOT NULL,
            replacement_cost_cents integer NOT NULL,
            rating text NOT NULL,
            last_update timestamptz NOT NULL,
            is_available boolean NOT NULL
        )",
        "INSERT INTO pg_temp.bench_pagila_catalog
         SELECT film_id,
                'The Projectionist''s Journal ' || lpad(film_id::text, 4, '0'),
                'Film ' || lpad(film_id::text, 4, '0') ||
                    ' follows a projectionist preparing for the last screening.',
                make_date(1980 + film_id % 40, 1 + film_id % 12, 1 + film_id % 28),
                CASE WHEN film_id % 3 = 1 THEN 5000 + film_id END,
                3 + film_id % 7,
                99 + film_id % 5 * 100,
                60 + film_id % 120,
                999 + film_id % 31 * 100,
                (ARRAY['G', 'PG', 'PG-13', 'R'])[(film_id - 1) % 4 + 1],
                TIMESTAMPTZ '2024-01-01 00:00:00+00' + film_id * INTERVAL '1 minute 1 microsecond',
                film_id % 3 <> 1
         FROM generate_series(1, 1000) AS films(film_id)",
        "ANALYZE pg_temp.bench_pagila_catalog",
        FORCE_GENERIC_PLAN,
    ]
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
    let last_update = Offset::UTC
        .to_timestamp(datetime(
            2024,
            1,
            1,
            (position / 60) as i8,
            (position % 60) as i8,
            0,
            position * 1_000,
        ))
        .expect("catalog fixture update times fall within the first day of 2024");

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

pub(super) fn wide_text_fixture() -> &'static [&'static str] {
    &[
        "CREATE TEMP TABLE bench_pagila_wide_text (
            film_id integer PRIMARY KEY, description text NOT NULL
        )",
        "ALTER TABLE pg_temp.bench_pagila_wide_text ALTER COLUMN description SET STORAGE PLAIN",
        "INSERT INTO pg_temp.bench_pagila_wide_text
         SELECT film_id, left(
                '[' || lpad(film_id::text, GREATEST(3, length(film_id::text)), '0') || ']' || chr(10) ||
                repeat('The booth clock ticks as the projectionist rewinds the last reel. ', 64),
                4096)
         FROM generate_series(1, 1000) AS films(film_id)",
        "ANALYZE pg_temp.bench_pagila_wide_text",
        FORCE_GENERIC_PLAN,
    ]
}

pub(super) fn wide_text_row(position: i32) -> WideTextRow {
    let seed = "The booth clock ticks as the projectionist rewinds the last reel. ";
    let mut description = format!("[{position:03}]\n");
    let body_bytes = WIDE_TEXT_BYTES - description.len();
    let body = seed.repeat(body_bytes.div_ceil(seed.len()));
    description.push_str(&body[..body_bytes]);
    (description,)
}
