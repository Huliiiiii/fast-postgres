CREATE SCHEMA fast_postgres_bench;

CREATE TABLE fast_postgres_bench.mixed (
    position integer PRIMARY KEY,
    number_a integer NOT NULL,
    text_a text NOT NULL,
    date_a date NOT NULL,
    small_a smallint NOT NULL,
    nullable_a bigint,
    timestamp_a timestamptz NOT NULL,
    flag_a boolean NOT NULL,
    float_a double precision NOT NULL,
    bytes_a bytea NOT NULL,
    number_b integer NOT NULL,
    text_b text NOT NULL,
    date_b date NOT NULL,
    small_b smallint NOT NULL,
    nullable_b bigint,
    timestamp_b timestamptz NOT NULL,
    flag_b boolean NOT NULL,
    float_b double precision NOT NULL,
    bytes_b bytea NOT NULL
);

CREATE TABLE fast_postgres_bench.wide_text (
    position integer PRIMARY KEY,
    description text NOT NULL
);
ALTER TABLE fast_postgres_bench.wide_text ALTER COLUMN description SET STORAGE PLAIN;
