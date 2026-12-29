# Stream (Sync, TCP)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-0-tcp.png)

![Client costs for Mixed Rows, 0 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-0-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **17.06 (100.0%)** | **17.97 (100.0%)** | 4.60     | 7,255        | 2.00        | 239.00          |
| zero-postgres  | 17.20 (100.8%)     | 18.25 (101.6%)     | 4.30     | 5,595        | 2.00        | 232.00          |
| libpq          | 17.51 (102.6%)     | 18.93 (105.3%)     | 4.68     | 6,434        | N/A         | N/A             |
| diesel         | 17.60 (103.2%)     | 22.96 (127.8%)     | 5.12     | 9,747        | N/A         | N/A             |
| postgres       | 18.62 (109.2%)     | 20.09 (111.8%)     | 6.07     | 14,386       | 10.00       | 488.00          |
| xitca-postgres | 20.29 (118.9%)     | 22.55 (125.5%)     | 7.96     | 9,488        | 3.00        | 1,712.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-1-tcp.png)

![Client costs for Mixed Rows, 1 row (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.22 (100.0%)** | 21.63 (105.9%)     | 4.85     | 9,344        | 5.00        | 552.59          |
| fast-postgres  | 18.29 (100.4%)     | **20.43 (100.0%)** | 5.17     | 9,932        | 5.97        | 731.71          |
| libpq          | 18.75 (102.9%)     | 21.49 (105.2%)     | 5.19     | 12,382       | N/A         | N/A             |
| diesel         | 19.19 (105.3%)     | 21.99 (107.7%)     | 5.64     | 16,562       | N/A         | N/A             |
| postgres       | 20.05 (110.0%)     | 22.62 (110.7%)     | 6.85     | 19,610       | 13.08       | 974.35          |
| xitca-postgres | 21.73 (119.2%)     | 25.38 (124.2%)     | 8.66     | 13,001       | 6.00        | 1,960.59        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-10-tcp.png)

![Client costs for Mixed Rows, 10 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **23.07 (100.0%)** | **26.16 (100.0%)** | 7.17     | 28,898       | 23.99       | 3,260.70        |
| zero-postgres  | 23.50 (101.9%)     | 26.95 (103.0%)     | 7.18     | 42,963       | 32.00       | 3,428.13        |
| libpq          | 25.53 (110.6%)     | 30.19 (115.4%)     | 9.38     | 65,889       | N/A         | N/A             |
| xitca-postgres | 27.52 (119.3%)     | 32.14 (122.9%)     | 11.75    | 44,694       | 33.00       | 4,188.13        |
| diesel         | 27.63 (119.8%)     | 31.01 (118.5%)     | 11.38    | 78,770       | N/A         | N/A             |
| postgres       | 28.59 (123.9%)     | 31.61 (120.8%)     | 12.59    | 67,772       | 40.88       | 5,507.49        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-100-tcp.png)

![Client costs for Mixed Rows, 100 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **63.16 (100.0%)** | **68.06 (100.0%)** | 28.48    | 221,946      | 208.49      | 25,701.99       |
| zero-postgres  | 66.91 (105.9%)     | 73.59 (108.1%)     | 35.53    | 379,345      | 302.00      | 32,284.61       |
| xitca-postgres | 72.02 (114.0%)     | 78.92 (116.0%)     | 47.16    | 366,889      | 303.86      | 32,344.69       |
| libpq          | 76.81 (121.6%)     | 87.89 (129.1%)     | 48.01    | 601,258      | N/A         | N/A             |
| diesel         | 94.85 (150.2%)     | 109.11 (160.3%)    | 66.87    | 701,237      | N/A         | N/A             |
| postgres       | 96.46 (152.7%)     | 104.84 (154.0%)    | 68.69    | 553,721      | 320.74      | 58,841.25       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-1000-tcp.png)

![Client costs for Mixed Rows, 1,000 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **406.55 (100.0%)** | **415.69 (100.0%)** | 314.30   | 3,742,529    | 3,002.00    | 320,610.70      |
| fast-postgres  | 411.31 (101.2%)     | 420.90 (101.3%)     | 245.35   | 2,117,601    | 2,006.39    | 106,257.66      |
| xitca-postgres | 419.10 (103.1%)     | 428.87 (103.2%)     | 414.30   | 3,623,268    | 3,058.33    | 581,508.44      |
| libpq          | 461.55 (113.5%)     | 483.58 (116.3%)     | 416.93   | 5,952,736    | N/A         | N/A             |
| diesel         | 659.67 (162.3%)     | 691.44 (166.3%)     | 612.39   | 6,924,667    | N/A         | N/A             |
| postgres       | 704.33 (173.2%)     | 741.63 (178.4%)     | 655.48   | 5,371,582    | 3,104.66    | 529,320.78      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-10000-tcp.png)

![Client costs for Mixed Rows, 10,000 rows (Stream, Sync, TCP)](plots/sync-mixed-rows-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,802.01 (100.0%)** | **3,847.51 (100.0%)** | 3,120.80 | 37,379,403   | 30,002.00   | 3,202,866.68    |
| fast-postgres  | 3,882.40 (102.1%)     | 3,917.19 (101.8%)     | 2,425.51 | 21,101,051   | 20,006.44   | 1,044,980.81    |
| xitca-postgres | 3,910.55 (102.9%)     | 3,985.03 (103.6%)     | 4,080.56 | 36,181,853   | 30,581.44   | 5,947,040.20    |
| libpq          | 4,259.79 (112.0%)     | 4,378.09 (113.8%)     | 4,037.78 | 59,464,421   | N/A         | N/A             |
| diesel         | 6,153.36 (161.8%)     | 6,279.57 (163.2%)     | 5,968.27 | 69,165,299   | N/A         | N/A             |
| postgres       | 6,626.81 (174.3%)     | 6,758.10 (175.6%)     | 6,428.12 | 53,476,317   | 30,910.43   | 5,096,701.35    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-1-tcp.png)

![Client costs for Double Mixed Rows, 1 row (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **19.49 (100.0%)** | **22.31 (100.0%)** | 5.46     | 11,866       | 7.66        | 1,115.55        |
| zero-postgres  | 19.62 (100.7%)     | 22.45 (100.6%)     | 5.01     | 14,365       | 7.00        | 1,090.85        |
| libpq          | 20.60 (105.7%)     | 24.20 (108.4%)     | 5.98     | 19,985       | N/A         | N/A             |
| diesel         | 21.30 (109.3%)     | 24.45 (109.6%)     | 6.64     | 24,753       | N/A         | N/A             |
| postgres       | 21.60 (110.9%)     | 26.27 (117.7%)     | 7.64     | 22,465       | 15.16       | 1,462.37        |
| xitca-postgres | 23.35 (119.8%)     | 29.16 (130.7%)     | 9.29     | 15,834       | 8.00        | 2,354.85        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-10-tcp.png)

![Client costs for Double Mixed Rows, 10 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **27.45 (100.0%)** | **31.12 (100.0%)** | 8.68     | 46,656       | 43.00       | 2,767.58        |
| zero-postgres  | 29.22 (106.4%)     | 33.13 (106.5%)     | 9.98     | 75,832       | 52.00       | 6,864.58        |
| libpq          | 33.00 (120.2%)     | 40.10 (128.9%)     | 13.62    | 117,557      | N/A         | N/A             |
| xitca-postgres | 33.11 (120.6%)     | 37.63 (120.9%)     | 14.42    | 72,486       | 53.00       | 6,832.58        |
| postgres       | 34.65 (126.2%)     | 39.08 (125.6%)     | 15.86    | 96,743       | 61.80       | 10,634.18       |
| diesel         | 35.89 (130.7%)     | 39.86 (128.1%)     | 16.56    | 136,626      | N/A         | N/A             |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-100-tcp.png)

![Client costs for Double Mixed Rows, 100 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **90.66 (100.0%)** | **96.80 (100.0%)** | 48.99    | 406,007      | 407.00      | 25,094.27       |
| zero-postgres  | 94.67 (104.4%)     | 107.36 (110.9%)    | 63.00    | 691,643      | 502.00      | 64,461.37       |
| xitca-postgres | 98.02 (108.1%)     | 106.71 (110.2%)    | 81.19    | 655,166      | 511.94      | 107,005.51      |
| libpq          | 116.80 (128.8%)    | 131.84 (136.2%)    | 86.92    | 1,095,040    | N/A         | N/A             |
| postgres       | 132.20 (145.8%)    | 146.53 (151.4%)    | 102.56   | 847,062      | 531.34      | 116,853.20      |
| diesel         | 148.50 (163.8%)    | 169.34 (174.9%)    | 120.64   | 1,257,299    | N/A         | N/A             |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-1000-tcp.png)

![Client costs for Double Mixed Rows, 1,000 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **674.14 (100.0%)** | **699.40 (100.0%)** | 580.34   | 6,847,966    | 5,002.00    | 640,896.23      |
| fast-postgres  | 690.32 (102.4%)     | 701.37 (100.3%)     | 450.14   | 3,968,564    | 4,006.48    | 211,052.66      |
| xitca-postgres | 711.21 (105.5%)     | 746.47 (106.7%)     | 748.43   | 6,498,640    | 5,114.38    | 1,169,125.45    |
| libpq          | 854.73 (126.8%)     | 898.59 (128.5%)     | 793.99   | 10,865,476   | N/A         | N/A             |
| postgres       | 1,029.61 (152.7%)   | 1,073.16 (153.4%)   | 960.63   | 8,271,277    | 5,192.66    | 1,035,011.07    |
| diesel         | 1,194.28 (177.2%)   | 1,230.32 (175.9%)   | 1,130.32 | 12,460,448   | N/A         | N/A             |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-10000-tcp.png)

![Client costs for Double Mixed Rows, 10,000 rows (Stream, Sync, TCP)](plots/sync-double-mixed-rows-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| zero-postgres  | **6,560.79 (100.0%)** | **6,674.19 (100.0%)** | 5,760.18  | 68,412,664   | 50,002.00   | 6,403,870.40    |
| fast-postgres  | 6,760.66 (103.0%)     | 6,877.20 (103.0%)     | 4,488.82  | 39,605,227   | 40,006.64   | 2,086,627.69    |
| xitca-postgres | 6,836.82 (104.2%)     | 6,896.65 (103.3%)     | 7,403.05  | 64,929,548   | 51,129.39   | 11,801,114.13   |
| libpq          | 8,031.16 (122.4%)     | 8,171.12 (122.4%)     | 7,704.09  | 108,580,179  | N/A         | N/A             |
| postgres       | 9,706.23 (147.9%)     | 9,954.77 (149.2%)     | 9,423.28  | 82,486,614   | 51,787.66   | 10,133,937.08   |
| diesel         | 11,293.99 (172.1%)    | 11,530.38 (172.8%)    | 11,040.70 | 124,506,640  | N/A         | N/A             |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Stream, Sync, TCP)](plots/sync-wide-text-stream-1-tcp.png)

![Client costs for 4 KiB text, 1 row (Stream, Sync, TCP)](plots/sync-wide-text-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **17.76 (100.0%)** | **21.18 (100.0%)** | 4.84     | 7,630        | 4.00        | 4,160.00        |
| fast-postgres  | 17.94 (101.0%)     | 21.67 (102.3%)     | 5.17     | 10,713       | 4.00        | 4,431.00        |
| diesel         | 23.62 (133.0%)     | 28.26 (133.4%)     | 8.84     | 32,025       | N/A         | N/A             |
| libpq          | 23.80 (134.0%)     | 27.76 (131.1%)     | 8.38     | 28,591       | N/A         | N/A             |
| postgres       | 25.87 (145.7%)     | 31.11 (146.9%)     | 10.99    | 41,574       | 16.00       | 12,896.00       |
| xitca-postgres | 27.60 (155.4%)     | 33.64 (158.9%)     | 12.81    | 33,277       | 5.00        | 5,696.00        |

### 10 rows

![Latency for 4 KiB text, 10 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-10-tcp.png)

![Client costs for 4 KiB text, 10 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **43.16 (100.0%)** | **47.46 (100.0%)** | 18.25    | 41,590       | 22.00       | 41,240.00       |
| fast-postgres  | 43.49 (100.8%)     | 47.74 (100.6%)     | 19.23    | 50,774       | 18.00       | 50,533.00       |
| xitca-postgres | 64.13 (148.6%)     | 81.63 (172.0%)     | 57.53    | 246,801      | 23.00       | 42,704.00       |
| libpq          | 64.62 (149.7%)     | 82.67 (174.2%)     | 46.64    | 244,376      | N/A         | N/A             |
| diesel         | 65.71 (152.3%)     | 82.17 (173.1%)     | 47.03    | 250,364      | N/A         | N/A             |
| postgres       | 73.34 (169.9%)     | 92.17 (194.2%)     | 55.84    | 281,751      | 67.90       | 124,509.11      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-100-tcp.png)

![Client costs for 4 KiB text, 100 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-100-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **333.99 (100.0%)** | **349.56 (100.0%)** | 151.21   | 414,193      | 108.00      | 419,173.00      |
| zero-postgres  | 336.71 (100.8%)     | 441.73 (126.4%)     | 150.31   | 387,401      | 202.00      | 412,040.00      |
| xitca-postgres | 390.24 (116.8%)     | 501.52 (143.5%)     | 711.09   | 2,549,233    | 277.71      | 1,297,521.05    |
| libpq          | 464.27 (139.0%)     | 516.35 (147.7%)     | 411.43   | 2,513,874    | N/A         | N/A             |
| diesel         | 472.92 (141.6%)     | 541.24 (154.8%)     | 418.47   | 2,544,536    | N/A         | N/A             |
| postgres       | 553.79 (165.8%)     | 613.91 (175.6%)     | 491.55   | 2,781,671    | 603.50      | 1,241,105.91    |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-1000-tcp.png)

![Client costs for 4 KiB text, 1,000 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **3,244.82 (100.0%)** | 4,363.08 (101.7%)     | 1,469.13 | 4,002,900    | 1,010.00    | 4,113,787.00    |
| zero-postgres  | 3,274.12 (100.9%)     | 4,352.84 (101.4%)     | 1,449.68 | 3,829,245    | 2,002.00    | 4,120,040.00    |
| xitca-postgres | 3,493.76 (107.7%)     | 4,307.61 (100.4%)     | 5,049.30 | 25,361,729   | 2,875.69    | 12,845,694.58   |
| libpq          | 4,056.98 (125.0%)     | **4,291.18 (100.0%)** | 3,810.37 | 24,918,447   | N/A         | N/A             |
| diesel         | 4,108.95 (126.6%)     | 4,546.02 (105.9%)     | 3,846.99 | 25,196,419   | N/A         | N/A             |
| postgres       | 4,659.64 (143.6%)     | 4,895.46 (114.1%)     | 4,395.60 | 27,521,613   | 5,980.52    | 12,407,663.27   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-10000-tcp.png)

![Client costs for 4 KiB text, 10,000 rows (Stream, Sync, TCP)](plots/sync-wide-text-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **31,148.50 (100.0%)** | 36,497.50 (100.0%)     | 14,106.89 | 39,889,356   | 10,034.06   | 41,076,587.73   |
| zero-postgres  | 31,187.15 (100.1%)     | **36,491.26 (100.0%)** | 13,919.50 | 38,244,270   | 20,002.00   | 41,200,040.00   |
| xitca-postgres | 34,193.62 (109.8%)     | 37,946.91 (104.0%)     | 50,124.38 | 252,761,555  | 28,449.62   | 127,902,890.15  |
| libpq          | 39,185.46 (125.8%)     | 40,473.56 (110.9%)     | 37,216.88 | 248,982,216  | N/A         | N/A             |
| diesel         | 39,364.47 (126.4%)     | 40,753.11 (111.7%)     | 37,418.48 | 251,730,483  | N/A         | N/A             |
| postgres       | 44,995.70 (144.5%)     | 46,320.88 (126.9%)     | 43,043.40 | 274,937,263  | 59,745.37   | 124,073,086.21  |
