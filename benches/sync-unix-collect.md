# Collect (Sync, Unix socket)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-0-unix.png)

![Client costs for Mixed Rows, 0 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-0-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **11.63 (100.0%)** | 12.34 (101.2%)     | 4.46     | 5,656        | 2.00        | 232.00          |
| fast-postgres  | 11.67 (100.3%)     | **12.20 (100.0%)** | 4.84     | 7,207        | 2.00        | 239.00          |
| libpq          | 11.77 (101.2%)     | 12.92 (105.9%)     | 4.41     | 6,751        | N/A         | N/A             |
| diesel         | 12.11 (104.1%)     | 13.63 (111.7%)     | 4.75     | 9,846        | N/A         | N/A             |
| postgres       | 12.86 (110.6%)     | 13.88 (113.7%)     | 6.74     | 14,061       | 9.00        | 456.00          |
| xitca-postgres | 14.50 (124.6%)     | 16.53 (135.5%)     | 8.69     | 10,678       | 3.01        | 1,794.08        |

### 1 row

![Latency for Mixed Rows, 1 row (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-1-unix.png)

![Client costs for Mixed Rows, 1 row (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **12.57 (100.0%)** | **13.32 (100.0%)** | 4.76     | 9,636        | 6.00        | 968.59          |
| fast-postgres  | 12.65 (100.6%)     | 13.47 (101.1%)     | 5.09     | 10,078       | 6.97        | 1,147.71        |
| libpq          | 12.86 (102.3%)     | 16.52 (124.0%)     | 4.88     | 10,999       | N/A         | N/A             |
| diesel         | 13.28 (105.6%)     | 14.30 (107.3%)     | 5.18     | 15,040       | N/A         | N/A             |
| postgres       | 14.33 (113.9%)     | 15.36 (115.3%)     | 7.49     | 17,984       | 14.08       | 1,334.35        |
| xitca-postgres | 15.77 (125.4%)     | 18.17 (136.4%)     | 9.34     | 14,363       | 7.00        | 2,376.59        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-10-unix.png)

![Client costs for Mixed Rows, 10 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **17.37 (100.0%)** | **18.36 (100.0%)** | 7.00     | 29,117       | 26.99       | 6,172.70        |
| zero-postgres  | 17.89 (103.0%)     | 19.02 (103.7%)     | 7.42     | 44,172       | 35.00       | 6,340.13        |
| libpq          | 18.10 (104.2%)     | 18.90 (102.9%)     | 7.28     | 48,076       | N/A         | N/A             |
| postgres       | 20.61 (118.6%)     | 22.39 (122.0%)     | 11.03    | 52,403       | 44.06       | 10,006.05       |
| diesel         | 20.75 (119.4%)     | 22.65 (123.4%)     | 9.89     | 61,023       | N/A         | N/A             |
| xitca-postgres | 22.19 (127.7%)     | 24.47 (133.3%)     | 12.64    | 46,914       | 36.00       | 7,100.13        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-100-unix.png)

![Client costs for Mixed Rows, 100 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **51.23 (100.0%)** | **56.10 (100.0%)** | 27.93    | 217,627      | 214.49      | 51,909.99       |
| zero-postgres  | 53.26 (103.9%)     | 58.49 (104.3%)     | 33.96    | 384,425      | 308.00      | 58,492.61       |
| xitca-postgres | 60.49 (118.1%)     | 70.04 (124.8%)     | 47.09    | 371,836      | 309.36      | 55,207.04       |
| libpq          | 63.83 (124.6%)     | 74.20 (132.3%)     | 37.09    | 418,139      | N/A         | N/A             |
| postgres       | 72.05 (140.6%)     | 81.90 (146.0%)     | 48.58    | 394,332      | 330.17      | 110,616.29      |
| diesel         | 85.16 (166.2%)     | 96.68 (172.3%)     | 57.47    | 517,134      | N/A         | N/A             |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-1000-unix.png)

![Client costs for Mixed Rows, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **326.61 (100.0%)** | **339.56 (100.0%)** | 297.63   | 3,766,855    | 3,011.00    | 533,186.70      |
| fast-postgres  | 347.95 (106.5%)     | 355.03 (104.6%)     | 228.08   | 2,048,803    | 2,015.39    | 318,833.66      |
| xitca-postgres | 356.70 (109.2%)     | 371.92 (109.5%)     | 403.55   | 3,639,996    | 3,067.19    | 796,370.84      |
| libpq          | 542.91 (166.2%)     | 572.14 (168.5%)     | 391.80   | 4,124,060    | N/A         | N/A             |
| postgres       | 551.91 (169.0%)     | 567.64 (167.2%)     | 429.40   | 3,887,350    | 3,170.45    | 1,106,483.09    |
| diesel         | 753.31 (230.6%)     | 784.97 (231.2%)     | 584.77   | 5,069,953    | N/A         | N/A             |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-10000-unix.png)

![Client costs for Mixed Rows, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-mixed-rows-collect-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,032.36 (100.0%)** | **3,083.91 (100.0%)** | 2,971.49 | 37,813,684   | 30,015.00   | 6,610,322.68    |
| fast-postgres  | 3,288.86 (108.5%)     | 3,312.27 (107.4%)     | 2,297.42 | 20,602,357   | 20,019.44   | 4,452,436.81    |
| xitca-postgres | 3,308.14 (109.1%)     | 3,368.55 (109.2%)     | 4,012.55 | 36,525,571   | 30,593.92   | 9,352,180.92    |
| libpq          | 5,090.48 (167.9%)     | 5,193.12 (168.4%)     | 3,854.18 | 41,340,422   | N/A         | N/A             |
| postgres       | 5,373.10 (177.2%)     | 5,437.86 (176.3%)     | 4,296.50 | 38,959,895   | 31,551.75   | 12,008,055.45   |
| diesel         | 7,224.88 (238.3%)     | 7,310.40 (237.0%)     | 5,816.53 | 50,796,563   | N/A         | N/A             |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-1-unix.png)

![Client costs for Double Mixed Rows, 1 row (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **14.01 (100.0%)** | **15.09 (100.0%)** | 5.46     | 12,066       | 8.66        | 1,915.55        |
| zero-postgres  | 14.36 (102.5%)     | 15.64 (103.6%)     | 5.33     | 14,699       | 8.00        | 1,890.85        |
| libpq          | 14.56 (103.9%)     | 16.11 (106.8%)     | 5.22     | 17,708       | N/A         | N/A             |
| diesel         | 15.34 (109.5%)     | 16.37 (108.5%)     | 5.96     | 22,419       | N/A         | N/A             |
| postgres       | 15.59 (111.3%)     | 16.83 (111.5%)     | 7.75     | 20,890       | 16.16       | 1,918.37        |
| xitca-postgres | 17.58 (125.5%)     | 19.23 (127.4%)     | 9.83     | 17,234       | 9.00        | 3,154.85        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-10-unix.png)

![Client costs for Double Mixed Rows, 10 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **21.50 (100.0%)** | **23.96 (100.0%)** | 8.69     | 47,079       | 46.00       | 8,367.58        |
| zero-postgres  | 24.08 (112.0%)     | 27.60 (115.2%)     | 10.51    | 77,312       | 55.00       | 12,464.58       |
| libpq          | 24.99 (116.2%)     | 30.92 (129.0%)     | 11.14    | 91,424       | N/A         | N/A             |
| postgres       | 25.90 (120.5%)     | 27.89 (116.4%)     | 13.65    | 81,297       | 65.22       | 18,058.82       |
| xitca-postgres | 27.52 (128.0%)     | 33.02 (137.8%)     | 15.53    | 74,994       | 56.00       | 12,432.58       |
| diesel         | 28.88 (134.3%)     | 33.89 (141.4%)     | 15.32    | 111,099      | N/A         | N/A             |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-100-unix.png)

![Client costs for Double Mixed Rows, 100 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **73.87 (100.0%)** | **79.11 (100.0%)** | 46.88    | 401,891      | 413.00      | 75,494.27       |
| zero-postgres  | 79.74 (107.9%)     | 87.64 (110.8%)     | 61.49    | 697,515      | 508.00      | 114,861.37      |
| xitca-postgres | 83.66 (113.3%)     | 97.88 (123.7%)     | 80.42    | 660,251      | 517.66      | 157,040.82      |
| libpq          | 109.81 (148.7%)    | 119.91 (151.6%)    | 70.63    | 828,510      | N/A         | N/A             |
| postgres       | 113.16 (153.2%)    | 124.36 (157.2%)    | 80.59    | 695,770      | 545.27      | 205,664.49      |
| diesel         | 146.17 (197.9%)    | 160.58 (203.0%)    | 109.09   | 992,270      | N/A         | N/A             |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-1000-unix.png)

![Client costs for Double Mixed Rows, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **574.09 (100.0%)** | 605.75 (103.5%)     | 559.76   | 6,873,656    | 5,011.00    | 1,049,696.23    |
| fast-postgres  | 574.17 (100.0%)     | **585.24 (100.0%)** | 423.06   | 3,895,842    | 4,015.48    | 619,852.66      |
| xitca-postgres | 584.48 (101.8%)     | 607.58 (103.8%)     | 727.90   | 6,512,257    | 5,122.99    | 1,578,420.30    |
| postgres       | 970.55 (169.1%)     | 1,002.62 (171.3%)   | 757.50   | 6,939,489    | 5,316.61    | 2,041,424.58    |
| libpq          | 1,068.05 (186.0%)   | 1,114.79 (190.5%)   | 838.70   | 8,224,094    | N/A         | N/A             |
| diesel         | 1,434.69 (249.9%)   | 1,483.24 (253.4%)   | 1,221.25 | 9,815,594    | N/A         | N/A             |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-10000-unix.png)

![Client costs for Double Mixed Rows, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-double-mixed-rows-collect-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **5,519.43 (100.0%)** | **5,631.64 (100.0%)** | 4,302.48  | 39,358,512   | 40,019.64   | 8,639,427.69    |
| zero-postgres  | 5,534.37 (100.3%)     | 5,665.97 (100.6%)     | 5,616.66  | 69,157,952   | 50,015.00   | 12,956,670.40   |
| xitca-postgres | 5,582.46 (101.1%)     | 5,676.18 (100.8%)     | 7,249.79  | 65,519,569   | 51,139.14   | 18,352,564.96   |
| postgres       | 9,621.66 (174.3%)     | 9,748.92 (173.1%)     | 7,591.94  | 69,792,206   | 53,016.31   | 21,364,522.17   |
| libpq          | 9,742.59 (176.5%)     | 9,885.41 (175.5%)     | 7,812.02  | 82,479,437   | N/A         | N/A             |
| diesel         | 13,342.35 (241.7%)    | 13,542.62 (240.5%)    | 11,618.31 | 98,411,211   | N/A         | N/A             |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-1-unix.png)

![Client costs for 4 KiB text, 1 row (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **12.70 (100.0%)** | **13.69 (100.0%)** | 5.29     | 8,007        | 5.00        | 4,256.00        |
| fast-postgres  | 12.98 (102.2%)     | 14.27 (104.2%)     | 5.75     | 10,940       | 5.00        | 4,527.00        |
| libpq          | 18.08 (142.3%)     | 22.36 (163.4%)     | 8.55     | 27,992       | N/A         | N/A             |
| diesel         | 18.93 (149.0%)     | 21.27 (155.4%)     | 8.79     | 31,371       | N/A         | N/A             |
| postgres       | 20.62 (162.3%)     | 24.65 (180.1%)     | 11.87    | 39,820       | 16.00       | 13,152.00       |
| xitca-postgres | 22.32 (175.7%)     | 25.67 (187.5%)     | 13.47    | 34,732       | 6.00        | 5,792.00        |

### 10 rows

![Latency for 4 KiB text, 10 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-10-unix.png)

![Client costs for 4 KiB text, 10 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **23.50 (100.0%)** | **28.48 (100.0%)** | 16.09    | 42,105       | 25.00       | 41,912.00       |
| fast-postgres  | 24.15 (102.8%)     | 29.14 (102.3%)     | 16.86    | 50,389       | 21.00       | 51,205.00       |
| xitca-postgres | 54.35 (231.3%)     | 73.77 (259.0%)     | 52.61    | 242,532      | 26.00       | 43,376.00       |
| libpq          | 56.31 (239.6%)     | 74.36 (261.1%)     | 47.17    | 232,493      | N/A         | N/A             |
| diesel         | 56.54 (240.6%)     | 73.71 (258.8%)     | 47.49    | 237,413      | N/A         | N/A             |
| postgres       | 63.88 (271.8%)     | 83.69 (293.8%)     | 56.30    | 278,531      | 76.00       | 200,200.00      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-100-unix.png)

![Client costs for 4 KiB text, 100 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-100-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **163.40 (100.0%)** | **176.54 (100.0%)** | 127.85   | 444,560      | 114.00      | 425,221.00      |
| zero-postgres  | 164.66 (100.8%)     | 177.85 (100.7%)     | 125.30   | 425,639      | 208.00      | 418,088.00      |
| xitca-postgres | 370.76 (226.9%)     | 424.25 (240.3%)     | 476.49   | 2,544,012    | 253.49      | 1,133,490.18    |
| postgres       | 518.32 (317.2%)     | 568.57 (322.1%)     | 507.22   | 2,837,030    | 664.00      | 2,069,608.00    |
| diesel         | 604.51 (370.0%)     | 675.95 (382.9%)     | 583.03   | 2,468,515    | N/A         | N/A             |
| libpq          | 614.30 (375.9%)     | 692.79 (392.4%)     | 590.33   | 2,450,494    | N/A         | N/A             |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-1000-unix.png)

![Client costs for 4 KiB text, 1,000 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-1000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **1,634.07 (100.0%)** | **2,774.57 (100.0%)** | 1,332.60 | 4,325,421    | 1,019.00    | 4,162,843.00    |
| zero-postgres  | 1,645.07 (100.7%)     | 2,775.07 (100.0%)     | 1,287.33 | 4,231,352    | 2,011.00    | 4,169,096.00    |
| xitca-postgres | 3,478.63 (212.9%)     | 3,673.66 (132.4%)     | 4,830.60 | 25,474,113   | 2,729.14    | 12,972,387.74   |
| postgres       | 5,094.33 (311.8%)     | 6,207.31 (223.7%)     | 5,066.40 | 28,312,516   | 6,516.79    | 20,731,428.67   |
| libpq          | 5,659.59 (346.3%)     | 6,829.32 (246.1%)     | 5,581.95 | 24,275,383   | N/A         | N/A             |
| diesel         | 5,665.77 (346.7%)     | 6,733.30 (242.7%)     | 5,548.09 | 24,416,959   | N/A         | N/A             |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-10000-unix.png)

![Client costs for 4 KiB text, 10,000 rows (Collect, Sync, Unix socket)](plots/sync-wide-text-collect-10000-unix-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **15,173.64 (100.0%)** | **20,515.29 (100.0%)** | 13,749.22 | 42,964,775   | 10,047.00   | 41,862,691.00   |
| zero-postgres  | 15,246.22 (100.5%)     | 20,745.77 (101.1%)     | 13,615.65 | 42,155,903   | 20,015.00   | 41,986,376.00   |
| xitca-postgres | 36,003.36 (237.3%)     | 36,947.05 (180.1%)     | 50,698.32 | 252,252,935  | 25,852.27   | 128,843,618.92  |
| diesel         | 54,558.46 (359.6%)     | 58,775.75 (286.5%)     | 54,631.82 | 242,904,163  | N/A         | N/A             |
| libpq          | 54,661.05 (360.2%)     | 58,664.94 (286.0%)     | 54,704.94 | 241,739,031  | N/A         | N/A             |
| postgres       | 55,446.25 (365.4%)     | 59,667.40 (290.8%)     | 55,691.59 | 281,874,179  | 65,020.19   | 208,271,258.99  |
