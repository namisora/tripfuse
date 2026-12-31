#!/bin/bash
# Compares how the engine and applications read bodies, see docs/parsers.md.
# Fetches the parsers into .work/ the first time.
#   tests/parsers/run.sh --count 100000 --seed 7
# Needs Rust, Python 3.12, Node, a JDK (17 or later) and PHP.
# On Debian and Ubuntu: python3-venv nodejs npm default-jdk-headless php-cgi php-xml
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$here/../.. w=${WORK:-$here/../../.work}/parsers
mkdir -p "$w/jars" "$w/classes" "$w/node"
[ -x "$w/venv/bin/python" ] || python3 -m venv "$w/venv"
"$w/venv/bin/pip" -q install --disable-pip-version-check -r "$here/requirements.txt"
cp "$here/package.json" "$here/package-lock.json" "$w/node/"
(cd "$w/node" && npm ci --silent --ignore-scripts)
while read -r sum path; do
    jar=$w/jars/${path##*/}
    [ -f "$jar" ] || curl -sSfL -o "$jar" "https://repo1.maven.org/maven2/$path"
    echo "$sum  $jar" | sha256sum -c --quiet
done < "$here/jars.sha256"
javac -nowarn -Xlint:none -cp "$w/jars/*" -d "$w/classes" "$here/App.java" 2>&1 | grep -v ^Note: || true
engine=$(cd "$root/engine" && cargo build -q --locked --release --example bodies --message-format=json \
    | python3 -c 'import json, sys; print([m["executable"] for m in map(json.loads, sys.stdin) if m.get("executable")][-1])')
NODE_PATH=$w/node/node_modules exec "$w/venv/bin/python" -B "$here/run.py" --engine "$engine" --classes "$w/classes:$w/jars/*" "$@"
