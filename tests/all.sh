#!/bin/bash
# Builds the engine and nginx with the module and runs all tests, as CI does.
# Fetches nginx, OWASP CRS and NAXSI into .work/ the first time. Some minutes on four cores.
#   NGINX_TAG=release-1.31.11 tests/all.sh
# Needs Rust, a C compiler, git, Python with PyYAML, and the headers of PCRE2, zlib and OpenSSL.
# On Debian and Ubuntu: gcc make git curl python3-yaml libpcre2-dev zlib1g-dev libssl-dev
set -euo pipefail
# Not called NGINX: nginx itself reads a variable of that name.
NGINX_TAG=${NGINX_TAG:-release-1.30.9} CRS=${CRS:-v4.32.0} NAXSI=${NAXSI:-82c8e732527818fc8a3d9e460a6d75e931782671}
FTW=2.8.0 FTW_SHA256=05c764379ffe0d3ea9319b7123534720c101ced282696dfa1e385aedbe8782bd
cd "$(dirname "$0")/.."
root=$PWD w=$PWD/.work
step() { printf '\n== %s\n' "$*"; }
mkdir -p "$w"

step "nginx $NGINX_TAG, OWASP CRS $CRS, NAXSI"
[ -d "$w/$NGINX_TAG" ] || git clone -q --depth 1 -b "$NGINX_TAG" https://github.com/nginx/nginx "$w/$NGINX_TAG"
[ -d "$w/crs-$CRS" ] || git clone -q --depth 1 -b "$CRS" https://github.com/coreruleset/coreruleset "$w/crs-$CRS"
[ -d "$w/naxsi" ] || git clone -q https://github.com/wargio/naxsi "$w/naxsi"
git -C "$w/naxsi" checkout -q "$NAXSI"
git -C "$w/naxsi" submodule update -q --init

step "Engine"
(cd engine
 cargo clippy --locked --release --all-targets -- -D warnings
 CRS_DIR=$w/crs-$CRS ROUNDS=3 cargo test --locked --release
 cargo build --locked --release)

step "nginx with the module"
prefix=$w/install-$NGINX_TAG
(cd "$w/$NGINX_TAG"
 auto/configure --prefix="$prefix" --with-compat --with-http_ssl_module --with-http_v2_module --with-http_realip_module --with-http_auth_request_module \
     --add-dynamic-module="$root/nginx" --add-dynamic-module="$w/naxsi/naxsi_src" > "$w/configure.log" || { tail -n 20 "$w/configure.log"; exit 1; }
 make -s -j4 > "$w/make.log" 2>&1 || { tail -n 40 "$w/make.log"; exit 1; }
 make -s install > /dev/null)

step "Module"
NGINX_PREFIX=$prefix python3 -m unittest tests/nginx/test_module.py
step "Official CRS tests"
python3 tests/crs/run.py --nginx "$prefix" --crs "$w/crs-$CRS" --expected tests/crs/known-failures.txt
step "The same tests with go-ftw, the program of the CRS project"
if [ "$(uname -sm)" = "Linux x86_64" ]; then
    ftw=$w/ftw_${FTW}_linux_amd64.tar.gz
    [ -f "$ftw" ] || curl -sSfL -o "$ftw" "https://github.com/coreruleset/go-ftw/releases/download/v$FTW/${ftw##*/}"
    echo "$FTW_SHA256  $ftw" | sha256sum -c --quiet
    mkdir -p "$w/ftw-$FTW" && tar xzf "$ftw" -C "$w/ftw-$FTW" ftw
    python3 tests/crs/run.py --nginx "$prefix" --crs "$w/crs-$CRS" --go-ftw "$w/ftw-$FTW/ftw" --expected tests/crs/known-failures.txt
else
    echo "Left out: not Linux on x86_64"
fi
step "The same decisions as NAXSI"
python3 tests/crs/compare_naxsi.py --nginx "$prefix" --naxsi "$w/naxsi" --crs "$w/crs-$CRS" --max-different 7
step "Everything passed"
