#!/usr/bin/env bash
# The analysis of the made-up fixture prints exactly expected.txt and writes the same to --out.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp)
trap 'rm -f "$out"' EXIT
# carriage returns are dropped on both sides (Python on Windows prints CRLF)
lf() { tr -d '\r' < "$1"; }
(cd "$here" && python3 ../analyze.py . --out "$out") | tr -d '\r' | diff - <(lf "$here/expected.txt")
lf "$out" | diff - <(lf "$here/expected.txt")
echo "fixture ok"
