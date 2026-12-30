# tripfuse

**An open-source request inspection engine that runs inside nginx, aimed at enterprise sites with high traffic.** It finds and refuses attacks before they reach your application. It uses the rules you already know, OWASP CRS and NAXSI, and adds what they were not made for: telling legitimate AI agents from hostile ones, and keeping an eye on post-quantum TLS.

> **Status: alpha, for testing only.** All official CRS tests pass, but only AI agents have reviewed the code so far, and it has never run in production. Use `tripfuse detect;`, which reports and never blocks. The [plan for 0.3](docs/plans/0.3.md) and the [list of gaps](docs/prior-art.md#gaps) say what is missing.

## Try it

One command, no compiler. The image is the official nginx with the module and OWASP CRS. It reports and never blocks:

```bash
docker run --rm -p 8080:80 ghcr.io/namisora/tripfuse:demo
```

Send it an attack from another terminal, and the first one prints an event:

```bash
curl "http://localhost:8080/?id=1%27%20or%201=1--%20-"
```
```json
{"time":"2026-12-28T03:29:27+00:00","client":"172.17.0.1","method":"GET","host":"localhost:8080","path":"/","status":200,"action":"detected","reason":"rule","score":5,"rules":[{"id":942100,"in":"ARGS:id"},{"id":949110,"in":"TX:blocking_inbound_anomaly_score"}],"rules_total":2}
```

In front of your own application, and blocking (then the answer is 403):

```bash
docker run --rm -p 8080:80 -e UPSTREAM=http://host.docker.internal:3000 -e MODE=on \
    --add-host host.docker.internal:host-gateway ghcr.io/namisora/tripfuse:demo
```

Did it report a request that was fine, or miss one that was not? Please [tell us](https://github.com/namisora/tripfuse/issues/new/choose).

## Why another engine

nginx users mostly choose between ModSecurity, which runs almost every rule on every request, and NAXSI, which is light but has its own rule format. Neither says anything about automated clients beyond matching a `User-Agent`, which anyone can copy. tripfuse tries to close these gaps:

| | |
|---|---|
| **Existing rules, unchanged** | SecLang and NAXSI rule files load as they are. Anything unsupported is an error at start-up, never a rule that is silently skipped |
| **Fast on clean traffic** | One scan decides which of the hundreds of rules could match at all. The others never run |
| **Safe with hostile input** | Parsing and matching are written in Rust, and regular expressions run in linear time. The C module only connects the engine to nginx |
| **Legitimate agents** | Prove who they are with signed requests ([Web Bot Auth](https://datatracker.ietf.org/doc/draft-ietf-webbotauth-httpsig-protocol/)). The rules still apply to them |
| **Hostile agents** | Are judged by behaviour: touching decoy paths, using credentials planted in decoy files, or probing at machine speed. A client is held for a limited time, and one behavioural signal alone is never enough |
| **Post-quantum TLS** | nginx and OpenSSL do the cryptography. tripfuse shows which clients still use classical key exchange, and can require a hybrid one per location |

## How it works

```
request ─► nginx (TLS) ─► tripfuse module ─► engine ─► your application
                              │                │
                              │                ├─ parse: query, cookies, form, multipart, JSON, XML
                              │                ├─ one scan: which rules could match?
                              │                └─ run those rules, add up the score
                              ├─ decoys and client behaviour (shared memory)
                              └─ agent signature, TLS key exchange
```

Everything happens in the nginx worker, without another process or network hop. The reasons behind the design are in the [decision records](docs/README.md#decisions).

## Results

OWASP CRS 4.32.0, official regression tests: **5,516 of 5,516** pass, both with [our runner](tests/crs/run.py) and with `go-ftw`, the program of the CRS project.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/bench-dark.svg">
  <img alt="Requests per second of one nginx worker with OWASP CRS. GET: tripfuse 8,353, ModSecurity 766. GET with 6 parameters: 7,125 and 520. JSON of 2.4 kB: 1,595 and 68. Form of 9.3 kB: 2,184 and 111. SQL injection: 7,455 and 690." src="docs/images/bench-light.svg" width="760">
</picture>

One nginx worker, 16 connections, the same CRS at paranoia level 1, blocking on, ModSecurity 3.0.19. An ordinary GET takes 0.15 ms with tripfuse and 1.32 ms with ModSecurity. Without an engine nginx answers it 68,016 times a second, so inspection is never free. Measured on a shared virtual machine: trust the proportions more than the numbers.

Versions, method and limits of this comparison: [docs/benchmarks.md](docs/benchmarks.md).

Five fuzz targets ran for 26 hours each, and nginx with the module five times for 5 h 15 min under mixed traffic, with and without reloads and with AddressSanitizer: no crash, and memory levels off. Still open: a few made-up rule files took more than 20 seconds to process. Numbers and gaps: [docs/long-runs.md](docs/long-runs.md).

## Install

Needs Rust 1.85+, a C compiler, PCRE2, zlib and OpenSSL. For post-quantum key exchange OpenSSL must be 3.5 or later.

```bash
git clone https://github.com/namisora/tripfuse
(cd tripfuse/engine && cargo build --release)

git clone --depth 1 -b release-1.30.9 https://github.com/nginx/nginx && cd nginx
auto/configure --with-compat --with-http_ssl_module --with-http_v2_module --add-dynamic-module=../tripfuse/nginx
make modules          # objs/ngx_http_tripfuse_module.so
```

Modules for the official nginx images are among the [release files](https://github.com/namisora/tripfuse/releases). Images without a configuration are there too, as `ghcr.io/namisora/tripfuse:VERSION-nginx1.30.9`; nginx loads the module once `nginx.conf` says so. To build such an image yourself:

```bash
docker build --build-arg NGINX=1.30.9 -t tripfuse .
```

The module must be built from the same nginx version as the server that loads it. Coming from an earlier version, read [docs/upgrading.md](docs/upgrading.md).

## Use

```nginx
load_module modules/ngx_http_tripfuse_module.so;

server {
    tripfuse            detect;
    tripfuse_rules_file /etc/tripfuse/rules/recommended.conf;
    tripfuse_rules_file /etc/tripfuse/crs/crs-setup.conf;
    tripfuse_rules_file /etc/tripfuse/crs/rules.conf;
}
```

[examples/nginx.conf](examples/nginx.conf) shows everything together. Log lines contain `[id "942100"]` like those of ModSecurity.

All directives, variables, events and metrics, agents, decoy files and NAXSI rules: **[docs/reference.md](docs/reference.md)**.

## Known limits

Please read [docs/limits.md](docs/limits.md) before you rely on it. The most important ones:

- **Rules only find what they describe.** Inspecting requests reduces risk; it does not repair an application.
- **It costs processor time in the nginx worker.** An ordinary request takes about a millisecond, 100 kB of hostile text can take 0.2 s.
- **Not supported:** persistent collections (`ip.*`, `global.*`), regex look-around, Lua, ModSecurity audit logs, compressed responses from the application. Rules with persistent collections load with a warning, and that part of them does nothing.
- **Applications rename things.** PHP makes `a_b` of `a.b`, for example. [Compared with real parsers](docs/parsers.md): what was fixed, and the differences that stay.
- **Not tested:** HTTP/3, WebSocket messages, Windows.

## Take part

[CONTRIBUTING.md](CONTRIBUTING.md) says how to build, test and send a change. Good places to begin are the [issues for a first contribution](https://github.com/namisora/tripfuse/contribute), the [plan for 0.3](docs/plans/0.3.md) and the [roadmap](docs/roadmap.md).

**Most wanted: a review of the [C module](nginx/ngx_http_tripfuse_module.c) by someone who knows nginx modules.** The author's notes say [where to look first](docs/reviews/2026-12-23-engine-author-notes.md#where-a-reviewer-should-look-first). Cases where the engine and your framework read a body differently are just as welcome.

Security problems: please report them [privately](SECURITY.md). Related projects, with strengths, weaknesses and our gaps: [docs/prior-art.md](docs/prior-art.md).

The project began as an event-log controller for limited, self-reverting containment. It still works and lives in [controller/](controller/).

## License

Apache-2.0
