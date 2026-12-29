# Benchmarks

## Run the benchmarks

### With Nix

Run `direnv allow` or `nix develop path:./nix`.
By default, `cargo x bench` starts or reuses a local PostgreSQL 19 server and leaves it running.

### With an existing PostgreSQL database

Set `FAST_POSTGRES_BENCH_URL` to the URL of a dedicated benchmark database.
The Sync suite requires the libpq development package.

### Run

```sh
cargo x bench       # Tokio
cargo x bench sync  # Sync
```

See `cargo x bench --help` for options.

### Generate reports

Each run saves its data in `benches/results/<run>/`.
Run `uv run benches/plot.py` to update the Stream and Collect reports for the latest complete run.
To select other runs, see `uv run benches/plot.py --help`.

## What the benchmarks measure

Each driver runs one prepared query at a time on a single connection.
Timing starts after 128 warmup queries.

Latency includes query execution, data transfer and decoding.

- **Stream** decodes and drops each row before reading the next.
- **Collect** stops the latency timer before dropping the result vector. CPU and instruction counters keep running.

CPU time includes user and kernel time across all client threads.
Instruction counts cover user space only.


## Workloads

<details>
<summary>Mixed Rows (9 columns)</summary>

```rust
type MixedRow = (
    i32, String, jiff::civil::Date, i16, Option<i64>, jiff::Timestamp, bool, f64, Vec<u8>,
);
```

```sql
SELECT number_a, text_a, date_a, small_a, nullable_a, timestamp_a, flag_a, float_a, bytes_a
FROM fast_postgres_bench.mixed
WHERE position BETWEEN $1 AND $2
ORDER BY position
```

</details>

<details>
<summary>Double Mixed Rows</summary>

```rust
type DoubleMixedRow = (
    i32, String, jiff::civil::Date, i16, Option<i64>, jiff::Timestamp, bool, f64, Vec<u8>,
    i32, String, jiff::civil::Date, i16, Option<i64>, jiff::Timestamp, bool, f64, Vec<u8>,
);
```

```sql
SELECT number_a, text_a, date_a, small_a, nullable_a, timestamp_a, flag_a, float_a, bytes_a,
       number_b, text_b, date_b, small_b, nullable_b, timestamp_b, flag_b, float_b, bytes_b
FROM fast_postgres_bench.mixed
WHERE position BETWEEN $1 AND $2
ORDER BY position
```

</details>

<details>
<summary>4 KiB text (1 column)</summary>

```rust
type WideTextRow = (String,);
```

```sql
SELECT description
FROM fast_postgres_bench.wide_text
WHERE position BETWEEN $1 AND $2
ORDER BY position
```

</details>

## Results

| Clients | Transport   | Stream                         | Collect                          |
| ------- | ----------- | ------------------------------ | -------------------------------- |
| Tokio   | TCP         | [Stream](tokio-tcp-stream.md)  | [Collect](tokio-tcp-collect.md)  |
| Tokio   | Unix socket | [Stream](tokio-unix-stream.md) | [Collect](tokio-unix-collect.md) |
| Sync    | TCP         | [Stream](sync-tcp-stream.md)   | [Collect](sync-tcp-collect.md)   |
| Sync    | Unix socket | [Stream](sync-unix-stream.md)  | [Collect](sync-unix-collect.md)  |
