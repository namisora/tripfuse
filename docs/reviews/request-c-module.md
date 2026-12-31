# Wanted: a review of the nginx module

For somebody who has written or maintained nginx modules in C. You need to know neither Rust nor this project.

- What: `nginx/ngx_http_tripfuse_module.c`, about 3,000 lines, and its interface to the engine, `nginx/tripfuse.h`, about 100 lines
- Version: [`v0.3.0-alpha.3`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c). All links below lead there
- State: written by an AI agent and reviewed only by AI agents. No person who knows nginx modules has read it
- Why it matters: until this review is done, the module should only report (`tripfuse detect;`) and not block in production

## What the module does

It hands each request to an inspection engine, a static library in Rust, and refuses the request if a rule says so. If asked to, it also holds back the response until its body was inspected. Everything runs in the nginx worker, without threads.

| Step | Where |
|---|---|
| Access phase: request line and headers, then the body, read asynchronously | [`access_handler`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1914), [`inspect`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1716), [`body_ready`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L974), [`collect_body`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L996) |
| Response: header and body filter | [`header_filter`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1994), [`hold_body`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2092), [`body_filter`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2175), [`pass_on`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2151) |
| Log phase: events and counters | [`log_handler`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2255) |
| Shared memory: clients that are on hold, counters | [`init_zone`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L830), [`client_find`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L460), [`tracker_hold`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L592), [`metrics_init`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L3078) |
| Configuration | [`merge_conf`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2617), [`compile`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2570) |

## Where to look first

The first two groups are the most valuable. If you have an hour, look only at those.

**1. Refused requests and their error pages.** New in this version, and only tested by their author.

- [`drop_body`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1662) removes the body of a refused request, so that the service behind `error_page 403 /uri` does not get it. Is it safe to change `request_body` and `headers_in` this way, also with keep-alive, HTTP/2, `proxy_request_buffering off` and `post_action`?
- [`inspect`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1716), the branch for `ctx->blocked`: can a refused request still reach a content handler?

**2. Responses.**

- [`refuse_response`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1972) replaces a response with `ngx_http_filter_finalize_request`. [`pass_on`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2151) makes sure that nothing of the original follows when that returns `NGX_AGAIN`. Does it hold for subrequests, `sendfile`, upstream buffering and buffers that are `last_in_chain` or `flush`?
- [`hold_body`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L2092) keeps the buffers of the response. Are they copied where they have to be? The module does not set `r->buffered` while it holds something back; is that a mistake?

**3. Reading the body.** [`access_handler`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L1914) and [`body_ready`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L974): reference counts, resuming the phases, a client that goes away in the middle, a body in a temporary file, HTTP/2.

**4. Context after internal redirects.** nginx clears the module contexts then. [`find_ctx`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L872) gets ours back from the pool cleanup handler. Is that sound for named locations, `error_page` and `try_files`?

**5. Shared memory.** [`client_find`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L460) removes old entries while other workers wait for the lock. [`init_zone`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L830) runs again on reload. What happens if a worker dies while it has the lock, and with another size of the zone after a reload?

**6. The border to Rust.** Who owns the memory behind each `tf_str`, and how long is it valid? Panics are caught on the Rust side, in `engine/src/ffi.rs`; [`engine_failed`](https://github.com/namisora/tripfuse/blob/v0.3.0-alpha.3/nginx/ngx_http_tripfuse_module.c#L893) decides what happens then.

## What was already checked

| Check | Result |
|---|---|
| 125 tests against a real nginx, 1.30.9 and 1.31.11 | Pass |
| The same with AddressSanitizer, 1.30.9 | No report. Leak detection was off |
| All 5,516 tests of OWASP CRS 4.32.0 through nginx | Pass |
| [Soak test](../long-runs.md), five times 5 h 15 min, with reloads | Memory levels off. This was before the changes of group 1 and `pass_on` |
| [Advisories](2026-12-30-modsecurity-advisories.md) of the ModSecurity connector, 14 | 4 applied and are fixed |

Not covered by any long run: TLS, HTTP/2, large uploads. HTTP/3 is not tested at all.

## Build and try

```bash
git clone -b v0.3.0-alpha.3 https://github.com/namisora/tripfuse && cd tripfuse
sudo apt-get install gcc make git curl python3-yaml libpcre2-dev zlib1g-dev libssl-dev    # Debian, Ubuntu; and Rust 1.85+
tests/all.sh    # some minutes; fetches nginx, CRS and NAXSI into .work/
```

After that, for the module alone: `make && make install` in `.work/release-1.30.9`, and `NGINX_PREFIX=$PWD/.work/install-release-1.30.9 python3 -m unittest tests/nginx/test_module.py`.

## How to answer

- **A way around the engine, a crash, a memory error or a leak:** [privately](https://github.com/namisora/tripfuse/security/advisories/new), please, not in an issue.
- **Everything else:** an issue, or a file in `docs/reviews/`.

For each finding, the place, what happens and how to trigger it are enough. A rough severity helps: crash or bypass, wrong in rare cases, style. Please also say **what you read and found in order**, and what you did not get to; that is as useful as a finding. A partial review is welcome.
