# Benchmarks

For Unix socket results, see [Unix socket benchmarks](unix-socket.md).

The benchmark inserts the results into a temporary table to reduce PostgreSQL execution time.

Run from the repository root:

```sh
cargo x bench       # Async
cargo x bench sync  # Blocking
```

The blocking suite requires libpq for Diesel and direct libpq benchmarks. Install the libpq development package for your system on the machine that runs the suite.

Args:

- `--url`: The database connection URL. Default is `postgresql://postgres@127.0.0.1:5432/postgres`
- `--socket`: Absolute Unix socket path. 
- `--case`: Filter by full case name or regex, such as `rental_history/1000`.

```sh
uv run benches/plot.py
```

## Results (TCP)

<details>
<summary>Test environment</summary>

- **CPU:** AMD Ryzen 9 9950X
- **OS:** Linux (kernel 6.18.3)
- **PostgreSQL:** 18.7
- **Rust compiler:** rustc 1.102.0-nightly
- **Allocator:** mimalloc 0.1.52
- **CPU affinity:** PostgreSQL on CPU 15 and benchmark clients on CPUs 0–7 

Driver versions

- **tokio-postgres:** 0.7.18
- **xitca-postgres:** 0.4.0
- **zero-postgres:** 0.11.0
- **SQLx:** 0.9.1
- **postgres:** 0.19.14
- **diesel-async:** 0.10.0
- **diesel:** 2.4.0
- **libpq:** 18.7

</details>

### Narrow rows

```rust
struct RentalHistoryRow {
    rental_id: i32,
    title: String,
    return_date: Option<String>,
}
```

```sql
SELECT rental_id, title, return_date
FROM pg_temp.bench_pagila_rental_history
ORDER BY rental_id DESC
LIMIT $1::integer
```

#### Tokio

##### 0 rows

![Tokio rental history · 0 rows latency ECDF over TCP](plots/rental-history-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 20.39 (104.7%)     | 21.82 (104.2%)     |
| zero-postgres  | **19.47 (100.0%)** | **20.95 (100.0%)** |
| xitca-postgres | 19.63 (100.8%)     | 21.16 (101.0%)     |
| tokio-postgres | 19.78 (101.6%)     | 21.44 (102.3%)     |
| SQLx (Tokio)   | 19.84 (101.9%)     | 21.21 (101.2%)     |
| diesel-async   | 20.37 (104.6%)     | 21.78 (104.0%)     |

##### 1 row

![Tokio rental history · 1 row latency ECDF over TCP](plots/rental-history-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 22.22 (104.4%)     | 23.61 (104.9%)     |
| zero-postgres  | **21.29 (100.0%)** | **22.51 (100.0%)** |
| xitca-postgres | 21.49 (100.9%)     | 22.57 (100.3%)     |
| tokio-postgres | 21.61 (101.5%)     | 23.45 (104.2%)     |
| SQLx (Tokio)   | 21.75 (102.2%)     | 22.99 (102.1%)     |
| diesel-async   | 22.26 (104.6%)     | 23.89 (106.1%)     |

##### 10 rows

![Tokio rental history · 10 rows latency ECDF over TCP](plots/rental-history-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 20.49 (102.5%)     | 25.65 (115.6%)     |
| zero-postgres  | **20.00 (100.0%)** | 22.25 (100.3%)     |
| xitca-postgres | 20.68 (103.4%)     | **22.18 (100.0%)** |
| tokio-postgres | 21.02 (105.1%)     | 23.07 (104.0%)     |
| diesel-async   | 21.94 (109.7%)     | 24.75 (111.6%)     |
| SQLx (Tokio)   | 22.41 (112.1%)     | 24.64 (111.1%)     |

##### 100 rows

![Tokio rental history · 100 rows latency ECDF over TCP](plots/rental-history-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **36.50 (100.0%)** | **40.27 (100.0%)** |
| zero-postgres  | 39.91 (109.3%)     | 43.57 (108.2%)     |
| xitca-postgres | 43.37 (118.8%)     | 47.01 (116.7%)     |
| tokio-postgres | 46.30 (126.8%)     | 50.22 (124.7%)     |
| diesel-async   | 51.75 (141.8%)     | 55.49 (137.8%)     |
| SQLx (Tokio)   | 60.71 (166.3%)     | 64.89 (161.2%)     |

##### 1,000 rows

![Tokio rental history · 1,000 rows latency ECDF over TCP](plots/rental-history-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **162.26 (100.0%)** | **167.52 (100.0%)** |
| zero-postgres  | 165.69 (102.1%)     | 174.48 (104.2%)     |
| xitca-postgres | 199.35 (122.9%)     | 209.08 (124.8%)     |
| tokio-postgres | 226.62 (139.7%)     | 246.99 (147.4%)     |
| diesel-async   | 280.30 (172.7%)     | 294.58 (175.8%)     |
| SQLx (Tokio)   | 365.18 (225.0%)     | 374.40 (223.5%)     |

#### Sync

##### 0 rows

![Synchronous rental history · 0 rows latency ECDF over TCP](plots/sync-rental-history-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 19.49 (102.6%)     | 21.18 (104.7%)     |
| zero-postgres  | **19.00 (100.0%)** | **20.23 (100.0%)** |
| libpq          | 19.31 (101.6%)     | 20.29 (100.3%)     |
| diesel         | 19.49 (102.6%)     | 20.81 (102.9%)     |
| postgres       | 20.24 (106.5%)     | 21.81 (107.8%)     |
| xitca-postgres | 22.27 (117.2%)     | 27.06 (133.8%)     |

##### 1 row

![Synchronous rental history · 1 row latency ECDF over TCP](plots/sync-rental-history-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 21.38 (103.8%)     | 23.22 (106.3%)     |
| zero-postgres  | **20.59 (100.0%)** | **21.84 (100.0%)** |
| libpq          | 20.88 (101.4%)     | 23.05 (105.5%)     |
| diesel         | 21.38 (103.8%)     | 23.33 (106.8%)     |
| postgres       | 22.10 (107.3%)     | 23.84 (109.1%)     |
| xitca-postgres | 24.18 (117.4%)     | 29.18 (133.6%)     |

##### 10 rows

![Synchronous rental history · 10 rows latency ECDF over TCP](plots/sync-rental-history-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 19.51 (102.9%)     | 21.56 (101.2%)     |
| libpq          | **18.96 (100.0%)** | **21.30 (100.0%)** |
| zero-postgres  | 19.37 (102.2%)     | 21.46 (100.8%)     |
| diesel         | 20.16 (106.3%)     | 22.14 (103.9%)     |
| postgres       | 21.21 (111.9%)     | 23.62 (110.9%)     |
| xitca-postgres | 23.04 (121.6%)     | 26.30 (123.5%)     |

##### 100 rows

![Synchronous rental history · 100 rows latency ECDF over TCP](plots/sync-rental-history-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 36.17 (111.2%)     | 39.83 (110.4%)     |
| libpq          | **32.52 (100.0%)** | **36.09 (100.0%)** |
| zero-postgres  | 37.83 (116.3%)     | 41.64 (115.4%)     |
| diesel         | 41.30 (127.0%)     | 45.09 (124.9%)     |
| xitca-postgres | 44.29 (136.2%)     | 48.52 (134.5%)     |
| postgres       | 45.20 (139.0%)     | 49.09 (136.0%)     |

##### 1,000 rows

![Synchronous rental history · 1,000 rows latency ECDF over TCP](plots/sync-rental-history-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **160.87 (100.0%)** | **166.48 (100.0%)** |
| zero-postgres  | 162.18 (100.8%)     | 170.83 (102.6%)     |
| xitca-postgres | 174.33 (108.4%)     | 185.96 (111.7%)     |
| libpq          | 183.36 (114.0%)     | 190.25 (114.3%)     |
| postgres       | 221.67 (137.8%)     | 231.66 (139.2%)     |
| diesel         | 266.15 (165.4%)     | 277.10 (166.4%)     |

### Regular rows

```rust
struct CatalogNarrowRow {
    film_id: i32,
    title: String,
    release_date: jiff::civil::Date,
    length: i16,
    latest_open_rental_id: Option<i64>,
    last_update: jiff::Timestamp,
    is_available: bool,
}
```

```sql
SELECT film_id, title, release_date, length, latest_open_rental_id, last_update, is_available
FROM pg_temp.bench_pagila_catalog
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

#### Tokio

##### 0 rows

![Tokio film catalog with narrow rows · 0 rows latency ECDF over TCP](plots/catalog-narrow-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 24.78 (129.0%)     | 27.87 (111.5%)     |
| zero-postgres  | **19.21 (100.0%)** | **25.00 (100.0%)** |
| SQLx (Tokio)   | 19.25 (100.2%)     | 26.04 (104.2%)     |
| xitca-postgres | 19.40 (101.0%)     | 26.25 (105.0%)     |
| tokio-postgres | 19.75 (102.8%)     | 26.29 (105.2%)     |
| diesel-async   | 24.34 (126.7%)     | 30.10 (120.4%)     |

##### 1 row

![Tokio film catalog with narrow rows · 1 row latency ECDF over TCP](plots/catalog-narrow-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.82 (106.3%)     | 20.85 (107.3%)     |
| zero-postgres  | **17.70 (100.0%)** | 19.73 (101.5%)     |
| xitca-postgres | 18.02 (101.8%)     | **19.43 (100.0%)** |
| tokio-postgres | 18.06 (102.0%)     | 19.60 (100.9%)     |
| SQLx (Tokio)   | 18.28 (103.3%)     | 19.74 (101.6%)     |
| diesel-async   | 18.70 (105.7%)     | 19.94 (102.6%)     |

##### 10 rows

![Tokio regular rows · 10 rows latency ECDF over TCP](plots/catalog-narrow-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 22.12 (104.0%)     | 25.11 (103.0%)     |
| zero-postgres  | **21.26 (100.0%)** | **24.36 (100.0%)** |
| xitca-postgres | 21.96 (103.3%)     | 24.63 (101.1%)     |
| tokio-postgres | 22.32 (105.0%)     | 25.07 (102.9%)     |
| diesel-async   | 23.93 (112.5%)     | 27.24 (111.8%)     |
| SQLx (Tokio)   | 24.41 (114.8%)     | 27.40 (112.5%)     |

##### 100 rows

![Tokio film catalog with narrow rows · 100 rows latency ECDF over TCP](plots/catalog-narrow-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **49.20 (100.0%)** | **53.41 (100.0%)** |
| zero-postgres  | 52.26 (106.2%)     | 57.41 (107.5%)     |
| xitca-postgres | 57.58 (117.0%)     | 61.88 (115.9%)     |
| tokio-postgres | 58.75 (119.4%)     | 64.44 (120.7%)     |
| diesel-async   | 72.68 (147.7%)     | 80.18 (150.1%)     |
| SQLx (Tokio)   | 84.71 (172.2%)     | 89.71 (168.0%)     |

##### 1,000 rows

![Tokio film catalog with narrow rows · 1,000 rows latency ECDF over TCP](plots/catalog-narrow-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **258.86 (100.0%)** | **267.44 (100.0%)** |
| zero-postgres  | 269.39 (104.1%)     | 276.24 (103.3%)     |
| xitca-postgres | 271.08 (104.7%)     | 281.39 (105.2%)     |
| tokio-postgres | 284.23 (109.8%)     | 295.27 (110.4%)     |
| diesel-async   | 409.35 (158.1%)     | 428.36 (160.2%)     |
| SQLx (Tokio)   | 524.69 (202.7%)     | 540.45 (202.1%)     |

#### Sync

##### 0 rows

![Synchronous film catalog with narrow rows · 0 rows latency ECDF over TCP](plots/sync-catalog-narrow-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.14 (103.8%)     | 18.59 (105.3%)     |
| zero-postgres  | **16.52 (100.0%)** | **17.66 (100.0%)** |
| libpq          | 16.66 (100.8%)     | 18.05 (102.2%)     |
| diesel         | 17.08 (103.4%)     | 18.43 (104.3%)     |
| postgres       | 17.63 (106.7%)     | 18.95 (107.3%)     |
| xitca-postgres | 19.54 (118.3%)     | 21.50 (121.7%)     |

##### 1 row

![Synchronous film catalog with narrow rows · 1 row latency ECDF over TCP](plots/sync-catalog-narrow-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.00 (104.5%)     | 22.50 (107.6%)     |
| zero-postgres  | **17.23 (100.0%)** | 23.84 (114.0%)     |
| libpq          | 17.83 (103.5%)     | 28.50 (136.3%)     |
| diesel         | 18.02 (104.6%)     | **20.91 (100.0%)** |
| postgres       | 18.73 (108.7%)     | 28.69 (137.2%)     |
| xitca-postgres | 21.05 (122.2%)     | 39.38 (188.4%)     |

##### 10 rows

![Synchronous regular rows · 10 rows latency ECDF over TCP](plots/sync-catalog-narrow-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 21.09 (102.6%)     | 24.23 (103.6%)     |
| zero-postgres  | **20.56 (100.0%)** | **23.39 (100.0%)** |
| libpq          | 20.62 (100.3%)     | 23.89 (102.1%)     |
| diesel         | 22.41 (109.0%)     | 25.43 (108.7%)     |
| postgres       | 22.59 (109.9%)     | 25.94 (110.9%)     |
| xitca-postgres | 24.96 (121.4%)     | 28.76 (123.0%)     |

##### 100 rows

![Synchronous film catalog with narrow rows · 100 rows latency ECDF over TCP](plots/sync-catalog-narrow-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 47.13 (102.6%)     | **53.26 (100.0%)** |
| libpq          | **45.95 (100.0%)** | 54.72 (102.7%)     |
| zero-postgres  | 49.09 (106.8%)     | 56.20 (105.5%)     |
| postgres       | 59.24 (128.9%)     | 69.68 (130.8%)     |
| diesel         | 60.04 (130.7%)     | 67.38 (126.5%)     |
| xitca-postgres | 63.54 (138.3%)     | 82.22 (154.4%)     |

##### 1,000 rows

![Synchronous film catalog with narrow rows · 1,000 rows latency ECDF over TCP](plots/sync-catalog-narrow-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 260.55 (100.9%)     | 307.45 (101.7%)     |
| zero-postgres  | **258.26 (100.0%)** | **302.36 (100.0%)** |
| xitca-postgres | 290.49 (112.5%)     | 330.43 (109.3%)     |
| libpq          | 336.18 (130.2%)     | 380.76 (125.9%)     |
| postgres       | 365.51 (141.5%)     | 394.47 (130.5%)     |
| diesel         | 473.36 (183.3%)     | 528.28 (174.7%)     |

### Wide Rows

```rust
struct CatalogWideRow {
    film_id: i32,
    title: String,
    description: String,
    release_date: jiff::civil::Date,
    latest_open_rental_id: Option<i64>,
    rental_duration: i32,
    rental_rate_cents: i32,
    length: i16,
    replacement_cost_cents: i32,
    rating: String,
    last_update: jiff::Timestamp,
    is_available: bool,
}
```

```sql
SELECT film_id, title, description, release_date, latest_open_rental_id,
       rental_duration, rental_rate_cents, length, replacement_cost_cents, rating,
       last_update, is_available
FROM pg_temp.bench_pagila_catalog
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

#### Tokio

##### 0 rows

![Tokio film catalog with wide rows · 0 rows latency ECDF over TCP](plots/catalog-wide-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 25.01 (129.9%)     | 28.97 (112.9%)     |
| xitca-postgres | **19.25 (100.0%)** | 26.30 (102.5%)     |
| zero-postgres  | 19.30 (100.3%)     | **25.66 (100.0%)** |
| SQLx (Tokio)   | 19.44 (101.0%)     | 27.08 (105.5%)     |
| tokio-postgres | 19.57 (101.7%)     | 26.70 (104.1%)     |
| diesel-async   | 24.49 (127.2%)     | 28.08 (109.5%)     |

##### 1 row

![Tokio film catalog with wide rows · 1 row latency ECDF over TCP](plots/catalog-wide-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 19.48 (106.4%)     | 22.47 (110.7%)     |
| zero-postgres  | **18.31 (100.0%)** | 20.36 (100.3%)     |
| xitca-postgres | 18.41 (100.5%)     | **20.30 (100.0%)** |
| tokio-postgres | 18.46 (100.8%)     | 20.43 (100.6%)     |
| SQLx (Tokio)   | 18.75 (102.4%)     | 20.80 (102.5%)     |
| diesel-async   | 19.15 (104.5%)     | 20.57 (101.3%)     |

##### 10 rows

![Tokio film catalog with wide rows · 10 rows latency ECDF over TCP](plots/catalog-wide-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 29.00 (101.3%)     | 43.95 (113.0%)     |
| xitca-postgres | **28.63 (100.0%)** | 38.98 (100.3%)     |
| zero-postgres  | 28.74 (100.4%)     | **38.88 (100.0%)** |
| tokio-postgres | 28.81 (100.6%)     | 42.29 (108.8%)     |
| diesel-async   | 30.45 (106.3%)     | 43.98 (113.1%)     |
| SQLx (Tokio)   | 32.58 (113.8%)     | 47.48 (122.1%)     |

##### 100 rows

![Tokio film catalog with wide rows · 100 rows latency ECDF over TCP](plots/catalog-wide-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 67.04 (100.1%)     | 72.55 (101.8%)     |
| zero-postgres  | **66.98 (100.0%)** | **71.23 (100.0%)** |
| xitca-postgres | 69.38 (103.6%)     | 73.87 (103.7%)     |
| tokio-postgres | 72.39 (108.1%)     | 77.90 (109.4%)     |
| diesel-async   | 88.40 (132.0%)     | 94.66 (132.9%)     |
| SQLx (Tokio)   | 103.45 (154.5%)    | 109.97 (154.4%)    |

##### 1,000 rows

![Tokio film catalog with wide rows · 1,000 rows latency ECDF over TCP](plots/catalog-wide-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 427.62 (100.7%)     | **440.66 (100.0%)** |
| zero-postgres  | **424.62 (100.0%)** | 479.95 (108.9%)     |
| tokio-postgres | 429.35 (101.1%)     | 442.54 (100.4%)     |
| xitca-postgres | 431.75 (101.7%)     | 442.81 (100.5%)     |
| diesel-async   | 548.95 (129.3%)     | 582.59 (132.2%)     |
| SQLx (Tokio)   | 754.49 (177.7%)     | 789.18 (179.1%)     |

#### Sync

##### 0 rows

![Synchronous film catalog with wide rows · 0 rows latency ECDF over TCP](plots/sync-catalog-wide-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.44 (104.6%)     | 18.55 (101.9%)     |
| zero-postgres  | **16.68 (100.0%)** | 18.29 (100.4%)     |
| libpq          | 16.91 (101.4%)     | **18.21 (100.0%)** |
| diesel         | 17.47 (104.7%)     | 19.00 (104.3%)     |
| postgres       | 17.76 (106.5%)     | 26.29 (144.3%)     |
| xitca-postgres | 19.78 (118.6%)     | 21.90 (120.2%)     |

##### 1 row

![Synchronous film catalog with wide rows · 1 row latency ECDF over TCP](plots/sync-catalog-wide-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.40 (104.0%)     | 20.14 (106.1%)     |
| zero-postgres  | **17.69 (100.0%)** | **18.98 (100.0%)** |
| libpq          | 18.08 (102.2%)     | 19.68 (103.7%)     |
| diesel         | 18.52 (104.6%)     | 20.02 (105.5%)     |
| postgres       | 18.77 (106.1%)     | 20.43 (107.7%)     |
| xitca-postgres | 20.93 (118.3%)     | 23.38 (123.2%)     |

##### 10 rows

![Synchronous film catalog with wide rows · 10 rows latency ECDF over TCP](plots/sync-catalog-wide-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 23.27 (102.2%)     | 26.60 (102.3%)     |
| libpq          | **22.77 (100.0%)** | **26.00 (100.0%)** |
| zero-postgres  | 23.03 (101.1%)     | 26.35 (101.3%)     |
| postgres       | 24.80 (108.9%)     | 28.09 (108.1%)     |
| diesel         | 25.49 (111.9%)     | 28.82 (110.9%)     |
| xitca-postgres | 26.64 (117.0%)     | 30.23 (116.3%)     |

##### 100 rows

![Synchronous film catalog with wide rows · 100 rows latency ECDF over TCP](plots/sync-catalog-wide-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **63.56 (100.0%)** | **68.98 (100.0%)** |
| zero-postgres  | 66.02 (103.9%)     | 71.54 (103.7%)     |
| libpq          | 71.18 (112.0%)     | 76.59 (111.0%)     |
| xitca-postgres | 74.25 (116.8%)     | 84.36 (122.3%)     |
| postgres       | 78.27 (123.1%)     | 85.01 (123.2%)     |
| diesel         | 94.26 (148.3%)     | 100.52 (145.7%)    |

##### 1,000 rows

![Synchronous film catalog with wide rows · 1,000 rows latency ECDF over TCP](plots/sync-catalog-wide-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 427.76 (100.3%)     | **437.01 (100.0%)** |
| zero-postgres  | **426.42 (100.0%)** | 481.05 (110.1%)     |
| xitca-postgres | 441.73 (103.6%)     | 452.84 (103.6%)     |
| postgres       | 590.91 (138.6%)     | 604.30 (138.3%)     |
| libpq          | 601.95 (141.2%)     | 635.05 (145.3%)     |
| diesel         | 828.83 (194.4%)     | 864.08 (197.7%)     |

### 4 KiB text

```rust
struct WideTextRow {
    description: String,
}
```

```sql
SELECT description
FROM pg_temp.bench_pagila_wide_text
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

#### Tokio

##### 0 rows

![Tokio 4 KiB text · 0 rows latency ECDF over TCP](plots/wide-text-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 23.95 (127.5%)     | 28.98 (111.9%)     |
| zero-postgres  | **18.77 (100.0%)** | 27.86 (107.5%)     |
| xitca-postgres | 20.09 (107.0%)     | **25.91 (100.0%)** |
| SQLx (Tokio)   | 21.30 (113.5%)     | 27.97 (108.0%)     |
| tokio-postgres | 21.87 (116.5%)     | 26.29 (101.5%)     |
| diesel-async   | 23.84 (127.0%)     | 28.79 (111.1%)     |

##### 1 row

![Tokio 4 KiB text · 1 row latency ECDF over TCP](plots/wide-text-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 25.43 (122.6%)     | 28.95 (106.2%)     |
| zero-postgres  | **20.75 (100.0%)** | **27.27 (100.0%)** |
| tokio-postgres | 25.04 (120.7%)     | 28.17 (103.3%)     |
| xitca-postgres | 25.18 (121.3%)     | 28.06 (102.9%)     |
| SQLx (Tokio)   | 25.21 (121.5%)     | 28.27 (103.7%)     |
| diesel-async   | 25.29 (121.9%)     | 28.51 (104.6%)     |

##### 10 rows

![Tokio 4 KiB text · 10 rows latency ECDF over TCP](plots/wide-text-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 49.85 (100.2%)     | 225.52 (247.9%)    |
| SQLx (Tokio)   | **49.73 (100.0%)** | 93.75 (103.1%)     |
| xitca-postgres | 50.15 (100.8%)     | 252.12 (277.1%)    |
| zero-postgres  | 50.55 (101.7%)     | 111.16 (122.2%)    |
| diesel-async   | 50.60 (101.7%)     | 99.84 (109.7%)     |
| tokio-postgres | 50.88 (102.3%)     | **90.97 (100.0%)** |

##### 100 rows

![Tokio 4 KiB text · 100 rows latency ECDF over TCP](plots/wide-text-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)              |
| -------------- | ------------------: | --------------------: |
| fast-postgres  | 321.35 (101.3%)     | 2,174.57 (104.0%)     |
| xitca-postgres | **317.30 (100.0%)** | 2,101.23 (100.5%)     |
| zero-postgres  | 318.23 (100.3%)     | 2,098.55 (100.3%)     |
| SQLx (Tokio)   | 318.25 (100.3%)     | 2,122.30 (101.5%)     |
| diesel-async   | 318.61 (100.4%)     | 2,126.79 (101.7%)     |
| tokio-postgres | 319.14 (100.6%)     | **2,091.33 (100.0%)** |

##### 1,000 rows

![Tokio 4 KiB text · 1,000 rows latency ECDF over TCP](plots/wide-text-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 3,010.00 (101.7%)     | 5,954.18 (196.6%)     |
| diesel-async   | **2,960.69 (100.0%)** | 5,850.17 (193.2%)     |
| zero-postgres  | 2,974.61 (100.5%)     | 5,019.81 (165.8%)     |
| xitca-postgres | 2,975.55 (100.5%)     | **3,028.10 (100.0%)** |
| SQLx (Tokio)   | 2,977.06 (100.6%)     | 3,058.20 (101.0%)     |
| tokio-postgres | 2,979.69 (100.6%)     | 6,392.54 (211.1%)     |

#### Sync

##### 0 rows

![Synchronous 4 KiB text · 0 rows latency ECDF over TCP](plots/sync-wide-text-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 16.68 (103.0%)     | 18.20 (105.6%)     |
| zero-postgres  | **16.19 (100.0%)** | **17.24 (100.0%)** |
| libpq          | 16.41 (101.4%)     | 17.32 (100.5%)     |
| diesel         | 16.74 (103.4%)     | 17.81 (103.3%)     |
| postgres       | 17.51 (108.2%)     | 18.66 (108.3%)     |
| xitca-postgres | 19.55 (120.7%)     | 21.01 (121.8%)     |

##### 1 row

![Synchronous 4 KiB text · 1 row latency ECDF over TCP](plots/sync-wide-text-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.32 (103.3%)     | 21.61 (102.1%)     |
| zero-postgres  | **17.74 (100.0%)** | **21.16 (100.0%)** |
| libpq          | 18.00 (101.5%)     | 21.33 (100.8%)     |
| diesel         | 18.34 (103.4%)     | 21.68 (102.5%)     |
| postgres       | 19.55 (110.2%)     | 23.03 (108.9%)     |
| xitca-postgres | 21.76 (122.6%)     | 25.84 (122.1%)     |

##### 10 rows

![Synchronous 4 KiB text · 10 rows latency ECDF over TCP](plots/sync-wide-text-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 45.88 (101.5%)     | 49.78 (101.6%)     |
| zero-postgres  | **45.20 (100.0%)** | **48.99 (100.0%)** |
| libpq          | 46.66 (103.2%)     | 50.74 (103.6%)     |
| xitca-postgres | 47.35 (104.7%)     | 52.54 (107.2%)     |
| diesel         | 47.54 (105.2%)     | 51.84 (105.8%)     |
| postgres       | 48.54 (107.4%)     | 52.88 (107.9%)     |

##### 100 rows

![Synchronous 4 KiB text · 100 rows latency ECDF over TCP](plots/sync-wide-text-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 323.63 (102.1%)     | 334.19 (102.6%)     |
| xitca-postgres | **317.06 (100.0%)** | **325.84 (100.0%)** |
| zero-postgres  | 326.23 (102.9%)     | 336.65 (103.3%)     |
| postgres       | 332.09 (104.7%)     | 341.40 (104.8%)     |
| libpq          | 445.15 (140.4%)     | 496.17 (152.3%)     |
| diesel         | 453.29 (143.0%)     | 505.01 (155.0%)     |

##### 1,000 rows

![Synchronous 4 KiB text · 1,000 rows latency ECDF over TCP](plots/sync-wide-text-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 3,092.94 (104.0%)     | 3,160.35 (104.2%)     |
| xitca-postgres | **2,974.23 (100.0%)** | **3,031.62 (100.0%)** |
| zero-postgres  | 3,091.33 (103.9%)     | 3,184.72 (105.1%)     |
| postgres       | 3,170.16 (106.6%)     | 3,283.92 (108.3%)     |
| libpq          | 3,746.64 (126.0%)     | 3,970.40 (131.0%)     |
| diesel         | 3,751.36 (126.1%)     | 3,968.25 (130.9%)     |
