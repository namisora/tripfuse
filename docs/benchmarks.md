# Benchmarks

## tripfuse and ModSecurity

Run on 2026-12-28 by the workflow [`bench`](../.github/workflows/bench.yml):

```bash
python3 bench/bench.py --nginx $NGINX_PREFIX --crs /path/to/coreruleset --rounds 5 --pin 0:2,3
```

| Request | no engine | tripfuse | ModSecurity | tripfuse / ModSecurity |
|---|---|---|---|---|
| GET | 68,016/s, 0.04 ms, 0.29 ms | 8,353/s, 0.15 ms, 2.13 ms | 766/s, 1.32 ms, 22.64 ms | 10.9x |
| GET, 6 parameters | 67,166/s, 0.04 ms, 0.29 ms | 7,125/s, 0.17 ms, 2.49 ms | 520/s, 1.93 ms, 32.59 ms | 13.7x |
| POST JSON, 2.4 kB | 47,674/s, 0.04 ms, 0.40 ms | 1,595/s, 0.66 ms, 11.06 ms | 68/s, 15.52 ms, 395.28 ms | 23.5x |
| POST form, 9.3 kB | 44,426/s, 0.05 ms, 0.42 ms | 2,184/s, 0.49 ms, 7.95 ms | 111/s, 9.30 ms, 161.14 ms | 19.7x |
| GET, SQL injection | 67,851/s, 0.04 ms, 0.31 ms | 7,455/s, 0.16 ms, 2.49 ms | 690/s, 1.45 ms, 25.03 ms | 10.8x |
| Worker memory after the run, MB | 2 | 34 | 32 | |

Requests per second with 16 connections, median latency with one connection, 99th percentile with 16. Median of five rounds in which the engines took turns; the request rate of an engine varied by at most 7% between rounds.

- **Both engines do the same work.** Same CRS 4.32.0 at paranoia level 1, same settings, blocking on. Both answered 200 to the first four requests and 403 to the last.
- **The build of ModSecurity is a good one.** Version 3.0.19 with PCRE2, YAJL and libxml2, connector 1.0.6, default options. It passes 5,470 of the 5,478 CRS tests in our runner. Without YAJL and libxml2 it does not look into JSON and XML bodies and appears much faster.
- **The machine is a shared virtual one** of GitHub Actions: AMD EPYC 9V74, four processors, one for the single nginx worker and two for the load generator. The proportions say more than the numbers.
- **It is a worst case for both.** nginx only sends a file of six bytes. With a real application behind it, the share of either engine is much smaller. The latency column shows what a request costs.
- **99th percentile with 16 connections** is mostly waiting for the one worker. The load generator is a closed loop, so independent clients would see worse.

The images are made from this table with `python3 bench/chart.py`.

## Earlier: version 0.2.0

Run on 2026-12-23 with an earlier `bench.py`, one round, on a virtual machine with two cores and ModSecurity 3.0.16.

| Request | no engine | tripfuse | ModSecurity |
|---|---|---|---|
| GET | 78,451/s, 0.01 ms | 2,845/s, 0.39 ms | 723/s, 1.52 ms |
| GET, 6 parameters | 65,358/s, 0.05 ms | 2,143/s, 0.34 ms | 507/s, 2.00 ms |
| POST JSON, 2.4 kB | 69,865/s, 0.05 ms | 449/s, 1.80 ms | 66/s, 16.51 ms |
| POST form, 9.3 kB | 56,135/s, 0.04 ms | 778/s, 1.08 ms | 111/s, 9.28 ms |
| GET, SQL injection | 87,479/s, 0.05 ms | 2,200/s, 0.27 ms | 395/s, 3.04 ms |
| Worker memory after the run, MB | 3 | 35 | 39 |

Requests per second with 16 connections, and median latency with one connection. One nginx worker, small static file, CRS at paranoia level 1, blocking on.

The load generator is a closed loop: a connection sends its next request when it has the answer. So a stalled server also slows the load down, and the 99th percentile that `bench.py` prints looks better than what independent clients would see. The table above is from before the script printed it.

## After the performance work

The table above is from tripfuse 0.2.0. The following is from another machine, a laptop with an Intel Core i5-1135G7, so **compare only within this table**. Same requests, nginx 1.30.9, one worker, 16 connections, median of three runs. ModSecurity was not run again.

| Requests per second | no engine | NAXSI | tripfuse, NAXSI rules | tripfuse, CRS, before | tripfuse, CRS, now |
|---|---|---|---|---|---|
| GET | 62,362 | 35,721 | 32,348 | 4,111 | 4,457 |
| GET, 6 parameters | 62,964 | 26,660 | 27,520 | 3,115 | 3,635 |
| POST JSON, 2.4 kB | 56,887 | 3,114 | 6,214 | 554 | 855 |
| POST form, 9.3 kB | 51,645 | 1,214 | 12,188 | 950 | 1,365 |
| GET, SQL injection | 63,242 | 29,175 | 25,505 | 3,404 | 3,775 |

The columns for no engine, NAXSI and "before" are from a run earlier the same day, the other two from after the change. The script is not in the repository yet; `bench.py` does not know NAXSI.

For the two columns with NAXSI rules the limits were set so high that nothing was refused, so both engines did all their work. With ordinary limits NAXSI stops earlier than tripfuse: it refused the JSON body 14,547 times a second, tripfuse 7,082 times.

A deny list with 100,000 networks and an event for every request lowered GET with CRS from 4,394 to 4,282 requests per second. Clients on the list were refused 91,668 times a second.

### 2026-12-24

The same laptop, both versions side by side on one core, median of five runs:

| Requests per second | CRS, `68c2097` | CRS, now | | NAXSI rules, `68c2097` | NAXSI rules, now | |
|---|---|---|---|---|---|---|
| GET | 4,138 | 6,106 | +48% | 32,215 | 33,410 | +4% |
| GET, 6 parameters | 3,163 | 5,071 | +60% | 28,516 | 29,535 | +4% |
| POST JSON, 2.4 kB | 560 | 1,320 | +136% | 6,236 | 6,871 | +10% |
| POST form, 9.3 kB | 926 | 1,685 | +82% | 12,426 | 12,378 | 0% |
| GET, SQL injection | 3,480 | 5,056 | +45% | 26,758 | 28,431 | +6% |

"Now" is `94edba5`. The slowest texts the fuzzer found, 100 kB each, take 59 and 69 ms since `20fb98b`, before 343 and 304 ms. A later run found a slower one: 101 ms, before 408 ms. The time grows in proportion to the length.

`tripfuse_metrics` costs less than 1% with NAXSI rules, median of nine runs, and nothing that stands out from the noise with CRS (-0.7 to -3.7%, median of five on a busier machine). Timing every request instead of one in 16 took up to 11% with NAXSI rules.

### Later on 2026-12-24: less work around the rules

A request without parameters spent a third of its time in the engine on memory management and a sixth on walking through the rules. Whole nginx, one worker, 16 connections, `0911743` and the new version by turns on the same core, median of five runs, on a laptop that was also doing other things. **Compare only within the table.**

| Requests per second | CRS, `0911743` | CRS, now | | NAXSI rules, `0911743` | NAXSI rules, now | |
|---|---|---|---|---|---|---|
| GET | 5,603 | 7,448 | +33% | 33,070 | 39,075 | +18% |
| GET, 6 parameters | 4,310 | 5,778 | +34% | 29,268 | 32,880 | +12% |
| POST JSON, 2.4 kB | 1,118 | 1,280 | +15% | 6,300 | 8,176 | +30% |
| POST form, 9.3 kB | 1,575 | 2,016 | +28% | 11,233 | 12,456 | +11% |
| GET, SQL injection | 4,873 | 6,831 | +40% | 26,816 | 31,896 | +19% |

In the engine alone, a form of 128 kB made of attack strings takes 23 ms, before 28 ms. A form with 1,000 short parameters: 1.7 ms, before 1.8 ms. The master process needs 32 MB with CRS, before 27 MB; the workers share it.

What changed: a table of eight-byte masks decides which rules to pass over, so that the rules themselves are not touched; TX variables have numbers instead of names; the tables of one request are cleared and given to the next; and the prefilter has one look-up for each byte ([ADR 5](adr/0005-prefilter.md)). No check was left out: 204,128 random requests at paranoia level 4 gave the same rules, variables and data as before.

## Versions of the run of 2026-12-23

nginx 1.30.9, OWASP CRS 4.32.0, tripfuse 0.2.0, ModSecurity 3.0.16 with PCRE2, YAJL and libxml2, ModSecurity-nginx from its main branch, everything built with default options. A virtual machine with two CPU cores; the load generator ran on the same machine.

## Reading the numbers of 2026-12-23

- **They are rough.** Client and server shared two cores, and the same case varied by up to 40% between runs. The order of the engines did not change.
- **The baseline does nothing but send a file from memory.** With a real application behind nginx, the share of the engine is much smaller. The latency column shows what a request costs.
- **Build ModSecurity with YAJL and libxml2.** Without them it does not look into JSON and XML bodies, appears more than ten times faster on JSON, and fails about 250 CRS tests. Our own first run made that mistake.

## CRS tests in the same runner

| Engine | Passed of 5,478 |
|---|---|
| tripfuse 0.2.0 | 5,478 |
| ModSecurity 3.0.16 | 5,470 |

At that time the runner left out 38 of the 5,516 tests, those in files that end in `.yml`. For ModSecurity, 4 of the 8 failures need a Unicode mapping file that this setup does not load; the other 4 concern multipart headers and were not investigated.

## Worst case

Time in the engine alone, from `engine/examples/profile.rs`:

| Form body | Time |
|---|---|
| 1,000 short arguments | 10 ms |
| 100 kB of ordinary text | 8 ms |
| 15 kB made of CRS attack strings | 6 ms |
| 150 kB made of CRS attack strings | 100 ms |
| 1.5 MB made of CRS attack strings | 550 ms |

The time grows with the size of the body, not faster, but it blocks a worker. This is why `rules/recommended.conf` limits bodies to 128 kB.
