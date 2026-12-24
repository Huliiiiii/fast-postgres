# Benchmarks

For Unix socket results, see [Unix socket benchmarks](unix-socket.md).

The benchmark inserts the results into a temporary table to reduce PostgreSQL execution time.
Each benchmark connection sets `plan_cache_mode = force_generic_plan` before running the prepared query.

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
| fast-postgres  | 16.52 (101.7%)     | 18.52 (105.2%)     |
| zero-postgres  | **16.25 (100.0%)** | **17.60 (100.0%)** |
| xitca-postgres | 16.53 (101.7%)     | 17.83 (101.3%)     |
| SQLx (Tokio)   | 16.55 (101.9%)     | 18.17 (103.2%)     |
| tokio-postgres | 16.59 (102.1%)     | 17.71 (100.6%)     |
| diesel-async   | 17.16 (105.6%)     | 18.84 (107.0%)     |

##### 1 row

![Tokio rental history · 1 row latency ECDF over TCP](plots/rental-history-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.53 (101.7%)     | 19.81 (100.8%)     |
| zero-postgres  | **18.22 (100.0%)** | **19.65 (100.0%)** |
| xitca-postgres | 18.45 (101.3%)     | 19.88 (101.2%)     |
| tokio-postgres | 18.57 (101.9%)     | 20.28 (103.2%)     |
| SQLx (Tokio)   | 18.68 (102.5%)     | 20.45 (104.1%)     |
| diesel-async   | 19.34 (106.1%)     | 21.06 (107.2%)     |

##### 10 rows

![Tokio rental history · 10 rows latency ECDF over TCP](plots/rental-history-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **20.27 (100.0%)** | **22.26 (100.0%)** |
| zero-postgres  | 20.54 (101.3%)     | 22.43 (100.8%)     |
| xitca-postgres | 21.16 (104.4%)     | 23.45 (105.3%)     |
| tokio-postgres | 21.46 (105.9%)     | 24.25 (109.0%)     |
| diesel-async   | 22.54 (111.2%)     | 25.17 (113.0%)     |
| SQLx (Tokio)   | 22.91 (113.1%)     | 25.27 (113.5%)     |

##### 100 rows

![Tokio rental history · 100 rows latency ECDF over TCP](plots/rental-history-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **36.17 (100.0%)** | **39.67 (100.0%)** |
| zero-postgres  | 40.81 (112.8%)     | 46.02 (116.0%)     |
| xitca-postgres | 43.34 (119.8%)     | 47.95 (120.9%)     |
| tokio-postgres | 45.52 (125.8%)     | 49.99 (126.0%)     |
| diesel-async   | 52.89 (146.2%)     | 58.41 (147.2%)     |
| SQLx (Tokio)   | 61.24 (169.3%)     | 67.21 (169.4%)     |

##### 1,000 rows

![Tokio rental history · 1,000 rows latency ECDF over TCP](plots/rental-history-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **158.04 (100.0%)** | **164.02 (100.0%)** |
| zero-postgres  | 169.92 (107.5%)     | 180.15 (109.8%)     |
| xitca-postgres | 195.44 (123.7%)     | 205.35 (125.2%)     |
| tokio-postgres | 217.59 (137.7%)     | 234.67 (143.1%)     |
| diesel-async   | 285.25 (180.5%)     | 305.72 (186.4%)     |
| SQLx (Tokio)   | 365.21 (231.1%)     | 382.01 (232.9%)     |

#### Sync

##### 0 rows

![Synchronous rental history · 0 rows latency ECDF over TCP](plots/sync-rental-history-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.83 (101.5%)     | 16.85 (101.6%)     |
| zero-postgres  | **15.59 (100.0%)** | **16.59 (100.0%)** |
| libpq          | 15.94 (102.3%)     | 17.09 (103.0%)     |
| diesel         | 16.38 (105.1%)     | 17.36 (104.6%)     |
| postgres       | 16.93 (108.6%)     | 18.23 (109.9%)     |
| xitca-postgres | 19.16 (122.9%)     | 20.86 (125.7%)     |

##### 1 row

![Synchronous rental history · 1 row latency ECDF over TCP](plots/sync-rental-history-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.95 (102.0%)     | 19.00 (100.9%)     |
| zero-postgres  | **17.60 (100.0%)** | **18.84 (100.0%)** |
| libpq          | 17.79 (101.1%)     | 18.88 (100.2%)     |
| diesel         | 18.27 (103.8%)     | 19.50 (103.5%)     |
| postgres       | 19.07 (108.4%)     | 20.27 (107.6%)     |
| xitca-postgres | 21.05 (119.6%)     | 23.11 (122.7%)     |

##### 10 rows

![Synchronous rental history · 10 rows latency ECDF over TCP](plots/sync-rental-history-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 19.51 (100.5%)     | 21.80 (100.2%)     |
| libpq          | **19.41 (100.0%)** | 21.94 (100.9%)     |
| zero-postgres  | 19.49 (100.4%)     | **21.75 (100.0%)** |
| diesel         | 20.60 (106.1%)     | 22.89 (105.3%)     |
| postgres       | 21.61 (111.4%)     | 24.36 (112.0%)     |
| xitca-postgres | 23.37 (120.4%)     | 26.38 (121.3%)     |

##### 100 rows

![Synchronous rental history · 100 rows latency ECDF over TCP](plots/sync-rental-history-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 35.46 (106.8%)     | 39.05 (106.1%)     |
| libpq          | **33.20 (100.0%)** | **36.80 (100.0%)** |
| zero-postgres  | 38.47 (115.9%)     | 42.16 (114.6%)     |
| diesel         | 42.05 (126.6%)     | 45.76 (124.3%)     |
| xitca-postgres | 44.38 (133.7%)     | 48.82 (132.7%)     |
| postgres       | 45.21 (136.2%)     | 49.13 (133.5%)     |

##### 1,000 rows

![Synchronous rental history · 1,000 rows latency ECDF over TCP](plots/sync-rental-history-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **156.66 (100.0%)** | **162.10 (100.0%)** |
| zero-postgres  | 159.47 (101.8%)     | 166.21 (102.5%)     |
| xitca-postgres | 170.33 (108.7%)     | 178.74 (110.3%)     |
| libpq          | 177.82 (113.5%)     | 183.94 (113.5%)     |
| postgres       | 217.14 (138.6%)     | 223.93 (138.1%)     |
| diesel         | 261.37 (166.8%)     | 269.58 (166.3%)     |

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
| fast-postgres  | 17.35 (100.7%)     | **18.47 (100.0%)** |
| zero-postgres  | **17.23 (100.0%)** | 18.68 (101.1%)     |
| xitca-postgres | 17.35 (100.7%)     | 18.56 (100.5%)     |
| tokio-postgres | 17.41 (101.0%)     | 18.81 (101.8%)     |
| SQLx (Tokio)   | 17.46 (101.3%)     | 18.75 (101.5%)     |
| diesel-async   | 17.87 (103.7%)     | 19.58 (106.0%)     |

##### 1 row

![Tokio film catalog with narrow rows · 1 row latency ECDF over TCP](plots/catalog-narrow-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.05 (101.2%)     | 19.68 (100.6%)     |
| zero-postgres  | **17.84 (100.0%)** | **19.57 (100.0%)** |
| xitca-postgres | 18.07 (101.3%)     | 19.73 (100.8%)     |
| tokio-postgres | 18.25 (102.3%)     | 19.73 (100.8%)     |
| SQLx (Tokio)   | 18.43 (103.3%)     | 20.26 (103.5%)     |
| diesel-async   | 18.91 (105.9%)     | 20.70 (105.8%)     |

##### 10 rows

![Tokio regular rows · 10 rows latency ECDF over TCP](plots/catalog-narrow-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **21.06 (100.0%)** | **24.00 (100.0%)** |
| zero-postgres  | 21.30 (101.1%)     | 24.49 (102.0%)     |
| xitca-postgres | 22.01 (104.5%)     | 27.77 (115.7%)     |
| tokio-postgres | 22.45 (106.6%)     | 25.53 (106.3%)     |
| diesel-async   | 23.79 (113.0%)     | 27.05 (112.7%)     |
| SQLx (Tokio)   | 24.57 (116.6%)     | 27.70 (115.4%)     |

##### 100 rows

![Tokio film catalog with narrow rows · 100 rows latency ECDF over TCP](plots/catalog-narrow-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **48.22 (100.0%)** | 58.24 (102.6%)     |
| zero-postgres  | 51.60 (107.0%)     | **56.79 (100.0%)** |
| xitca-postgres | 56.93 (118.1%)     | 61.94 (109.1%)     |
| tokio-postgres | 60.18 (124.8%)     | 69.00 (121.5%)     |
| diesel-async   | 69.50 (144.1%)     | 76.96 (135.5%)     |
| SQLx (Tokio)   | 85.53 (177.4%)     | 92.91 (163.6%)     |

##### 1,000 rows

![Tokio film catalog with narrow rows · 1,000 rows latency ECDF over TCP](plots/catalog-narrow-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 255.07 (100.6%)     | 267.27 (101.0%)     |
| zero-postgres  | **253.50 (100.0%)** | **264.75 (100.0%)** |
| xitca-postgres | 273.62 (107.9%)     | 290.15 (109.6%)     |
| tokio-postgres | 298.45 (117.7%)     | 321.15 (121.3%)     |
| diesel-async   | 385.19 (151.9%)     | 418.87 (158.2%)     |
| SQLx (Tokio)   | 532.95 (210.2%)     | 557.47 (210.6%)     |

#### Sync

##### 0 rows

![Synchronous film catalog with narrow rows · 0 rows latency ECDF over TCP](plots/sync-catalog-narrow-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 16.73 (100.7%)     | 17.96 (101.3%)     |
| zero-postgres  | **16.62 (100.0%)** | **17.73 (100.0%)** |
| libpq          | 16.93 (101.9%)     | 18.80 (106.0%)     |
| diesel         | 17.38 (104.6%)     | 19.40 (109.4%)     |
| postgres       | 17.70 (106.5%)     | 19.15 (108.0%)     |
| xitca-postgres | 19.76 (118.9%)     | 21.20 (119.6%)     |

##### 1 row

![Synchronous film catalog with narrow rows · 1 row latency ECDF over TCP](plots/sync-catalog-narrow-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.51 (100.6%)     | **18.64 (100.0%)** |
| zero-postgres  | **17.41 (100.0%)** | 18.73 (100.5%)     |
| libpq          | 17.68 (101.6%)     | 19.09 (102.4%)     |
| diesel         | 18.13 (104.1%)     | 19.72 (105.7%)     |
| postgres       | 18.61 (106.8%)     | 20.17 (108.2%)     |
| xitca-postgres | 20.60 (118.3%)     | 22.97 (123.2%)     |

##### 10 rows

![Synchronous regular rows · 10 rows latency ECDF over TCP](plots/sync-catalog-narrow-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **20.49 (100.0%)** | **22.86 (100.0%)** |
| zero-postgres  | 20.66 (100.8%)     | 23.49 (102.8%)     |
| libpq          | 20.72 (101.1%)     | 23.59 (103.2%)     |
| diesel         | 22.65 (110.6%)     | 25.71 (112.4%)     |
| postgres       | 22.69 (110.8%)     | 25.54 (111.7%)     |
| xitca-postgres | 24.40 (119.1%)     | 27.49 (120.3%)     |

##### 100 rows

![Synchronous film catalog with narrow rows · 100 rows latency ECDF over TCP](plots/sync-catalog-narrow-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **46.79 (100.0%)** | 50.97 (100.1%)     |
| libpq          | 46.81 (100.0%)     | **50.90 (100.0%)** |
| zero-postgres  | 49.58 (106.0%)     | 53.80 (105.7%)     |
| xitca-postgres | 57.14 (122.1%)     | 63.21 (124.2%)     |
| postgres       | 58.20 (124.4%)     | 64.98 (127.7%)     |
| diesel         | 61.91 (132.3%)     | 66.94 (131.5%)     |

##### 1,000 rows

![Synchronous film catalog with narrow rows · 1,000 rows latency ECDF over TCP](plots/sync-catalog-narrow-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 253.01 (100.2%)     | 264.46 (101.9%)     |
| zero-postgres  | **252.54 (100.0%)** | **259.53 (100.0%)** |
| xitca-postgres | 263.89 (104.5%)     | 273.65 (105.4%)     |
| libpq          | 326.88 (129.4%)     | 338.00 (130.2%)     |
| postgres       | 365.02 (144.5%)     | 378.00 (145.6%)     |
| diesel         | 470.34 (186.2%)     | 487.61 (187.9%)     |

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

##### 1 row

![Tokio film catalog with wide rows · 1 row latency ECDF over TCP](plots/catalog-wide-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **18.38 (100.0%)** | **19.91 (100.0%)** |
| zero-postgres  | 18.41 (100.2%)     | 21.14 (106.2%)     |
| xitca-postgres | 18.44 (100.3%)     | 20.06 (100.8%)     |
| tokio-postgres | 18.57 (101.0%)     | 20.14 (101.2%)     |
| SQLx (Tokio)   | 18.82 (102.3%)     | 20.10 (101.0%)     |
| diesel-async   | 19.40 (105.5%)     | 21.78 (109.4%)     |

##### 10 rows

![Tokio film catalog with wide rows · 10 rows latency ECDF over TCP](plots/catalog-wide-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **23.03 (100.0%)** | **26.27 (100.0%)** |
| zero-postgres  | 23.70 (102.9%)     | 27.11 (103.2%)     |
| xitca-postgres | 24.20 (105.0%)     | 27.45 (104.5%)     |
| tokio-postgres | 24.59 (106.7%)     | 27.87 (106.1%)     |
| diesel-async   | 26.65 (115.7%)     | 29.97 (114.1%)     |
| SQLx (Tokio)   | 27.83 (120.8%)     | 31.29 (119.1%)     |

##### 100 rows

![Tokio film catalog with wide rows · 100 rows latency ECDF over TCP](plots/catalog-wide-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **63.59 (100.0%)** | **67.39 (100.0%)** |
| zero-postgres  | 64.74 (101.8%)     | 69.47 (103.1%)     |
| xitca-postgres | 69.65 (109.5%)     | 74.53 (110.6%)     |
| tokio-postgres | 71.36 (112.2%)     | 78.07 (115.8%)     |
| diesel-async   | 86.61 (136.2%)     | 93.53 (138.8%)     |
| SQLx (Tokio)   | 105.51 (165.9%)    | 110.83 (164.5%)    |

##### 1,000 rows

![Tokio film catalog with wide rows · 1,000 rows latency ECDF over TCP](plots/catalog-wide-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 413.13 (101.9%)     | 422.08 (101.2%)     |
| zero-postgres  | **405.44 (100.0%)** | **416.89 (100.0%)** |
| xitca-postgres | 409.74 (101.1%)     | 428.23 (102.7%)     |
| tokio-postgres | 411.64 (101.5%)     | 431.92 (103.6%)     |
| diesel-async   | 540.77 (133.4%)     | 634.26 (152.1%)     |
| SQLx (Tokio)   | 777.47 (191.8%)     | 802.44 (192.5%)     |

#### Sync

##### 1 row

![Synchronous film catalog with wide rows · 1 row latency ECDF over TCP](plots/sync-catalog-wide-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.90 (100.2%)     | **19.26 (100.0%)** |
| zero-postgres  | **17.86 (100.0%)** | 19.33 (100.4%)     |
| libpq          | 18.37 (102.9%)     | 20.03 (104.0%)     |
| diesel         | 18.75 (104.9%)     | 20.25 (105.2%)     |
| postgres       | 18.86 (105.5%)     | 20.46 (106.2%)     |
| xitca-postgres | 20.96 (117.3%)     | 23.09 (119.9%)     |

##### 10 rows

![Synchronous film catalog with wide rows · 10 rows latency ECDF over TCP](plots/sync-catalog-wide-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **22.45 (100.0%)** | **25.75 (100.0%)** |
| zero-postgres  | 23.04 (102.6%)     | 26.17 (101.6%)     |
| libpq          | 23.14 (103.1%)     | 26.25 (101.9%)     |
| postgres       | 24.77 (110.3%)     | 28.02 (108.8%)     |
| diesel         | 25.65 (114.2%)     | 28.90 (112.3%)     |
| xitca-postgres | 26.56 (118.3%)     | 30.71 (119.3%)     |

##### 100 rows

![Synchronous film catalog with wide rows · 100 rows latency ECDF over TCP](plots/sync-catalog-wide-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **62.30 (100.0%)** | **66.12 (100.0%)** |
| zero-postgres  | 65.15 (104.6%)     | 70.24 (106.2%)     |
| libpq          | 68.05 (109.2%)     | 72.06 (109.0%)     |
| xitca-postgres | 68.96 (110.7%)     | 74.63 (112.9%)     |
| postgres       | 76.77 (123.2%)     | 81.97 (124.0%)     |
| diesel         | 92.10 (147.8%)     | 97.17 (147.0%)     |

##### 1,000 rows

![Synchronous film catalog with wide rows · 1,000 rows latency ECDF over TCP](plots/sync-catalog-wide-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 412.63 (101.7%)     | 420.57 (101.3%)     |
| zero-postgres  | **405.65 (100.0%)** | **415.13 (100.0%)** |
| xitca-postgres | 421.91 (104.0%)     | 435.19 (104.8%)     |
| libpq          | 573.48 (141.4%)     | 592.59 (142.7%)     |
| postgres       | 574.29 (141.6%)     | 587.89 (141.6%)     |
| diesel         | 810.94 (199.9%)     | 832.86 (200.6%)     |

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

##### 1 row

![Tokio 4 KiB text · 1 row latency ECDF over TCP](plots/wide-text-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 18.26 (101.7%)     | 21.59 (101.7%)     |
| zero-postgres  | **17.95 (100.0%)** | **21.22 (100.0%)** |
| xitca-postgres | 18.59 (103.6%)     | 21.93 (103.4%)     |
| SQLx (Tokio)   | 18.84 (105.0%)     | 22.43 (105.7%)     |
| tokio-postgres | 19.03 (106.0%)     | 22.33 (105.2%)     |
| diesel-async   | 19.49 (108.5%)     | 22.95 (108.2%)     |

##### 10 rows

![Tokio 4 KiB text · 10 rows latency ECDF over TCP](plots/wide-text-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 43.22 (101.7%)     | 47.27 (100.8%)     |
| zero-postgres  | **42.48 (100.0%)** | 46.92 (100.1%)     |
| xitca-postgres | 42.53 (100.1%)     | **46.89 (100.0%)** |
| SQLx (Tokio)   | 43.24 (101.8%)     | 47.67 (101.7%)     |
| tokio-postgres | 46.43 (109.3%)     | 52.71 (112.4%)     |
| diesel-async   | 47.04 (110.7%)     | 52.96 (113.0%)     |

##### 100 rows

![Tokio 4 KiB text · 100 rows latency ECDF over TCP](plots/wide-text-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 299.03 (103.9%)     | 311.25 (104.3%)     |
| xitca-postgres | **287.85 (100.0%)** | **298.28 (100.0%)** |
| SQLx (Tokio)   | 288.69 (100.3%)     | 298.82 (100.2%)     |
| zero-postgres  | 291.40 (101.2%)     | 301.76 (101.2%)     |
| tokio-postgres | 293.65 (102.0%)     | 305.07 (102.3%)     |
| diesel-async   | 294.04 (102.2%)     | 309.19 (103.7%)     |

##### 1,000 rows

![Tokio 4 KiB text · 1,000 rows latency ECDF over TCP](plots/wide-text-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 2,841.23 (103.3%)     | 2,908.14 (104.1%)     |
| xitca-postgres | **2,750.77 (100.0%)** | 2,797.40 (100.1%)     |
| SQLx (Tokio)   | 2,751.08 (100.0%)     | 2,840.49 (101.7%)     |
| zero-postgres  | 2,757.13 (100.2%)     | **2,793.86 (100.0%)** |
| diesel-async   | 2,773.77 (100.8%)     | 2,833.14 (101.4%)     |
| tokio-postgres | 2,778.78 (101.0%)     | 2,838.37 (101.6%)     |

#### Sync

##### 1 row

![Synchronous 4 KiB text · 1 row latency ECDF over TCP](plots/sync-wide-text-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.75 (101.4%)     | 21.14 (101.2%)     |
| zero-postgres  | **17.51 (100.0%)** | **20.89 (100.0%)** |
| libpq          | 17.73 (101.3%)     | 21.12 (101.1%)     |
| diesel         | 18.08 (103.3%)     | 21.43 (102.6%)     |
| postgres       | 19.43 (110.9%)     | 22.77 (109.0%)     |
| xitca-postgres | 21.53 (122.9%)     | 25.11 (120.2%)     |

##### 10 rows

![Synchronous 4 KiB text · 10 rows latency ECDF over TCP](plots/sync-wide-text-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 42.16 (101.9%)     | 46.83 (100.9%)     |
| zero-postgres  | **41.39 (100.0%)** | **46.40 (100.0%)** |
| libpq          | 43.63 (105.4%)     | 48.66 (104.9%)     |
| diesel         | 44.07 (106.5%)     | 49.24 (106.1%)     |
| xitca-postgres | 45.66 (110.3%)     | 50.48 (108.8%)     |
| postgres       | 46.11 (111.4%)     | 51.20 (110.3%)     |

##### 100 rows

![Synchronous 4 KiB text · 100 rows latency ECDF over TCP](plots/sync-wide-text-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 295.15 (100.8%)     | **337.10 (100.0%)** |
| zero-postgres  | **292.75 (100.0%)** | 382.45 (113.5%)     |
| xitca-postgres | 297.55 (101.6%)     | 379.10 (112.5%)     |
| postgres       | 310.41 (106.0%)     | 397.75 (118.0%)     |
| libpq          | 418.68 (143.0%)     | 535.88 (159.0%)     |
| diesel         | 423.01 (144.5%)     | 518.13 (153.7%)     |

##### 1,000 rows

![Synchronous 4 KiB text · 1,000 rows latency ECDF over TCP](plots/sync-wide-text-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 2,792.68 (102.0%)     | 2,876.23 (102.0%)     |
| zero-postgres  | **2,739.21 (100.0%)** | **2,821.13 (100.0%)** |
| xitca-postgres | 2,769.91 (101.1%)     | 2,828.28 (100.3%)     |
| postgres       | 2,961.16 (108.1%)     | 3,379.13 (119.8%)     |
| libpq          | 3,516.73 (128.4%)     | 3,651.04 (129.4%)     |
| diesel         | 3,556.87 (129.9%)     | 4,594.97 (162.9%)     |
