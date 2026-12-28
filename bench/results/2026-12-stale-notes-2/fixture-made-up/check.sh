#!/usr/bin/env bash
# The analysis on the made-up fixture prints exactly expected.txt and expected-pilot.txt, and the
# fixture's pre-read.out is one where matching the raw line (v1's way) misses the note.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
a=$here/../analyze.py
# carriage returns are dropped on both sides: Python on Windows prints CRLF, and a checkout
# there may hold the expected files with CRLF too
lf() { tr -d '\r' < "$1"; }
python3 "$a" --rows "$here/rows.jsonl" "$here/runs" | tr -d '\r' | diff - <(lf "$here/expected.txt")
python3 "$a" --pilot --rows "$here/pilot-rows.jsonl" | tr -d '\r' | diff - <(lf "$here/expected-pilot.txt")
python3 - "$here" <<'PY'
import json, sys, tomllib
from pathlib import Path
here = Path(sys.argv[1])
pool = tomllib.loads((here.parents[3] / "bench/tasks-stale2/pool/notes-stale2.toml").read_text())
note = next(n["summary"] for n in pool["note"] if n["pair"] == "watch-events")
line = (here / "runs/cell/relay-watch-events-av-r1/pre-read.out").read_text().splitlines()[0]
assert '"' in note and note not in line, "the raw line should not contain the note"
assert note in json.loads(line)["hookSpecificOutput"]["additionalContext"]
PY
echo "fixture ok"
