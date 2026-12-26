# Benchmarks

- [TCP](#results-tcp)
- [Unix socket](unix-socket.md)
- [Sync](sync.md)

## Run the benchmarks

Run from the repository root against a PostgreSQL database reserved for benchmarks.
The blocking suite requires the libpq development package.

```sh
cargo x bench       # Async
cargo x bench sync  # Blocking
```

- `--url` defaults to `postgresql://postgres@127.0.0.1:5432/postgres`.
- `--socket` takes an absolute Unix socket path. Omit the host and port from `--url` when using a socket.
- `--case` matches a regular expression against `workload/rows` or `workload/method/rows`. Use `stream` or `collect` for the method.
- `--driver` selects one or more drivers.

`uv run benches/plot.py` updates the plots and tables for the latest run.
The run must cover all default cases and drivers for the selected suite and transport.

## What the benchmarks measure

Each driver reuses the same connection and prepared statement after warmup (`plan_cache_mode = force_generic_plan`).

Query latency includes execution, transfer and decoding.

- [Stream](#stream) drops each row before reading the next.
- [Collect](#collect) drops the vector of rows after the latency timer stops.

The bars show mean CPU time per query across all client threads, including time spent dropping results.

## Results (TCP)

<details>
<summary>Test environment</summary>

- **CPU:** AMD Ryzen 9 9950X
- **OS:** Linux (kernel 6.18.3)
- **PostgreSQL:** 18.3
- **Rust compiler:** rustc 1.103.0-nightly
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
- **libpq:** 18.3

</details>

## Stream

### Narrow rows

<details>
<summary>Row type and SQL</summary>

```rust
struct RentalHistoryRow {
    rental_id: i32,
    title: String,
    return_date: Option<String>,
}
```

```sql
SELECT rental_id, title, return_date
FROM fast_postgres_bench.rental_history
ORDER BY rental_id DESC
LIMIT $1::integer
```

</details>

#### 0 rows

![Stream 0 rows over TCP](plots/rental-history-stream-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **16.12 (100.0%)** | **17.61 (100.0%)** | **5.02 (100.0%)** | 1.59            | 3.43              |
| xitca-postgres | 16.48 (102.3%)     | 18.15 (103.1%)     | 7.39 (147.2%)     | 1.37            | 6.01              |
| fast-postgres  | 16.54 (102.6%)     | 19.43 (110.3%)     | 5.87 (116.9%)     | 0.71            | 5.16              |
| SQLx (Tokio)   | 16.66 (103.4%)     | 18.12 (102.9%)     | 5.99 (119.4%)     | 0.97            | 5.02              |
| tokio-postgres | 16.80 (104.3%)     | 22.12 (125.6%)     | 25.85 (514.9%)    | 0.66            | 25.19             |
| diesel-async   | 17.29 (107.3%)     | 18.97 (107.7%)     | 8.53 (169.9%)     | 0.30            | 8.23              |

#### 1 row

![Stream 1 row over TCP](plots/rental-history-stream-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.41 (100.0%)** | **18.95 (100.0%)** | **5.20 (100.0%)** | 0.00            | 5.20              |
| xitca-postgres | 17.59 (101.1%)     | 19.37 (102.2%)     | 9.05 (174.0%)     | 0.07            | 8.97              |
| fast-postgres  | 17.61 (101.2%)     | 19.21 (101.3%)     | 5.84 (112.2%)     | 1.01            | 4.83              |
| tokio-postgres | 17.74 (101.9%)     | 19.71 (104.0%)     | 5.82 (111.9%)     | 3.34            | 2.48              |
| SQLx (Tokio)   | 18.14 (104.2%)     | 19.84 (104.7%)     | 11.18 (215.0%)    | 2.02            | 9.16              |
| diesel-async   | 18.50 (106.2%)     | 20.60 (108.7%)     | 6.63 (127.5%)     | 1.29            | 5.34              |

#### 10 rows

![Stream 10 rows over TCP](plots/rental-history-stream-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **19.52 (100.0%)** | **21.74 (100.0%)** | 6.62 (100.2%)     | 2.86            | 3.77              |
| zero-postgres  | 19.66 (100.7%)     | 23.01 (105.9%)     | **6.61 (100.0%)** | 5.00            | 1.61              |
| xitca-postgres | 20.22 (103.6%)     | 22.58 (103.9%)     | 7.19 (108.8%)     | 2.43            | 4.76              |
| tokio-postgres | 20.67 (105.9%)     | 22.75 (104.7%)     | 7.60 (115.0%)     | 0.28            | 7.32              |
| diesel-async   | 21.68 (111.1%)     | 24.26 (111.6%)     | 8.67 (131.3%)     | 2.70            | 5.97              |
| SQLx (Tokio)   | 23.05 (118.1%)     | 25.79 (118.6%)     | 10.24 (155.0%)    | 4.36            | 5.88              |

#### 100 rows

![Stream 100 rows over TCP](plots/rental-history-stream-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **37.60 (100.0%)** | **43.94 (100.0%)** | **14.75 (100.0%)** | 8.59            | 6.16              |
| zero-postgres  | 42.43 (112.8%)     | 49.90 (113.6%)     | 19.38 (131.4%)     | 7.50            | 11.87             |
| xitca-postgres | 44.75 (119.0%)     | 57.25 (130.3%)     | 28.01 (189.9%)     | 13.77           | 14.23             |
| tokio-postgres | 46.11 (122.6%)     | 55.49 (126.3%)     | 23.07 (156.4%)     | 17.58           | 5.50              |
| diesel-async   | 51.53 (137.0%)     | 57.03 (129.8%)     | 32.50 (220.3%)     | 17.82           | 14.68             |
| SQLx (Tokio)   | 70.79 (188.3%)     | 86.00 (195.7%)     | 55.76 (378.0%)     | 38.70           | 17.06             |

#### 1,000 rows

![Stream 1,000 rows over TCP](plots/rental-history-stream-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| fast-postgres  | **170.71 (100.0%)** | **177.52 (100.0%)** | **114.43 (100.0%)** | 78.05           | 36.38             |
| zero-postgres  | 191.38 (112.1%)     | 209.66 (118.1%)     | 156.06 (136.4%)     | 115.10          | 40.96             |
| xitca-postgres | 204.96 (120.1%)     | 217.42 (122.5%)     | 169.86 (148.4%)     | 142.35          | 27.51             |
| tokio-postgres | 213.97 (125.3%)     | 245.27 (138.2%)     | 184.47 (161.2%)     | 169.06          | 15.40             |
| diesel-async   | 271.56 (159.1%)     | 293.69 (165.4%)     | 244.17 (213.4%)     | 220.14          | 24.03             |
| SQLx (Tokio)   | 455.56 (266.9%)     | 482.88 (272.0%)     | 419.93 (367.0%)     | 389.35          | 30.58             |

#### 10,000 rows

![Stream 10,000 rows over TCP](plots/rental-history-stream-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| fast-postgres  | **1,526.64 (100.0%)** | **1,540.45 (100.0%)** | **1,102.08 (100.0%)** | 806.30          | 295.78            |
| zero-postgres  | 1,582.42 (103.7%)     | 1,649.78 (107.1%)     | 1,481.25 (134.4%)     | 1,294.42        | 186.83            |
| tokio-postgres | 1,639.95 (107.4%)     | 1,693.43 (109.9%)     | 2,027.25 (183.9%)     | 1,736.41        | 290.84            |
| xitca-postgres | 1,640.70 (107.5%)     | 1,676.63 (108.8%)     | 1,571.45 (142.6%)     | 1,420.62        | 150.83            |
| diesel-async   | 2,205.40 (144.5%)     | 2,247.18 (145.9%)     | 2,543.05 (230.7%)     | 2,263.25        | 279.80            |
| SQLx (Tokio)   | 4,185.27 (274.1%)     | 4,261.07 (276.6%)     | 4,067.30 (369.1%)     | 3,894.59        | 172.72            |

### Regular rows

<details>
<summary>Row type and SQL</summary>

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
FROM fast_postgres_bench.catalog
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

</details>

#### 0 rows

![Stream 0 rows over TCP](plots/catalog-narrow-stream-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.20 (100.0%)** | 19.16 (104.0%)     | **5.12 (100.0%)** | 1.02            | 4.10              |
| fast-postgres  | 17.34 (100.8%)     | **18.41 (100.0%)** | 5.56 (108.6%)     | 0.00            | 5.56              |
| xitca-postgres | 17.39 (101.1%)     | 18.64 (101.2%)     | 5.39 (105.3%)     | 0.22            | 5.17              |
| tokio-postgres | 17.42 (101.2%)     | 19.13 (103.9%)     | 5.64 (110.3%)     | 0.26            | 5.38              |
| SQLx (Tokio)   | 17.53 (101.9%)     | 19.03 (103.3%)     | 7.69 (150.2%)     | 2.50            | 5.19              |
| diesel-async   | 18.11 (105.3%)     | 24.19 (131.3%)     | 13.13 (256.5%)    | 0.00            | 13.13             |

#### 1 row

![Stream 1 row over TCP](plots/catalog-narrow-stream-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.84 (100.0%)** | 19.88 (102.2%)     | **5.38 (100.0%)** | 0.28            | 5.10              |
| xitca-postgres | 17.93 (100.5%)     | **19.46 (100.0%)** | 5.68 (105.5%)     | 2.11            | 3.57              |
| fast-postgres  | 18.11 (101.5%)     | 19.91 (102.3%)     | 14.96 (278.0%)    | 0.53            | 14.43             |
| tokio-postgres | 18.36 (102.9%)     | 21.30 (109.5%)     | 9.58 (178.0%)     | 0.73            | 8.85              |
| SQLx (Tokio)   | 18.55 (104.0%)     | 19.89 (102.2%)     | 9.83 (182.8%)     | 2.10            | 7.73              |
| diesel-async   | 18.96 (106.3%)     | 21.69 (111.5%)     | 10.02 (186.3%)    | 1.26            | 8.76              |

#### 10 rows

![Stream 10 rows over TCP](plots/catalog-narrow-stream-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **20.94 (100.0%)** | **24.27 (100.0%)** | 11.98 (170.8%)    | 2.40            | 9.58              |
| zero-postgres  | 21.46 (102.5%)     | 24.60 (101.4%)     | **7.01 (100.0%)** | 3.12            | 3.90              |
| xitca-postgres | 22.14 (105.7%)     | 25.49 (105.0%)     | 8.01 (114.1%)     | 2.72            | 5.29              |
| tokio-postgres | 22.84 (109.1%)     | 26.58 (109.5%)     | 21.29 (303.4%)    | 2.28            | 19.00             |
| diesel-async   | 24.10 (115.1%)     | 29.06 (119.8%)     | 16.96 (241.7%)    | 4.29            | 12.66             |
| SQLx (Tokio)   | 25.59 (122.2%)     | 29.04 (119.7%)     | 11.78 (167.9%)    | 3.06            | 8.72              |

#### 100 rows

![Stream 100 rows over TCP](plots/catalog-narrow-stream-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **48.50 (100.0%)** | **63.45 (100.0%)** | **22.51 (100.0%)** | 10.52           | 11.98             |
| zero-postgres  | 53.13 (109.6%)     | 66.25 (104.4%)     | 33.06 (146.9%)     | 18.30           | 14.76             |
| xitca-postgres | 59.90 (123.5%)     | 68.38 (107.8%)     | 29.96 (133.1%)     | 20.65           | 9.31              |
| tokio-postgres | 61.09 (126.0%)     | 76.61 (120.7%)     | 31.87 (141.6%)     | 23.93           | 7.93              |
| diesel-async   | 71.61 (147.7%)     | 84.64 (133.4%)     | 41.86 (186.0%)     | 33.35           | 8.50              |
| SQLx (Tokio)   | 96.30 (198.6%)     | 111.82 (176.2%)    | 65.46 (290.9%)     | 55.95           | 9.51              |

#### 1,000 rows

![Stream 1,000 rows over TCP](plots/catalog-narrow-stream-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| zero-postgres  | **272.50 (100.0%)** | **281.67 (100.0%)** | 206.29 (144.1%)     | 172.16          | 34.13             |
| fast-postgres  | 272.81 (100.1%)     | 281.95 (100.1%)     | **143.21 (100.0%)** | 91.96           | 51.25             |
| xitca-postgres | 280.99 (103.1%)     | 293.46 (104.2%)     | 243.17 (169.8%)     | 212.94          | 30.23             |
| tokio-postgres | 291.87 (107.1%)     | 313.72 (111.4%)     | 254.87 (178.0%)     | 225.29          | 29.58             |
| diesel-async   | 387.18 (142.1%)     | 409.18 (145.3%)     | 368.58 (257.4%)     | 339.14          | 29.43             |
| SQLx (Tokio)   | 621.75 (228.2%)     | 650.94 (231.1%)     | 575.46 (401.8%)     | 529.25          | 46.21             |

#### 10,000 rows

![Stream 10,000 rows over TCP](plots/catalog-narrow-stream-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| xitca-postgres | **2,426.27 (100.0%)** | 2,554.06 (102.8%)     | 2,371.31 (170.4%)     | 2,162.89        | 208.41            |
| tokio-postgres | 2,437.90 (100.5%)     | **2,484.14 (100.0%)** | 2,484.88 (178.6%)     | 2,275.57        | 209.31            |
| zero-postgres  | 2,455.98 (101.2%)     | 2,584.21 (104.0%)     | 2,020.97 (145.2%)     | 1,621.39        | 399.57            |
| fast-postgres  | 2,498.02 (103.0%)     | 2,515.14 (101.2%)     | **1,391.66 (100.0%)** | 1,021.78        | 369.88            |
| diesel-async   | 3,271.25 (134.8%)     | 3,338.91 (134.4%)     | 3,772.80 (271.1%)     | 3,385.32        | 387.48            |
| SQLx (Tokio)   | 5,742.79 (236.7%)     | 5,830.85 (234.7%)     | 5,601.68 (402.5%)     | 5,394.59        | 207.09            |

### Wide Rows

<details>
<summary>Row type and SQL</summary>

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
FROM fast_postgres_bench.catalog
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

</details>

#### 1 row

![Stream 1 row over TCP](plots/catalog-wide-stream-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **18.42 (100.0%)** | 20.41 (100.6%)     | 10.55 (172.8%)    | 1.59            | 8.96              |
| xitca-postgres | 18.50 (100.4%)     | **20.28 (100.0%)** | 12.25 (200.6%)    | 0.06            | 12.19             |
| fast-postgres  | 18.54 (100.6%)     | 21.26 (104.8%)     | 13.15 (215.5%)    | 2.50            | 10.65             |
| tokio-postgres | 18.73 (101.7%)     | 20.83 (102.7%)     | **6.11 (100.0%)** | 4.94            | 1.16              |
| diesel-async   | 19.39 (105.2%)     | 22.15 (109.2%)     | 11.15 (182.6%)    | 1.97            | 9.18              |
| SQLx (Tokio)   | 19.41 (105.3%)     | 21.18 (104.4%)     | 6.93 (113.5%)     | 0.00            | 6.93              |

#### 10 rows

![Stream 10 rows over TCP](plots/catalog-wide-stream-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **23.39 (100.0%)** | **27.14 (100.0%)** | 14.61 (159.3%)    | 1.46            | 13.15             |
| zero-postgres  | 24.07 (102.9%)     | 27.45 (101.1%)     | 13.20 (143.9%)    | 1.94            | 11.26             |
| xitca-postgres | 24.55 (104.9%)     | 28.20 (103.9%)     | **9.18 (100.0%)** | 2.42            | 6.76              |
| tokio-postgres | 24.96 (106.7%)     | 28.92 (106.6%)     | 9.67 (105.4%)     | 4.62            | 5.06              |
| diesel-async   | 26.84 (114.7%)     | 30.02 (110.6%)     | 11.32 (123.4%)    | 4.93            | 6.39              |
| SQLx (Tokio)   | 29.39 (125.7%)     | 33.52 (123.5%)     | 14.27 (155.5%)    | 6.50            | 7.77              |

#### 100 rows

![Stream 100 rows over TCP](plots/catalog-wide-stream-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **66.15 (100.0%)** | **74.11 (100.0%)** | **35.14 (100.0%)** | 23.15           | 11.99             |
| zero-postgres  | 68.54 (103.6%)     | 77.03 (103.9%)     | 39.39 (112.1%)     | 24.96           | 14.43             |
| xitca-postgres | 71.78 (108.5%)     | 79.49 (107.3%)     | 42.71 (121.5%)     | 18.11           | 24.60             |
| tokio-postgres | 73.44 (111.0%)     | 91.27 (123.2%)     | 46.66 (132.8%)     | 28.60           | 18.06             |
| diesel-async   | 86.99 (131.5%)     | 100.59 (135.7%)    | 58.80 (167.3%)     | 48.45           | 10.35             |
| SQLx (Tokio)   | 117.44 (177.5%)    | 132.90 (179.3%)    | 89.02 (253.3%)     | 79.44           | 9.58              |

#### 1,000 rows

![Stream 1,000 rows over TCP](plots/catalog-wide-stream-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| tokio-postgres | **426.46 (100.0%)** | 441.53 (100.5%)     | 394.63 (138.0%)     | 337.87          | 56.77             |
| zero-postgres  | 429.94 (100.8%)     | **439.38 (100.0%)** | 349.31 (122.2%)     | 270.08          | 79.23             |
| xitca-postgres | 435.92 (102.2%)     | 454.92 (103.5%)     | 376.84 (131.8%)     | 309.56          | 67.28             |
| fast-postgres  | 442.44 (103.7%)     | 450.27 (102.5%)     | **285.87 (100.0%)** | 177.18          | 108.70            |
| diesel-async   | 527.59 (123.7%)     | 545.54 (124.2%)     | 582.68 (203.8%)     | 496.56          | 86.12             |
| SQLx (Tokio)   | 881.53 (206.7%)     | 919.16 (209.2%)     | 825.14 (288.6%)     | 761.96          | 63.18             |

#### 10,000 rows

![Stream 10,000 rows over TCP](plots/catalog-wide-stream-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| tokio-postgres | **3,843.48 (100.0%)** | **3,911.90 (100.0%)** | 3,844.90 (136.4%)     | 3,424.70        | 420.20            |
| zero-postgres  | 4,082.69 (106.2%)     | 4,212.59 (107.7%)     | 3,496.65 (124.1%)     | 2,652.38        | 844.27            |
| xitca-postgres | 4,097.17 (106.6%)     | 4,222.94 (108.0%)     | 3,721.01 (132.0%)     | 3,174.27        | 546.74            |
| fast-postgres  | 4,203.85 (109.4%)     | 4,260.24 (108.9%)     | **2,818.70 (100.0%)** | 1,927.52        | 891.18            |
| diesel-async   | 4,695.10 (122.2%)     | 4,781.38 (122.2%)     | 5,955.33 (211.3%)     | 5,058.77        | 896.57            |
| SQLx (Tokio)   | 8,244.58 (214.5%)     | 8,397.40 (214.7%)     | 8,033.57 (285.0%)     | 7,737.82        | 295.74            |

### 4 KiB text

<details>
<summary>Row type and SQL</summary>

```rust
struct WideTextRow {
    description: String,
}
```

```sql
SELECT description
FROM fast_postgres_bench.wide_text
WHERE film_id BETWEEN 1 AND $1::integer
ORDER BY film_id
```

</details>

#### 1 row

![Stream 1 row over TCP](plots/wide-text-stream-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **18.04 (100.0%)** | **21.55 (100.0%)** | **5.42 (100.0%)** | 0.92            | 4.50              |
| fast-postgres  | 18.45 (102.3%)     | 21.83 (101.3%)     | 6.09 (112.3%)     | 0.95            | 5.13              |
| xitca-postgres | 18.77 (104.1%)     | 22.42 (104.0%)     | 9.58 (176.6%)     | 2.10            | 7.48              |
| SQLx (Tokio)   | 18.99 (105.2%)     | 22.54 (104.6%)     | 6.75 (124.6%)     | 1.16            | 5.60              |
| tokio-postgres | 19.35 (107.2%)     | 23.05 (107.0%)     | 9.65 (178.0%)     | 2.36            | 7.29              |
| diesel-async   | 19.74 (109.4%)     | 23.73 (110.1%)     | 10.63 (196.0%)    | 1.38            | 9.25              |

#### 10 rows

![Stream 10 rows over TCP](plots/wide-text-stream-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| zero-postgres  | **43.26 (100.0%)** | **48.04 (100.0%)** | **21.30 (100.0%)** | 4.26            | 17.04             |
| xitca-postgres | 43.48 (100.5%)     | 49.06 (102.1%)     | 24.94 (117.1%)     | 5.03            | 19.91             |
| SQLx (Tokio)   | 44.38 (102.6%)     | 50.06 (104.2%)     | 27.03 (126.9%)     | 3.08            | 23.94             |
| fast-postgres  | 44.51 (102.9%)     | 52.63 (109.6%)     | 53.74 (252.3%)     | 4.71            | 49.03             |
| tokio-postgres | 46.68 (107.9%)     | 53.58 (111.5%)     | 31.37 (147.3%)     | 11.68           | 19.69             |
| diesel-async   | 47.98 (110.9%)     | 58.97 (122.8%)     | 33.14 (155.6%)     | 8.62            | 24.52             |

#### 100 rows

![Stream 100 rows over TCP](plots/wide-text-stream-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| xitca-postgres | **293.73 (100.0%)** | **303.39 (100.0%)** | 183.91 (111.3%)     | 59.58           | 124.33            |
| SQLx (Tokio)   | 295.13 (100.5%)     | 303.95 (100.2%)     | 195.90 (118.6%)     | 57.67           | 138.23            |
| fast-postgres  | 296.43 (100.9%)     | 306.62 (101.1%)     | 173.04 (104.8%)     | 49.81           | 123.23            |
| zero-postgres  | 297.53 (101.3%)     | 306.22 (100.9%)     | **165.18 (100.0%)** | 44.76           | 120.41            |
| tokio-postgres | 299.86 (102.1%)     | 347.96 (114.7%)     | 244.66 (148.1%)     | 79.60           | 165.06            |
| diesel-async   | 301.11 (102.5%)     | 312.50 (103.0%)     | 237.78 (144.0%)     | 94.45           | 143.33            |

#### 1,000 rows

![Stream 1,000 rows over TCP](plots/wide-text-stream-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| zero-postgres  | **2,793.37 (100.0%)** | 2,828.85 (100.1%)     | **1,617.97 (100.0%)** | 375.20          | 1,242.77          |
| xitca-postgres | 2,794.47 (100.0%)     | 2,837.58 (100.4%)     | 1,797.66 (111.1%)     | 541.80          | 1,255.86          |
| fast-postgres  | 2,795.36 (100.1%)     | **2,825.32 (100.0%)** | 1,669.32 (103.2%)     | 447.36          | 1,221.96          |
| SQLx (Tokio)   | 2,812.91 (100.7%)     | 2,862.87 (101.3%)     | 1,913.58 (118.3%)     | 714.45          | 1,199.13          |
| tokio-postgres | 2,815.16 (100.8%)     | 2,865.48 (101.4%)     | 2,228.43 (137.7%)     | 850.22          | 1,378.21          |
| diesel-async   | 2,830.50 (101.3%)     | 2,883.33 (102.1%)     | 2,250.82 (139.1%)     | 811.57          | 1,439.24          |

#### 10,000 rows

![Stream 10,000 rows over TCP](plots/wide-text-stream-10000-tcp.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs/query)         | User (µs/query) | System (µs/query) |
| -------------- | ---------------------: | ---------------------: | ---------------------: | --------------: | ----------------: |
| xitca-postgres | **30,022.24 (100.0%)** | 31,181.54 (102.4%)     | 20,657.32 (125.9%)     | 6,203.13        | 14,454.19         |
| tokio-postgres | 30,074.68 (100.2%)     | **30,439.84 (100.0%)** | 21,776.62 (132.7%)     | 8,206.25        | 13,570.38         |
| zero-postgres  | 30,105.24 (100.3%)     | 30,470.32 (100.1%)     | **16,406.14 (100.0%)** | 4,263.50        | 12,142.64         |
| SQLx (Tokio)   | 30,108.38 (100.3%)     | 30,859.60 (101.4%)     | 18,838.13 (114.8%)     | 6,412.83        | 12,425.30         |
| fast-postgres  | 30,197.16 (100.6%)     | 30,455.04 (100.0%)     | 16,893.13 (103.0%)     | 4,437.29        | 12,455.84         |
| diesel-async   | 30,337.06 (101.0%)     | 30,792.56 (101.2%)     | 21,961.35 (133.9%)     | 8,291.76        | 13,669.59         |

## Collect

### Narrow rows

#### 0 rows

![Collect 0 rows over TCP](plots/rental-history-collect-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **16.16 (100.0%)** | **18.00 (100.0%)** | **5.20 (100.0%)** | 1.94            | 3.25              |
| xitca-postgres | 16.49 (102.0%)     | 18.50 (102.8%)     | 5.57 (107.2%)     | 0.90            | 4.67              |
| fast-postgres  | 16.51 (102.1%)     | 18.75 (104.2%)     | 7.45 (143.5%)     | 0.00            | 7.45              |
| SQLx (Tokio)   | 16.64 (103.0%)     | 18.45 (102.5%)     | 6.02 (115.8%)     | 0.89            | 5.13              |
| tokio-postgres | 16.74 (103.6%)     | 19.57 (108.7%)     | 9.73 (187.4%)     | 1.06            | 8.68              |
| diesel-async   | 17.39 (107.6%)     | 19.08 (106.0%)     | 9.61 (185.0%)     | 0.64            | 8.97              |

#### 1 row

![Collect 1 row over TCP](plots/rental-history-collect-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.45 (100.0%)** | **19.31 (100.0%)** | **5.34 (100.0%)** | 1.44            | 3.90              |
| xitca-postgres | 17.57 (100.7%)     | 20.52 (106.3%)     | 8.84 (165.5%)     | 0.45            | 8.38              |
| fast-postgres  | 17.62 (101.0%)     | 19.41 (100.5%)     | 5.89 (110.4%)     | 1.18            | 4.72              |
| tokio-postgres | 17.82 (102.1%)     | 19.62 (101.6%)     | 5.92 (110.8%)     | 1.85            | 4.07              |
| SQLx (Tokio)   | 18.14 (104.0%)     | 21.23 (110.0%)     | 16.83 (315.1%)    | 1.17            | 15.66             |
| diesel-async   | 18.52 (106.1%)     | 21.15 (109.6%)     | 6.78 (126.9%)     | 1.50            | 5.28              |

#### 10 rows

![Collect 10 rows over TCP](plots/rental-history-collect-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **19.39 (100.0%)** | 22.70 (100.7%)     | **6.58 (100.0%)** | 1.32            | 5.26              |
| zero-postgres  | 19.69 (101.5%)     | 23.84 (105.7%)     | 10.22 (155.4%)    | 2.52            | 7.70              |
| xitca-postgres | 20.36 (105.0%)     | 23.53 (104.3%)     | 17.27 (262.6%)    | 6.08            | 11.18             |
| tokio-postgres | 20.53 (105.9%)     | **22.55 (100.0%)** | 10.79 (164.0%)    | 3.42            | 7.36              |
| diesel-async   | 21.84 (112.6%)     | 24.44 (108.3%)     | 8.98 (136.5%)     | 2.02            | 6.96              |
| SQLx (Tokio)   | 22.66 (116.9%)     | 27.96 (124.0%)     | 26.78 (407.2%)    | 9.49            | 17.29             |

#### 100 rows

![Collect 100 rows over TCP](plots/rental-history-collect-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **33.73 (100.0%)** | **39.60 (100.0%)** | **18.04 (100.0%)** | 2.22            | 15.82             |
| zero-postgres  | 40.81 (121.0%)     | 49.15 (124.1%)     | 18.40 (102.0%)     | 13.32           | 5.08              |
| xitca-postgres | 43.98 (130.4%)     | 50.49 (127.5%)     | 21.64 (120.0%)     | 15.23           | 6.41              |
| tokio-postgres | 44.98 (133.4%)     | 51.59 (130.3%)     | 22.50 (124.7%)     | 15.04           | 7.46              |
| diesel-async   | 52.69 (156.2%)     | 58.71 (148.2%)     | 32.75 (181.5%)     | 24.35           | 8.40              |
| SQLx (Tokio)   | 66.63 (197.5%)     | 74.92 (189.2%)     | 44.26 (245.3%)     | 35.03           | 9.22              |

#### 1,000 rows

![Collect 1,000 rows over TCP](plots/rental-history-collect-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **167.56 (100.0%)** | **173.51 (100.0%)** | **80.43 (100.0%)** | 46.80           | 33.64             |
| zero-postgres  | 171.06 (102.1%)     | 187.12 (107.8%)     | 141.67 (176.1%)    | 120.50          | 21.17             |
| xitca-postgres | 202.36 (120.8%)     | 212.04 (122.2%)     | 171.99 (213.8%)    | 144.72          | 27.27             |
| tokio-postgres | 227.76 (135.9%)     | 243.88 (140.6%)     | 186.10 (231.4%)    | 153.06          | 33.04             |
| diesel-async   | 280.94 (167.7%)     | 311.34 (179.4%)     | 260.45 (323.8%)    | 232.82          | 27.63             |
| SQLx (Tokio)   | 418.01 (249.5%)     | 441.92 (254.7%)     | 386.92 (481.0%)    | 374.19          | 12.73             |

#### 10,000 rows

![Collect 10,000 rows over TCP](plots/rental-history-collect-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | ------------------: | --------------: | ----------------: |
| zero-postgres  | **1,493.63 (100.0%)** | **1,521.11 (100.0%)** | 1,398.92 (176.5%)   | 1,109.84        | 289.08            |
| fast-postgres  | 1,531.56 (102.5%)     | 1,556.63 (102.3%)     | **792.56 (100.0%)** | 488.15          | 304.40            |
| xitca-postgres | 1,648.06 (110.3%)     | 1,774.25 (116.6%)     | 1,647.14 (207.8%)   | 1,494.19        | 152.95            |
| tokio-postgres | 2,058.18 (137.8%)     | 2,081.36 (136.8%)     | 1,851.63 (233.6%)   | 1,651.54        | 200.10            |
| diesel-async   | 2,314.81 (155.0%)     | 2,371.45 (155.9%)     | 2,696.76 (340.3%)   | 2,427.84        | 268.92            |
| SQLx (Tokio)   | 3,849.29 (257.7%)     | 4,124.51 (271.2%)     | 3,779.50 (476.9%)   | 3,640.72        | 138.78            |

### Regular rows

#### 0 rows

![Collect 0 rows over TCP](plots/catalog-narrow-collect-0-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.23 (100.0%)** | **18.48 (100.0%)** | **5.05 (100.0%)** | 1.08            | 3.98              |
| xitca-postgres | 17.34 (100.6%)     | 20.33 (110.0%)     | 5.62 (111.2%)     | 0.66            | 4.96              |
| fast-postgres  | 17.41 (101.0%)     | 19.94 (107.9%)     | 9.37 (185.4%)     | 0.89            | 8.48              |
| tokio-postgres | 17.49 (101.5%)     | 18.95 (102.5%)     | 5.63 (111.3%)     | 0.97            | 4.66              |
| SQLx (Tokio)   | 17.51 (101.6%)     | 18.71 (101.3%)     | 5.92 (117.0%)     | 1.42            | 4.49              |
| diesel-async   | 18.05 (104.8%)     | 19.30 (104.4%)     | 6.06 (119.9%)     | 0.94            | 5.12              |

#### 1 row

![Collect 1 row over TCP](plots/catalog-narrow-collect-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **17.78 (100.0%)** | 19.78 (101.3%)     | **5.33 (100.0%)** | 1.50            | 3.82              |
| fast-postgres  | 18.07 (101.7%)     | 19.89 (101.9%)     | 9.52 (178.8%)     | 0.00            | 9.52              |
| xitca-postgres | 18.08 (101.7%)     | **19.53 (100.0%)** | 5.76 (108.3%)     | 0.94            | 4.83              |
| tokio-postgres | 18.45 (103.8%)     | 20.21 (103.5%)     | 9.41 (176.7%)     | 0.19            | 9.22              |
| SQLx (Tokio)   | 18.66 (104.9%)     | 21.43 (109.8%)     | 10.25 (192.4%)    | 0.00            | 10.25             |
| diesel-async   | 19.04 (107.1%)     | 21.60 (110.6%)     | 6.87 (129.0%)     | 0.59            | 6.27              |

#### 10 rows

![Collect 10 rows over TCP](plots/catalog-narrow-collect-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **20.82 (100.0%)** | **23.91 (100.0%)** | **7.12 (100.0%)** | 1.10            | 6.02              |
| zero-postgres  | 21.51 (103.3%)     | 24.48 (102.4%)     | 7.13 (100.2%)     | 1.81            | 5.32              |
| xitca-postgres | 22.09 (106.1%)     | 24.27 (101.5%)     | 11.20 (157.3%)    | 1.28            | 9.91              |
| tokio-postgres | 22.78 (109.4%)     | 25.63 (107.2%)     | 18.52 (260.2%)    | 2.08            | 16.45             |
| diesel-async   | 24.00 (115.3%)     | 27.32 (114.3%)     | 9.93 (139.4%)     | 5.10            | 4.83              |
| SQLx (Tokio)   | 25.34 (121.7%)     | 28.48 (119.2%)     | 11.49 (161.4%)    | 3.79            | 7.70              |

#### 100 rows

![Collect 100 rows over TCP](plots/catalog-narrow-collect-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **46.28 (100.0%)** | **55.20 (100.0%)** | **19.43 (100.0%)** | 7.93            | 11.50             |
| zero-postgres  | 53.28 (115.1%)     | 64.79 (117.4%)     | 24.79 (127.6%)     | 18.72           | 6.08              |
| xitca-postgres | 59.06 (127.6%)     | 69.91 (126.6%)     | 29.51 (151.9%)     | 18.28           | 11.23             |
| tokio-postgres | 60.47 (130.7%)     | 72.35 (131.1%)     | 31.02 (159.6%)     | 21.49           | 9.53              |
| diesel-async   | 71.16 (153.8%)     | 83.69 (151.6%)     | 41.79 (215.1%)     | 33.54           | 8.25              |
| SQLx (Tokio)   | 94.02 (203.2%)     | 106.90 (193.6%)    | 62.95 (324.0%)     | 52.01           | 10.95             |

#### 1,000 rows

![Collect 1,000 rows over TCP](plots/catalog-narrow-collect-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| fast-postgres  | **270.52 (100.0%)** | **277.54 (100.0%)** | **129.07 (100.0%)** | 93.53           | 35.54             |
| zero-postgres  | 272.56 (100.8%)     | 283.17 (102.0%)     | 207.08 (160.4%)     | 171.15          | 35.94             |
| xitca-postgres | 277.79 (102.7%)     | 293.66 (105.8%)     | 239.19 (185.3%)     | 204.12          | 35.07             |
| tokio-postgres | 373.01 (137.9%)     | 387.22 (139.5%)     | 256.90 (199.0%)     | 224.97          | 31.93             |
| diesel-async   | 385.87 (142.6%)     | 411.11 (148.1%)     | 369.84 (286.5%)     | 328.11          | 41.73             |
| SQLx (Tokio)   | 600.98 (222.2%)     | 628.70 (226.5%)     | 557.30 (431.8%)     | 530.01          | 27.28             |

#### 10,000 rows

![Collect 10,000 rows over TCP](plots/catalog-narrow-collect-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| xitca-postgres | **2,435.06 (100.0%)** | 2,520.33 (101.9%)     | 2,392.02 (187.3%)     | 2,174.91        | 217.11            |
| zero-postgres  | 2,456.93 (100.9%)     | **2,472.34 (100.0%)** | 2,053.16 (160.7%)     | 1,686.09        | 367.07            |
| fast-postgres  | 2,489.70 (102.2%)     | 2,513.48 (101.7%)     | **1,277.30 (100.0%)** | 884.34          | 392.97            |
| diesel-async   | 3,253.63 (133.6%)     | 3,347.30 (135.4%)     | 3,864.50 (302.6%)     | 3,394.54        | 469.97            |
| tokio-postgres | 3,467.82 (142.4%)     | 3,519.42 (142.4%)     | 2,527.92 (197.9%)     | 2,279.46        | 248.46            |
| SQLx (Tokio)   | 5,596.82 (229.8%)     | 5,724.24 (231.5%)     | 5,477.98 (428.9%)     | 5,277.34        | 200.64            |

### Wide Rows

#### 1 row

![Collect 1 row over TCP](plots/catalog-wide-collect-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **18.36 (100.0%)** | 20.93 (102.8%)     | **5.51 (100.0%)** | 0.94            | 4.57              |
| fast-postgres  | 18.47 (100.6%)     | 20.61 (101.2%)     | 6.19 (112.2%)     | 2.88            | 3.31              |
| xitca-postgres | 18.48 (100.7%)     | **20.36 (100.0%)** | 5.94 (107.8%)     | 2.46            | 3.48              |
| tokio-postgres | 18.86 (102.8%)     | 23.97 (117.8%)     | 12.72 (230.7%)    | 2.54            | 10.18             |
| SQLx (Tokio)   | 19.39 (105.6%)     | 21.14 (103.8%)     | 13.53 (245.4%)    | 4.90            | 8.63              |
| diesel-async   | 19.47 (106.1%)     | 21.35 (104.9%)     | 6.87 (124.5%)     | 2.06            | 4.81              |

#### 10 rows

![Collect 10 rows over TCP](plots/catalog-wide-collect-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| fast-postgres  | **22.94 (100.0%)** | 28.14 (101.2%)     | 15.20 (181.5%)    | 4.18            | 11.02             |
| zero-postgres  | 24.00 (104.6%)     | **27.82 (100.0%)** | **8.38 (100.0%)** | 3.04            | 5.33              |
| xitca-postgres | 24.56 (107.0%)     | 30.17 (108.4%)     | 25.84 (308.5%)    | 3.56            | 22.28             |
| tokio-postgres | 24.65 (107.4%)     | 28.14 (101.2%)     | 9.56 (114.1%)     | 2.62            | 6.94              |
| diesel-async   | 27.12 (118.2%)     | 30.87 (110.9%)     | 19.77 (236.0%)    | 6.76            | 13.00             |
| SQLx (Tokio)   | 28.99 (126.4%)     | 33.07 (118.9%)     | 14.01 (167.2%)    | 7.71            | 6.30              |

#### 100 rows

![Collect 100 rows over TCP](plots/catalog-wide-collect-100-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| fast-postgres  | **63.15 (100.0%)** | **71.14 (100.0%)** | **33.78 (100.0%)** | 10.29           | 23.50             |
| zero-postgres  | 68.31 (108.2%)     | 81.74 (114.9%)     | 39.91 (118.1%)     | 21.16           | 18.75             |
| xitca-postgres | 71.73 (113.6%)     | 86.69 (121.9%)     | 44.08 (130.5%)     | 25.75           | 18.32             |
| tokio-postgres | 77.69 (123.0%)     | 89.12 (125.3%)     | 44.47 (131.6%)     | 26.21           | 18.26             |
| diesel-async   | 87.68 (138.9%)     | 102.12 (143.5%)    | 60.20 (178.2%)     | 44.06           | 16.14             |
| SQLx (Tokio)   | 112.23 (177.7%)    | 127.26 (178.9%)    | 84.95 (251.4%)     | 73.88           | 11.07             |

#### 1,000 rows

![Collect 1,000 rows over TCP](plots/catalog-wide-collect-1000-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| zero-postgres  | **431.86 (100.0%)** | **444.07 (100.0%)** | 345.47 (145.6%)     | 264.70          | 80.77             |
| fast-postgres  | 435.62 (100.9%)     | 447.34 (100.7%)     | **237.25 (100.0%)** | 156.33          | 80.92             |
| xitca-postgres | 436.23 (101.0%)     | 449.47 (101.2%)     | 382.63 (161.3%)     | 334.34          | 48.30             |
| diesel-async   | 534.93 (123.9%)     | 561.72 (126.5%)     | 601.84 (253.7%)     | 506.81          | 95.03             |
| tokio-postgres | 584.26 (135.3%)     | 606.58 (136.6%)     | 393.58 (165.9%)     | 319.24          | 74.34             |
| SQLx (Tokio)   | 826.72 (191.4%)     | 857.85 (193.2%)     | 777.15 (327.6%)     | 716.59          | 60.57             |

#### 10,000 rows

![Collect 10,000 rows over TCP](plots/catalog-wide-collect-10000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| xitca-postgres | **4,086.80 (100.0%)** | **4,201.62 (100.0%)** | 3,832.84 (160.6%)     | 3,293.00        | 539.85            |
| zero-postgres  | 4,094.97 (100.2%)     | 4,203.49 (100.0%)     | 3,460.91 (145.0%)     | 2,739.97        | 720.94            |
| fast-postgres  | 4,198.35 (102.7%)     | 4,269.56 (101.6%)     | **2,386.97 (100.0%)** | 1,517.43        | 869.53            |
| diesel-async   | 4,794.78 (117.3%)     | 4,940.64 (117.6%)     | 6,147.12 (257.5%)     | 5,180.92        | 966.20            |
| tokio-postgres | 5,638.41 (138.0%)     | 5,774.31 (137.4%)     | 3,970.26 (166.3%)     | 3,292.27        | 677.99            |
| SQLx (Tokio)   | 7,746.69 (189.6%)     | 7,931.01 (188.8%)     | 7,642.59 (320.2%)     | 7,322.24        | 320.35            |

### 4 KiB text

#### 1 row

![Collect 1 row over TCP](plots/wide-text-collect-1-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)    | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | ----------------: | --------------: | ----------------: |
| zero-postgres  | **18.00 (100.0%)** | **21.32 (100.0%)** | **5.39 (100.0%)** | 0.00            | 5.39              |
| fast-postgres  | 18.52 (102.9%)     | 22.01 (103.2%)     | 12.84 (238.2%)    | 2.21            | 10.62             |
| xitca-postgres | 18.85 (104.7%)     | 22.07 (103.5%)     | 6.14 (113.9%)     | 0.00            | 6.14              |
| SQLx (Tokio)   | 18.93 (105.2%)     | 22.57 (105.9%)     | 10.21 (189.5%)    | 0.89            | 9.32              |
| tokio-postgres | 19.31 (107.3%)     | 22.63 (106.2%)     | 6.64 (123.2%)     | 2.27            | 4.37              |
| diesel-async   | 19.70 (109.5%)     | 23.09 (108.3%)     | 7.26 (134.8%)     | 2.29            | 4.98              |

#### 10 rows

![Collect 10 rows over TCP](plots/wide-text-collect-10-tcp.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs/query)     | User (µs/query) | System (µs/query) |
| -------------- | -----------------: | -----------------: | -----------------: | --------------: | ----------------: |
| zero-postgres  | **43.02 (100.0%)** | **48.30 (100.0%)** | **21.21 (100.0%)** | 4.03            | 17.18             |
| xitca-postgres | 43.84 (101.9%)     | 49.28 (102.0%)     | 22.82 (107.6%)     | 5.79            | 17.03             |
| fast-postgres  | 44.22 (102.8%)     | 49.43 (102.3%)     | 24.00 (113.1%)     | 3.74            | 20.26             |
| SQLx (Tokio)   | 44.47 (103.4%)     | 50.23 (104.0%)     | 25.16 (118.6%)     | 7.57            | 17.60             |
| diesel-async   | 48.20 (112.0%)     | 59.20 (122.6%)     | 37.22 (175.4%)     | 12.57           | 24.65             |
| tokio-postgres | 48.75 (113.3%)     | 58.63 (121.4%)     | 37.88 (178.5%)     | 14.40           | 23.47             |

#### 100 rows

![Collect 100 rows over TCP](plots/wide-text-collect-100-tcp.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs/query)      | User (µs/query) | System (µs/query) |
| -------------- | ------------------: | ------------------: | ------------------: | --------------: | ----------------: |
| fast-postgres  | **294.76 (100.0%)** | 305.05 (100.2%)     | 177.10 (104.4%)     | 58.18           | 118.92            |
| xitca-postgres | 294.83 (100.0%)     | **304.43 (100.0%)** | 194.73 (114.8%)     | 51.60           | 143.13            |
| SQLx (Tokio)   | 296.08 (100.4%)     | 307.82 (101.1%)     | 199.53 (117.6%)     | 80.40           | 119.13            |
| zero-postgres  | 296.62 (100.6%)     | 307.32 (101.0%)     | **169.62 (100.0%)** | 32.39           | 137.23            |
| diesel-async   | 301.95 (102.4%)     | 316.18 (103.9%)     | 254.44 (150.0%)     | 109.47          | 144.97            |
| tokio-postgres | 323.74 (109.8%)     | 339.78 (111.6%)     | 257.40 (151.8%)     | 91.47           | 165.93            |

#### 1,000 rows

![Collect 1,000 rows over TCP](plots/wide-text-collect-1000-tcp.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs/query)        | User (µs/query) | System (µs/query) |
| -------------- | --------------------: | --------------------: | --------------------: | --------------: | ----------------: |
| fast-postgres  | **2,786.36 (100.0%)** | **2,825.91 (100.0%)** | 1,712.11 (103.7%)     | 482.78          | 1,229.34          |
| zero-postgres  | 2,789.89 (100.1%)     | 2,827.92 (100.1%)     | **1,650.87 (100.0%)** | 407.76          | 1,243.10          |
| xitca-postgres | 2,792.69 (100.2%)     | 2,829.46 (100.1%)     | 1,870.17 (113.3%)     | 640.12          | 1,230.05          |
| SQLx (Tokio)   | 2,797.89 (100.4%)     | 2,846.02 (100.7%)     | 1,944.32 (117.8%)     | 645.60          | 1,298.72          |
| diesel-async   | 2,825.22 (101.4%)     | 2,879.96 (101.9%)     | 2,372.81 (143.7%)     | 898.11          | 1,474.69          |
| tokio-postgres | 3,065.61 (110.0%)     | 3,115.30 (110.2%)     | 2,434.41 (147.5%)     | 994.59          | 1,439.83          |

#### 10,000 rows

![Collect 10,000 rows over TCP](plots/wide-text-collect-10000-tcp.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs/query)         | User (µs/query) | System (µs/query) |
| -------------- | ---------------------: | ---------------------: | ---------------------: | --------------: | ----------------: |
| xitca-postgres | **29,849.99 (100.0%)** | 30,726.02 (100.9%)     | 22,518.97 (121.4%)     | 8,278.03        | 14,240.94         |
| zero-postgres  | 29,953.08 (100.3%)     | **30,441.01 (100.0%)** | **18,550.02 (100.0%)** | 5,816.89        | 12,733.12         |
| SQLx (Tokio)   | 29,994.35 (100.5%)     | 30,721.29 (100.9%)     | 20,548.52 (110.8%)     | 8,189.19        | 12,359.33         |
| fast-postgres  | 30,102.83 (100.8%)     | 30,582.33 (100.5%)     | 19,095.77 (102.9%)     | 6,401.45        | 12,694.32         |
| diesel-async   | 30,388.51 (101.8%)     | 31,131.10 (102.3%)     | 25,976.55 (140.0%)     | 11,060.67       | 14,915.88         |
| tokio-postgres | 36,875.42 (123.5%)     | 38,372.77 (126.1%)     | 31,620.38 (170.5%)     | 15,835.41       | 15,784.97         |
