## A whole crawl, 2026-12-26

Intel(R) Xeon(R) 6975P-C, 4 cores, 15 GB, Linux-7.0.0-1021-aws-x86_64-with-glibc2.43 (x86_64); load 4.35, 3.74, 1.93 at the start. Python 3.13.18, rustc 1.101.0 (4fe83d837 2026-12-22), go version go1.26.12 linux/amd64, Node v24.24.0. Netweir at 40d540a.

Versions: colly v2.3.0, crawl4ai 0.9.5, crawlee 1.11.1, crawlee-node 3.18.2, httpx 0.28.1, netweir 0.14.0, scrapling 0.5.1, scrapy 2.20.0, selectolax 1.0.2, spider-rs 2.53.9.

100 sites of 100 pages, 50 ms per answer, 8 per site. Each round waited for a load below 3.0. Each figure is the median of 3 runs; pages/s gives the slowest and fastest run in brackets. Wrong, missing and twice are the worst run's.

### 100 in flight

| Crawler | Pages/s | Latency p50 | p95 | Client p50 | p95 | Server p50 | CPU/page | CPU use | Peak memory | In flight | MB/in flight | Wrong | Missing | Twice |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| netweir | 1,883 (1,876–1,894) | 53 ms | 57 ms | 3.0 ms | 6.2 ms | 50 ms | 0.29 ms | 0.55 | 96 MB | 100 | 0.96 | 0 | 0 | 0 |
| netweir-declarative | 1,864 (1,861–1,865) | 52 ms | 54 ms | 1.6 ms | 3.9 ms | 50 ms | 0.25 ms | 0.47 | 95 MB | 100 | 0.95 | 0 | 0 | 0 |
| scrapy | 843 (843–888) | 89 ms | 127 ms | 37.9 ms | 75.8 ms | 51 ms | 1.18 ms | 0.99 | 122 MB | 100 | 1.22 | 0 | 0 | 0 |
| scrapling | 186 (185–187) | 52 ms | 53 ms | 1.3 ms | 2.3 ms | 51 ms | 0.73 ms | 0.14 | 83 MB | 10 | 8.31 | 0 | 0 | 0 |
| httpx+selectolax | 337 (334–339) | 83 ms | 102 ms | 32.2 ms | 51.6 ms | 50 ms | 2.97 ms | 1.00 | 138 MB | 100 | 1.38 | 0 | 0 | 0 |
| crawlee | 1,112 (1,112–1,123) | 65 ms | 84 ms | 14.6 ms | 33.7 ms | 50 ms | 1.04 ms | 1.16 | 251 MB | 100 | 2.51 | 0 | 0 | 0 |
| crawl4ai | 76 (76–77) | - | - | - | - | 51 ms | 5.63 ms | 0.43 | 151 MB | 20 | 7.58 | 0 | 0 | 100 |
| spider-rs | 1,341 (1,337–1,343) | 51 ms | 52 ms | 0.7 ms | 1.8 ms | 50 ms | 0.23 ms | 0.31 | 291 MB | 96 | 3.03 | 0 | 0 | 0 |
| colly | 1,888 (1,884–1,904) | 51 ms | 53 ms | 0.3 ms | 1.9 ms | 50 ms | 0.47 ms | 0.88 | 97 MB | 100 | 0.97 | 0 | 0 | 0 |
| crawlee-node | 212 (212–212) | 51 ms | 55 ms | 0.5 ms | 4.2 ms | 51 ms | 2.42 ms | 0.51 | 955 MB | 14 | 68.19 | 0 | 0 | 0 |

