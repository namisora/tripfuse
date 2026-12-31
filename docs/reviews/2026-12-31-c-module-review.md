# Review of the nginx C module (`v0.3.0-alpha.2`)

- Date: 2026-12-31
- Reviewer: whoever opened [pull request 12](https://github.com/namisora/tripfuse/pull/12). Whether that was a person or an AI agent is not recorded
- Code: `v0.3.0-alpha.2`, `nginx/ngx_http_tripfuse_module.c`, `nginx/tripfuse.h`, `engine/src/ffi.rs`
- **Still needed:** the fixes in this change were written by the reviewer, so another reviewer still needs to sign off on the diff before merge.

Every area in [the review request](request-c-module.md) was read against the nginx 1.30.9 source (`src/http/`, `src/http/v2/`, `src/core/ngx_cycle.c`, `src/os/unix/ngx_process.c`). There are 12 new tests in `tests/nginx/test_module.py` (`CModuleReview`). On the module of `v0.3.0-alpha.2`, 8 of them fail; the other 4 also pass there.

## Findings

| # | Area | Severity | Place | What happened | State |
|---|---|---|---|---|---|
| 1 | 1. Refused requests | **Bypass (High)** | `inspect` (`ctx->blocked`) | A named `error_page 403 @name` without `clcf->handler` (e.g. `root html;` or `try_files $uri =403;`) bypassed the `clcf->handler` guard and served the refused URI directly via `ngx_http_static_module` (or other `NGX_HTTP_CONTENT_PHASE` handlers). | Fixed with `content_guard` in `NGX_HTTP_CONTENT_PHASE`; `test_named_error_page_without_handler_does_not_serve_refused_uri` |
| 2 | 1. Refused requests | **Wrong in rare cases / Desync (High)** | `drop_body`, `pass_t` | `body_read` lived in `pass_t`, so an internal redirect to a location with different rules (`end_pass`) cleared `body_read` even though `r->request_body` was already read; a phase-1 refusal in the second location then broke `error_page 403 /uri`. In addition, `drop_body` left `r->request_body->temp_file`/`buf` and `r->headers_in.transfer_encoding` set, and set `content_length_n = 0` on `GET` error pages (causing `proxy_pass` to send `Content-Length: 0` on a `GET`). | Fixed (`body_read` moved to `ctx_t`; `temp_file` cleaned up; `content_length_n = -1` for `GET`/`HEAD`, `0` otherwise; `headers_in.headers` entries keep their hash intact because `proxy_pass`/`grpc_pass` rely on `header[i].hash` to suppress `Content-Length` and `Transfer-Encoding`); `test_drop_body_after_redirect_switches_rules`, `test_drop_body_clears_headers_and_temp_file_and_keepalive`, `test_http2_drop_body_on_error_page` |
| 3 | 2. Responses | **Crash / Alert & Upstream Drain (High)** | `pass_on` | After `ngx_http_filter_finalize_request` returned `NGX_AGAIN` and the replacement error page finished flushing (`!r->connection->buffered && r->out == NULL`), any subsequent original chunk arriving in `body_filter` caused `pass_on` to call `next_body_filter(r, NULL)`. `ngx_http_write_filter` rejects an empty chain with `[alert] the http output chain is empty` and `ngx_debug_point()`. When `next_body_filter(r, NULL)` returned `NGX_OK`, `pass_on` also returned `NGX_OK` instead of `NGX_ERROR`, allowing upstream to keep streaming the discarded response. | Fixed (`pass_on` returns `NGX_ERROR` once `!r->connection->buffered && r->out == NULL` or when flushing returns `NGX_OK`, matching `ngx_http_image_filter_module`; preserves `NGX_HTTP_V2_BUFFERED` in `r->connection->buffered`); `test_phase3_refusal_stalled_upstream_no_empty_output_chain_alert`, `test_7hhv_x783_78j8_refused_in_phase_3_with_a_stalled_page` |
| 4 | 2. Responses | **Wrong / Contract violation (High)** | `header_filter`, `hold_body`, `body_filter` | (a) Rejecting a response over `SecResponseBodyLimit` set `ctx->blocked = 1` without setting `ctx->reason = REASON_SIZE` or logging a warning, and buffered up to `limit` bytes even when `content_length_n` already exceeded `limit`. (b) `hold_body` silently discarded `in_file` buffers if `!ngx_buf_in_memory(in->buf)` and dropped `b->flush`. (c) `body_filter` used `conf->rules` instead of `ctx->pass.rules`, only called `find_ctx` on `r->filter_finalize` (missing `r->internal`), left `ctx->pass.held` set on early return, did not set `ctx->ended` on `r->header_only`, and could return HTTP status codes (`rc > NGX_OK`) from a body filter. | Fixed (`response_too_large` helper in `header_filter` and `body_filter`; reject non-memory `in_file` buffers; preserve `b->flush`; use `ctx->pass.rules` and `find_ctx`; convert `rc > NGX_OK` to `NGX_ERROR`); `test_response_over_limit_records_size_reason_and_metric` |
| 5 | 3. Reading the body | **Wrong / Leak (Medium)** | `inspect`, `body_ready`, `collect_body` | (a) `inspect` unconditionally set `r->request_body_in_persistent_file = 0`, breaking `client_body_in_file_only on;`. (b) If `ngx_http_read_client_request_body` returned `NGX_ERROR`, `r->main->count` was not decremented (nginx only decrements for `rc >= NGX_HTTP_SPECIAL_RESPONSE`). (c) `body_ready` did not use `find_ctx` or check `ctx == NULL`. (d) `collect_body` did not guard `total < 0` or `b->file == NULL || b->file->fd == NGX_INVALID_FILE`. | Fixed; `test_client_body_in_file_only_preserved`, `test_client_abort_mid_body` |
| 6 | 4. Context & redirects | **Wrong in subrequests (Medium)** | `find_ctx`, `variable` | Subrequests share `r->pool` with `r->main` and have `r->internal == 1`. Calling `find_ctx(sr)` attached `r->main`'s context onto `sr`, and `VAR_EVENT` formatted `sr`'s status/fields together with `r->main`'s transaction. | Fixed (`find_ctx` always resolves on `r->main`; `VAR_EVENT` calls `event(r->main, ctx, &s)`); `test_subrequest_event_variable_uses_main_request` |
| 7 | 5. Shared memory | **Wrong eviction + Data race + Config (Medium)** | `client_find`, `metrics_handler`, `set_zone` | (a) When all 16 oldest LRU entries in `client_find` were actively held/watched, the loop fell off to the 17th-oldest entry instead of evicting the oldest entry. (b) `metrics_handler` read non-atomic `sh->clients`, `sh->evicted`, and `sh->holds` without locking `pool->mutex` and without NULL checks on `m` or `z[i].data`. (c) `set_zone` accepted an empty zone name (`:1m`) and characters (`"`, `\`, control bytes) that corrupt Prometheus metrics output. | Fixed; `test_invalid_tracker_zone_names_rejected`, `test_zone_size_change_on_reload` |
| 8 | 6. Border to Rust & Config | **Fail-open on panic / Config merge (High)** | `start`, `check_planted`, `enforce`, `engine_failed`, `foreign_referer`, `merge_conf`, `set_list` | (a) `start`, `check_planted`, `header_filter`, and `body_filter` ignored `TF_ERROR` from FFI calls (`check_planted` treated `-1` as `<= 0`, which could fail open if `run_phase` did not run again). (b) `merge_conf` dropped `http`-level `tripfuse_decoy_file`/`tripfuse_decoy_answer` when a `server` block also declared one, and omitted NULL checks on `ngx_array_push_n` and `tf_list_new`. (c) `enforce` called `ngx_memcpy` without checking `v.url.len > 0` and did not clamp `v.status` to `300..599` (note: `SecDefaultAction` in `engine/src/seclang.rs:938` also lacks the `300..600` range check that `SecRule` has). (d) `engine_failed` logged `"request refused"` in `detect` mode even though it passed the request. (e) `foreign_referer` called `ngx_strncasecmp(p, NULL, 0)` when `r->headers_in.server.len == 0`. | Fixed in the C module; `test_http_and_server_decoy_files_merge` |

## What was read and found in order

1. **Refused requests and `error_page` (`drop_body`, `inspect`, `access_handler`)**:
   - Verified `drop_body` against `ngx_http_proxy_module.c`, `ngx_http_fastcgi_module.c`, `ngx_http_grpc_module.c`, `ngx_http_request.c`, and `ngx_http_v2.c`.
   - Keep-alive, HTTP/2, and `proxy_request_buffering off`: safe once `ctx->body_read` is true and `!r->reading_body` (nginx has already drained the wire body and copied any pipelined bytes back to `r->header_in`; `ngx_http_read_client_request_body` clears `r->request_body_no_buffering` when `r->request_body != NULL`). When the body has not been read yet (phase 1 refusal), `drop_body` returns `NGX_DECLINED` so `ngx_http_special_response_handler` discards the body cleanly.
   - Important invariant confirmed: `drop_body` must **not** zero `h[i].hash` inside `r->headers_in.headers`, because `ngx_http_proxy_module` and `ngx_http_grpc_module` look up `header[i].hash` in `headers->hash` to skip `Content-Length` and `Transfer-Encoding`; zeroing `hash` caused `proxy_pass` to emit a stray `Transfer-Encoding: ` header.
   - Found findings #1 and #2.

2. **Responses (`refuse_response`, `header_filter`, `hold_body`, `body_filter`, `pass_on`)**:
   - Verified against `ngx_http_special_response.c`, `ngx_http_write_filter_module.c`, `ngx_http_copy_filter_module.c`, `ngx_http_v2_filter_module.c`, `ngx_http_image_filter_module.c`, and `ngx_http_upstream.c`.
   - **`r->buffered` question**: Not setting `r->buffered` while `ctx->pass.holding == 1` is **correct**. `ngx_http_writer` calls `ngx_http_output_filter(r, NULL)` while `r->buffered` is set; like nginx's own `ngx_http_image_filter_module` and `ngx_http_xslt_filter_module`, a filter waiting for more upstream input cannot flush on `in == NULL`, and setting `r->buffered` would cause a stall until `send_timeout`.
   - **Buffer copying**: `hold_body` copies all in-memory data into `r->pool` (`b->temporary = 1`) before marking incoming buffers consumed, which is safe for upstream buffer reuse (`proxy_buffering` / `ngx_event_pipe`) and `ngx_http_copy_filter` (`r->main_filter_need_in_memory = 1; r->filter_need_in_memory = 1;`).
   - Found findings #3 and #4.

3. **Reading the body (`access_handler`, `inspect`, `body_ready`, `collect_body`)**:
   - Verified `r->main->count` transitions across HTTP/1.1 synchronous preread, HTTP/1.1 asynchronous read, HTTP/1.1 timeout/client-abort/413, HTTP/2 preread (`in_closed`), and HTTP/2 asynchronous `DATA` frames (`ngx_http_v2_state_data`). The `r->main->count--` in `inspect` (async path) and `body_ready` (sync path) balances `ngx_http_read_client_request_body`'s `r->main->count++` except when `rc == NGX_ERROR`.
   - Verified `ngx_read_file` uses `pread()` on Linux and does not disturb the kernel file offset for downstream upstream/sendfile reads.
   - Found finding #5.

4. **Context after internal redirects (`find_ctx`, `new_ctx`, `ctx_cleanup`)**:
   - Verified every call site in nginx that zeroes `r->ctx`: `ngx_http_internal_redirect` (`r->internal = 1`), `ngx_http_named_location` (`r->internal = 1`), and `ngx_http_filter_finalize_request` (`r->filter_finalize = 1`). Pool cleanup runs in `ngx_http_free_request` after `log_handler`, so `r->pool->cleanup` outlives `ngx_http_terminate_request` cleanly.
   - Found finding #6 (subrequest pollution).

5. **Shared memory (`init_zone`, `client_find`, `tracker_*`, `fetch_*`, `metrics_*`)**:
   - Verified worker-death lock recovery: nginx master's `ngx_unlock_mutexes()` calls `ngx_shmtx_force_unlock(&sp->mutex, pid)` on every `ngx_slab_pool_t` in `ngx_cycle->shared_memory`. Because the module uses `pool->mutex`, a dead worker's lock is released automatically (as with `limit_req`/`limit_conn`, a SIGKILL mid-rbtree-rotation remains a general nginx slab-pool trade-off).
   - Verified zone size change on reload (`ngx_cycle.c:465-502`): when `shm.size` changes, nginx allocates a new shared memory segment and calls `init_zone(zone, NULL)`, initializing a fresh `tracker_sh_t` cleanly.
   - Found finding #7.

6. **Border to Rust (`nginx/tripfuse.h`, `engine/src/ffi.rs`) and configuration (`merge_conf`, `compile`, `plant`, `set_*`)**:
   - Audited memory ownership of every `tf_str` across `tripfuse.h` and `engine/src/ffi.rs`. All request/response strings passed into Rust are copied or consumed within the call; `tf_verdict.url` is copied into `r->pool` immediately in `enforce`; `tf_file.body` points into `Rc<Decoys>` owned by the cycle pool, which outlives all requests in that worker.
   - Found finding #8.

## Checks run

All commands ran in the `tf-build` container against nginx 1.30.9:

- Module tests (`NGINX_PREFIX=/src/.work/install-release-1.30.9 python3 -m unittest tests/nginx/test_module.py`): **137 of 137 pass** (12 new tests in `CModuleReview`).
- Official OWASP CRS 4.32.0 suite (`python3 tests/crs/run.py --nginx /src/.work/install-release-1.30.9 --crs /src/.work/crs-v4.32.0 --expected tests/crs/known-failures.txt`): **5,516 of 5,516 pass** (100%, 0 new failures).
- AddressSanitizer + UndefinedBehaviorSanitizer build of nginx 1.30.9 (`-fsanitize=address,undefined`, `ASAN_OPTIONS=detect_leaks=0:detect_odr_violation=0:halt_on_error=1`, `UBSAN_OPTIONS=print_stacktrace=1:halt_on_error=1`) running `CModuleReview`, `Advisories`, `Responses`, `Redirects`, and `Operations`: **0 ASan or UBSan errors in `ngx_http_tripfuse_module.c`** (only a pre-existing `ngx_pstrdup(NULL, 0)` UBSan report inside nginx core `src/core/ngx_string.c:84` on `nginx -t`).

## Not covered

- HTTP/3 (`ngx_http_v3_read_request_body` and QUIC streams) was not tested.
- A multi-hour soak test with reloads after these changes has not yet been re-run.

## Second reading

By Claude Opus 5.6, an AI agent, on 2026-12-31. It read the diff and ran all 137 module tests, also with AddressSanitizer on nginx 1.31.11: no failures, no reports. Error pages stay whole over HTTP/1.1 and HTTP/2 when a response is refused while it still arrives. Two faults were left, and it fixed them. Nobody else has read these two fixes.

| # | Severity | What happened | Test |
|---|---|---|---|
| 9 | Refused arguments reach the application | After `rewrite ^ /denied last;` in a named location, the service behind `/denied` got the arguments of the refused request. Also in `v0.3.0-alpha.2` | `test_rewrite_in_a_named_error_page_drops_the_refused_arguments` |
| 10 | nginx does not start | The merging of decoy files (finding 8) failed if `http` and `server` had the same path | `test_decoy_file_of_the_server_replaces_the_same_path_of_http` |

`SecDefaultAction` (finding 8c) now checks the status in the engine too.
