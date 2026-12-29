# Collect (Tokio, TCP)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-0-tcp.png)

![Client costs for Mixed Rows, 0 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-0-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **17.74 (100.0%)** | 19.29 (101.6%)     | 5.62     | 13,837       | 2.00        | 239.00          |
| zero-postgres  | 17.79 (100.3%)     | 19.39 (102.1%)     | 5.11     | 10,697       | 2.00        | 232.00          |
| xitca-postgres | 17.81 (100.4%)     | 19.38 (102.1%)     | 5.48     | 10,561       | 3.00        | 1,712.00        |
| tokio-postgres | 18.00 (101.5%)     | **18.99 (100.0%)** | 5.52     | 12,163       | 9.00        | 456.00          |
| SQLx (Tokio)   | 18.14 (102.2%)     | 19.56 (103.0%)     | 6.08     | 13,975       | 12.04       | 3,268.64        |
| diesel-async   | 18.70 (105.4%)     | 19.83 (104.4%)     | 6.30     | 18,009       | 20.00       | 3,671.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Collect, Tokio, TCP)](plots/mixed-rows-collect-1-tcp.png)

![Client costs for Mixed Rows, 1 row (Collect, Tokio, TCP)](plots/mixed-rows-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.95 (100.0%)** | 22.16 (108.0%)     | 5.62     | 15,055       | 6.00        | 968.59          |
| fast-postgres  | 19.05 (100.5%)     | **20.53 (100.0%)** | 6.14     | 16,706       | 6.97        | 1,147.71        |
| xitca-postgres | 19.24 (101.5%)     | 20.76 (101.1%)     | 6.12     | 14,210       | 6.00        | 2,232.59        |
| tokio-postgres | 19.47 (102.7%)     | 21.13 (102.9%)     | 6.37     | 16,136       | 14.08       | 1,334.35        |
| SQLx (Tokio)   | 19.59 (103.4%)     | 21.49 (104.7%)     | 6.88     | 19,368       | 16.10       | 4,157.91        |
| diesel-async   | 20.05 (105.8%)     | 21.55 (105.0%)     | 6.86     | 22,419       | 24.04       | 4,490.47        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-10-tcp.png)

![Client costs for Mixed Rows, 10 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **23.38 (100.0%)** | **26.84 (100.0%)** | 8.13     | 35,250       | 26.99       | 6,172.70        |
| zero-postgres  | 24.35 (104.1%)     | 27.41 (102.1%)     | 8.43     | 52,904       | 35.00       | 6,340.13        |
| xitca-postgres | 25.45 (108.8%)     | 28.59 (106.5%)     | 9.64     | 45,934       | 26.00       | 5,660.13        |
| tokio-postgres | 25.83 (110.5%)     | 29.04 (108.2%)     | 10.16    | 51,077       | 44.06       | 10,006.05       |
| diesel-async   | 27.54 (117.8%)     | 30.95 (115.3%)     | 11.96    | 61,660       | 53.88       | 11,602.49       |
| SQLx (Tokio)   | 28.75 (123.0%)     | 32.02 (119.3%)     | 13.44    | 67,939       | 45.49       | 10,162.69       |

### 100 rows

![Latency for Mixed Rows, 100 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-100-tcp.png)

![Client costs for Mixed Rows, 100 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **63.01 (100.0%)** | **70.04 (100.0%)** | 29.25    | 227,147      | 214.49      | 51,909.99       |
| zero-postgres  | 66.92 (106.2%)     | 73.15 (104.4%)     | 38.11    | 428,096      | 308.00      | 58,492.61       |
| xitca-postgres | 73.16 (116.1%)     | 81.31 (116.1%)     | 45.39    | 364,029      | 210.38      | 48,157.60       |
| tokio-postgres | 83.72 (132.9%)     | 93.64 (133.7%)     | 48.53    | 397,953      | 330.20      | 110,644.02      |
| diesel-async   | 87.76 (139.3%)     | 98.28 (140.3%)     | 60.40    | 455,082      | 336.54      | 88,229.05       |
| SQLx (Tokio)   | 106.41 (168.9%)    | 115.40 (164.8%)    | 78.83    | 549,928      | 320.86      | 72,368.96       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-1000-tcp.png)

![Client costs for Mixed Rows, 1,000 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **410.78 (100.0%)** | 427.17 (101.4%)     | 335.37   | 4,170,894    | 3,011.00    | 533,186.70      |
| fast-postgres  | 411.10 (100.1%)     | **421.10 (100.0%)** | 239.71   | 2,085,876    | 2,015.99    | 321,412.56      |
| xitca-postgres | 420.06 (102.3%)     | 445.14 (105.7%)     | 390.58   | 3,529,816    | 2,056.11    | 660,622.82      |
| diesel-async   | 548.40 (133.5%)     | 578.53 (137.4%)     | 612.64   | 4,410,144    | 3,120.82    | 741,085.02      |
| tokio-postgres | 622.19 (151.5%)     | 653.70 (155.2%)     | 437.95   | 3,938,150    | 3,170.93    | 1,108,499.90    |
| SQLx (Tokio)   | 783.26 (190.7%)     | 827.68 (196.6%)     | 735.40   | 5,319,320    | 3,024.35    | 455,178.53      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-10000-tcp.png)

![Client costs for Mixed Rows, 10,000 rows (Collect, Tokio, TCP)](plots/mixed-rows-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| xitca-postgres | **3,732.79 (100.0%)** | **3,797.00 (100.0%)** | 3,675.01 | 35,092,493   | 20,365.97   | 8,280,720.70    |
| zero-postgres  | 3,810.79 (102.1%)     | 3,857.58 (101.6%)     | 3,294.10 | 41,897,190   | 30,015.00   | 6,610,322.68    |
| fast-postgres  | 3,886.49 (104.1%)     | 3,924.29 (103.4%)     | 2,341.91 | 20,987,669   | 20,021.51   | 4,462,674.74    |
| diesel-async   | 4,886.10 (130.9%)     | 4,992.36 (131.5%)     | 6,164.95 | 44,332,486   | 30,933.13   | 8,501,541.84    |
| tokio-postgres | 6,029.03 (161.5%)     | 6,128.72 (161.4%)     | 4,242.37 | 39,502,236   | 31,552.60   | 12,009,913.92   |
| SQLx (Tokio)   | 7,198.31 (192.8%)     | 7,330.31 (193.1%)     | 7,068.80 | 53,510,515   | 30,031.71   | 5,587,843.53    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-1-tcp.png)

![Client costs for Double Mixed Rows, 1 row (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **20.27 (100.0%)** | 22.93 (102.1%)     | 6.98     | 18,627       | 8.66        | 1,915.55        |
| zero-postgres  | 20.33 (100.3%)     | 23.10 (102.8%)     | 5.99     | 20,157       | 8.00        | 1,890.85        |
| xitca-postgres | 20.51 (101.2%)     | **22.47 (100.0%)** | 6.39     | 17,096       | 8.00        | 2,866.85        |
| tokio-postgres | 20.76 (102.4%)     | 22.88 (101.8%)     | 6.67     | 19,087       | 16.16       | 1,918.37        |
| SQLx (Tokio)   | 21.35 (105.3%)     | 24.45 (108.8%)     | 7.52     | 23,222       | 18.14       | 5,291.09        |
| diesel-async   | 21.60 (106.6%)     | 24.95 (111.0%)     | 7.62     | 25,983       | 26.16       | 5,837.37        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-10-tcp.png)

![Client costs for Double Mixed Rows, 10 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **27.40 (100.0%)** | **31.00 (100.0%)** | 9.11     | 52,626       | 46.00       | 8,367.58        |
| zero-postgres  | 29.64 (108.2%)     | 33.34 (107.6%)     | 10.85    | 86,315       | 55.00       | 12,464.58       |
| xitca-postgres | 30.68 (112.0%)     | 34.34 (110.8%)     | 12.21    | 74,054       | 46.00       | 9,552.58        |
| tokio-postgres | 31.27 (114.1%)     | 34.97 (112.8%)     | 12.70    | 80,228       | 65.22       | 18,058.82       |
| diesel-async   | 34.16 (124.7%)     | 38.40 (123.9%)     | 15.92    | 95,729       | 74.76       | 19,726.30       |
| SQLx (Tokio)   | 36.71 (134.0%)     | 41.13 (132.7%)     | 18.13    | 105,128      | 65.95       | 17,241.06       |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-100-tcp.png)

![Client costs for Double Mixed Rows, 100 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **91.00 (100.0%)** | **96.74 (100.0%)** | 49.67    | 414,645      | 413.14      | 76,211.48       |
| zero-postgres  | 94.50 (103.9%)     | 107.99 (111.6%)    | 65.93    | 744,385      | 508.00      | 114,861.37      |
| xitca-postgres | 101.61 (111.7%)    | 110.75 (114.5%)    | 74.42    | 655,418      | 416.60      | 124,708.74      |
| tokio-postgres | 130.05 (142.9%)    | 139.96 (144.7%)    | 79.89    | 703,207      | 545.51      | 206,529.20      |
| diesel-async   | 130.93 (143.9%)    | 143.36 (148.2%)    | 103.01   | 801,003      | 546.19      | 170,837.05      |
| SQLx (Tokio)   | 156.06 (171.5%)    | 169.20 (174.9%)    | 126.69   | 918,185      | 521.07      | 121,205.36      |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-1000-tcp.png)

![Client costs for Double Mixed Rows, 1,000 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **676.24 (100.0%)** | **706.57 (100.0%)** | 600.02   | 7,296,102    | 5,011.00    | 1,049,696.23    |
| fast-postgres  | 696.01 (102.9%)     | 712.40 (100.8%)     | 453.71   | 3,966,802    | 4,016.56    | 624,451.94      |
| xitca-postgres | 699.31 (103.4%)     | 757.38 (107.2%)     | 668.23   | 6,351,073    | 4,074.44    | 1,348,338.57    |
| diesel-async   | 919.32 (135.9%)     | 968.02 (137.0%)     | 1,119.38 | 7,913,234    | 5,206.98    | 1,436,378.75    |
| tokio-postgres | 1,119.15 (165.5%)   | 1,157.20 (163.8%)   | 760.92   | 7,068,768    | 5,316.62    | 2,041,575.02    |
| SQLx (Tokio)   | 1,273.69 (188.4%)   | 1,327.96 (187.9%)   | 1,206.05 | 9,002,105    | 5,024.61    | 865,703.19      |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-10000-tcp.png)

![Client costs for Double Mixed Rows, 10,000 rows (Collect, Tokio, TCP)](plots/double-mixed-rows-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| xitca-postgres | **6,380.02 (100.0%)** | **6,577.66 (100.0%)** | 6,332.32  | 63,455,289   | 40,338.50   | 16,706,679.87   |
| zero-postgres  | 6,580.06 (103.1%)     | 6,668.77 (101.4%)     | 6,012.02  | 73,724,398   | 50,015.00   | 12,956,670.40   |
| fast-postgres  | 6,817.70 (106.9%)     | 6,969.74 (106.0%)     | 4,405.90  | 40,118,907   | 40,036.18   | 8,713,464.76    |
| diesel-async   | 8,534.59 (133.8%)     | 8,673.29 (131.9%)     | 10,674.96 | 79,627,603   | 51,810.01   | 16,671,405.80   |
| tokio-postgres | 11,045.30 (173.1%)    | 11,191.20 (170.1%)    | 7,461.81  | 70,672,272   | 53,016.77   | 21,363,914.53   |
| SQLx (Tokio)   | 11,866.70 (186.0%)    | 12,085.36 (183.7%)    | 11,708.11 | 90,405,568   | 50,031.55   | 10,852,991.92   |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Collect, Tokio, TCP)](plots/wide-text-collect-1-tcp.png)

![Client costs for 4 KiB text, 1 row (Collect, Tokio, TCP)](plots/wide-text-collect-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.36 (100.0%)** | **21.76 (100.0%)** | 5.56     | 13,453       | 5.00        | 4,256.00        |
| fast-postgres  | 18.55 (101.0%)     | 21.88 (100.6%)     | 6.07     | 17,660       | 5.00        | 4,527.00        |
| SQLx (Tokio)   | 23.89 (130.1%)     | 29.23 (134.3%)     | 10.32    | 39,512       | 16.99       | 15,178.84       |
| xitca-postgres | 23.98 (130.6%)     | 28.86 (132.6%)     | 9.67     | 34,619       | 5.00        | 5,776.00        |
| tokio-postgres | 24.05 (130.9%)     | 29.39 (135.0%)     | 10.08    | 38,083       | 16.00       | 13,152.00       |
| diesel-async   | 25.54 (139.1%)     | 29.81 (137.0%)     | 10.71    | 43,984       | 27.00       | 15,863.00       |

### 10 rows

![Latency for 4 KiB text, 10 rows (Collect, Tokio, TCP)](plots/wide-text-collect-10-tcp.png)

![Client costs for 4 KiB text, 10 rows (Collect, Tokio, TCP)](plots/wide-text-collect-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **44.25 (100.0%)** | **49.35 (100.0%)** | 21.73    | 59,476       | 25.00       | 41,912.00       |
| fast-postgres  | 45.31 (102.4%)     | 50.70 (102.7%)     | 23.59    | 76,232       | 22.12       | 58,138.50       |
| xitca-postgres | 67.16 (151.8%)     | 84.57 (171.4%)     | 49.37    | 244,980      | 16.00       | 43,216.00       |
| SQLx (Tokio)   | 69.42 (156.9%)     | 88.65 (179.6%)     | 52.10    | 259,362      | 39.04       | 72,214.85       |
| diesel-async   | 74.94 (169.4%)     | 94.45 (191.4%)     | 70.01    | 290,551      | 78.53       | 128,028.05      |
| tokio-postgres | 82.77 (187.0%)     | 102.92 (208.5%)    | 64.40    | 286,498      | 76.00       | 200,200.00      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Collect, Tokio, TCP)](plots/wide-text-collect-100-tcp.png)

![Client costs for 4 KiB text, 100 rows (Collect, Tokio, TCP)](plots/wide-text-collect-100-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **320.24 (100.0%)** | **337.75 (100.0%)** | 177.75   | 584,118      | 208.00      | 418,088.00      |
| fast-postgres  | 324.06 (101.2%)     | 341.16 (101.0%)     | 182.97   | 669,864      | 118.44      | 452,600.34      |
| xitca-postgres | 459.17 (143.4%)     | 521.89 (154.5%)     | 417.43   | 2,504,204    | 118.20      | 1,199,804.27    |
| SQLx (Tokio)   | 507.71 (158.5%)     | 612.64 (181.4%)     | 453.22   | 2,593,355    | 221.85      | 446,624.06      |
| diesel-async   | 527.42 (164.7%)     | 586.38 (173.6%)     | 695.84   | 2,917,212    | 586.14      | 1,249,570.24    |
| tokio-postgres | 685.45 (214.0%)     | 751.68 (222.6%)     | 591.95   | 2,952,862    | 664.00      | 2,069,607.92    |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Collect, Tokio, TCP)](plots/wide-text-collect-1000-tcp.png)

![Client costs for 4 KiB text, 1,000 rows (Collect, Tokio, TCP)](plots/wide-text-collect-1000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **3,127.99 (100.0%)** | 4,340.25 (100.7%)     | 1,766.68 | 6,518,472    | 1,092.34    | 4,614,863.22    |
| zero-postgres  | 3,129.82 (100.1%)     | **4,309.56 (100.0%)** | 1,784.18 | 5,925,833    | 2,011.00    | 4,169,096.00    |
| xitca-postgres | 4,086.32 (130.6%)     | 4,425.11 (102.7%)     | 3,923.44 | 24,363,143   | 1,027.52    | 13,094,711.01   |
| SQLx (Tokio)   | 4,336.56 (138.6%)     | 4,651.31 (107.9%)     | 4,074.59 | 25,603,065   | 2,025.45    | 4,193,863.14    |
| diesel-async   | 4,654.95 (148.8%)     | 4,959.19 (115.1%)     | 6,226.81 | 29,056,296   | 5,631.68    | 12,455,705.19   |
| tokio-postgres | 6,674.82 (213.4%)     | 7,847.96 (182.1%)     | 5,693.28 | 29,490,190   | 6,515.96    | 20,731,415.36   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Collect, Tokio, TCP)](plots/wide-text-collect-10000-tcp.png)

![Client costs for 4 KiB text, 10,000 rows (Collect, Tokio, TCP)](plots/wide-text-collect-10000-tcp-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **30,229.16 (100.0%)** | **35,801.58 (100.0%)** | 18,613.40 | 64,547,252   | 10,665.23   | 45,676,381.23   |
| zero-postgres  | 30,405.51 (100.6%)     | 37,477.82 (104.7%)     | 18,962.76 | 57,822,195   | 20,015.00   | 41,986,376.00   |
| xitca-postgres | 42,072.26 (139.2%)     | 65,114.82 (181.9%)     | 53,612.05 | 242,657,824  | 10,068.19   | 134,310,308.52  |
| SQLx (Tokio)   | 43,441.36 (143.7%)     | 46,991.14 (131.3%)     | 41,524.98 | 255,650,413  | 20,033.19   | 41,935,411.10   |
| diesel-async   | 47,636.03 (157.6%)     | 71,982.47 (201.1%)     | 64,537.94 | 288,823,669  | 55,778.71   | 124,828,462.89  |
| tokio-postgres | 68,276.97 (225.9%)     | 74,239.55 (207.4%)     | 62,367.62 | 293,723,862  | 65,018.93   | 208,271,238.96  |
