#!/bin/bash
# try.sh PLAIN DEMO: do the two container images do what the README says?
set -euo pipefail
plain=$1 demo=$2 names=()
trap 'docker rm -f "${names[@]}" >/dev/null 2>&1; docker network rm try-net >/dev/null 2>&1 || true; rm -f "${conf:-}"' EXIT
fail() { echo "FAILED: $*"; for n in "${names[@]}"; do echo "--- $n"; docker logs "$n" 2>&1 | tail -n 20; done; exit 1; }
start() { names+=("$1"); docker run -d --name "$@" >/dev/null; }
wait_for() { for _ in $(seq 60); do curl -so /dev/null "http://localhost:$1/" && return; sleep 0.5; done; fail "no answer on port $1"; }
code() { curl -s -o /dev/null -w '%{http_code}' "$1"; }
sqli='?id=1%27%20or%201=1--%20-'

conf=$(mktemp); chmod 644 "$conf"
cat > "$conf" <<'N'
load_module modules/ngx_http_tripfuse_module.so;
events {}
http { server {
    listen 80; root /usr/share/nginx/html;
    tripfuse on;
    tripfuse_rules_file /etc/tripfuse/rules/recommended.conf;
    tripfuse_rules 'SecRule ARGS "@detectSQLi" "id:1,phase:2,deny"';
} }
N
docker network create try-net >/dev/null
start try-plain -p 8090:80 -v "$conf:/etc/nginx/nginx.conf:ro" "$plain"
start try-app --network try-net "$plain"
start try-demo -p 8091:80 "$demo"
start try-on -p 8092:80 --network try-net -e MODE=on -e UPSTREAM=http://try-app "$demo"
for p in 8090 8091 8092; do wait_for $p; done

[ "$(code "http://localhost:8090/?q=hello")" = 200 ] || fail "plain: a clean request is refused"
[ "$(code "http://localhost:8090/$sqli")" = 403 ] || fail "plain: an attack passes"

[ -z "$(docker logs try-demo 2>/dev/null | grep '^{')" ] || fail "demo: an event for a clean request"
[ "$(code "http://localhost:8091/$sqli")" = 200 ] || fail "demo: refuses although it should only report"
sleep 1
event=$(docker logs try-demo 2>/dev/null | grep '^{') || fail "demo: no event"
python3 -c 'import json,sys; e=json.loads(sys.argv[1]); assert e["action"]=="detected" and 942100 in [r["id"] for r in e["rules"]], e' "$event" || fail "demo: wrong event"
echo "$event"

curl -s "http://localhost:8092/" | grep -q "Welcome to nginx" || fail "on: the application does not answer"
[ "$(code "http://localhost:8092/$sqli")" = 403 ] || fail "on: an attack passes"
docker exec try-demo curl -s http://127.0.0.1:9145/metrics | grep -q '^tripfuse_requests_total' || fail "demo: no metrics"
echo OK
