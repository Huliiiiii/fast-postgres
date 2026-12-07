# Unix socket benchmarks

For benchmark commands, the test environment, and TCP results, see the [benchmark README](README.md).

## Narrow rows

See the [Rust row type and SQL query](README.md#narrow-rows).

### Tokio

#### 0 rows

![Tokio rental history · 0 rows latency ECDF over Unix socket](plots/rental-history-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.34 (107.3%)     | 16.21 (103.2%)     |
| zero-postgres  | **14.30 (100.0%)** | 15.98 (101.7%)     |
| xitca-postgres | 14.63 (102.3%)     | **15.71 (100.0%)** |
| tokio-postgres | 14.65 (102.5%)     | 15.72 (100.1%)     |
| SQLx (Tokio)   | 14.71 (102.9%)     | 16.48 (104.9%)     |
| diesel-async   | 15.22 (106.4%)     | 16.15 (102.8%)     |

#### 1 row

![Tokio rental history · 1 row latency ECDF over Unix socket](plots/rental-history-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 16.95 (107.2%)     | 18.03 (107.0%)     |
| zero-postgres  | **15.82 (100.0%)** | **16.85 (100.0%)** |
| xitca-postgres | 16.24 (102.7%)     | 17.08 (101.4%)     |
| tokio-postgres | 16.35 (103.4%)     | 17.56 (104.2%)     |
| SQLx (Tokio)   | 16.58 (104.8%)     | 17.54 (104.1%)     |
| diesel-async   | 16.96 (107.2%)     | 18.43 (109.3%)     |

#### 10 rows

![Tokio rental history · 10 rows latency ECDF over Unix socket](plots/rental-history-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.51 (104.5%)     | 16.51 (104.6%)     |
| zero-postgres  | **14.85 (100.0%)** | **15.78 (100.0%)** |
| xitca-postgres | 15.51 (104.5%)     | 16.26 (103.1%)     |
| tokio-postgres | 15.69 (105.7%)     | 16.89 (107.1%)     |
| diesel-async   | 16.71 (112.5%)     | 17.94 (113.7%)     |
| SQLx (Tokio)   | 17.25 (116.2%)     | 18.15 (115.1%)     |

#### 100 rows

![Tokio rental history · 100 rows latency ECDF over Unix socket](plots/rental-history-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **32.10 (100.0%)** | **34.04 (100.0%)** |
| zero-postgres  | 35.61 (110.9%)     | 37.84 (111.2%)     |
| xitca-postgres | 38.93 (121.3%)     | 41.33 (121.4%)     |
| tokio-postgres | 41.53 (129.4%)     | 44.45 (130.6%)     |
| diesel-async   | 47.09 (146.7%)     | 50.20 (147.5%)     |
| SQLx (Tokio)   | 55.91 (174.2%)     | 59.26 (174.1%)     |

#### 1,000 rows

![Tokio rental history · 1,000 rows latency ECDF over Unix socket](plots/rental-history-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **141.50 (100.0%)** | **147.43 (100.0%)** |
| zero-postgres  | 155.84 (110.1%)     | 167.84 (113.8%)     |
| xitca-postgres | 189.06 (133.6%)     | 195.71 (132.7%)     |
| tokio-postgres | 216.06 (152.7%)     | 234.30 (158.9%)     |
| diesel-async   | 269.38 (190.4%)     | 282.02 (191.3%)     |
| SQLx (Tokio)   | 355.27 (251.1%)     | 367.80 (249.5%)     |

### Sync

#### 0 rows

![Synchronous rental history · 0 rows latency ECDF over Unix socket](plots/sync-rental-history-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.89 (103.1%)     | 14.75 (104.3%)     |
| zero-postgres  | **13.46 (100.0%)** | **14.14 (100.0%)** |
| libpq          | 13.59 (100.9%)     | 14.30 (101.1%)     |
| diesel         | 13.81 (102.6%)     | 14.78 (104.5%)     |
| postgres       | 15.20 (112.9%)     | 16.09 (113.8%)     |
| xitca-postgres | 17.15 (127.4%)     | 18.64 (131.8%)     |

#### 1 row

![Synchronous rental history · 1 row latency ECDF over Unix socket](plots/sync-rental-history-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.59 (103.0%)     | 16.29 (102.4%)     |
| zero-postgres  | **15.13 (100.0%)** | **15.91 (100.0%)** |
| libpq          | 15.27 (100.9%)     | 16.00 (100.6%)     |
| diesel         | 15.59 (103.1%)     | 16.81 (105.7%)     |
| postgres       | 16.79 (111.0%)     | 17.70 (111.3%)     |
| xitca-postgres | 18.82 (124.4%)     | 20.01 (125.8%)     |

#### 10 rows

![Synchronous rental history · 10 rows latency ECDF over Unix socket](plots/sync-rental-history-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 14.13 (106.7%)     | 14.98 (105.6%)     |
| libpq          | **13.24 (100.0%)** | **14.18 (100.0%)** |
| zero-postgres  | 13.77 (103.9%)     | 14.78 (104.2%)     |
| diesel         | 14.51 (109.5%)     | 15.62 (110.2%)     |
| postgres       | 16.09 (121.5%)     | 17.31 (122.1%)     |
| xitca-postgres | 17.75 (134.0%)     | 19.16 (135.1%)     |

#### 100 rows

![Synchronous rental history · 100 rows latency ECDF over Unix socket](plots/sync-rental-history-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 31.22 (114.1%)     | 33.48 (115.5%)     |
| libpq          | **27.35 (100.0%)** | **28.99 (100.0%)** |
| zero-postgres  | 32.97 (120.6%)     | 37.50 (129.3%)     |
| diesel         | 36.26 (132.6%)     | 38.73 (133.6%)     |
| xitca-postgres | 39.66 (145.0%)     | 46.11 (159.0%)     |
| postgres       | 40.40 (147.7%)     | 43.68 (150.7%)     |

#### 1,000 rows

![Synchronous rental history · 1,000 rows latency ECDF over Unix socket](plots/sync-rental-history-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **139.90 (100.0%)** | **146.38 (100.0%)** |
| zero-postgres  | 140.91 (100.7%)     | 149.54 (102.2%)     |
| xitca-postgres | 156.21 (111.7%)     | 173.90 (118.8%)     |
| libpq          | 158.74 (113.5%)     | 166.51 (113.8%)     |
| postgres       | 202.48 (144.7%)     | 218.13 (149.0%)     |
| diesel         | 240.55 (171.9%)     | 255.65 (174.7%)     |

## Regular rows

See the [Rust row type and SQL query](README.md#regular-rows).

### Tokio

#### 0 rows

![Tokio film catalog with narrow rows · 0 rows latency ECDF over Unix socket](plots/catalog-narrow-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.66 (108.5%)     | 14.07 (111.8%)     |
| zero-postgres  | **11.66 (100.0%)** | **12.58 (100.0%)** |
| SQLx (Tokio)   | 11.75 (100.8%)     | 12.80 (101.7%)     |
| xitca-postgres | 11.77 (100.9%)     | 12.92 (102.7%)     |
| tokio-postgres | 11.85 (101.6%)     | 12.92 (102.7%)     |
| diesel-async   | 12.42 (106.5%)     | 13.51 (107.3%)     |

#### 1 row

![Tokio film catalog with narrow rows · 1 row latency ECDF over Unix socket](plots/catalog-narrow-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.48 (107.9%)     | 14.67 (110.2%)     |
| zero-postgres  | **12.50 (100.0%)** | **13.31 (100.0%)** |
| xitca-postgres | 12.57 (100.6%)     | 13.64 (102.4%)     |
| tokio-postgres | 12.70 (101.6%)     | 13.77 (103.4%)     |
| SQLx (Tokio)   | 12.81 (102.5%)     | 13.89 (104.3%)     |
| diesel-async   | 13.37 (106.9%)     | 14.49 (108.8%)     |

#### 10 rows

![Tokio regular rows · 10 rows latency ECDF over Unix socket](plots/catalog-narrow-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 16.87 (104.6%)     | 18.32 (104.2%)     |
| zero-postgres  | **16.13 (100.0%)** | **17.57 (100.0%)** |
| xitca-postgres | 16.85 (104.5%)     | 17.89 (101.8%)     |
| tokio-postgres | 17.12 (106.2%)     | 18.36 (104.5%)     |
| diesel-async   | 18.59 (115.3%)     | 20.03 (114.0%)     |
| SQLx (Tokio)   | 19.33 (119.8%)     | 20.59 (117.2%)     |

#### 100 rows

![Tokio film catalog with narrow rows · 100 rows latency ECDF over Unix socket](plots/catalog-narrow-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **43.57 (100.0%)** | **47.42 (100.0%)** |
| zero-postgres  | 47.47 (108.9%)     | 51.61 (108.8%)     |
| xitca-postgres | 52.79 (121.2%)     | 56.42 (119.0%)     |
| tokio-postgres | 53.32 (122.4%)     | 58.21 (122.8%)     |
| diesel-async   | 63.69 (146.2%)     | 69.69 (147.0%)     |
| SQLx (Tokio)   | 77.23 (177.3%)     | 83.91 (176.9%)     |

#### 1,000 rows

![Tokio film catalog with narrow rows · 1,000 rows latency ECDF over Unix socket](plots/catalog-narrow-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **227.66 (100.0%)** | **234.69 (100.0%)** |
| zero-postgres  | 234.07 (102.8%)     | 243.47 (103.7%)     |
| tokio-postgres | 273.92 (120.3%)     | 289.50 (123.4%)     |
| xitca-postgres | 274.58 (120.6%)     | 287.20 (122.4%)     |
| diesel-async   | 363.56 (159.7%)     | 384.17 (163.7%)     |
| SQLx (Tokio)   | 507.04 (222.7%)     | 521.52 (222.2%)     |

### Sync

#### 0 rows

![Synchronous film catalog with narrow rows · 0 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 11.66 (105.9%)     | 12.59 (106.0%)     |
| zero-postgres  | **11.01 (100.0%)** | **11.88 (100.0%)** |
| libpq          | 11.02 (100.1%)     | 12.04 (101.4%)     |
| diesel         | 11.51 (104.5%)     | 12.86 (108.3%)     |
| postgres       | 12.39 (112.6%)     | 13.39 (112.7%)     |
| xitca-postgres | 13.87 (125.9%)     | 15.56 (130.9%)     |

#### 1 row

![Synchronous film catalog with narrow rows · 1 row latency ECDF over Unix socket](plots/sync-catalog-narrow-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.38 (106.1%)     | 13.22 (107.2%)     |
| zero-postgres  | **11.67 (100.0%)** | **12.33 (100.0%)** |
| libpq          | **11.67 (100.0%)** | 12.39 (100.5%)     |
| diesel         | 12.04 (103.2%)     | 12.92 (104.8%)     |
| postgres       | 13.27 (113.6%)     | 14.23 (115.3%)     |
| xitca-postgres | 14.94 (128.0%)     | 16.28 (132.0%)     |

#### 10 rows

![Synchronous regular rows · 10 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 15.58 (105.6%)     | 16.27 (104.4%)     |
| libpq          | **14.75 (100.0%)** | **15.59 (100.0%)** |
| zero-postgres  | 15.03 (101.9%)     | 15.89 (101.9%)     |
| diesel         | 16.61 (112.6%)     | 17.77 (114.0%)     |
| postgres       | 17.58 (119.2%)     | 18.70 (120.0%)     |
| xitca-postgres | 19.39 (131.5%)     | 21.77 (139.7%)     |

#### 100 rows

![Synchronous film catalog with narrow rows · 100 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 42.42 (103.9%)     | 46.15 (104.7%)     |
| libpq          | **40.83 (100.0%)** | **44.08 (100.0%)** |
| zero-postgres  | 44.38 (108.7%)     | 47.69 (108.2%)     |
| xitca-postgres | 53.54 (131.1%)     | 60.11 (136.4%)     |
| postgres       | 53.78 (131.7%)     | 57.69 (130.9%)     |
| diesel         | 55.17 (135.1%)     | 58.87 (133.5%)     |

#### 1,000 rows

![Synchronous film catalog with narrow rows · 1,000 rows latency ECDF over Unix socket](plots/sync-catalog-narrow-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 226.46 (100.7%)     | 236.93 (102.1%)     |
| zero-postgres  | **224.83 (100.0%)** | **232.16 (100.0%)** |
| xitca-postgres | 236.68 (105.3%)     | 251.10 (108.2%)     |
| libpq          | 300.63 (133.7%)     | 312.85 (134.8%)     |
| postgres       | 332.41 (147.8%)     | 344.00 (148.2%)     |
| diesel         | 438.71 (195.1%)     | 453.01 (195.1%)     |

## Wide Rows

See the [Rust row type and SQL query](README.md#wide-rows).

### Tokio

#### 0 rows

![Tokio film catalog with wide rows · 0 rows latency ECDF over Unix socket](plots/catalog-wide-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.95 (108.9%)     | 14.21 (108.4%)     |
| zero-postgres  | **11.89 (100.0%)** | 13.63 (104.1%)     |
| SQLx (Tokio)   | 11.90 (100.1%)     | **13.10 (100.0%)** |
| xitca-postgres | 11.91 (100.2%)     | 13.57 (103.5%)     |
| tokio-postgres | 12.03 (101.2%)     | 13.23 (101.0%)     |
| diesel-async   | 12.68 (106.7%)     | 14.19 (108.3%)     |

#### 1 row

![Tokio film catalog with wide rows · 1 row latency ECDF over Unix socket](plots/catalog-wide-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 14.10 (108.7%)     | 14.97 (108.4%)     |
| zero-postgres  | **12.96 (100.0%)** | **13.81 (100.0%)** |
| xitca-postgres | 13.06 (100.8%)     | 14.03 (101.6%)     |
| tokio-postgres | 13.14 (101.4%)     | 14.11 (102.2%)     |
| SQLx (Tokio)   | 13.39 (103.3%)     | 14.24 (103.1%)     |
| diesel-async   | 13.84 (106.7%)     | 14.90 (107.9%)     |

#### 10 rows

![Tokio film catalog with wide rows · 10 rows latency ECDF over Unix socket](plots/catalog-wide-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 19.38 (102.5%)     | 20.91 (103.6%)     |
| zero-postgres  | **18.90 (100.0%)** | **20.19 (100.0%)** |
| xitca-postgres | 19.38 (102.5%)     | 20.56 (101.8%)     |
| tokio-postgres | 19.83 (104.9%)     | 21.89 (108.4%)     |
| diesel-async   | 21.62 (114.4%)     | 22.92 (113.5%)     |
| SQLx (Tokio)   | 22.94 (121.4%)     | 25.82 (127.9%)     |

#### 100 rows

![Tokio film catalog with wide rows · 100 rows latency ECDF over Unix socket](plots/catalog-wide-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **54.96 (100.0%)** | **64.17 (100.0%)** |
| zero-postgres  | 55.77 (101.5%)     | 72.27 (112.6%)     |
| xitca-postgres | 62.02 (112.8%)     | 76.94 (119.9%)     |
| tokio-postgres | 63.36 (115.3%)     | 82.20 (128.1%)     |
| diesel-async   | 79.11 (143.9%)     | 96.39 (150.2%)     |
| SQLx (Tokio)   | 96.21 (175.0%)     | 103.36 (161.1%)    |

#### 1,000 rows

![Tokio film catalog with wide rows · 1,000 rows latency ECDF over Unix socket](plots/catalog-wide-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 363.91 (100.8%)     | **379.25 (100.0%)** |
| zero-postgres  | **361.11 (100.0%)** | 469.55 (123.8%)     |
| tokio-postgres | 384.70 (106.5%)     | 414.81 (109.4%)     |
| xitca-postgres | 387.69 (107.4%)     | 425.93 (112.3%)     |
| diesel-async   | 526.01 (145.7%)     | 589.24 (155.4%)     |
| SQLx (Tokio)   | 718.73 (199.0%)     | 834.12 (219.9%)     |

### Sync

#### 0 rows

![Synchronous film catalog with wide rows · 0 rows latency ECDF over Unix socket](plots/sync-catalog-wide-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 11.73 (102.7%)     | 12.68 (104.2%)     |
| libpq          | **11.42 (100.0%)** | 12.69 (104.3%)     |
| zero-postgres  | 11.51 (100.8%)     | **12.17 (100.0%)** |
| diesel         | 11.67 (102.2%)     | 12.79 (105.1%)     |
| postgres       | 12.55 (109.9%)     | 13.45 (110.5%)     |
| xitca-postgres | 14.13 (123.7%)     | 15.84 (130.1%)     |

#### 1 row

![Synchronous film catalog with wide rows · 1 row latency ECDF over Unix socket](plots/sync-catalog-wide-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.88 (106.0%)     | 13.82 (105.2%)     |
| zero-postgres  | **12.15 (100.0%)** | 13.20 (100.4%)     |
| libpq          | 12.16 (100.1%)     | **13.14 (100.0%)** |
| diesel         | 12.69 (104.5%)     | 14.33 (109.0%)     |
| postgres       | 13.73 (112.9%)     | 14.76 (112.3%)     |
| xitca-postgres | 15.39 (126.6%)     | 16.79 (127.8%)     |

#### 10 rows

![Synchronous film catalog with wide rows · 10 rows latency ECDF over Unix socket](plots/sync-catalog-wide-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 17.89 (103.8%)     | 19.15 (104.9%)     |
| libpq          | **17.23 (100.0%)** | **18.25 (100.0%)** |
| zero-postgres  | 17.61 (102.2%)     | 18.41 (100.9%)     |
| diesel         | 19.92 (115.6%)     | 21.09 (115.5%)     |
| postgres       | 19.98 (115.9%)     | 21.30 (116.7%)     |
| xitca-postgres | 21.64 (125.6%)     | 23.44 (128.4%)     |

#### 100 rows

![Synchronous film catalog with wide rows · 100 rows latency ECDF over Unix socket](plots/sync-catalog-wide-100-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | **52.90 (100.0%)** | **57.60 (100.0%)** |
| zero-postgres  | 54.24 (102.5%)     | 58.94 (102.3%)     |
| libpq          | 57.20 (108.1%)     | 64.00 (111.1%)     |
| xitca-postgres | 61.64 (116.5%)     | 68.46 (118.9%)     |
| postgres       | 67.62 (127.8%)     | 75.89 (131.8%)     |
| diesel         | 80.70 (152.6%)     | 88.50 (153.6%)     |

#### 1,000 rows

![Synchronous film catalog with wide rows · 1,000 rows latency ECDF over Unix socket](plots/sync-catalog-wide-1000-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 366.61 (101.3%)     | **383.07 (100.0%)** |
| zero-postgres  | **361.79 (100.0%)** | 423.31 (110.5%)     |
| xitca-postgres | 374.81 (103.6%)     | 423.99 (110.7%)     |
| postgres       | 525.88 (145.4%)     | 544.99 (142.3%)     |
| libpq          | 528.24 (146.0%)     | 676.87 (176.7%)     |
| diesel         | 763.09 (210.9%)     | 930.77 (243.0%)     |

## 4 KiB text

See the [Rust row type and SQL query](README.md#4-kib-text).

### Tokio

#### 0 rows

![Tokio 4 KiB text · 0 rows latency ECDF over Unix socket](plots/wide-text-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 12.11 (106.9%)     | 13.32 (109.2%)     |
| zero-postgres  | **11.33 (100.0%)** | **12.20 (100.0%)** |
| SQLx (Tokio)   | 11.65 (102.8%)     | 12.48 (102.3%)     |
| xitca-postgres | 11.66 (102.9%)     | 12.68 (103.9%)     |
| tokio-postgres | 11.71 (103.4%)     | 12.99 (106.5%)     |
| diesel-async   | 12.07 (106.5%)     | 13.38 (109.7%)     |

#### 1 row

![Tokio 4 KiB text · 1 row latency ECDF over Unix socket](plots/wide-text-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 14.67 (107.6%)     | 16.44 (106.4%)     |
| zero-postgres  | **13.62 (100.0%)** | 16.55 (107.1%)     |
| xitca-postgres | 14.19 (104.1%)     | **15.46 (100.0%)** |
| SQLx (Tokio)   | 14.37 (105.4%)     | **15.46 (100.0%)** |
| tokio-postgres | 14.47 (106.2%)     | 15.56 (100.6%)     |
| diesel-async   | 14.94 (109.6%)     | 16.70 (108.0%)     |

#### 10 rows

![Tokio 4 KiB text · 10 rows latency ECDF over Unix socket](plots/wide-text-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 26.39 (107.9%)     | 31.19 (105.6%)     |
| zero-postgres  | **24.45 (100.0%)** | **29.54 (100.0%)** |
| xitca-postgres | 25.69 (105.1%)     | 30.32 (102.6%)     |
| SQLx (Tokio)   | 26.80 (109.6%)     | 30.96 (104.8%)     |
| tokio-postgres | 32.12 (131.4%)     | 36.53 (123.7%)     |
| diesel-async   | 33.09 (135.4%)     | 38.04 (128.8%)     |

#### 100 rows

![Tokio 4 KiB text · 100 rows latency ECDF over Unix socket](plots/wide-text-100-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | 153.93 (100.3%)     | 161.39 (101.0%)     |
| xitca-postgres | **153.54 (100.0%)** | **159.84 (100.0%)** |
| SQLx (Tokio)   | 154.30 (100.5%)     | 161.77 (101.2%)     |
| zero-postgres  | 156.03 (101.6%)     | 161.90 (101.3%)     |
| tokio-postgres | 190.02 (123.8%)     | 202.39 (126.6%)     |
| diesel-async   | 192.87 (125.6%)     | 205.03 (128.3%)     |

#### 1,000 rows

![Tokio 4 KiB text · 1,000 rows latency ECDF over Unix socket](plots/wide-text-1000-unix.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | 1,366.14 (109.0%)     | 1,455.00 (103.1%)     |
| xitca-postgres | **1,253.84 (100.0%)** | **1,411.87 (100.0%)** |
| SQLx (Tokio)   | 1,362.87 (108.7%)     | 1,439.29 (101.9%)     |
| zero-postgres  | 1,468.42 (117.1%)     | 1,485.73 (105.2%)     |
| tokio-postgres | 1,708.52 (136.3%)     | 1,809.45 (128.2%)     |
| diesel-async   | 1,747.50 (139.4%)     | 1,892.55 (134.0%)     |

### Sync

#### 0 rows

![Synchronous 4 KiB text · 0 rows latency ECDF over Unix socket](plots/sync-wide-text-0-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 11.03 (104.6%)     | 11.89 (104.5%)     |
| zero-postgres  | **10.54 (100.0%)** | **11.38 (100.0%)** |
| libpq          | 10.72 (101.7%)     | 11.72 (103.0%)     |
| diesel         | 10.97 (104.1%)     | 11.73 (103.1%)     |
| postgres       | 12.20 (115.8%)     | 13.21 (116.0%)     |
| xitca-postgres | 13.84 (131.3%)     | 15.52 (136.4%)     |

#### 1 row

![Synchronous 4 KiB text · 1 row latency ECDF over Unix socket](plots/sync-wide-text-1-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 13.31 (105.1%)     | 14.07 (103.0%)     |
| zero-postgres  | **12.66 (100.0%)** | **13.66 (100.0%)** |
| libpq          | 12.77 (100.9%)     | 13.73 (100.5%)     |
| diesel         | 13.12 (103.6%)     | 14.31 (104.8%)     |
| postgres       | 14.96 (118.1%)     | 15.90 (116.4%)     |
| xitca-postgres | 16.63 (131.3%)     | 18.46 (135.2%)     |

#### 10 rows

![Synchronous 4 KiB text · 10 rows latency ECDF over Unix socket](plots/sync-wide-text-10-unix.png)

| Driver         | P50 (µs)           | P95 (µs)           |
| -------------- | -----------------: | -----------------: |
| fast-postgres  | 25.48 (103.2%)     | 29.81 (101.7%)     |
| zero-postgres  | **24.70 (100.0%)** | **29.30 (100.0%)** |
| libpq          | 26.10 (105.7%)     | 30.56 (104.3%)     |
| diesel         | 26.31 (106.5%)     | 30.88 (105.4%)     |
| xitca-postgres | 28.26 (114.4%)     | 32.76 (111.8%)     |
| postgres       | 31.89 (129.1%)     | 35.64 (121.6%)     |

#### 100 rows

![Synchronous 4 KiB text · 100 rows latency ECDF over Unix socket](plots/sync-wide-text-100-unix.png)

| Driver         | P50 (µs)            | P95 (µs)            |
| -------------- | ------------------: | ------------------: |
| fast-postgres  | **155.26 (100.0%)** | **162.02 (100.0%)** |
| zero-postgres  | 157.71 (101.6%)     | 163.74 (101.1%)     |
| xitca-postgres | 161.23 (103.8%)     | 168.71 (104.1%)     |
| postgres       | 196.67 (126.7%)     | 204.24 (126.1%)     |
| diesel         | 269.64 (173.7%)     | 292.07 (180.3%)     |
| libpq          | 271.68 (175.0%)     | 319.15 (197.0%)     |

#### 1,000 rows

![Synchronous 4 KiB text · 1,000 rows latency ECDF over Unix socket](plots/sync-wide-text-1000-unix.png)

| Driver         | P50 (µs)              | P95 (µs)              |
| -------------- | --------------------: | --------------------: |
| fast-postgres  | **1,466.81 (100.0%)** | **1,497.34 (100.0%)** |
| xitca-postgres | 1,477.64 (100.7%)     | 1,500.33 (100.2%)     |
| zero-postgres  | 1,491.54 (101.7%)     | 1,511.54 (100.9%)     |
| postgres       | 1,819.72 (124.1%)     | 1,909.73 (127.5%)     |
| diesel         | 2,216.14 (151.1%)     | 2,574.69 (172.0%)     |
| libpq          | 2,220.57 (151.4%)     | 2,615.11 (174.7%)     |
