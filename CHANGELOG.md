# Changelog

What an operator has to check before a new version is in [docs/upgrading.md](docs/upgrading.md).

## 0.3.0-alpha.3

**Update if you use an earlier version and `error_page` leads to a named location:** a refused request could still get the file it asked for, or reach the application. Still for testing only, with `tripfuse detect;`.

- **Security:** `error_page 403 @name` without a content handler such as `proxy_pass`, for example with `root` or `try_files $uri`, served the refused URI. For `/`, the request could reach the application by way of the index file.
- **Security:** after `rewrite ^ /denied last;` in a named location, the service behind `/denied` got the arguments of the refused request.
- Eight groups of faults in the C module, found by [a review](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/docs/reviews/2026-12-31-c-module-review.md): among them an `[alert]` in the log after a refused response, `client_body_in_file_only` without effect, and refusals for the size of a response without a reason in the log.
- `tripfuse_decoy_file` in a server adds to those in `http` instead of replacing all of them.
- `SecDefaultAction` with a status outside 300 to 599 is an error, as in `SecRule`.
- What to check before the update: [docs/upgrading.md](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/docs/upgrading.md).

## 0.3.0-alpha.2

**Update if you use 0.3.0-alpha.1:** requests could get past the rules, and refused responses could reach the client. Still for testing only, with `tripfuse detect;`. The fixes have not been reviewed by a second person yet.

- **Security:** ways around the rules and leaks of refused responses, found by trying all published ModSecurity advisories. See [the review](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.2/docs/reviews/2026-12-30-modsecurity-advisories.md).
- A rule that adds to a variable with every match, such as `setvar:tx.a=%{tx.a}%{tx.a}`, could take all memory. One request can now build 16 MB of such texts.
- **Security:** bodies that some applications read differently, found by comparing with parsers of Python, PHP, Node and Java. See [docs/parsers.md](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.2/docs/parsers.md).
- The CRS tests also run with `go-ftw`: all 5,516 pass. Our own runner had left out 38 of them.
- What to check before the update: [docs/upgrading.md](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.2/docs/upgrading.md).

## 0.3.0-alpha.1

The first release with files to download. **For testing, with `tripfuse detect;`.** It has never run in production, and nobody with nginx module experience has reviewed the C module yet.

- Container images with the module in the official nginx image, for amd64 and arm64, and one to try it out with OWASP CRS 4.32.0.
- Modules for nginx 1.30.9 and 1.31.11, taken from these images. They were tried only there. On another system, build from source.
- Decoy files with planted credentials, and watching instead of refusing the clients that use them.
- Kinds of agents: what an agent proves is kept apart from what it claims.
- One JSON event per refused request, and metrics for Prometheus.
- A limit for the processor time of one request.
- More requests per second with CRS, see [the benchmarks](docs/benchmarks.md).
- Fuzz targets and a soak test.

## 0.2.0

The inspection engine for nginx: SecLang and NAXSI rules, all tests of OWASP CRS 4.32.0, agents proven by signature, decoy paths, and a policy for post-quantum key exchange. Never published as a release.

The controller, which came before the engine, has [its own changelog](controller/CHANGELOG.md).
