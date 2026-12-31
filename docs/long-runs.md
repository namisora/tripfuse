# Long runs

What fuzzing and the soak test found when they ran for hours: five runs one after the other, 28 to 30 December 2026, on shared GitHub runners. The first was on `main` at `8a89780`, the others at `d3fae23`, which differs only in documents. Logs: [1](https://github.com/namisora/tripfuse/actions/runs/52226369458), [2](https://github.com/namisora/tripfuse/actions/runs/52311514758), [3](https://github.com/namisora/tripfuse/actions/runs/52429485287), [4](https://github.com/namisora/tripfuse/actions/runs/52474472439), [5](https://github.com/namisora/tripfuse/actions/runs/52532280671).

**No crash, no sanitizer report, no wrong answer. In the last run, 14 inputs of the target `rules` took longer than 20 seconds; later runs showed why, see below.** This lowers the odds of a fault; it does not prove that there is none.

## Fuzzing

Each target ran for 26 h 15 min in total, five times 5 h 15 min on one runner with 4 processes. Each run began with the inputs that the one before had kept. An input that takes longer than 20 seconds, or a process that needs more than 3 GB, counts as a finding.

| Target | What it feeds | Inputs tried | Crashes | Too slow |
|---|---|---|---|---|
| `bodies` | Body parsers | 1,662 million | 0 | 0 |
| `agents` | Agent signatures | 806 million | 0 | 0 |
| `transforms` | Transformations | 270 million | 0 | 0 |
| `rules` | SecLang parser, then a request against the rules | 13.5 million | 0 | **14** |
| `request` | Whole requests against all of CRS | 2.8 million | 0 | 0 |

**The 14 slow inputs** are rule files that the fuzzer made up, each with a request to try them on. A client cannot send rules; they come from the operator. The workflow did not keep them, but two later runs, on 30 and 31 December, stopped at inputs of the same kind and kept them. Each is a regular expression with nested repetitions that would need more than 64 MB. The engine refuses it as intended, after 0.6 to 2.2 seconds; with the sanitizer, twice per input and four processes on the runner, that is more than 20 seconds. In fuzz builds the limit is now 8 MB, where the refusal takes 0.07 seconds and all of CRS still loads. `rules` has to run for 24 hours again.

`request` is by far the slowest, between 3 and 13 inputs per second and process, so it is also the least explored. In the later runs a good part of its time went into reading the kept inputs again. Those are included in the numbers above.

## Soak test

Three kinds of run, each five times for 5 h 15 min, with nginx started anew every time: nginx 1.30.9 with two workers and CRS 4.32.0, clean requests, attacks, damaged HTTP, slow clients, and clients that go away in the middle. Once a second a clean request had to get 200, or 403 if its address was on hold for an earlier attack, and an attack 403. Memory is the private memory of the larger worker, read once a minute. The table has the lowest and highest value of the five runs.

| Run | Requests, all five | Largest worker after 30 min | Largest worker at the end | Highest |
|---|---|---|---|---|
| No reload | 18.8 million | 29-30 MB | 31-32 MB | 34 MB |
| Reload every 5 minutes | 18.8 million | 41-43 MB | 46-47 MB | 51 MB |
| Reload every 5 minutes, AddressSanitizer | 9.4 million | 569-588 MB | 609-621 MB | 632 MB |

With reloads the memory grows during the first hour and then stays between 41 and 51 MB per worker. AddressSanitizer needs much more memory by design; that run looks for memory errors, not for consumption. Leak detection was off in it.

Five runs of 5 h 15 min are not one of 12 hours, which the [plan for 0.3](plans/0.3.md) first asked for: what only shows after 6 hours would not be seen here. This was accepted, as there is no machine for a longer run.

Not covered: TLS, HTTP/2, large uploads, and more than about 200 requests per second.

## Repeat it

```bash
cd engine && cargo fuzz run bodies -- -fork=4 -ignore_timeouts=0 -ignore_ooms=0 -max_total_time=18900 -timeout=20 -rss_limit_mb=3000
python3 bench/soak.py --nginx PREFIX --crs /path/to/coreruleset --dir DIR --hours 5.25 --reload 300
```

Or start the workflow [`long`](../.github/workflows/long.yml) by hand in a fork. It keeps the corpus for the next run.
