# Unix socket benchmarks

For benchmark commands, the test environment, and TCP results, see the [benchmark README](README.md).

## Narrow rows

See the [Rust row type and SQL query](README.md#narrow-rows).

### Tokio

#### 0 rows

![Tokio rental history · 0 rows latency ECDF over Unix socket](plots/rental-history-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 10.85 (103.2%)     | 12.27 (104.7%)     |
| zero-postgres  | **10.51 (100.0%)** | **11.72 (100.0%)** |
| xitca-postgres | 10.77 (102.5%)     | 11.99 (102.3%)     |
| SQLx (Tokio)   | 10.84 (103.1%)     | 12.20 (104.1%)     |
| tokio-postgres | 11.03 (105.0%)     | 12.28 (104.8%)     |
| diesel-async   | 11.53 (109.7%)     | 12.65 (107.9%)     |

#### 1 row

![Tokio rental history · 1 row latency ECDF over Unix socket](plots/rental-history-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.34 (102.9%)     | 14.22 (100.9%)     |
| zero-postgres  | **12.96 (100.0%)** | **14.09 (100.0%)** |
| xitca-postgres | 13.24 (102.2%)     | 14.34 (101.8%)     |
| tokio-postgres | 13.51 (104.2%)     | 14.81 (105.1%)     |
| SQLx (Tokio)   | 13.54 (104.5%)     | 14.42 (102.3%)     |
| diesel-async   | 14.12 (108.9%)     | 15.00 (106.5%)     |

#### 10 rows

![Tokio rental history · 10 rows latency ECDF over Unix socket](plots/rental-history-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **15.11 (100.0%)** | **16.09 (100.0%)** |
| zero-postgres  | 15.46 (102.3%)     | 16.16 (100.4%)     |
| xitca-postgres | 15.72 (104.0%)     | 16.81 (104.5%)     |
| tokio-postgres | 16.23 (107.4%)     | 17.46 (108.5%)     |
| diesel-async   | 17.34 (114.8%)     | 18.68 (116.1%)     |
| SQLx (Tokio)   | 17.61 (116.6%)     | 18.68 (116.1%)     |

#### 100 rows

![Tokio rental history · 100 rows latency ECDF over Unix socket](plots/rental-history-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **31.63 (100.0%)** | **34.22 (100.0%)** |
| zero-postgres  | 36.27 (114.7%)     | 39.12 (114.3%)     |
| xitca-postgres | 38.65 (122.2%)     | 41.96 (122.6%)     |
| tokio-postgres | 40.87 (129.2%)     | 44.00 (128.6%)     |
| diesel-async   | 48.21 (152.4%)     | 51.64 (150.9%)     |
| SQLx (Tokio)   | 56.66 (179.1%)     | 61.45 (179.5%)     |

#### 1,000 rows

![Tokio rental history · 1,000 rows latency ECDF over Unix socket](plots/rental-history-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **137.86 (100.0%)** | **143.67 (100.0%)** |
| zero-postgres  | 157.63 (114.3%)     | 167.38 (116.5%)     |
| xitca-postgres | 184.07 (133.5%)     | 192.15 (133.7%)     |
| tokio-postgres | 207.06 (150.2%)     | 224.70 (156.4%)     |
| diesel-async   | 275.93 (200.2%)     | 295.48 (205.7%)     |
| SQLx (Tokio)   | 354.96 (257.5%)     | 366.91 (255.4%)     |

### Sync

#### 0 rows

![Synchronous rental history · 0 rows latency ECDF over Unix socket](plots/sync-rental-history-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 10.23 (101.9%)     | 11.27 (101.9%)     |
| zero-postgres  | **10.03 (100.0%)** | 11.13 (100.6%)     |
| libpq          | 10.28 (102.4%)     | **11.06 (100.0%)** |
| diesel         | 10.60 (105.6%)     | 11.77 (106.4%)     |
| postgres       | 11.46 (114.2%)     | 12.74 (115.2%)     |
| xitca-postgres | 12.80 (127.6%)     | 15.79 (142.7%)     |

#### 1 row

![Synchronous rental history · 1 row latency ECDF over Unix socket](plots/sync-rental-history-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.40 (103.0%)     | 13.29 (103.3%)     |
| zero-postgres  | **12.04 (100.0%)** | 12.90 (100.3%)     |
| libpq          | 12.07 (100.2%)     | **12.86 (100.0%)** |
| diesel         | 12.50 (103.8%)     | 13.35 (103.7%)     |
| postgres       | 13.98 (116.1%)     | 14.95 (116.2%)     |
| xitca-postgres | 15.54 (129.0%)     | 16.89 (131.3%)     |

#### 10 rows

![Synchronous rental history · 10 rows latency ECDF over Unix socket](plots/sync-rental-history-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 14.17 (103.4%)     | 15.03 (100.3%)     |
| libpq          | **13.71 (100.0%)** | **14.98 (100.0%)** |
| zero-postgres  | 14.23 (103.8%)     | 15.15 (101.1%)     |
| diesel         | 14.84 (108.3%)     | 15.87 (105.9%)     |
| postgres       | 16.52 (120.5%)     | 17.79 (118.8%)     |
| xitca-postgres | 18.19 (132.7%)     | 19.83 (132.4%)     |

#### 100 rows

![Synchronous rental history · 100 rows latency ECDF over Unix socket](plots/sync-rental-history-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 30.71 (108.7%)     | 33.16 (107.4%)     |
| libpq          | **28.26 (100.0%)** | **30.89 (100.0%)** |
| zero-postgres  | 33.70 (119.3%)     | 36.17 (117.1%)     |
| diesel         | 37.10 (131.3%)     | 39.85 (129.0%)     |
| xitca-postgres | 39.86 (141.0%)     | 44.94 (145.5%)     |
| postgres       | 40.71 (144.0%)     | 44.00 (142.5%)     |

#### 1,000 rows

![Synchronous rental history · 1,000 rows latency ECDF over Unix socket](plots/sync-rental-history-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **135.94 (100.0%)** | **141.80 (100.0%)** |
| zero-postgres  | 141.54 (104.1%)     | 148.98 (105.1%)     |
| xitca-postgres | 153.14 (112.6%)     | 165.98 (117.1%)     |
| libpq          | 153.61 (113.0%)     | 159.60 (112.6%)     |
| postgres       | 199.40 (146.7%)     | 213.47 (150.5%)     |
| diesel         | 237.46 (174.7%)     | 245.37 (173.0%)     |

## Regular rows

See the [Rust row type and SQL query](README.md#regular-rows).

### Tokio

#### 0 rows

![Tokio film catalog with narrow rows · 0 rows latency ECDF over Unix socket](plots/catalog-narrow-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 11.79 (100.7%)     | 12.78 (101.8%)     |
| zero-postgres  | **11.71 (100.0%)** | **12.56 (100.0%)** |
| xitca-postgres | 11.79 (100.7%)     | 13.20 (105.0%)     |
| tokio-postgres | 11.87 (101.4%)     | 12.95 (103.1%)     |
| SQLx (Tokio)   | 11.91 (101.7%)     | 12.94 (103.0%)     |
| diesel-async   | 12.51 (106.8%)     | 13.62 (108.4%)     |

#### 1 row

![Tokio film catalog with narrow rows · 1 row latency ECDF over Unix socket](plots/catalog-narrow-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.84 (101.4%)     | 13.75 (100.7%)     |
| zero-postgres  | **12.66 (100.0%)** | 13.95 (102.1%)     |
| xitca-postgres | 12.73 (100.6%)     | **13.65 (100.0%)** |
| tokio-postgres | 12.89 (101.8%)     | 13.72 (100.4%)     |
| SQLx (Tokio)   | 13.01 (102.7%)     | 14.08 (103.1%)     |
| diesel-async   | 13.53 (106.8%)     | 14.53 (106.4%)     |

#### 10 rows

![Tokio regular rows · 10 rows latency ECDF over Unix socket](plots/catalog-narrow-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **16.04 (100.0%)** | **17.06 (100.0%)** |
| zero-postgres  | 16.19 (100.9%)     | 17.16 (100.6%)     |
| xitca-postgres | 16.90 (105.4%)     | 18.00 (105.5%)     |
| tokio-postgres | 17.46 (108.9%)     | 18.77 (110.0%)     |
| diesel-async   | 18.75 (116.9%)     | 19.94 (116.9%)     |
| SQLx (Tokio)   | 19.52 (121.7%)     | 20.66 (121.1%)     |

#### 100 rows

![Tokio film catalog with narrow rows · 100 rows latency ECDF over Unix socket](plots/catalog-narrow-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **42.36 (100.0%)** | **46.73 (100.0%)** |
| zero-postgres  | 47.26 (111.6%)     | 51.01 (109.2%)     |
| xitca-postgres | 51.28 (121.1%)     | 55.20 (118.1%)     |
| tokio-postgres | 54.84 (129.5%)     | 59.89 (128.2%)     |
| diesel-async   | 63.96 (151.0%)     | 68.88 (147.4%)     |
| SQLx (Tokio)   | 78.27 (184.8%)     | 83.07 (177.8%)     |

#### 1,000 rows

![Tokio film catalog with narrow rows · 1,000 rows latency ECDF over Unix socket](plots/catalog-narrow-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 221.91 (100.2%)     | **228.27 (100.0%)** |
| zero-postgres  | **221.49 (100.0%)** | 233.99 (102.5%)     |
| xitca-postgres | 259.73 (117.3%)     | 275.25 (120.6%)     |
| tokio-postgres | 287.15 (129.6%)     | 301.59 (132.1%)     |
| diesel-async   | 370.87 (167.4%)     | 387.45 (169.7%)     |
| SQLx (Tokio)   | 518.66 (234.2%)     | 533.72 (233.8%)     |

### Sync

#### 0 rows

![Synchronous film catalog with narrow rows · 0 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **11.15 (100.0%)** | **11.97 (100.0%)** |
| zero-postgres  | 11.18 (100.3%)     | 12.00 (100.2%)     |
| libpq          | 11.29 (101.3%)     | 12.18 (101.8%)     |
| diesel         | 11.63 (104.3%)     | 12.40 (103.6%)     |
| postgres       | 12.50 (112.1%)     | 13.41 (112.0%)     |
| xitca-postgres | 14.04 (125.9%)     | 15.35 (128.2%)     |

#### 1 row

![Synchronous film catalog with narrow rows · 1 row latency ECDF over Unix socket](plots/sync-catalog-narrow-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.04 (102.8%)     | 13.04 (103.9%)     |
| zero-postgres  | **11.71 (100.0%)** | **12.55 (100.0%)** |
| libpq          | 11.94 (102.0%)     | 12.79 (101.9%)     |
| diesel         | 12.43 (106.2%)     | 13.34 (106.2%)     |
| postgres       | 13.37 (114.1%)     | 14.24 (113.4%)     |
| xitca-postgres | 15.02 (128.2%)     | 16.36 (130.3%)     |

#### 10 rows

![Synchronous regular rows · 10 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.25 (101.3%)     | 16.04 (100.4%)     |
| libpq          | **15.06 (100.0%)** | **15.97 (100.0%)** |
| zero-postgres  | 15.23 (101.1%)     | 16.02 (100.3%)     |
| diesel         | 16.89 (112.2%)     | 18.09 (113.3%)     |
| postgres       | 17.72 (117.7%)     | 18.86 (118.1%)     |
| xitca-postgres | 19.32 (128.3%)     | 20.54 (128.6%)     |

#### 100 rows

![Synchronous film catalog with narrow rows · 100 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 42.23 (101.1%)     | 45.73 (101.5%)     |
| libpq          | **41.79 (100.0%)** | **45.05 (100.0%)** |
| zero-postgres  | 44.96 (107.6%)     | 48.47 (107.6%)     |
| postgres       | 53.54 (128.1%)     | 57.37 (127.3%)     |
| xitca-postgres | 53.60 (128.3%)     | 57.55 (127.7%)     |
| diesel         | 56.28 (134.7%)     | 59.82 (132.8%)     |

#### 1,000 rows

![Synchronous film catalog with narrow rows · 1,000 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 221.41 (100.3%)     | 229.32 (100.4%)     |
| zero-postgres  | **220.78 (100.0%)** | **228.34 (100.0%)** |
| xitca-postgres | 234.02 (106.0%)     | 247.72 (108.5%)     |
| libpq          | 291.50 (132.0%)     | 304.22 (133.2%)     |
| postgres       | 328.10 (148.6%)     | 342.05 (149.8%)     |
| diesel         | 433.44 (196.3%)     | 448.61 (196.5%)     |

## Wide Rows

See the [Rust row type and SQL query](README.md#wide-rows).

### Tokio

#### 1 row

![Tokio film catalog with wide rows · 1 row latency ECDF over Unix socket](plots/catalog-wide-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.23 (100.2%)     | 14.24 (100.1%)     |
| zero-postgres  | **13.21 (100.0%)** | 14.35 (100.9%)     |
| xitca-postgres | 13.23 (100.1%)     | **14.22 (100.0%)** |
| tokio-postgres | 13.37 (101.1%)     | 14.68 (103.2%)     |
| SQLx (Tokio)   | 13.61 (103.0%)     | 14.56 (102.4%)     |
| diesel-async   | 14.00 (105.9%)     | 15.24 (107.2%)     |

#### 10 rows

![Tokio film catalog with wide rows · 10 rows latency ECDF over Unix socket](plots/catalog-wide-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **18.17 (100.0%)** | **19.36 (100.0%)** |
| zero-postgres  | 18.89 (103.9%)     | 19.88 (102.7%)     |
| xitca-postgres | 19.32 (106.3%)     | 20.42 (105.5%)     |
| tokio-postgres | 19.58 (107.7%)     | 20.70 (106.9%)     |
| diesel-async   | 21.66 (119.2%)     | 22.91 (118.4%)     |
| SQLx (Tokio)   | 23.02 (126.7%)     | 24.54 (126.8%)     |

#### 100 rows

![Tokio film catalog with wide rows · 100 rows latency ECDF over Unix socket](plots/catalog-wide-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **52.67 (100.0%)** | **57.08 (100.0%)** |
| zero-postgres  | 55.11 (104.6%)     | 60.16 (105.4%)     |
| xitca-postgres | 60.65 (115.2%)     | 64.56 (113.1%)     |
| tokio-postgres | 62.54 (118.7%)     | 68.14 (119.4%)     |
| diesel-async   | 79.20 (150.4%)     | 85.02 (149.0%)     |
| SQLx (Tokio)   | 98.84 (187.7%)     | 103.61 (181.5%)    |

#### 1,000 rows

![Tokio film catalog with wide rows · 1,000 rows latency ECDF over Unix socket](plots/catalog-wide-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 348.43 (103.3%)     | 354.53 (100.6%)     |
| zero-postgres  | **337.32 (100.0%)** | **352.57 (100.0%)** |
| tokio-postgres | 377.97 (112.0%)     | 406.25 (115.2%)     |
| xitca-postgres | 384.23 (113.9%)     | 396.64 (112.5%)     |
| diesel-async   | 527.81 (156.5%)     | 554.63 (157.3%)     |
| SQLx (Tokio)   | 752.67 (223.1%)     | 772.37 (219.1%)     |

### Sync

#### 1 row

![Synchronous film catalog with wide rows · 1 row latency ECDF over Unix socket](plots/sync-catalog-wide-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.43 (100.6%)     | 13.27 (101.5%)     |
| zero-postgres  | **12.36 (100.0%)** | **13.06 (100.0%)** |
| libpq          | 12.58 (101.8%)     | 13.47 (103.1%)     |
| diesel         | 13.03 (105.4%)     | 14.05 (107.5%)     |
| postgres       | 13.74 (111.1%)     | 14.68 (112.3%)     |
| xitca-postgres | 15.51 (125.4%)     | 16.83 (128.8%)     |

#### 10 rows

![Synchronous film catalog with wide rows · 10 rows latency ECDF over Unix socket](plots/sync-catalog-wide-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **17.26 (100.0%)** | **18.22 (100.0%)** |
| libpq          | 17.42 (100.9%)     | 18.77 (103.0%)     |
| zero-postgres  | 17.73 (102.7%)     | 18.75 (102.9%)     |
| postgres       | 19.88 (115.2%)     | 21.40 (117.4%)     |
| diesel         | 20.29 (117.5%)     | 21.88 (120.1%)     |
| xitca-postgres | 21.50 (124.6%)     | 23.12 (126.9%)     |

#### 100 rows

![Synchronous film catalog with wide rows · 100 rows latency ECDF over Unix socket](plots/sync-catalog-wide-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **51.27 (100.0%)** | **55.20 (100.0%)** |
| zero-postgres  | 52.66 (102.7%)     | 57.38 (103.9%)     |
| libpq          | 56.01 (109.2%)     | 60.08 (108.8%)     |
| xitca-postgres | 56.82 (110.8%)     | 61.96 (112.2%)     |
| postgres       | 66.15 (129.0%)     | 70.47 (127.7%)     |
| diesel         | 80.25 (156.5%)     | 84.95 (153.9%)     |

#### 1,000 rows

![Synchronous film catalog with wide rows · 1,000 rows latency ECDF over Unix socket](plots/sync-catalog-wide-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 347.33 (101.6%)     | 355.67 (101.7%)     |
| zero-postgres  | **341.96 (100.0%)** | **349.79 (100.0%)** |
| xitca-postgres | 356.28 (104.2%)     | 369.33 (105.6%)     |
| libpq          | 500.36 (146.3%)     | 513.86 (146.9%)     |
| postgres       | 508.21 (148.6%)     | 519.19 (148.4%)     |
| diesel         | 739.37 (216.2%)     | 761.07 (217.6%)     |

## 4 KiB text

See the [Rust row type and SQL query](README.md#4-kib-text).

### Tokio

#### 1 row

![Tokio 4 KiB text · 1 row latency ECDF over Unix socket](plots/wide-text-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.72 (103.1%)     | 22.69 (151.1%)     |
| zero-postgres  | **13.30 (100.0%)** | 15.05 (100.2%)     |
| xitca-postgres | 13.79 (103.7%)     | **15.02 (100.0%)** |
| SQLx (Tokio)   | 14.13 (106.2%)     | 15.73 (104.7%)     |
| tokio-postgres | 14.22 (106.9%)     | 15.30 (101.9%)     |
| diesel-async   | 14.75 (110.8%)     | 17.83 (118.8%)     |

#### 10 rows

![Tokio 4 KiB text · 10 rows latency ECDF over Unix socket](plots/wide-text-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 23.90 (103.6%)     | 28.51 (103.5%)     |
| zero-postgres  | **23.06 (100.0%)** | **27.54 (100.0%)** |
| xitca-postgres | 23.98 (104.0%)     | 28.11 (102.1%)     |
| SQLx (Tokio)   | 25.91 (112.3%)     | 29.55 (107.3%)     |
| tokio-postgres | 31.90 (138.3%)     | 35.98 (130.6%)     |
| diesel-async   | 32.63 (141.5%)     | 36.63 (133.0%)     |

#### 100 rows

![Tokio 4 KiB text · 100 rows latency ECDF over Unix socket](plots/wide-text-100-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 137.89 (105.3%)     | 203.19 (124.7%)     |
| zero-postgres  | **131.00 (100.0%)** | **162.97 (100.0%)** |
| xitca-postgres | 135.72 (103.6%)     | 183.20 (112.4%)     |
| SQLx (Tokio)   | 143.83 (109.8%)     | 225.43 (138.3%)     |
| tokio-postgres | 199.15 (152.0%)     | 278.27 (170.8%)     |
| diesel-async   | 200.82 (153.3%)     | 290.28 (178.1%)     |

#### 1,000 rows

![Tokio 4 KiB text · 1,000 rows latency ECDF over Unix socket](plots/wide-text-1000-unix.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 1,279.38 (105.6%)     | 2,195.31 (112.9%)     |
| xitca-postgres | **1,211.67 (100.0%)** | 2,311.20 (118.9%)     |
| zero-postgres  | 1,222.71 (100.9%)     | **1,943.85 (100.0%)** |
| SQLx (Tokio)   | 1,262.12 (104.2%)     | 2,321.98 (119.5%)     |
| diesel-async   | 1,804.83 (149.0%)     | 2,981.61 (153.4%)     |
| tokio-postgres | 1,834.72 (151.4%)     | 2,696.98 (138.7%)     |

### Sync

#### 1 row

![Synchronous 4 KiB text · 1 row latency ECDF over Unix socket](plots/sync-wide-text-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.81 (103.3%)     | 13.73 (104.4%)     |
| zero-postgres  | **12.40 (100.0%)** | **13.14 (100.0%)** |
| libpq          | 12.56 (101.3%)     | 13.38 (101.8%)     |
| diesel         | 12.91 (104.1%)     | 13.83 (105.2%)     |
| postgres       | 14.60 (117.7%)     | 15.72 (119.6%)     |
| xitca-postgres | 16.33 (131.7%)     | 18.19 (138.4%)     |

#### 10 rows

![Synchronous 4 KiB text · 10 rows latency ECDF over Unix socket](plots/sync-wide-text-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 21.78 (100.3%)     | 26.60 (100.3%)     |
| zero-postgres  | **21.71 (100.0%)** | **26.53 (100.0%)** |
| libpq          | 22.91 (105.5%)     | 27.83 (104.9%)     |
| diesel         | 23.33 (107.5%)     | 28.22 (106.4%)     |
| xitca-postgres | 25.41 (117.0%)     | 30.42 (114.7%)     |
| postgres       | 30.16 (138.9%)     | 33.59 (126.6%)     |

#### 100 rows

![Synchronous 4 KiB text · 100 rows latency ECDF over Unix socket](plots/sync-wide-text-100-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 131.06 (101.0%)     | 136.87 (100.4%)     |
| zero-postgres  | **129.79 (100.0%)** | **136.31 (100.0%)** |
| xitca-postgres | 137.20 (105.7%)     | 144.17 (105.8%)     |
| postgres       | 186.91 (144.0%)     | 194.31 (142.6%)     |
| libpq          | 259.05 (199.6%)     | 279.16 (204.8%)     |
| diesel         | 259.99 (200.3%)     | 280.77 (206.0%)     |

#### 1,000 rows

![Synchronous 4 KiB text · 1,000 rows latency ECDF over Unix socket](plots/sync-wide-text-1000-unix.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 1,234.24 (100.8%)     | 1,263.01 (100.6%)     |
| zero-postgres  | **1,224.93 (100.0%)** | **1,255.04 (100.0%)** |
| xitca-postgres | 1,258.21 (102.7%)     | 1,273.60 (101.5%)     |
| postgres       | 1,732.05 (141.4%)     | 1,771.99 (141.2%)     |
| diesel         | 2,141.14 (174.8%)     | 2,298.72 (183.2%)     |
| libpq          | 2,147.83 (175.3%)     | 2,300.74 (183.3%)     |
