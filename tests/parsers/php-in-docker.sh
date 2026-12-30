#!/bin/sh
# For run.py --php: one version of PHP everywhere. The socket is in /tmp.
root=$(cd "$(dirname "$0")/../.." && pwd)
exec docker run --rm --init --network none -u "$(id -u):$(id -g)" -e PHP_FCGI_MAX_REQUESTS \
    -v /tmp:/tmp -v "$root:$root:ro" php:8.4.29-cli php-cgi "$@"
