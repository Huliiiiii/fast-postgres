CREATE SCHEMA fast_postgres_bench;
COMMENT ON SCHEMA fast_postgres_bench IS 'fast-postgres benchmark fixtures v2';

CREATE TABLE fast_postgres_bench.catalog (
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
);

INSERT INTO fast_postgres_bench.catalog
SELECT film_id,
       'The Projectionist''s Journal ' || lpad(film_id::text, GREATEST(4, length(film_id::text)), '0'),
       'Film ' || lpad(film_id::text, GREATEST(4, length(film_id::text)), '0') ||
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
FROM generate_series(1, 10000) AS films(film_id);

ANALYZE fast_postgres_bench.catalog;

CREATE TABLE fast_postgres_bench.rental_history AS
SELECT 10000 + 2 * film_id AS rental_id, title,
       CASE WHEN film_id % 3 <> 1
            THEN to_char(DATE '2024-01-01' + film_id % 28, 'YYYY-MM-DD') END AS return_date
FROM fast_postgres_bench.catalog;

CREATE INDEX ON fast_postgres_bench.rental_history (rental_id);
ANALYZE fast_postgres_bench.rental_history;

CREATE TABLE fast_postgres_bench.wide_text (
    film_id integer PRIMARY KEY,
    description text NOT NULL
);
ALTER TABLE fast_postgres_bench.wide_text ALTER COLUMN description SET STORAGE PLAIN;

INSERT INTO fast_postgres_bench.wide_text
SELECT film_id, left(
       '[' || lpad(film_id::text, GREATEST(3, length(film_id::text)), '0') || ']' || chr(10) ||
       repeat('The booth clock ticks as the projectionist rewinds the last reel. ', 64),
       4096)
FROM generate_series(1, 10000) AS films(film_id);

ANALYZE fast_postgres_bench.wide_text;
