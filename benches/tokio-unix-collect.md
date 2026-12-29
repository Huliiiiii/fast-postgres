# Collect (Tokio, Unix socket)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-0-unix.png)

![Client costs for Mixed Rows, 0 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-0-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **12.17 (100.0%)** | **13.09 (100.0%)** | 5.87     | 11,589       | 2.00        | 232.00          |
| xitca-postgres | 12.27 (100.8%)     | 13.83 (105.7%)     | 6.36     | 11,455       | 3.01        | 1,794.11        |
| fast-postgres  | 12.33 (101.3%)     | 13.44 (102.7%)     | 11.40    | 14,711       | 2.00        | 239.00          |
| SQLx (Tokio)   | 12.50 (102.7%)     | 13.74 (105.0%)     | 9.93     | 14,641       | 12.00       | 3,104.00        |
| tokio-postgres | 12.59 (103.4%)     | 15.11 (115.5%)     | 12.59    | 12,952       | 9.00        | 456.00          |
| diesel-async   | 12.95 (106.4%)     | 14.36 (109.7%)     | 11.79    | 18,743       | 20.00       | 3,671.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-1-unix.png)

![Client costs for Mixed Rows, 1 row (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **13.37 (100.0%)** | **14.71 (100.0%)** | 11.90    | 15,935       | 6.00        | 968.59          |
| fast-postgres  | 13.45 (100.6%)     | 14.87 (101.1%)     | 13.17    | 17,515       | 6.97        | 1,147.71        |
| xitca-postgres | 13.57 (101.6%)     | 14.86 (101.0%)     | 17.18    | 15,035       | 6.00        | 2,232.59        |
| tokio-postgres | 13.79 (103.2%)     | 15.20 (103.3%)     | 10.43    | 16,871       | 14.08       | 1,334.38        |
| SQLx (Tokio)   | 14.21 (106.3%)     | 17.13 (116.5%)     | 14.48    | 20,021       | 16.10       | 4,144.19        |
| diesel-async   | 14.32 (107.1%)     | 15.70 (106.7%)     | 15.94    | 23,010       | 24.08       | 4,573.38        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-10-unix.png)

![Client costs for Mixed Rows, 10 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **18.02 (100.0%)** | 20.90 (103.6%)     | 12.50    | 35,813       | 26.99       | 6,172.70        |
| zero-postgres  | 18.70 (103.8%)     | **20.17 (100.0%)** | 12.55    | 53,363       | 35.00       | 6,340.13        |
| xitca-postgres | 19.72 (109.4%)     | 22.34 (110.8%)     | 10.57    | 46,493       | 26.00       | 5,660.13        |
| tokio-postgres | 20.15 (111.8%)     | 21.82 (108.2%)     | 19.01    | 51,376       | 44.06       | 10,006.05       |
| diesel-async   | 22.15 (122.9%)     | 25.02 (124.0%)     | 15.97    | 61,853       | 53.88       | 11,602.49       |
| SQLx (Tokio)   | 23.30 (129.3%)     | 27.03 (134.0%)     | 18.51    | 68,237       | 45.52       | 10,272.50       |

### 100 rows

![Latency for Mixed Rows, 100 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-100-unix.png)

![Client costs for Mixed Rows, 100 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **51.76 (100.0%)** | **57.28 (100.0%)** | 30.07    | 223,647      | 214.49      | 51,909.99       |
| zero-postgres  | 55.03 (106.3%)     | 64.70 (113.0%)     | 37.41    | 424,185      | 308.00      | 58,492.61       |
| xitca-postgres | 63.12 (121.9%)     | 70.33 (122.8%)     | 44.72    | 360,947      | 210.41      | 48,783.87       |
| tokio-postgres | 70.86 (136.9%)     | 78.42 (136.9%)     | 48.25    | 394,376      | 330.01      | 110,026.06      |
| diesel-async   | 80.87 (156.2%)     | 93.81 (163.8%)     | 62.79    | 451,578      | 336.54      | 88,215.30       |
| SQLx (Tokio)   | 98.94 (191.1%)     | 112.68 (196.7%)    | 81.09    | 546,892      | 321.00      | 74,117.30       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-1000-unix.png)

![Client costs for Mixed Rows, 1,000 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **325.06 (100.0%)** | 354.43 (101.2%)     | 309.95   | 4,106,778    | 3,011.00    | 533,186.70      |
| fast-postgres  | 342.56 (105.4%)     | **350.18 (100.0%)** | 234.32   | 2,063,184    | 2,017.89    | 331,432.87      |
| xitca-postgres | 388.90 (119.6%)     | 435.09 (124.2%)     | 381.40   | 3,480,008    | 2,033.56    | 679,061.30      |
| diesel-async   | 536.01 (164.9%)     | 564.76 (161.3%)     | 617.36   | 4,373,643    | 3,119.77    | 737,214.15      |
| tokio-postgres | 543.06 (167.1%)     | 574.41 (164.0%)     | 431.63   | 3,890,815    | 3,170.56    | 1,106,826.57    |
| SQLx (Tokio)   | 738.97 (227.3%)     | 776.56 (221.8%)     | 723.85   | 5,285,940    | 3,024.31    | 455,054.78      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-10000-unix.png)

![Client costs for Mixed Rows, 10,000 rows (Collect, Tokio, Unix socket)](plots/mixed-rows-collect-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,025.85 (100.0%)** | **3,120.89 (100.0%)** | 3,118.47 | 41,224,096   | 30,015.00   | 6,610,322.68    |
| fast-postgres  | 3,224.46 (106.6%)     | 3,244.11 (103.9%)     | 2,341.61 | 20,734,830   | 20,025.72   | 4,487,339.87    |
| xitca-postgres | 3,518.67 (116.3%)     | 3,749.82 (120.2%)     | 3,623.83 | 34,581,370   | 20,072.81   | 8,624,216.53    |
| diesel-async   | 4,924.12 (162.7%)     | 5,095.79 (163.3%)     | 6,398.75 | 43,999,598   | 30,921.36   | 8,466,831.53    |
| tokio-postgres | 5,260.57 (173.9%)     | 5,575.06 (178.6%)     | 4,533.00 | 39,107,097   | 31,548.49   | 11,995,470.88   |
| SQLx (Tokio)   | 7,176.58 (237.2%)     | 7,834.74 (251.0%)     | 7,267.81 | 53,128,459   | 30,031.31   | 5,584,561.40    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-1-unix.png)

![Client costs for Double Mixed Rows, 1 row (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **14.57 (100.0%)** | 17.12 (104.8%)     | 40.94    | 19,443       | 8.66        | 1,915.55        |
| zero-postgres  | 15.01 (103.0%)     | 16.55 (101.3%)     | 8.53     | 20,951       | 8.00        | 1,890.85        |
| xitca-postgres | 15.08 (103.5%)     | **16.34 (100.0%)** | 15.72    | 17,894       | 8.00        | 2,866.85        |
| tokio-postgres | 15.24 (104.6%)     | 16.47 (100.8%)     | 14.12    | 19,795       | 16.16       | 1,918.37        |
| SQLx (Tokio)   | 15.70 (107.8%)     | 16.64 (101.8%)     | 14.82    | 23,879       | 18.16       | 5,373.41        |
| diesel-async   | 15.96 (109.6%)     | 17.51 (107.2%)     | 10.11    | 26,511       | 26.16       | 5,837.37        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-10-unix.png)

![Client costs for Double Mixed Rows, 10 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **22.06 (100.0%)** | **24.38 (100.0%)** | 10.38    | 52,951       | 46.00       | 8,367.58        |
| zero-postgres  | 24.83 (112.6%)     | 26.01 (106.7%)     | 12.09    | 86,487       | 55.00       | 12,464.58       |
| xitca-postgres | 25.28 (114.6%)     | 27.38 (112.3%)     | 13.10    | 74,368       | 46.00       | 9,552.58        |
| tokio-postgres | 25.65 (116.3%)     | 27.29 (112.0%)     | 13.43    | 80,271       | 65.22       | 18,058.82       |
| diesel-async   | 28.73 (130.3%)     | 32.16 (131.9%)     | 17.07    | 95,668       | 74.80       | 19,809.18       |
| SQLx (Tokio)   | 30.87 (139.9%)     | 33.04 (135.6%)     | 18.78    | 105,173      | 66.02       | 17,542.90       |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-100-unix.png)

![Client costs for Double Mixed Rows, 100 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **75.09 (100.0%)** | **81.43 (100.0%)** | 50.18    | 410,029      | 413.59      | 77,870.85       |
| zero-postgres  | 81.30 (108.3%)     | 91.51 (112.4%)     | 64.34    | 737,537      | 508.00      | 114,861.37      |
| xitca-postgres | 93.01 (123.9%)     | 107.59 (132.1%)    | 75.65    | 650,259      | 415.50      | 122,802.86      |
| tokio-postgres | 114.26 (152.2%)    | 126.83 (155.7%)    | 81.28    | 696,009      | 545.21      | 205,403.73      |
| diesel-async   | 120.74 (160.8%)    | 133.43 (163.9%)    | 103.76   | 794,294      | 545.92      | 170,408.45      |
| SQLx (Tokio)   | 145.80 (194.2%)    | 159.70 (196.1%)    | 128.16   | 912,676      | 521.06      | 121,164.33      |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-1000-unix.png)

![Client costs for Double Mixed Rows, 1,000 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **569.93 (100.0%)** | **577.39 (100.0%)** | 437.65   | 3,922,542    | 4,017.13    | 626,546.33      |
| zero-postgres  | 582.61 (102.2%)     | 623.81 (108.0%)     | 576.08   | 7,210,361    | 5,011.00    | 1,049,696.23    |
| xitca-postgres | 654.60 (114.9%)     | 687.89 (119.1%)     | 644.93   | 6,319,694    | 4,042.94    | 1,377,193.60    |
| diesel-async   | 906.63 (159.1%)     | 941.69 (163.1%)     | 1,125.58 | 7,857,752    | 5,206.14    | 1,432,689.32    |
| tokio-postgres | 978.49 (171.7%)     | 1,007.89 (174.6%)   | 766.91   | 6,983,625    | 5,315.90    | 2,039,035.27    |
| SQLx (Tokio)   | 1,210.35 (212.4%)   | 1,275.71 (220.9%)   | 1,201.60 | 8,945,362    | 5,024.54    | 865,539.14      |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-10000-unix.png)

![Client costs for Double Mixed Rows, 10,000 rows (Collect, Tokio, Unix socket)](plots/double-mixed-rows-collect-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **5,523.93 (100.0%)** | **5,675.19 (100.0%)** | 4,420.40  | 39,589,304   | 40,046.29   | 8,762,034.43    |
| zero-postgres  | 5,724.14 (103.6%)     | 5,911.11 (104.2%)     | 6,253.84  | 72,810,915   | 50,015.00   | 12,956,670.40   |
| xitca-postgres | 6,190.16 (112.1%)     | 6,430.84 (113.3%)     | 6,314.42  | 62,720,103   | 40,108.15   | 17,049,812.64   |
| diesel-async   | 8,598.02 (155.7%)     | 8,821.83 (155.4%)     | 11,364.47 | 79,181,930   | 51,789.78   | 16,613,504.39   |
| tokio-postgres | 9,677.82 (175.2%)     | 9,857.53 (173.7%)     | 7,663.28  | 69,907,028   | 53,014.94   | 21,359,539.36   |
| SQLx (Tokio)   | 11,799.87 (213.6%)    | 12,022.16 (211.8%)    | 11,897.54 | 89,780,500   | 50,032.02   | 10,856,712.03   |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Collect, Tokio, Unix socket)](plots/wide-text-collect-1-unix.png)

![Client costs for 4 KiB text, 1 row (Collect, Tokio, Unix socket)](plots/wide-text-collect-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **13.24 (100.0%)** | **14.81 (100.0%)** | 6.77     | 14,242       | 5.00        | 4,256.00        |
| fast-postgres  | 13.53 (102.2%)     | 15.81 (106.8%)     | 7.32     | 18,451       | 5.00        | 4,527.00        |
| xitca-postgres | 20.33 (153.5%)     | 23.03 (155.5%)     | 11.21    | 35,404       | 5.00        | 5,776.00        |
| tokio-postgres | 20.45 (154.4%)     | 22.41 (151.4%)     | 11.36    | 38,734       | 16.00       | 13,152.00       |
| SQLx (Tokio)   | 20.45 (154.4%)     | 23.12 (156.2%)     | 11.77    | 40,072       | 17.00       | 15,220.00       |
| diesel-async   | 20.94 (158.1%)     | 22.94 (154.9%)     | 11.94    | 44,406       | 27.00       | 15,863.00       |

### 10 rows

![Latency for 4 KiB text, 10 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-10-unix.png)

![Client costs for 4 KiB text, 10 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **24.36 (100.0%)** | **29.49 (100.0%)** | 18.09    | 53,283       | 25.00       | 41,912.00       |
| fast-postgres  | 26.10 (107.2%)     | 31.21 (105.8%)     | 20.19    | 63,688       | 28.51       | 99,490.54       |
| xitca-postgres | 59.85 (245.7%)     | 81.52 (276.5%)     | 52.98    | 242,610      | 16.00       | 43,216.00       |
| SQLx (Tokio)   | 61.20 (251.3%)     | 82.13 (278.6%)     | 54.36    | 258,532      | 38.61       | 66,054.04       |
| diesel-async   | 66.27 (272.1%)     | 88.53 (300.2%)     | 74.88    | 291,539      | 79.16       | 128,048.71      |
| tokio-postgres | 69.53 (285.5%)     | 92.20 (312.7%)     | 66.46    | 284,685      | 76.00       | 200,200.03      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-100-unix.png)

![Client costs for 4 KiB text, 100 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-100-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **162.58 (100.0%)** | **175.13 (100.0%)** | 148.13   | 584,202      | 163.91      | 734,523.74      |
| zero-postgres  | 162.62 (100.0%)     | 176.33 (100.7%)     | 140.73   | 519,960      | 208.00      | 418,088.00      |
| xitca-postgres | 476.70 (293.2%)     | 542.70 (309.9%)     | 463.36   | 2,473,831    | 116.16      | 1,137,239.55    |
| SQLx (Tokio)   | 488.95 (300.7%)     | 547.10 (312.4%)     | 474.25   | 2,580,268    | 221.65      | 443,822.12      |
| diesel-async   | 505.91 (311.2%)     | 560.56 (320.1%)     | 724.77   | 2,947,948    | 588.34      | 1,249,630.56    |
| tokio-postgres | 571.91 (351.8%)     | 640.40 (365.7%)     | 627.37   | 2,899,657    | 664.00      | 2,069,608.03    |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-1000-unix.png)

![Client costs for 4 KiB text, 1,000 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-1000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **1,625.64 (100.0%)** | **2,785.31 (100.0%)** | 1,471.37 | 5,380,127    | 2,011.00    | 4,169,096.00    |
| fast-postgres  | 1,627.41 (100.1%)     | 2,787.22 (100.1%)     | 1,542.86 | 5,943,256    | 1,367.71    | 6,315,989.54    |
| xitca-postgres | 4,412.55 (271.4%)     | 4,763.76 (171.0%)     | 4,419.22 | 24,519,132   | 1,089.87    | 13,795,560.16   |
| SQLx (Tokio)   | 4,592.45 (282.5%)     | 4,858.70 (174.4%)     | 4,573.58 | 25,468,319   | 2,025.39    | 4,194,208.95    |
| diesel-async   | 4,859.43 (298.9%)     | 5,161.01 (185.3%)     | 7,118.18 | 29,111,296   | 5,636.46    | 12,454,537.25   |
| tokio-postgres | 5,603.24 (344.7%)     | 6,589.80 (236.6%)     | 6,102.19 | 28,932,876   | 6,516.08    | 20,731,417.39   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-10000-unix.png)

![Client costs for 4 KiB text, 10,000 rows (Collect, Tokio, Unix socket)](plots/wide-text-collect-10000-unix-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **14,968.43 (100.0%)** | **20,447.13 (100.0%)** | 15,275.52 | 54,273,869   | 16,232.13   | 80,028,534.59   |
| zero-postgres  | 14,978.48 (100.1%)     | 24,676.15 (120.7%)     | 15,315.07 | 50,306,234   | 20,015.00   | 41,986,376.00   |
| xitca-postgres | 45,619.71 (304.8%)     | 47,606.76 (232.8%)     | 45,679.51 | 244,497,421  | 10,770.71   | 139,021,425.53  |
| SQLx (Tokio)   | 47,395.70 (316.6%)     | 51,509.89 (251.9%)     | 47,693.40 | 254,275,265  | 20,032.72   | 41,931,457.87   |
| diesel-async   | 50,806.89 (339.4%)     | 54,180.47 (265.0%)     | 68,660.83 | 287,339,632  | 55,670.18   | 124,807,880.72  |
| tokio-postgres | 61,014.95 (407.6%)     | 128,975.91 (630.8%)    | 73,500.51 | 288,214,962  | 65,021.87   | 208,271,286.19  |
