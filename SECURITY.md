# Security

Please do not open a public issue for a way around the engine, a crash, a memory error or a leak of data.

**[Report it privately](https://github.com/namisora/tripfuse/security/advisories/new)** through GitHub. Only the maintainer and the people you invite can read it. Helpful are the version or commit, the nginx configuration, the rules, and a request that shows the problem.

This is a small project without a team on call. We aim to answer within a week. You will be named in the advisory if you like.

| Counts | Does not count |
|---|---|
| A request that the engine reads differently from common applications, so that rules miss an attack | An attack that the loaded rules do not describe: tell the [OWASP CRS](https://github.com/coreruleset/coreruleset) |
| A crash, a memory error, or a request that keeps a worker busy far beyond `tripfuse_time_limit` | Anything in the [known limits](docs/limits.md), unless it is worse than written there |
| Getting others held, or getting around a hold, in a way that is not documented | Weaknesses of the `controller/` when someone can already write to its logs |

Only the latest version gets fixes. The engine is alpha and has never run in production.
