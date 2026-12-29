# Stream (Tokio, TCP)

## Mixed Rows

### 0 rows

![Latency for Mixed Rows, 0 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-0-tcp.png)

![Client costs for Mixed Rows, 0 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-0-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **17.68 (100.0%)** | 19.39 (103.3%)     | 5.09     | 10,603       | 2.00        | 232.00          |
| fast-postgres  | 17.79 (100.6%)     | **18.77 (100.0%)** | 5.55     | 13,709       | 2.00        | 239.00          |
| tokio-postgres | 17.91 (101.3%)     | 18.93 (100.8%)     | 5.48     | 11,861       | 9.00        | 424.00          |
| xitca-postgres | 17.94 (101.5%)     | 19.35 (103.0%)     | 5.52     | 10,496       | 3.00        | 1,712.00        |
| SQLx (Tokio)   | 18.11 (102.4%)     | 19.27 (102.6%)     | 5.91     | 13,781       | 12.04       | 3,254.92        |
| diesel-async   | 18.64 (105.4%)     | 20.06 (106.8%)     | 6.25     | 17,565       | 20.00       | 3,671.00        |

### 1 row

![Latency for Mixed Rows, 1 row (Stream, Tokio, TCP)](plots/mixed-rows-stream-1-tcp.png)

![Client costs for Mixed Rows, 1 row (Stream, Tokio, TCP)](plots/mixed-rows-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.93 (100.0%)** | 21.63 (105.2%)     | 5.49     | 14,715       | 5.00        | 552.59          |
| fast-postgres  | 19.00 (100.3%)     | **20.57 (100.0%)** | 6.09     | 16,403       | 5.97        | 731.71          |
| xitca-postgres | 19.18 (101.3%)     | 20.58 (100.1%)     | 5.95     | 13,911       | 5.00        | 1,816.59        |
| tokio-postgres | 19.52 (103.1%)     | 21.43 (104.2%)     | 6.14     | 15,454       | 12.08       | 910.35          |
| SQLx (Tokio)   | 19.55 (103.2%)     | 21.19 (103.0%)     | 6.76     | 18,926       | 15.12       | 3,810.51        |
| diesel-async   | 19.97 (105.5%)     | 21.65 (105.3%)     | 7.03     | 21,673       | 23.04       | 4,074.47        |

### 10 rows

![Latency for Mixed Rows, 10 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-10-tcp.png)

![Client costs for Mixed Rows, 10 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **23.61 (100.0%)** | **26.74 (100.0%)** | 8.01     | 35,286       | 23.99       | 3,260.70        |
| zero-postgres  | 24.64 (104.3%)     | 28.02 (104.8%)     | 8.23     | 51,615       | 32.00       | 3,428.13        |
| xitca-postgres | 25.35 (107.3%)     | 28.27 (105.7%)     | 9.41     | 44,771       | 23.00       | 2,748.13        |
| tokio-postgres | 25.72 (108.9%)     | 28.77 (107.6%)     | 9.79     | 49,087       | 39.88       | 5,443.49        |
| diesel-async   | 27.49 (116.4%)     | 30.59 (114.4%)     | 11.61    | 59,858       | 50.88       | 8,690.49        |
| SQLx (Tokio)   | 29.12 (123.3%)     | 32.52 (121.6%)     | 13.35    | 66,605       | 42.49       | 7,250.69        |

### 100 rows

![Latency for Mixed Rows, 100 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-100-tcp.png)

![Client costs for Mixed Rows, 100 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **64.91 (100.0%)** | **70.53 (100.0%)** | 31.27    | 236,031      | 208.49      | 25,701.99       |
| zero-postgres  | 68.13 (105.0%)     | 73.97 (104.9%)     | 37.97    | 423,211      | 302.00      | 32,284.61       |
| xitca-postgres | 74.30 (114.5%)     | 85.75 (121.6%)     | 45.64    | 360,116      | 204.37      | 21,605.56       |
| tokio-postgres | 76.67 (118.1%)     | 82.47 (116.9%)     | 47.58    | 392,985      | 319.54      | 58,787.77       |
| diesel-async   | 87.90 (135.4%)     | 96.90 (137.4%)     | 59.07    | 448,453      | 330.54      | 62,034.77       |
| SQLx (Tokio)   | 108.90 (167.8%)    | 117.54 (166.6%)    | 79.83    | 545,318      | 314.87      | 46,229.29       |

### 1,000 rows

![Latency for Mixed Rows, 1,000 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-1000-tcp.png)

![Client costs for Mixed Rows, 1,000 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **406.56 (100.0%)** | **418.19 (100.0%)** | 335.54   | 4,144,789    | 3,002.00    | 320,610.70      |
| fast-postgres  | 413.54 (101.7%)     | 427.83 (102.3%)     | 267.46   | 2,205,601    | 2,008.46    | 122,222.75      |
| xitca-postgres | 430.04 (105.8%)     | 459.39 (109.9%)     | 394.39   | 3,520,426    | 2,039.39    | 457,593.52      |
| tokio-postgres | 441.02 (108.5%)     | 460.33 (110.1%)     | 454.79   | 3,882,579    | 3,105.94    | 546,198.37      |
| diesel-async   | 543.20 (133.6%)     | 571.32 (136.6%)     | 599.75   | 4,392,765    | 3,111.80    | 528,385.67      |
| SQLx (Tokio)   | 788.01 (193.8%)     | 826.54 (197.6%)     | 735.31   | 5,310,317    | 3,015.41    | 243,122.15      |

### 10,000 rows

![Latency for Mixed Rows, 10,000 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-10000-tcp.png)

![Client costs for Mixed Rows, 10,000 rows (Stream, Tokio, TCP)](plots/mixed-rows-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| xitca-postgres | **3,777.74 (100.0%)** | 3,896.14 (101.2%)     | 3,663.09 | 34,673,445   | 20,140.33   | 5,176,010.16    |
| zero-postgres  | 3,805.22 (100.7%)     | **3,850.89 (100.0%)** | 3,322.34 | 41,370,936   | 30,002.00   | 3,202,866.79    |
| tokio-postgres | 3,887.35 (102.9%)     | 3,961.43 (102.9%)     | 4,973.25 | 39,222,313   | 30,906.02   | 5,087,672.72    |
| fast-postgres  | 3,899.15 (103.2%)     | 4,003.04 (104.0%)     | 2,625.70 | 21,954,440   | 20,016.21   | 1,116,245.56    |
| diesel-async   | 4,873.13 (129.0%)     | 4,966.34 (129.0%)     | 5,868.05 | 43,770,385   | 30,935.26   | 5,136,448.41    |
| SQLx (Tokio)   | 7,347.13 (194.5%)     | 7,499.75 (194.8%)     | 7,154.60 | 52,962,929   | 30,018.73   | 2,180,483.44    |

## Double Mixed Rows

### 1 row

![Latency for Double Mixed Rows, 1 row (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-1-tcp.png)

![Client costs for Double Mixed Rows, 1 row (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **20.26 (100.0%)** | 23.48 (103.1%)     | 6.71     | 18,350       | 7.66        | 1,115.55        |
| zero-postgres  | 20.34 (100.4%)     | **22.77 (100.0%)** | 5.87     | 19,773       | 7.00        | 1,090.85        |
| xitca-postgres | 20.66 (102.0%)     | 23.48 (103.1%)     | 6.67     | 16,757       | 7.00        | 2,066.85        |
| tokio-postgres | 20.71 (102.2%)     | 22.78 (100.0%)     | 6.61     | 18,352       | 14.16       | 1,398.37        |
| SQLx (Tokio)   | 21.19 (104.6%)     | 24.25 (106.5%)     | 7.48     | 22,737       | 17.14       | 4,504.81        |
| diesel-async   | 21.56 (106.4%)     | 24.84 (109.1%)     | 7.58     | 25,171       | 25.16       | 5,037.37        |

### 10 rows

![Latency for Double Mixed Rows, 10 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-10-tcp.png)

![Client costs for Double Mixed Rows, 10 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **27.67 (100.0%)** | **31.24 (100.0%)** | 9.26     | 53,169       | 43.00       | 2,767.58        |
| zero-postgres  | 29.67 (107.2%)     | 33.73 (108.0%)     | 10.75    | 84,744       | 52.00       | 6,864.58        |
| xitca-postgres | 30.73 (111.1%)     | 34.83 (111.5%)     | 12.22    | 72,645       | 43.00       | 3,952.58        |
| tokio-postgres | 31.33 (113.2%)     | 35.49 (113.6%)     | 12.69    | 78,315       | 60.80       | 10,570.18       |
| diesel-async   | 33.83 (122.3%)     | 37.56 (120.2%)     | 15.14    | 93,444       | 71.76       | 14,126.30       |
| SQLx (Tokio)   | 37.18 (134.4%)     | 42.81 (137.0%)     | 18.41    | 103,541      | 62.95       | 11,641.06       |

### 100 rows

![Latency for Double Mixed Rows, 100 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-100-tcp.png)

![Client costs for Double Mixed Rows, 100 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-100-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| fast-postgres  | **92.24 (100.0%)** | **98.97 (100.0%)** | 53.01    | 430,355      | 407.17      | 25,781.14       |
| zero-postgres  | 94.87 (102.9%)     | 102.07 (103.1%)    | 64.45    | 738,348      | 502.00      | 64,461.37       |
| xitca-postgres | 103.75 (112.5%)    | 115.63 (116.8%)    | 75.44    | 650,392      | 410.67      | 75,041.95       |
| tokio-postgres | 109.27 (118.5%)    | 120.14 (121.4%)    | 81.05    | 697,143      | 531.09      | 123,347.54      |
| diesel-async   | 130.79 (141.8%)    | 143.40 (144.9%)    | 101.00   | 793,676      | 540.17      | 120,409.40      |
| SQLx (Tokio)   | 159.52 (172.9%)    | 169.84 (171.6%)    | 128.38   | 913,397      | 515.06      | 70,778.05       |

### 1,000 rows

![Latency for Double Mixed Rows, 1,000 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-1000-tcp.png)

![Client costs for Double Mixed Rows, 1,000 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)            | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | ------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **677.57 (100.0%)** | 710.76 (100.8%)     | 592.42   | 7,268,497    | 5,002.00    | 640,896.23      |
| fast-postgres  | 692.06 (102.1%)     | **705.44 (100.0%)** | 488.51   | 4,165,730    | 4,008.60    | 220,165.85      |
| xitca-postgres | 728.14 (107.5%)     | 770.66 (109.2%)     | 677.53   | 6,326,413    | 4,050.88    | 950,560.98      |
| tokio-postgres | 731.27 (107.9%)     | 779.77 (110.5%)     | 917.75   | 6,968,141    | 5,192.49    | 1,045,538.43    |
| diesel-async   | 913.10 (134.8%)     | 962.27 (136.4%)     | 1,101.41 | 7,868,731    | 5,199.06    | 1,030,261.30    |
| SQLx (Tokio)   | 1,300.15 (191.9%)   | 1,349.70 (191.3%)   | 1,220.92 | 8,990,802    | 5,015.66    | 457,232.31      |

### 10,000 rows

![Latency for Double Mixed Rows, 10,000 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-10000-tcp.png)

![Client costs for Double Mixed Rows, 10,000 rows (Stream, Tokio, TCP)](plots/double-mixed-rows-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | --------: | -----------: | ----------: | --------------: |
| xitca-postgres | **6,543.42 (100.0%)** | 6,760.24 (101.2%)     | 6,368.60  | 62,663,455   | 40,155.41   | 10,365,360.14   |
| zero-postgres  | 6,564.88 (100.3%)     | **6,682.58 (100.0%)** | 5,900.51  | 72,728,277   | 50,002.00   | 6,403,870.40    |
| fast-postgres  | 6,750.08 (103.2%)     | 6,859.12 (102.6%)     | 4,805.01  | 41,546,837   | 40,010.81   | 2,104,731.15    |
| tokio-postgres | 6,778.67 (103.6%)     | 6,903.72 (103.3%)     | 9,388.11  | 70,183,972   | 51,802.00   | 10,167,196.23   |
| diesel-async   | 8,503.70 (130.0%)     | 8,622.81 (129.0%)     | 10,366.92 | 78,589,290   | 51,851.13   | 10,272,346.75   |
| SQLx (Tokio)   | 12,110.86 (185.1%)    | 12,278.62 (183.7%)    | 11,823.25 | 89,763,447   | 50,018.69   | 4,301,286.19    |

## 4 KiB text

### 1 row

![Latency for 4 KiB text, 1 row (Stream, Tokio, TCP)](plots/wide-text-stream-1-tcp.png)

![Client costs for 4 KiB text, 1 row (Stream, Tokio, TCP)](plots/wide-text-stream-1-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **18.19 (100.0%)** | **21.56 (100.0%)** | 5.37     | 13,014       | 4.00        | 4,160.00        |
| fast-postgres  | 18.58 (102.1%)     | 22.79 (105.7%)     | 6.09     | 17,222       | 4.00        | 4,431.00        |
| SQLx (Tokio)   | 23.53 (129.3%)     | 29.21 (135.5%)     | 10.18    | 39,002       | 16.00       | 15,110.28       |
| tokio-postgres | 23.71 (130.3%)     | 29.09 (134.9%)     | 9.78     | 37,541       | 15.00       | 12,832.00       |
| xitca-postgres | 23.77 (130.7%)     | 28.85 (133.8%)     | 9.55     | 34,218       | 4.00        | 5,680.00        |
| diesel-async   | 25.24 (138.7%)     | 29.83 (138.3%)     | 10.61    | 43,211       | 26.00       | 15,767.00       |

### 10 rows

![Latency for 4 KiB text, 10 rows (Stream, Tokio, TCP)](plots/wide-text-stream-10-tcp.png)

![Client costs for 4 KiB text, 10 rows (Stream, Tokio, TCP)](plots/wide-text-stream-10-tcp-costs.png)

| Driver         | P50 (µs)           | P95 (µs)           | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | -----------------: | -----------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **43.88 (100.0%)** | **48.46 (100.0%)** | 21.53    | 58,339       | 22.00       | 41,240.00       |
| fast-postgres  | 44.54 (101.5%)     | 49.45 (102.0%)     | 23.06    | 76,258       | 19.11       | 57,425.49       |
| xitca-postgres | 68.13 (155.3%)     | 88.52 (182.7%)     | 49.68    | 244,781      | 13.00       | 42,544.00       |
| SQLx (Tokio)   | 68.82 (156.8%)     | 86.33 (178.1%)     | 51.62    | 258,781      | 35.96       | 70,391.85       |
| tokio-postgres | 72.49 (165.2%)     | 90.27 (186.3%)     | 66.93    | 282,817      | 64.48       | 124,419.75      |
| diesel-async   | 73.26 (167.0%)     | 92.79 (191.5%)     | 68.70    | 289,331      | 75.50       | 127,382.76      |

### 100 rows

![Latency for 4 KiB text, 100 rows (Stream, Tokio, TCP)](plots/wide-text-stream-100-tcp.png)

![Client costs for 4 KiB text, 100 rows (Stream, Tokio, TCP)](plots/wide-text-stream-100-tcp-costs.png)

| Driver         | P50 (µs)            | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | ------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **323.92 (100.0%)** | 436.54 (127.2%)       | 177.73   | 540,134      | 202.00      | 412,040.00      |
| fast-postgres  | 324.88 (100.3%)     | **343.29 (100.0%)**   | 179.16   | 627,123      | 111.66      | 441,767.11      |
| xitca-postgres | 460.47 (142.2%)     | 532.36 (155.1%)       | 416.88   | 2,452,817    | 113.06      | 1,276,077.91    |
| tokio-postgres | 506.42 (156.3%)     | 586.62 (170.9%)       | 664.69   | 2,872,441    | 568.69      | 1,240,597.95    |
| diesel-async   | 508.20 (156.9%)     | 568.48 (165.6%)       | 662.92   | 2,879,708    | 580.06      | 1,243,524.47    |
| SQLx (Tokio)   | 513.17 (158.4%)     | 207,950.26 (60575.0%) | 450.30   | 2,547,961    | 215.87      | 440,733.68      |

### 1,000 rows

![Latency for 4 KiB text, 1,000 rows (Stream, Tokio, TCP)](plots/wide-text-stream-1000-tcp.png)

![Client costs for 4 KiB text, 1,000 rows (Stream, Tokio, TCP)](plots/wide-text-stream-1000-tcp-costs.png)

| Driver         | P50 (µs)              | P95 (µs)              | CPU (µs) | Instructions | Allocations | Bytes requested |
| -------------- | --------------------: | --------------------: | -------: | -----------: | ----------: | --------------: |
| zero-postgres  | **3,124.43 (100.0%)** | 4,366.37 (101.8%)     | 1,752.22 | 5,459,935    | 2,002.00    | 4,120,040.00    |
| fast-postgres  | 3,150.53 (100.8%)     | 4,375.63 (102.0%)     | 1,742.88 | 6,118,932    | 1,033.73    | 4,260,599.33    |
| xitca-postgres | 4,033.58 (129.1%)     | **4,291.00 (100.0%)** | 3,856.15 | 23,882,387   | 1,017.67    | 13,037,018.55   |
| SQLx (Tokio)   | 4,261.85 (136.4%)     | 4,486.93 (104.6%)     | 4,003.68 | 25,137,827   | 2,016.62    | 4,145,087.91    |
| tokio-postgres | 4,462.81 (142.8%)     | 4,775.56 (111.3%)     | 5,969.15 | 28,454,928   | 5,614.11    | 12,404,664.49   |
| diesel-async   | 4,499.28 (144.0%)     | 4,721.23 (110.0%)     | 5,995.18 | 28,491,209   | 5,626.51    | 12,407,517.57   |

### 10,000 rows

![Latency for 4 KiB text, 10,000 rows (Stream, Tokio, TCP)](plots/wide-text-stream-10000-tcp.png)

![Client costs for 4 KiB text, 10,000 rows (Stream, Tokio, TCP)](plots/wide-text-stream-10000-tcp-costs.png)

| Driver         | P50 (µs)               | P95 (µs)               | CPU (µs)  | Instructions | Allocations | Bytes requested |
| -------------- | ---------------------: | ---------------------: | --------: | -----------: | ----------: | --------------: |
| zero-postgres  | **30,270.35 (100.0%)** | 35,953.24 (100.4%)     | 17,047.88 | 53,821,436   | 20,002.00   | 41,200,040.00   |
| fast-postgres  | 30,341.69 (100.2%)     | **35,796.54 (100.0%)** | 16,842.01 | 60,601,809   | 10,409.45   | 43,390,300.12   |
| xitca-postgres | 39,876.80 (131.7%)     | 41,588.88 (116.2%)     | 38,831.52 | 238,094,081  | 10,050.24   | 133,038,449.50  |
| SQLx (Tokio)   | 41,479.37 (137.0%)     | 42,368.14 (118.4%)     | 39,195.93 | 251,108,076  | 20,020.13   | 41,147,904.39   |
| tokio-postgres | 43,942.66 (145.2%)     | 48,099.99 (134.4%)     | 58,541.27 | 283,809,135  | 56,046.54   | 124,043,467.77  |
| diesel-async   | 44,010.00 (145.4%)     | 47,052.92 (131.4%)     | 58,503.69 | 284,659,658  | 56,053.34   | 124,048,017.53  |
