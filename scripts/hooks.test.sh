#!/usr/bin/env bash
# Tests for .githooks/pre-commit in a throwaway repository: what it refuses, and the ordinary
# commits it lets through. Needs bash and git.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
fail=0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid
migrations=crates/margincode-store/migrations

check() { # check NAME COMMAND...
  if "${@:2}"; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi
}
g() { git -C "$tmp/repo" "$@"; }
put() { mkdir -p "$(dirname "$tmp/repo/$1")"; printf '%s\n' "$2" > "$tmp/repo/$1"; }
commits() { g commit -q "$@" 2> "$tmp/err"; }
refuses() { ! commits "$@" && grep -qF 'pre-commit:' "$tmp/err"; }

git init -q -b main "$tmp/repo"
mkdir -p "$tmp/repo/.githooks"
cp "$root/.githooks/pre-commit" "$tmp/repo/.githooks/"
chmod +x "$tmp/repo/.githooks/pre-commit"
put a.rs one
put old.rs 'the Walrus was here'
put "$migrations/0001_a.sql" 'select 1;'
g add -A && g commit -q -m base
g update-ref refs/remotes/origin/main HEAD
g config core.hooksPath .githooks

put "$migrations/0002_b.sql" 'select 2;'; g add -A
check "a new migration passes" commits -m new
put "$migrations/0002_b.sql" 'select 3;'; g add -A
check "... and changes until it is merged" commits -m again
put "$migrations/0001_a.sql" 'select 9;'; g add -A
check "a changed merged migration is refused" refuses -m x
g reset -q --hard
g rm -q "$migrations/0001_a.sql"
check "... a deleted one too" refuses -m x
g reset -q --hard

put b.rs 'walrus'; g add -A
check "with no word set, any word passes" commits -m word
g config --add margincode.keepOut walrus
g config --add margincode.keepOut 'sea lion'
put a.rs two; g add -A
check "an ordinary commit passes" commits -m a
put a.rs 'use walrus_core::X;'; g add -A
check "an added line with the word is refused" refuses -m x
check "... and shown" grep -qF 'walrus_core' "$tmp/err"
put a.rs 'a Sea Lion'
check "... any word set, in any case, with commit -a" refuses -a -m x
g reset -q --hard
put walrus/x.rs one; g add -A
check "... and in a new file's name" refuses -m x
g reset -q --hard
put old.rs 'gone'; g add -A
check "taking the word out passes" commits -m out

# a merge with a conflict commits through the hook, with lines the other side already had
g checkout -q -b side HEAD~1
put a.rs side; g add -A; commits -m side
g checkout -q main
put a.rs main; put c.rs walrus; g add -A; g commit -q --no-verify -m main
g checkout -q side
g merge -q main > /dev/null 2>&1 || true
put a.rs both; g add -A
check "a merge that brings the word passes" commits -m merge

exit "$fail"
