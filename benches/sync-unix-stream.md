# Stream (Sync, Unix socket)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-0-unix.png)

![Client costs for Mixed Rows, 0 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-0-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **11.67 (100.0%)** | **12.17 (100.0%)** | 4.90     | 7,255        | 2.00        | 239.00          |
| zero-postgres  | 11.70 (100.3%)     | 12.91 (106.1%)     | 4.76     | 5,597        | 2.00        | 232.00          |
| libpq          | 11.78 (100.9%)     | 13.29 (109.2%)     | 4.40     | 6,465        | N/A         | N/A             |
| diesel         | 11.98 (102.7%)     | 13.54 (111.3%)     | 4.59     | 9,747        | N/A         | N/A             |
| postgres       | 13.10 (112.2%)     | 14.62 (120.1%)     | 7.10     | 15,437       | 10.00       | 488.00          |
| xitca-postgres | 14.44 (123.7%)     | 16.26 (133.6%)     | 8.67     | 10,634       | 3.01        | 1,794.08        |

### 1 row

![Latency for Mixed Rows, 1 row (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-1-unix.png)

![Client costs for Mixed Rows, 1 row (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **12.52 (100.0%)** | **13.22 (100.0%)** | 4.76     | 9,347        | 5.00        | 552.59          |
| fast-postgres  | 12.65 (101.0%)     | 13.44 (101.6%)     | 5.05     | 9,932        | 5.97        | 731.71          |
| libpq          | 12.87 (102.8%)     | 13.96 (105.5%)     | 4.72     | 12,412       | N/A         | N/A             |
| diesel         | 13.44 (107.3%)     | 14.65 (110.8%)     | 5.31     | 16,562       | N/A         | N/A             |
| postgres       | 14.62 (116.8%)     | 17.25 (130.5%)     | 7.88     | 20,667       | 13.08       | 974.35          |
| xitca-postgres | 15.85 (126.6%)     | 18.21 (137.7%)     | 9.63     | 14,131       | 6.00        | 1,960.59        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-10-unix.png)

![Client costs for Mixed Rows, 10 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **17.59 (100.0%)** | **19.56 (100.0%)** | 7.33     | 28,900       | 23.99       | 3,260.70        |
| zero-postgres  | 18.08 (102.8%)     | 20.50 (104.8%)     | 7.48     | 42,973       | 32.00       | 3,428.13        |
| libpq          | 19.43 (110.5%)     | 21.91 (112.0%)     | 8.63     | 65,916       | N/A         | N/A             |
| xitca-postgres | 22.11 (125.7%)     | 24.48 (125.2%)     | 12.75    | 45,805       | 33.00       | 4,188.13        |
| diesel         | 22.14 (125.9%)     | 27.32 (139.7%)     | 11.42    | 78,611       | N/A         | N/A             |
| postgres       | 23.31 (132.6%)     | 25.58 (130.8%)     | 13.69    | 68,843       | 40.88       | 5,507.49        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-100-unix.png)

![Client costs for Mixed Rows, 100 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **52.43 (100.0%)** | **57.05 (100.0%)** | 28.61    | 221,946      | 208.49      | 25,701.99       |
| zero-postgres  | 54.57 (104.1%)     | 59.97 (105.1%)     | 34.86    | 379,404      | 302.00      | 32,284.61       |
| xitca-postgres | 60.81 (116.0%)     | 70.76 (124.0%)     | 46.89    | 367,472      | 304.66      | 37,569.58       |
| libpq          | 67.29 (128.3%)     | 77.90 (136.5%)     | 46.92    | 601,054      | N/A         | N/A             |
| diesel         | 89.02 (169.8%)     | 101.15 (177.3%)    | 68.04    | 699,641      | N/A         | N/A             |
| postgres       | 91.42 (174.4%)     | 102.64 (179.9%)    | 71.60    | 554,770      | 320.73      | 58,813.81       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-1000-unix.png)

![Client costs for Mixed Rows, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **326.91 (100.0%)** | **344.56 (100.0%)** | 300.58   | 3,743,134    | 3,002.00    | 320,610.70      |
| fast-postgres  | 347.56 (106.3%)     | 354.88 (103.0%)     | 243.05   | 2,117,608    | 2,006.39    | 106,257.66      |
| xitca-postgres | 357.01 (109.2%)     | 373.87 (108.5%)     | 404.68   | 3,619,524    | 3,058.16    | 583,064.55      |
| libpq          | 435.33 (133.2%)     | 467.99 (135.8%)     | 414.37   | 5,951,237    | N/A         | N/A             |
| diesel         | 651.66 (199.3%)     | 686.89 (199.4%)     | 626.88   | 6,908,485    | N/A         | N/A             |
| postgres       | 670.98 (205.3%)     | 704.20 (204.4%)     | 646.73   | 5,368,681    | 3,102.79    | 521,719.17      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-10000-unix.png)

![Client costs for Mixed Rows, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-mixed-rows-stream-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,009.55 (100.0%)** | **3,079.03 (100.0%)** | 2,950.13 | 37,385,530   | 30,002.00   | 3,202,866.68    |
| fast-postgres  | 3,290.06 (109.3%)     | 3,312.31 (107.6%)     | 2,437.98 | 21,101,162   | 20,006.44   | 1,044,980.81    |
| xitca-postgres | 3,318.77 (110.3%)     | 3,506.05 (113.9%)     | 3,992.26 | 36,148,918   | 30,580.20   | 5,950,008.08    |
| libpq          | 4,078.03 (135.5%)     | 4,204.49 (136.6%)     | 4,044.51 | 59,459,188   | N/A         | N/A             |
| diesel         | 6,203.60 (206.1%)     | 6,347.53 (206.2%)     | 6,162.53 | 69,005,452   | N/A         | N/A             |
| postgres       | 6,441.79 (214.0%)     | 6,569.45 (213.4%)     | 6,396.98 | 53,446,808   | 30,901.18   | 5,058,137.08    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-1-unix.png)

![Client costs for Double Mixed Rows, 1 row (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **14.05 (100.0%)** | 15.78 (102.5%)     | 5.62     | 11,891       | 7.66        | 1,115.55        |
| zero-postgres  | 14.38 (102.4%)     | **15.40 (100.0%)** | 5.17     | 14,369       | 7.00        | 1,090.85        |
| libpq          | 14.80 (105.4%)     | 16.33 (106.0%)     | 5.42     | 19,964       | N/A         | N/A             |
| diesel         | 15.56 (110.8%)     | 17.24 (112.0%)     | 6.23     | 24,783       | N/A         | N/A             |
| postgres       | 15.96 (113.7%)     | 17.78 (115.5%)     | 8.26     | 23,532       | 15.16       | 1,462.37        |
| xitca-postgres | 17.60 (125.3%)     | 23.14 (150.3%)     | 10.08    | 16,954       | 8.00        | 2,354.85        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-10-unix.png)

![Client costs for Double Mixed Rows, 10 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **21.72 (100.0%)** | **24.63 (100.0%)** | 8.85     | 46,656       | 43.00       | 2,767.58        |
| zero-postgres  | 24.21 (111.5%)     | 28.51 (115.8%)     | 10.78    | 75,838       | 52.00       | 6,864.58        |
| libpq          | 27.00 (124.3%)     | 32.61 (132.4%)     | 12.93    | 117,348      | N/A         | N/A             |
| xitca-postgres | 27.42 (126.2%)     | 30.79 (125.0%)     | 15.13    | 73,603       | 53.00       | 6,832.58        |
| postgres       | 28.87 (132.9%)     | 32.09 (130.3%)     | 16.50    | 97,812       | 61.80       | 10,634.18       |
| diesel         | 30.79 (141.8%)     | 35.52 (144.2%)     | 16.98    | 136,674      | N/A         | N/A             |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-100-unix.png)

![Client costs for Double Mixed Rows, 100 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **74.92 (100.0%)** | **80.07 (100.0%)** | 47.83    | 406,010      | 407.00      | 25,094.27       |
| zero-postgres  | 81.57 (108.9%)     | 89.50 (111.8%)     | 61.56    | 691,671      | 502.00      | 64,461.37       |
| xitca-postgres | 83.95 (112.0%)     | 98.08 (122.5%)     | 80.07    | 654,843      | 510.11      | 96,805.06       |
| libpq          | 106.33 (141.9%)    | 122.33 (152.8%)    | 87.10    | 1,092,941    | N/A         | N/A             |
| postgres       | 121.39 (162.0%)    | 129.73 (162.0%)    | 101.63   | 847,927      | 531.20      | 116,481.34      |
| diesel         | 143.43 (191.4%)    | 155.94 (194.8%)    | 123.21   | 1,255,591    | N/A         | N/A             |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-1000-unix.png)

![Client costs for Double Mixed Rows, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **571.40 (100.0%)** | **578.87 (100.0%)** | 433.79   | 3,968,597    | 4,006.48    | 211,052.66      |
| xitca-postgres | 584.48 (102.3%)     | 599.45 (103.6%)     | 720.19   | 6,488,388    | 5,113.90    | 1,169,809.98    |
| zero-postgres  | 590.32 (103.3%)     | 616.59 (106.5%)     | 566.51   | 6,848,229    | 5,002.00    | 640,896.23      |
| libpq          | 821.73 (143.8%)     | 871.84 (150.6%)     | 799.93   | 10,844,260   | N/A         | N/A             |
| postgres       | 971.72 (170.1%)     | 1,032.82 (178.4%)   | 952.85   | 8,268,704    | 5,190.03    | 1,023,844.82    |
| diesel         | 1,186.00 (207.6%)   | 1,229.88 (212.5%)   | 1,161.97 | 12,444,375   | N/A         | N/A             |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-10000-unix.png)

![Client costs for Double Mixed Rows, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-double-mixed-rows-stream-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **5,512.98 (100.0%)** | 5,693.55 (101.0%)     | 4,337.83  | 39,605,454   | 40,006.64   | 2,086,627.69    |
| xitca-postgres | 5,589.85 (101.4%)     | **5,636.92 (100.0%)** | 7,124.62  | 64,824,640   | 51,126.90   | 11,803,392.53   |
| zero-postgres  | 5,672.61 (102.9%)     | 5,792.08 (102.8%)     | 5,644.70  | 68,415,256   | 50,002.00   | 6,403,870.40    |
| libpq          | 7,906.11 (143.4%)     | 8,009.50 (142.1%)     | 7,870.14  | 108,371,350  | N/A         | N/A             |
| postgres       | 9,396.97 (170.5%)     | 9,514.84 (168.8%)     | 9,350.65  | 82,435,337   | 51,770.87   | 10,062,374.07   |
| diesel         | 11,539.11 (209.3%)    | 11,761.75 (208.7%)    | 11,480.97 | 124,340,887  | N/A         | N/A             |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-1-unix.png)

![Client costs for 4 KiB text, 1 row (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **12.73 (100.0%)** | **14.08 (100.0%)** | 5.30     | 7,635        | 4.00        | 4,160.00        |
| fast-postgres  | 12.95 (101.7%)     | 16.01 (113.7%)     | 5.78     | 10,713       | 4.00        | 4,431.00        |
| libpq          | 18.05 (141.8%)     | 21.56 (153.2%)     | 8.35     | 28,622       | N/A         | N/A             |
| diesel         | 18.62 (146.3%)     | 20.89 (148.4%)     | 8.64     | 32,056       | N/A         | N/A             |
| postgres       | 20.36 (159.9%)     | 23.54 (167.3%)     | 11.94    | 42,638       | 16.00       | 12,896.00       |
| xitca-postgres | 21.88 (171.8%)     | 25.07 (178.1%)     | 13.38    | 34,402       | 5.00        | 5,696.00        |

### 10 rows

![Latency for 4 KiB text, 10 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-10-unix.png)

![Client costs for 4 KiB text, 10 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **23.07 (100.0%)** | **28.44 (100.0%)** | 15.62    | 41,599       | 22.00       | 41,240.00       |
| fast-postgres  | 24.23 (105.0%)     | 28.93 (101.7%)     | 17.13    | 50,774       | 18.00       | 50,533.00       |
| libpq          | 54.16 (234.7%)     | 71.57 (251.6%)     | 45.56    | 244,067      | N/A         | N/A             |
| diesel         | 54.68 (237.0%)     | 72.83 (256.0%)     | 46.29    | 249,056      | N/A         | N/A             |
| xitca-postgres | 55.57 (240.9%)     | 75.60 (265.8%)     | 54.05    | 241,593      | 23.01       | 42,836.69       |
| postgres       | 63.51 (275.2%)     | 83.22 (292.6%)     | 56.32    | 281,331      | 69.88       | 124,564.73      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-100-unix.png)

![Client costs for 4 KiB text, 100 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-100-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **166.70 (100.0%)** | **181.13 (100.0%)** | 125.84   | 414,192      | 108.00      | 419,173.00      |
| zero-postgres  | 168.32 (101.0%)     | 277.79 (153.4%)     | 124.81   | 387,555      | 202.00      | 412,040.00      |
| xitca-postgres | 375.45 (225.2%)     | 438.32 (242.0%)     | 479.15   | 2,507,238    | 255.69      | 1,271,458.03    |
| libpq          | 427.69 (256.6%)     | 480.08 (265.0%)     | 413.90   | 2,513,496    | N/A         | N/A             |
| diesel         | 434.39 (260.6%)     | 488.38 (269.6%)     | 419.89   | 2,526,315    | N/A         | N/A             |
| postgres       | 491.94 (295.1%)     | 538.01 (297.0%)     | 479.33   | 2,781,001    | 609.72      | 1,241,280.16    |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-1000-unix.png)

![Client costs for 4 KiB text, 1,000 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-1000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **1,643.18 (100.0%)** | **2,793.56 (100.0%)** | 1,281.26 | 3,830,747    | 2,002.00    | 4,120,040.00    |
| fast-postgres  | 1,644.38 (100.1%)     | 2,821.34 (101.0%)     | 1,311.80 | 4,002,893    | 1,010.00    | 4,113,787.00    |
| xitca-postgres | 3,403.01 (207.1%)     | 3,596.60 (128.7%)     | 4,752.65 | 25,006,903   | 2,700.71    | 12,903,252.94   |
| libpq          | 4,104.61 (249.8%)     | 4,279.21 (153.2%)     | 4,076.53 | 24,916,083   | N/A         | N/A             |
| diesel         | 4,119.24 (250.7%)     | 4,300.33 (153.9%)     | 4,091.14 | 25,007,206   | N/A         | N/A             |
| postgres       | 4,696.58 (285.8%)     | 4,863.54 (174.1%)     | 4,667.07 | 27,486,769   | 6,009.31    | 12,408,468.68   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-10000-unix.png)

![Client costs for 4 KiB text, 10,000 rows (Stream, Sync, Unix socket)](plots/sync-wide-text-stream-10000-unix-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **15,671.34 (100.0%)** | **20,880.84 (100.0%)** | 12,592.45 | 39,889,183   | 10,034.00   | 41,076,355.00   |
| zero-postgres  | 15,821.37 (101.0%)     | 28,782.97 (137.8%)     | 12,769.15 | 38,259,274   | 20,002.00   | 41,200,040.00   |
| xitca-postgres | 34,730.84 (221.6%)     | 67,310.56 (322.4%)     | 53,297.71 | 248,079,549  | 25,645.56   | 127,989,831.99  |
| libpq          | 40,563.28 (258.8%)     | 41,849.54 (200.4%)     | 40,476.12 | 248,958,832  | N/A         | N/A             |
| diesel         | 40,651.47 (259.4%)     | 48,176.72 (230.7%)     | 41,383.69 | 249,833,351  | N/A         | N/A             |
| postgres       | 46,430.05 (296.3%)     | 49,048.35 (234.9%)     | 46,644.41 | 274,557,542  | 60,007.54   | 124,080,419.19  |
