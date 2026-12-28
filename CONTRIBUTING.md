# Contributing

Bug reports, questions and small fixes are as welcome as code. You do not need to know nginx modules or Rust to help: a request that is judged wrongly is a valuable report.

## Report something

- **A clean request is reported, or an attack is missed:** open an issue with the request, made up so that it contains nothing real. If ModSecurity with the same rules decides differently, say so.
- **A way around the engine, a crash, a leak:** [privately, please](SECURITY.md).
- **A question or an idea:** in the [discussions](https://github.com/namisora/tripfuse/discussions).

## Change something

```bash
sudo apt-get install gcc make git python3-yaml libpcre2-dev zlib1g-dev libssl-dev    # Debian, Ubuntu; and Rust 1.85+
tests/all.sh
```

This fetches nginx, OWASP CRS and NAXSI, builds everything and runs all tests. It takes some minutes. While you work on one part, one of these is faster:

| You change | Run |
|---|---|
| `engine/` | `cd engine && cargo test` |
| `nginx/` | `tests/all.sh` once, then `make` in `.work/release-1.30.9`, `make install`, and `NGINX_PREFIX=$PWD/.work/install-release-1.30.9 python3 -m unittest tests/nginx/test_module.py` |
| `Dockerfile`, `examples/demo/` | build both images, then `tests/image/try.sh PLAIN DEMO` |
| Documents | nothing |

Then open a pull request:

- One topic each. Say what changed, why, and what you ran.
- A bug fix comes with a test that fails without it.
- Do not copy code from ModSecurity or NAXSI. NAXSI is GPL-3.0, this project is Apache-2.0.
- For something larger, open an issue or a draft pull request first, so that nobody works in vain.

[AGENTS.md](AGENTS.md) has the layout of the repository and all rules. They are the same for people and for AI agents. If an agent wrote a change, say so in the pull request, and read the change before you send it.

By contributing you agree that your work is under the [Apache License 2.0](LICENSE).
