# Long runs

What fuzzing and the soak test found when they ran for hours: the run of 28 December 2026 on `main` at `8a89780`, on shared GitHub runners. [Log of the run](https://github.com/namisora/tripfuse/actions/runs/52226369458).

**No crash, no timeout, no sanitizer report, no wrong answer.** This lowers the odds of a fault; it does not prove that there is none. The [plan for 0.3](plans/0.3.md) asks for longer runs than these.

## Fuzzing

Each target ran for 5 h 15 min on one runner with 4 processes. An input that takes longer than 20 seconds, or a process that needs more than 3 GB, counts as a finding.

| Target | What it feeds | Inputs tried | Findings |
|---|---|---|---|
| `bodies` | Body parsers | 882 million | 0 |
| `agents` | Agent signatures | 168 million | 0 |
| `transforms` | Transformations | 62 million | 0 |
| `rules` | SecLang and NAXSI parsers | 4.4 million | 0 |
| `request` | Whole requests against all of CRS | 1.0 million | 0 |

`request` is by far the slowest, about 13 inputs per second and process, so it is also the least explored. An earlier run of the same length had no findings in the other four targets either; its log is no longer available, and it did not test `request` properly.

## Soak test

Three runs of 5 h 15 min each, nginx 1.30.9 with two workers and CRS 4.32.0: clean requests, attacks, damaged HTTP, slow clients, and clients that go away in the middle. Once a second a clean request had to get 200, or 403 if its address was on hold for an earlier attack, and an attack 403. Memory is the private memory of the larger worker, read once a minute.

| Run | Requests | Largest worker after 30 min | Largest worker at the end | Highest |
|---|---|---|---|---|
| No reload | 3.76 million | 29 MB | 31 MB | 34 MB |
| Reload every 5 minutes | 3.76 million | 42 MB | 47 MB | 51 MB |
| Reload every 5 minutes, AddressSanitizer | 1.89 million | 571 MB | 612 MB | 626 MB |

With reloads the memory grows during the first hour and then stays between 42 and 51 MB per worker. AddressSanitizer needs much more memory by design; that run looks for memory errors, not for consumption. Leak detection was off in it.

Not covered: TLS, HTTP/2, large uploads, and more than about 200 requests per second.

## Repeat it

```bash
cd engine && cargo fuzz run bodies -- -fork=4 -max_total_time=18900 -timeout=20 -rss_limit_mb=3000
python3 bench/soak.py --nginx PREFIX --crs /path/to/coreruleset --dir DIR --hours 5.25 --reload 300
```

Or start the workflow [`long`](../.github/workflows/long.yml) by hand in a fork. It keeps the corpus for the next run.
