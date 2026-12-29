# Collect (Sync, TCP)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-0-tcp.png)

![Client costs for Mixed Rows, 0 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-0-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **17.10 (100.0%)** | **18.38 (100.0%)** | 4.33     | 5,652        | 2.00        | 232.00          |
| fast-postgres  | 17.16 (100.4%)     | 19.99 (108.7%)     | 4.84     | 7,207        | 2.00        | 239.00          |
| libpq          | 17.48 (102.2%)     | 20.07 (109.2%)     | 4.69     | 6,720        | N/A         | N/A             |
| diesel         | 17.71 (103.6%)     | 18.62 (101.3%)     | 4.84     | 9,846        | N/A         | N/A             |
| postgres       | 18.42 (107.7%)     | 20.08 (109.2%)     | 5.98     | 13,002       | 9.00        | 456.00          |
| xitca-postgres | 20.60 (120.4%)     | 26.79 (145.7%)     | 8.33     | 9,538        | 3.00        | 1,712.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-1-tcp.png)

![Client costs for Mixed Rows, 1 row (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.27 (100.0%)** | 20.78 (102.3%)     | 4.80     | 9,634        | 6.00        | 968.59          |
| fast-postgres  | 18.27 (100.0%)     | **20.31 (100.0%)** | 5.15     | 10,078       | 6.97        | 1,147.71        |
| libpq          | 18.68 (102.2%)     | 22.33 (110.0%)     | 5.24     | 10,968       | N/A         | N/A             |
| diesel         | 19.19 (105.0%)     | 22.62 (111.4%)     | 5.73     | 15,040       | N/A         | N/A             |
| postgres       | 19.62 (107.3%)     | 22.68 (111.7%)     | 6.73     | 16,928       | 14.08       | 1,334.35        |
| xitca-postgres | 21.64 (118.4%)     | 26.99 (132.9%)     | 8.85     | 13,232       | 7.00        | 2,376.59        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-10-tcp.png)

![Client costs for Mixed Rows, 10 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **22.89 (100.0%)** | **26.65 (100.0%)** | 7.25     | 29,117       | 26.99       | 6,172.70        |
| zero-postgres  | 23.42 (102.3%)     | 26.76 (100.4%)     | 7.30     | 44,161       | 35.00       | 6,340.13        |
| libpq          | 24.28 (106.1%)     | 27.27 (102.3%)     | 8.00     | 48,048       | N/A         | N/A             |
| postgres       | 26.16 (114.3%)     | 29.78 (111.7%)     | 10.31    | 51,337       | 44.06       | 10,006.05       |
| diesel         | 26.39 (115.3%)     | 29.99 (112.5%)     | 10.25    | 61,026       | N/A         | N/A             |
| xitca-postgres | 27.73 (121.1%)     | 32.45 (121.8%)     | 11.89    | 45,794       | 36.00       | 7,100.13        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-100-tcp.png)

![Client costs for Mixed Rows, 100 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **62.16 (100.0%)** | **68.03 (100.0%)** | 27.62    | 217,623      | 214.49      | 51,909.99       |
| zero-postgres  | 65.91 (106.0%)     | 73.48 (108.0%)     | 35.31    | 384,338      | 308.00      | 58,492.61       |
| xitca-postgres | 71.80 (115.5%)     | 82.41 (121.1%)     | 47.75    | 371,081      | 309.00      | 52,772.61       |
| libpq          | 76.84 (123.6%)     | 85.69 (126.0%)     | 37.09    | 418,350      | N/A         | N/A             |
| postgres       | 83.42 (134.2%)     | 90.77 (133.4%)     | 47.87    | 393,606      | 330.31      | 111,083.12      |
| diesel         | 96.67 (155.5%)     | 109.17 (160.5%)    | 57.42    | 517,358      | N/A         | N/A             |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-1000-tcp.png)

![Client costs for Mixed Rows, 1,000 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **409.85 (100.0%)** | 419.86 (100.2%)     | 309.95   | 3,765,890    | 3,011.00    | 533,186.70      |
| fast-postgres  | 410.83 (100.2%)     | **419.12 (100.0%)** | 230.22   | 2,048,811    | 2,015.39    | 318,833.66      |
| xitca-postgres | 418.63 (102.1%)     | 427.80 (102.1%)     | 412.23   | 3,642,528    | 3,067.34    | 794,678.03      |
| postgres       | 621.60 (151.7%)     | 643.37 (153.5%)     | 428.29   | 3,888,449    | 3,171.25    | 1,109,611.99    |
| libpq          | 628.72 (153.4%)     | 661.17 (157.8%)     | 392.08   | 4,124,192    | N/A         | N/A             |
| diesel         | 821.90 (200.5%)     | 861.63 (205.6%)     | 587.70   | 5,070,162    | N/A         | N/A             |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-10000-tcp.png)

![Client costs for Mixed Rows, 10,000 rows (Collect, Sync, TCP)](plots/sync-mixed-rows-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,813.84 (100.0%)** | **3,851.68 (100.0%)** | 3,091.51 | 37,807,091   | 30,015.00   | 6,610,322.68    |
| fast-postgres  | 3,882.84 (101.8%)     | 3,920.76 (101.8%)     | 2,274.78 | 20,602,381   | 20,019.44   | 4,452,436.81    |
| xitca-postgres | 3,911.69 (102.6%)     | 3,993.84 (103.7%)     | 4,090.99 | 36,556,808   | 30,594.59   | 9,352,806.53    |
| libpq          | 5,926.50 (155.4%)     | 6,070.58 (157.6%)     | 3,839.01 | 41,344,161   | N/A         | N/A             |
| postgres       | 6,037.92 (158.3%)     | 6,106.47 (158.5%)     | 4,221.89 | 38,975,055   | 31,552.24   | 12,009,552.93   |
| diesel         | 7,887.14 (206.8%)     | 7,998.82 (207.7%)     | 5,809.86 | 50,800,304   | N/A         | N/A             |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-1-tcp.png)

![Client costs for Double Mixed Rows, 1 row (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **19.56 (100.0%)** | 24.02 (105.5%)     | 5.73     | 12,041       | 8.66        | 1,915.55        |
| zero-postgres  | 19.78 (101.1%)     | **22.76 (100.0%)** | 5.18     | 14,695       | 8.00        | 1,890.85        |
| libpq          | 20.36 (104.1%)     | 23.61 (103.7%)     | 5.75     | 17,709       | N/A         | N/A             |
| postgres       | 21.09 (107.8%)     | 24.05 (105.6%)     | 6.99     | 19,821       | 16.16       | 1,918.37        |
| diesel         | 21.23 (108.6%)     | 24.34 (106.9%)     | 6.41     | 22,420       | N/A         | N/A             |
| xitca-postgres | 23.30 (119.2%)     | 27.87 (122.4%)     | 9.25     | 16,118       | 9.00        | 3,154.85        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-10-tcp.png)

![Client costs for Double Mixed Rows, 10 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **27.41 (100.0%)** | **32.03 (100.0%)** | 8.72     | 47,079       | 46.00       | 8,367.58        |
| zero-postgres  | 28.98 (105.7%)     | 32.85 (102.6%)     | 9.93     | 77,301       | 55.00       | 12,464.58       |
| libpq          | 30.31 (110.6%)     | 34.10 (106.5%)     | 11.07    | 91,429       | N/A         | N/A             |
| postgres       | 31.66 (115.5%)     | 35.70 (111.4%)     | 12.98    | 80,225       | 65.22       | 18,058.82       |
| xitca-postgres | 33.28 (121.4%)     | 40.45 (126.3%)     | 14.75    | 73,871       | 56.00       | 12,432.58       |
| diesel         | 34.38 (125.5%)     | 39.35 (122.9%)     | 15.51    | 111,102      | N/A         | N/A             |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-100-tcp.png)

![Client costs for Double Mixed Rows, 100 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **89.91 (100.0%)** | **97.44 (100.0%)** | 47.70    | 401,888      | 413.00      | 75,494.27       |
| zero-postgres  | 93.36 (103.8%)     | 102.63 (105.3%)    | 62.01    | 697,439      | 508.00      | 114,861.37      |
| xitca-postgres | 97.22 (108.1%)     | 108.39 (111.2%)    | 81.92    | 661,510      | 517.76      | 157,188.63      |
| libpq          | 126.43 (140.6%)    | 135.37 (138.9%)    | 71.44    | 828,960      | N/A         | N/A             |
| postgres       | 129.66 (144.2%)    | 142.40 (146.1%)    | 80.02    | 697,060      | 545.49      | 206,474.24      |
| diesel         | 164.27 (182.7%)    | 176.87 (181.5%)    | 108.97   | 992,732      | N/A         | N/A             |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-1000-tcp.png)

![Client costs for Double Mixed Rows, 1,000 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **677.72 (100.0%)** | **695.87 (100.0%)** | 576.35   | 6,872,669    | 5,011.00    | 1,049,696.23    |
| fast-postgres  | 693.66 (102.4%)     | 706.83 (101.6%)     | 431.00   | 3,895,841    | 4,015.48    | 619,852.66      |
| xitca-postgres | 710.47 (104.8%)     | 721.75 (103.7%)     | 748.10   | 6,520,478    | 5,123.21    | 1,577,999.28    |
| postgres       | 1,105.90 (163.2%)   | 1,136.30 (163.3%)   | 740.65   | 6,940,076    | 5,316.84    | 2,042,412.31    |
| libpq          | 1,198.73 (176.9%)   | 1,244.03 (178.8%)   | 850.45   | 8,224,220    | N/A         | N/A             |
| diesel         | 1,551.18 (228.9%)   | 1,620.84 (232.9%)   | 1,213.85 | 9,815,636    | N/A         | N/A             |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-10000-tcp.png)

![Client costs for Double Mixed Rows, 10,000 rows (Collect, Sync, TCP)](plots/sync-double-mixed-rows-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| zero-postgres  | **6,585.83 (100.0%)** | **6,709.99 (100.0%)** | 5,773.48  | 69,155,027   | 50,015.00   | 12,956,670.40   |
| fast-postgres  | 6,738.05 (102.3%)     | 6,831.67 (101.8%)     | 4,261.52  | 39,358,752   | 40,019.64   | 8,639,427.69    |
| xitca-postgres | 6,811.98 (103.4%)     | 6,869.66 (102.4%)     | 7,477.44  | 65,626,998   | 51,139.37   | 18,355,732.24   |
| postgres       | 10,910.10 (165.7%)    | 11,041.08 (164.5%)    | 7,382.21  | 69,803,883   | 53,018.15   | 21,370,045.69   |
| libpq          | 11,058.65 (167.9%)    | 11,379.02 (169.6%)    | 7,829.29  | 82,488,472   | N/A         | N/A             |
| diesel         | 14,737.81 (223.8%)    | 15,009.00 (223.7%)    | 11,667.71 | 98,421,136   | N/A         | N/A             |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Collect, Sync, TCP)](plots/sync-wide-text-collect-1-tcp.png)

![Client costs for 4 KiB text, 1 row (Collect, Sync, TCP)](plots/sync-wide-text-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **17.82 (100.0%)** | 21.67 (101.1%)     | 4.92     | 8,002        | 5.00        | 4,256.00        |
| fast-postgres  | 17.86 (100.2%)     | **21.43 (100.0%)** | 5.11     | 10,942       | 5.00        | 4,527.00        |
| libpq          | 23.71 (133.1%)     | 28.30 (132.1%)     | 8.35     | 27,929       | N/A         | N/A             |
| diesel         | 24.33 (136.5%)     | 28.68 (133.8%)     | 8.88     | 31,370       | N/A         | N/A             |
| postgres       | 25.25 (141.6%)     | 29.57 (138.0%)     | 10.32    | 38,760       | 16.00       | 13,152.00       |
| xitca-postgres | 27.64 (155.1%)     | 33.03 (154.1%)     | 12.58    | 33,610       | 6.00        | 5,792.00        |

### 10 rows

![Latency for 4 KiB text, 10 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-10-tcp.png)

![Client costs for 4 KiB text, 10 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **43.48 (100.0%)** | **47.67 (100.0%)** | 18.32    | 42,081       | 25.00       | 41,912.00       |
| fast-postgres  | 44.48 (102.3%)     | 48.81 (102.4%)     | 19.68    | 50,384       | 21.00       | 51,205.00       |
| xitca-postgres | 62.27 (143.2%)     | 80.55 (169.0%)     | 57.04    | 247,449      | 26.00       | 43,376.00       |
| diesel         | 77.67 (178.6%)     | 95.25 (199.8%)     | 51.30    | 238,585      | N/A         | N/A             |
| libpq          | 78.48 (180.5%)     | 107.18 (224.8%)    | 51.62    | 233,610      | N/A         | N/A             |
| postgres       | 80.24 (184.5%)     | 100.01 (209.8%)    | 58.26    | 281,378      | 76.00       | 200,200.00      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-100-tcp.png)

![Client costs for 4 KiB text, 100 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-100-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **331.12 (100.0%)** | 347.39 (100.7%)     | 152.26   | 425,309      | 208.00      | 418,088.00      |
| fast-postgres  | 331.30 (100.1%)     | **345.14 (100.0%)** | 153.84   | 444,397      | 114.00      | 425,221.00      |
| xitca-postgres | 390.18 (117.8%)     | 444.60 (128.8%)     | 519.13   | 2,586,102    | 283.08      | 1,302,875.85    |
| postgres       | 659.90 (199.3%)     | 716.60 (207.6%)     | 548.20   | 2,905,963    | 664.00      | 2,069,608.00    |
| diesel         | 770.90 (232.8%)     | 834.72 (241.9%)     | 610.39   | 2,476,305    | N/A         | N/A             |
| libpq          | 782.74 (236.4%)     | 865.84 (250.9%)     | 622.35   | 2,458,085    | N/A         | N/A             |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-1000-tcp.png)

![Client costs for 4 KiB text, 1,000 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,243.12 (100.0%)** | 4,389.68 (102.4%)     | 1,506.40 | 4,226,962    | 2,011.00    | 4,169,096.00    |
| fast-postgres  | 3,246.15 (100.1%)     | 4,381.46 (102.2%)     | 1,493.86 | 4,322,289    | 1,019.00    | 4,162,843.00    |
| xitca-postgres | 3,539.21 (109.1%)     | **4,286.79 (100.0%)** | 5,084.71 | 25,779,712   | 2,892.79    | 12,902,800.77   |
| postgres       | 6,564.55 (202.4%)     | 7,653.33 (178.5%)     | 5,424.14 | 28,977,036   | 6,516.00    | 20,731,416.03   |
| libpq          | 7,230.35 (222.9%)     | 8,394.75 (195.8%)     | 5,802.50 | 24,318,928   | N/A         | N/A             |
| diesel         | 7,319.62 (225.7%)     | 8,445.13 (197.0%)     | 5,863.11 | 24,459,590   | N/A         | N/A             |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-10000-tcp.png)

![Client costs for 4 KiB text, 10,000 rows (Collect, Sync, TCP)](plots/sync-wide-text-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **31,234.80 (100.0%)** | **36,779.94 (100.0%)** | 15,871.54 | 42,962,503   | 10,047.00   | 41,862,691.00   |
| zero-postgres  | 31,354.42 (100.4%)     | 36,813.85 (100.1%)     | 15,861.27 | 42,132,106   | 20,015.00   | 41,986,376.00   |
| xitca-postgres | 35,915.60 (115.0%)     | 39,385.22 (107.1%)     | 52,419.25 | 256,053,011  | 28,227.27   | 128,649,786.23  |
| libpq          | 67,060.02 (214.7%)     | 74,928.16 (203.7%)     | 56,051.64 | 242,163,232  | N/A         | N/A             |
| diesel         | 67,111.99 (214.9%)     | 73,277.56 (199.2%)     | 55,607.64 | 243,328,910  | N/A         | N/A             |
| postgres       | 67,548.35 (216.3%)     | 73,194.30 (199.0%)     | 58,983.11 | 288,073,579  | 65,009.55   | 208,271,088.83  |
