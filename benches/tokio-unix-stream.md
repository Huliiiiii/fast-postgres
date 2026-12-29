# Stream (Tokio, Unix socket)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-0-unix.png)

![Client costs for Mixed Rows, 0 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-0-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **12.12 (100.0%)** | **13.23 (100.0%)** | 6.33     | 14,573       | 2.00        | 239.03          |
| zero-postgres  | 12.19 (100.6%)     | 13.57 (102.6%)     | 6.04     | 11,471       | 2.00        | 232.00          |
| xitca-postgres | 12.40 (102.3%)     | 13.91 (105.1%)     | 9.34     | 11,386       | 3.01        | 1,794.08        |
| SQLx (Tokio)   | 12.52 (103.3%)     | 13.63 (103.0%)     | 8.30     | 14,440       | 12.00       | 3,104.00        |
| tokio-postgres | 12.54 (103.5%)     | 13.73 (103.8%)     | 6.54     | 12,658       | 9.00        | 424.02          |
| diesel-async   | 13.07 (107.8%)     | 14.87 (112.3%)     | 7.10     | 18,203       | 20.00       | 3,671.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-1-unix.png)

![Client costs for Mixed Rows, 1 row (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **13.34 (100.0%)** | 14.62 (100.1%)     | 9.65     | 15,542       | 5.00        | 552.59          |
| fast-postgres  | 13.46 (100.9%)     | 14.75 (101.0%)     | 6.76     | 17,234       | 5.97        | 731.71          |
| xitca-postgres | 13.66 (102.4%)     | **14.61 (100.0%)** | 6.97     | 14,744       | 5.00        | 1,816.59        |
| tokio-postgres | 13.81 (103.5%)     | 16.55 (113.3%)     | 6.95     | 16,203       | 12.08       | 910.35          |
| SQLx (Tokio)   | 14.31 (107.3%)     | 15.98 (109.4%)     | 7.92     | 19,577       | 15.10       | 3,728.19        |
| diesel-async   | 14.37 (107.8%)     | 15.91 (108.9%)     | 7.84     | 22,292       | 23.08       | 4,157.35        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-10-unix.png)

![Client costs for Mixed Rows, 10 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **18.19 (100.0%)** | **19.96 (100.0%)** | 12.17    | 35,893       | 23.99       | 3,260.72        |
| zero-postgres  | 18.82 (103.4%)     | 21.89 (109.7%)     | 12.46    | 52,136       | 32.00       | 3,428.13        |
| xitca-postgres | 19.72 (108.4%)     | 23.63 (118.4%)     | 17.23    | 45,391       | 23.00       | 2,748.16        |
| tokio-postgres | 20.17 (110.8%)     | 21.69 (108.7%)     | 10.71    | 49,510       | 39.88       | 5,443.49        |
| diesel-async   | 21.85 (120.1%)     | 24.89 (124.7%)     | 22.40    | 60,123       | 50.88       | 8,690.51        |
| SQLx (Tokio)   | 23.42 (128.7%)     | 26.50 (132.8%)     | 19.99    | 66,947       | 42.52       | 7,360.45        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-100-unix.png)

![Client costs for Mixed Rows, 100 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **53.65 (100.0%)** | **59.02 (100.0%)** | 32.49    | 233,239      | 208.49      | 25,701.99       |
| zero-postgres  | 56.22 (104.8%)     | 62.58 (106.0%)     | 37.76    | 419,171      | 302.00      | 32,284.63       |
| xitca-postgres | 64.74 (120.7%)     | 73.40 (124.4%)     | 45.95    | 356,720      | 204.61      | 23,898.04       |
| tokio-postgres | 67.37 (125.6%)     | 80.18 (135.9%)     | 58.75    | 389,252      | 319.52      | 58,705.34       |
| diesel-async   | 80.02 (149.2%)     | 90.00 (152.5%)     | 60.95    | 445,025      | 330.52      | 61,979.78       |
| SQLx (Tokio)   | 101.02 (188.3%)    | 111.51 (188.9%)    | 81.93    | 542,473      | 314.99      | 47,800.02       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-1000-unix.png)

![Client costs for Mixed Rows, 1,000 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **332.83 (100.0%)** | **351.46 (100.0%)** | 312.21   | 4,079,909    | 3,002.00    | 320,610.70      |
| fast-postgres  | 341.98 (102.7%)     | 353.55 (100.6%)     | 266.78   | 2,181,394    | 2,008.17    | 112,898.83      |
| xitca-postgres | 403.92 (121.4%)     | 429.76 (122.3%)     | 382.30   | 3,465,006    | 2,023.35    | 462,256.17      |
| tokio-postgres | 408.35 (122.7%)     | 438.27 (124.7%)     | 478.02   | 3,847,899    | 3,103.61    | 535,461.02      |
| diesel-async   | 527.08 (158.4%)     | 559.64 (159.2%)     | 603.05   | 4,354,798    | 3,110.73    | 524,405.21      |
| SQLx (Tokio)   | 763.60 (229.4%)     | 793.92 (225.9%)     | 741.11   | 5,275,963    | 3,015.31    | 242,478.78      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-10000-unix.png)

![Client costs for Mixed Rows, 10,000 rows (Stream, Tokio, Unix socket)](plots/mixed-rows-stream-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,179.04 (100.0%)** | 5,305.60 (141.6%)     | 3,394.28 | 40,761,315   | 30,002.00   | 3,202,866.68    |
| fast-postgres  | 3,222.86 (101.4%)     | 4,438.13 (118.5%)     | 2,715.39 | 21,724,777   | 20,013.74   | 1,079,134.13    |
| tokio-postgres | 3,625.98 (114.1%)     | **3,746.49 (100.0%)** | 4,956.58 | 38,441,419   | 30,900.62   | 5,071,077.11    |
| xitca-postgres | 3,648.71 (114.8%)     | 4,244.64 (113.3%)     | 3,717.26 | 34,261,211   | 20,080.71   | 5,201,150.73    |
| diesel-async   | 4,927.82 (155.0%)     | 5,471.41 (146.0%)     | 6,298.35 | 43,469,879   | 30,925.62   | 5,133,599.88    |
| SQLx (Tokio)   | 7,311.32 (230.0%)     | 7,613.72 (203.2%)     | 7,308.25 | 52,615,702   | 30,018.31   | 2,177,091.68    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-1-unix.png)

![Client costs for Double Mixed Rows, 1 row (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **14.70 (100.0%)** | 16.67 (102.1%)     | 12.25    | 19,205       | 7.66        | 1,115.58        |
| zero-postgres  | 14.96 (101.7%)     | **16.33 (100.0%)** | 6.76     | 20,578       | 7.00        | 1,090.85        |
| xitca-postgres | 15.08 (102.6%)     | 16.75 (102.6%)     | 12.30    | 17,563       | 7.00        | 2,066.85        |
| tokio-postgres | 15.50 (105.4%)     | 18.16 (111.2%)     | 7.83     | 19,072       | 14.16       | 1,398.37        |
| SQLx (Tokio)   | 15.73 (107.0%)     | 16.89 (103.4%)     | 8.16     | 23,383       | 17.16       | 4,573.41        |
| diesel-async   | 15.94 (108.4%)     | 17.93 (109.8%)     | 8.33     | 25,716       | 25.16       | 5,037.37        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-10-unix.png)

![Client costs for Double Mixed Rows, 10 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **22.52 (100.0%)** | **25.19 (100.0%)** | 23.92    | 53,583       | 43.00       | 2,767.58        |
| zero-postgres  | 24.93 (110.7%)     | 29.21 (116.0%)     | 12.19    | 85,012       | 52.00       | 6,864.58        |
| xitca-postgres | 25.35 (112.5%)     | 27.16 (107.8%)     | 18.74    | 73,042       | 43.00       | 3,952.58        |
| tokio-postgres | 25.86 (114.8%)     | 30.79 (122.2%)     | 23.99    | 78,495       | 60.80       | 10,570.18       |
| diesel-async   | 28.52 (126.6%)     | 32.41 (128.7%)     | 21.47    | 93,475       | 71.80       | 14,209.18       |
| SQLx (Tokio)   | 31.37 (139.3%)     | 35.59 (141.3%)     | 19.66    | 103,666      | 63.02       | 11,942.92       |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-100-unix.png)

![Client costs for Double Mixed Rows, 100 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-100-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **75.81 (100.0%)** | **81.71 (100.0%)** | 53.17    | 426,158      | 407.90      | 30,365.26       |
| zero-postgres  | 82.77 (109.2%)     | 94.69 (115.9%)     | 64.55    | 731,826      | 502.00      | 64,461.37       |
| xitca-postgres | 94.99 (125.3%)     | 111.99 (137.1%)    | 76.49    | 645,491      | 407.26      | 56,958.33       |
| tokio-postgres | 99.85 (131.7%)     | 111.41 (136.3%)    | 82.23    | 688,478      | 529.80      | 118,748.65      |
| diesel-async   | 120.62 (159.1%)    | 135.01 (165.2%)    | 102.18   | 784,742      | 539.93      | 120,063.32      |
| SQLx (Tokio)   | 149.88 (197.7%)    | 166.15 (203.3%)    | 131.19   | 907,997      | 515.06      | 70,764.33       |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-1000-unix.png)

![Client costs for Double Mixed Rows, 1,000 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-1000-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **566.96 (100.0%)** | **578.11 (100.0%)** | 476.49   | 4,118,791    | 4,009.24    | 223,570.29      |
| zero-postgres  | 609.33 (107.5%)     | 656.41 (113.5%)     | 588.70   | 7,188,766    | 5,002.00    | 640,896.23      |
| xitca-postgres | 682.74 (120.4%)     | 730.76 (126.4%)     | 660.58   | 6,282,750    | 4,031.19    | 968,682.58      |
| tokio-postgres | 691.35 (121.9%)     | 724.86 (125.4%)     | 898.16   | 6,877,319    | 5,188.55    | 1,029,472.08    |
| diesel-async   | 900.04 (158.7%)     | 933.28 (161.4%)     | 1,108.00 | 7,809,313    | 5,197.14    | 1,023,738.95    |
| SQLx (Tokio)   | 1,242.92 (219.2%)   | 1,298.39 (224.6%)   | 1,223.31 | 8,932,769    | 5,015.54    | 456,737.75      |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-10000-unix.png)

![Client costs for Double Mixed Rows, 10,000 rows (Stream, Tokio, Unix socket)](plots/double-mixed-rows-stream-10000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **5,481.84 (100.0%)** | **5,595.06 (100.0%)** | 4,708.78  | 41,061,261   | 40,034.93   | 2,230,711.76    |
| zero-postgres  | 5,871.32 (107.1%)     | 6,082.56 (108.7%)     | 6,267.52  | 72,025,031   | 50,002.00   | 6,403,870.40    |
| xitca-postgres | 6,400.50 (116.8%)     | 6,792.52 (121.4%)     | 6,451.75  | 62,110,845   | 40,092.64   | 10,469,051.82   |
| tokio-postgres | 6,507.50 (118.7%)     | 6,668.42 (119.2%)     | 9,132.39  | 68,830,214   | 51,771.52   | 10,084,995.52   |
| diesel-async   | 8,556.99 (156.1%)     | 8,879.50 (158.7%)     | 11,279.25 | 78,109,497   | 51,775.94   | 10,061,196.72   |
| SQLx (Tokio)   | 12,135.32 (221.4%)    | 12,417.44 (221.9%)    | 12,107.89 | 89,179,318   | 50,018.92   | 4,303,118.80    |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Stream, Tokio, Unix socket)](plots/wide-text-stream-1-unix.png)

![Client costs for 4 KiB text, 1 row (Stream, Tokio, Unix socket)](plots/wide-text-stream-1-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **13.10 (100.0%)** | **14.12 (100.0%)** | 6.66     | 13,832       | 4.00        | 4,160.00        |
| fast-postgres  | 13.46 (102.8%)     | 16.16 (114.5%)     | 7.14     | 18,029       | 4.00        | 4,431.00        |
| tokio-postgres | 19.09 (145.7%)     | 22.73 (161.0%)     | 11.27    | 38,188       | 15.00       | 12,832.00       |
| diesel-async   | 19.27 (147.1%)     | 22.88 (162.1%)     | 11.95    | 43,687       | 26.00       | 15,767.00       |
| xitca-postgres | 19.50 (148.9%)     | 22.22 (157.4%)     | 11.00    | 35,028       | 4.00        | 5,680.00        |
| SQLx (Tokio)   | 20.31 (155.0%)     | 22.54 (159.7%)     | 11.57    | 39,581       | 16.00       | 15,124.00       |

### 10 rows

![Latency for 4 KiB text, 10 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-10-unix.png)

![Client costs for 4 KiB text, 10 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-10-unix-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **24.07 (100.0%)** | **30.15 (100.0%)** | 17.93    | 52,688       | 22.00       | 41,240.00       |
| fast-postgres  | 25.86 (107.4%)     | 31.32 (103.9%)     | 20.18    | 63,573       | 25.32       | 97,605.92       |
| xitca-postgres | 59.13 (245.6%)     | 80.94 (268.5%)     | 51.51    | 242,082      | 13.00       | 42,544.00       |
| SQLx (Tokio)   | 60.51 (251.4%)     | 80.40 (266.7%)     | 54.01    | 257,986      | 35.61       | 65,356.97       |
| tokio-postgres | 64.64 (268.5%)     | 83.83 (278.1%)     | 72.27    | 284,428      | 65.13       | 124,441.01      |
| diesel-async   | 64.94 (269.7%)     | 83.37 (276.5%)     | 72.30    | 290,479      | 76.15       | 127,376.39      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-100-unix.png)

![Client costs for 4 KiB text, 100 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-100-unix-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **162.37 (100.0%)** | **177.43 (100.0%)** | 145.34   | 554,013      | 146.37      | 657,485.33      |
| zero-postgres  | 164.23 (101.1%)     | 252.30 (142.2%)     | 141.25   | 486,106      | 202.00      | 412,040.00      |
| xitca-postgres | 464.04 (285.8%)     | 525.70 (296.3%)     | 448.44   | 2,423,571    | 108.46      | 951,617.01      |
| SQLx (Tokio)   | 479.85 (295.5%)     | 534.92 (301.5%)     | 466.60   | 2,541,280    | 215.64      | 437,717.61      |
| diesel-async   | 496.09 (305.5%)     | 547.61 (308.6%)     | 704.88   | 2,907,711    | 582.04      | 1,243,576.91    |
| tokio-postgres | 498.66 (307.1%)     | 547.62 (308.6%)     | 708.63   | 2,896,564    | 571.32      | 1,240,647.29    |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-1000-unix.png)

![Client costs for 4 KiB text, 1,000 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-1000-unix-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **1,616.96 (100.0%)** | 2,761.42 (101.0%)     | 1,497.60 | 5,625,092    | 1,253.93    | 5,621,139.75    |
| zero-postgres  | 1,625.12 (100.5%)     | **2,735.39 (100.0%)** | 1,447.96 | 5,024,436    | 2,002.00    | 4,120,040.00    |
| xitca-postgres | 4,400.71 (272.2%)     | 4,670.56 (170.7%)     | 4,439.01 | 24,067,344   | 1,080.13    | 13,722,944.92   |
| SQLx (Tokio)   | 4,555.60 (281.7%)     | 4,753.59 (173.8%)     | 4,530.59 | 25,075,812   | 2,016.38    | 4,145,048.25    |
| diesel-async   | 4,714.39 (291.6%)     | 4,901.06 (179.2%)     | 6,901.75 | 28,606,706   | 5,632.27    | 12,405,353.12   |
| tokio-postgres | 4,720.64 (291.9%)     | 4,876.46 (178.3%)     | 6,935.45 | 28,576,187   | 5,620.16    | 12,402,345.36   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-10000-unix.png)

![Client costs for 4 KiB text, 10,000 rows (Stream, Tokio, Unix socket)](plots/wide-text-stream-10000-unix-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| fast-postgres  | **15,174.71 (100.0%)** | 20,509.75 (100.1%)     | 14,379.50 | 55,570,031   | 12,918.86   | 58,879,911.38   |
| zero-postgres  | 15,300.12 (100.8%)     | **20,485.87 (100.0%)** | 13,781.97 | 49,110,534   | 20,002.00   | 41,200,040.00   |
| xitca-postgres | 43,713.09 (288.1%)     | 45,111.26 (220.2%)     | 44,031.70 | 240,337,058  | 10,761.93   | 138,540,622.09  |
| SQLx (Tokio)   | 45,034.38 (296.8%)     | 46,395.25 (226.5%)     | 44,969.13 | 250,467,868  | 20,019.67   | 41,144,373.42   |
| tokio-postgres | 47,003.07 (309.7%)     | 48,282.55 (235.7%)     | 68,061.92 | 283,600,538  | 55,944.44   | 124,024,631.77  |
| diesel-async   | 47,140.99 (310.7%)     | 64,245.82 (313.6%)     | 69,810.93 | 284,339,233  | 55,989.53   | 124,027,519.69  |
