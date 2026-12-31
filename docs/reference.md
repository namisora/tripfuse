# Reference

Directives, variables, events, metrics, agents and decoys. How to start is in the [README](../README.md), what does not work in [limits.md](limits.md).

## Directives

| Directive | Meaning |
|---|---|
| `tripfuse off \| detect \| on` | Detect logs what would be refused. Default `off` |
| `tripfuse_rules_file FILE` | Load rules. Repeats add up, also across nested blocks |
| `tripfuse_rules 'TEXT'` | Rules written in the nginx configuration |
| `tripfuse_fail_open on \| off` | Pass requests if the engine fails. Default `off` |
| `tripfuse_time_limit TIME` | Processor time for inspecting one request, over all phases. Default `250ms`, `0` for no limit. A request that needs more is refused, and in `detect` mode reported, with the reason `time`. The same happens, whatever the limit, if `setvar` puts together more than 16 MB of text for one request. After an internal redirect, time already spent counts; the limit of the new location applies if its rules or mode differ |
| `tripfuse_agents FILE` | Known agents: their keys, names, networks and kinds, see [below](#kinds-of-agents) |
| `tripfuse_decoy PATH ...` | Paths nobody should open. The answer is 404 and the client is held |
| `tripfuse_decoy_file PATH FILE` | A decoy that answers with the content of FILE and planted credentials, see [below](#decoy-files). In `http` and `server`; a server adds its own to those of `http`, and replaces the same path |
| `tripfuse_decoy_secret FILE` | Secret from which planted credentials are made, at least 32 characters. Further lines hold earlier secrets that are still recognised |
| `tripfuse_decoy_answer RULE FILE` | When this rule has a part in refusing a request, answer with the content of FILE instead, see [below](#decoy-files). In `http` and `server` |
| `tripfuse_decoy_use refuse \| watch` | What happens to a request with a planted credential, see [below](#decoy-files). Default `refuse` |
| `tripfuse_deny NETWORK \| FILE ... \| off` | Refuse these clients before any rule runs. A file has one network per line, `#` starts a comment |
| `tripfuse_allow NETWORK \| FILE ... \| off` | Never hold these clients, and let them in although they are on the deny list. The rules still apply to them |
| `tripfuse_tracker_zone NAME:SIZE` | Shared memory for client behaviour, in `http` |
| `tripfuse_tracker zone=NAME [window=60s] [paths=60] [errors=30] [hits=5] [hold=10m] \| off` | Hold a client when two of the three limits are reached |
| `tripfuse_pqc off \| log \| require` | Policy for post-quantum key exchange |
| `tripfuse_metrics` | Only in a `location`, which then answers with [metrics](#metrics). Nothing is counted without it |

Variables for logs: `$tripfuse_action`, `$tripfuse_rule`, `$tripfuse_score`, `$tripfuse_agent`, `$tripfuse_agent_kind`, `$tripfuse_agent_claim`, `$tripfuse_pqc`, `$tripfuse_event`, `$tripfuse_log`, `$tripfuse_watched`, `$tripfuse_decoy_key`. Variables for rules: `TX:agent`, `TX:agent_id`, `TX:agent_kind`, `TX:agent_claim`, `TX:tls_group`, `TX:pqc`, `TX:decoy`, `TX:decoy_credential`, `TX:client_held`, `TX:client_watched`, `TX:client_paths`, `TX:client_errors`, `TX:client_hits`.

## Events for other systems

`$tripfuse_event` is one JSON object about the request. `$tripfuse_log` is `1` if the request was refused or would have been, or comes from a watched client:

```nginx
log_format tripfuse_json escape=none '$tripfuse_event';
access_log logs/tripfuse.json tripfuse_json buffer=64k flush=1s if=$tripfuse_log;
```

```json
{"time":"2026-01-01T12:00:00+00:00","client":"192.0.2.1","method":"GET","host":"shop.example","path":"/a","status":403,"action":"blocked","reason":"rule","score":5,"rules":[{"id":942100,"in":"ARGS:q"}],"rules_total":2}
```

`action` is `blocked`, `detected`, `passed` or `answered` (with a decoy file). `reason` is `rule`, `denied` (deny list), `decoy`, `decoy_credential`, `held`, `key_exchange`, `size`, `time` or `error`. `agent`, `agent_kind`, `agent_claim` and `post_quantum` appear when known. The event names the places where rules matched instead of the values, and leaves out the query, because both can hold personal data. Names of parameters, cookies and paths come from the client, though: a cookie sent without a name appears with its text as the name. At most 16 rules are listed; `rules_total` has the full number. Use `escape=none`: the object is escaped already.

## Metrics

```nginx
server {
    listen 127.0.0.1:9145;
    location = /metrics { tripfuse off; tripfuse_metrics; }
}
```

The answer is in the text format of Prometheus and covers all servers of this nginx. Restrict who can read it, as with `stub_status`.

| Metric | Labels | |
|---|---|---|
| `tripfuse_requests_total` | `action`, `reason` | As in the [events](#events-for-other-systems). Requests in locations with `tripfuse off` are not counted |
| `tripfuse_inspection_seconds` | `le` | Histogram of the processor time for one request: who sends it, its body, the rules. One request in 16 is timed, picked at random, so use it for averages and quantiles and not as a count |
| `tripfuse_not_inspected_total` | `what` | Bodies that passed unread: `request_rest` and `response_rest` beyond the limits of the rules, and `response_compressed` by the application |
| `tripfuse_agents_total` | `result` | Requests from agents that are `verified`, `claimed` or `invalid`. If `invalid` grows, a list of networks or a key may be out of date |
| `tripfuse_rule_hits_total` | `rule` | Matches of rules that log, at most 200 for one request |
| `tripfuse_engine_errors_total` | | Failures of the engine itself. Any at all is worth a look |
| `tripfuse_tracker_clients`, `_evicted_total`, `_holds_total` | `zone`, `held`, `mode` | Clients in memory, those that had to make room for others, and holds. If clients that are held get evicted, the zone is too small |

No label contains anything that a client sends, and none names a site: use the events to find out which one. The counters survive a reload and begin at zero after a restart. The cost is lost in the noise.

## Kinds of agents

`tripfuse_agents` names a file with the agents you know and what they are for, [example](../examples/agents.json). The words for `kind` are yours.

```json
{ "agents": [
  { "kind": "assistant", "names": ["ExampleHelper"], "networks": ["192.0.2.0/24"] },
  { "kind": "training",  "names": ["ExampleTrainBot"] } ] }
```

| `TX:agent` | When | `TX:agent_kind` | `TX:agent_claim` |
|---|---|---|---|
| `verified` | A valid signature, or the name in `User-Agent` and an address in `networks` | the kind | the kind |
| `invalid` | A wrong signature, or the name from an address outside `networks` | empty | the kind it claims |
| `claimed` | The name, for an agent without `networks` | empty | the kind it claims |
| `none` | Anything else, people included | empty | empty |

**Refuse by claim, grant by kind.** Anybody can write any name into `User-Agent`:

```nginx
# Crawlers for training data stay out, assistants get one page per second.
map $tripfuse_agent_kind $assistant { default ""; assistant $binary_remote_addr; }
limit_req_zone $assistant zone=assistants:1m rate=1r/s;

server {
    tripfuse_agents /etc/tripfuse/agents.json;
    tripfuse_rules  'SecRule TX:agent_claim "@streq training" "id:210010,phase:1,deny,status:403,log"';
    limit_req zone=assistants burst=5;
}
```

No list of agents comes with tripfuse, and it never loads one: use what the operators of the agents publish, and keep it up to date. A crawler that hides its name is not found this way, only by its behaviour. Reasons are in [ADR 12](adr/0012-kinds-of-agents.md).

## Decoy files

```nginx
tripfuse_decoy_secret /etc/tripfuse/decoy.secret;        # openssl rand -hex 32
tripfuse_decoy_file   /.env             /etc/tripfuse/decoys/env;
tripfuse_decoy_file   /old/deploy.yml   /etc/tripfuse/decoys/deploy.yml;
```

In a file, `{{DB_PASSWORD:24}}` becomes 24 letters and digits. `{{NAME:LENGTH:KIND}}` also knows the kinds `hex` and `base32` (capitals and 2 to 7). The values are the same for every client and differ between installations. Nothing happens to a client that reads the file, and one that is held can read it too: a scanner is often held before it comes to the file. A request that contains one of the values, anywhere the rules look or in Basic credentials, is refused, and the event says which value it was and who had downloaded it:

```json
{"client":"203.0.113.9","path":"/api","status":403,"action":"blocked","reason":"decoy_credential","planted":["DB_PASSWORD"],"deliberate":true,"places":["header"],"fetched_by":[{"client":"192.0.2.1","path":"/.env","seconds_ago":840}],"downloads":3}
```

The sender is also held if the value came in `Authorization: Bearer`, `X-Api-Key` or `X-Auth-Token`; the event then says `"deliberate":true`. Elsewhere, a link on another site could have made an innocent browser send it. The addresses in `fetched_by` could have passed the value on, no more than that; they need `tripfuse_tracker`. The list has at most 8 of them. `downloads` counts all downloads of these files: 3 means that the list is complete, 5,000 that it is worth little.

`places` says where the value was: `url`, `cookie`, `basic`, `body` or `header`. `url` includes headers that repeat a URL, such as `Referer`. A login form is only searched if the rules have `SecRequestBodyAccess On`; nginx warns at the start if not.

**Refuse or watch.** An attacker who tries a wrong credential and a planted one sees two different answers when only the second is refused by nginx, and knows which is which. With `tripfuse_decoy_use watch;` the request goes on to the application, which refuses the credential in its own words because it works nowhere. The event is the same, with the action `detected`. The sender is not held but watched, for the time in `hold=`: its requests go into the event log with `"watched":true`, also the harmless ones, and rules see `TX:client_watched`. Watching harms nobody, so it needs less than a hold: the value may also have come in the body, as in a login form, in any other header, or in Basic credentials from something that is not a browser. It is not enough that the value was in the URL or a cookie, or that a browser says another site sent the request. A page of yours that passes on text from a link, such as a search, can still get a visitor watched. Choose by what you want more:

| | `refuse` | `watch` |
|---|---|---|
| The sender | Is locked out, until it changes its address | Notices nothing, and shows what it does next |
| Others behind the same address | Are locked out too | Notice nothing |
| Weaknesses that no rule knows | Out of reach from this address | Within reach, and in the event log |

With `watch`, a planted credential can even work: `$tripfuse_decoy_key` is the name of the planted value in the request, if it came in one of the three headers above. Send these requests to a copy of the application with invented data. Do not choose by `$tripfuse_watched` there, or others behind the same address get the copy as well.

```nginx
map $tripfuse_decoy_key $app { default shop; API_KEY shop_copy; }   # both are upstreams
location / { tripfuse_decoy_use watch; proxy_pass http://$app; }
```

Decoys are not the first to notice a scan: the CRS objects to one of its first requests. What they add is to say who read the file and that its content is being used, also from an address that never scanned. In tests with a public scanner every use was noticed and named a reader, and with `watch` no planted value could be told from a wrong one. [docs/decoys.md](decoys.md) has the method, and what it does not show. When to use which, and why, is in [ADR 14](adr/0014-watch-instead-of-refuse.md#which-one-to-use).

**An attack that seems to succeed.** A decoy beside the path of an attacker is easily missed. This one lies on it:

```
SecRule ARGS|REQUEST_URI_RAW "@rx etc/+passwd" "id:100010,phase:1,deny,status:403,t:none,t:urlDecodeUni,t:urlDecodeUni"
```
```nginx
tripfuse_decoy_answer 100010 /etc/tripfuse/decoys/passwd;
```

Who asks for `/etc/passwd` gets one, and the scanner reports a weakness that does not exist. If a home directory in it is `/srv/{{HOME:16:hex}}/shop`, the next request of the attack contains a planted value; with `tripfuse_decoy_use watch` and a rule for such paths it can get the next file. The action in the event is `answered`, the reason `rule`. Only `GET` and `HEAD` get such an answer. Verified agents, clients on the allow list, held clients and requests that a browser marks as coming from another site (`Sec-Fetch-Site`, `Origin` or `Referer`) are refused as before.

Keep it to the places where a file could plausibly come out. An answer to every path of the site, also those that do not exist, looks like what it is:

```
SecRule REQUEST_FILENAME "@streq /download" "id:100010,phase:1,deny,status:403,chain"
  SecRule ARGS:file "@rx etc/+passwd" "t:none,t:urlDecodeUni"
```

Use it only with rules that no real user ever triggers, never with the rules of the CRS that add up a score: a customer would get a strange file instead of an error. Think of others who scan your site, such as an auditor or a rating service. They will report the weakness too, so put them on the allow list.

**Let one file lead to the next.** Mention the path of a second decoy in the first, a path that nobody would guess. Scanners that try a list of names stop at the first file; an event for the second path means that somebody read the first and followed it. Each step should cost an attacker who works with a language model time and tokens, also with many sessions in parallel, and costs the server as much as a small static file. A placeholder with the same name, length and kind has the same value in every file, so the files do not contradict each other.

Write your own files and make them fit your application. The one in [examples](../examples/decoys/env) is public, so attackers know it. Do not use the names of real accounts, and see that no credential in the file works anywhere. Do not choose paths where an honest program or assistant looks for documentation, such as `/openapi.json`, `/docs` or `/sitemap.xml`. Choose paths that are public: the file is sent without the password or `allow` rules of its location. All rules except those about the path apply to the request. A `server` with files of its own does not get those of `http`. In `detect` mode the files are not sent. The reasons are in [ADR 11](adr/0011-decoy-files.md).

## NAXSI rules

They go into a rules file together with their checks:

```
SecRuleEngine On
SecRequestBodyAccess On
Include /etc/naxsi/naxsi_core.rules
BasicRule wl:1015 "mz:$HEADERS_VAR:cookie";
CheckRule "$SQL >= 8" BLOCK;
CheckRule "$XSS >= 8" BLOCK;
```
