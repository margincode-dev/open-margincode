#!/usr/bin/env bash
# The two tests of PREREG-2.md on Claude, on a computer with Docker, in one throwaway container without ports or mounts.
# The key is read from the environment variable CLAUDE_API_KEY; it is never printed or written down.
#   pc.sh setup      build both wordings in the container (15 to 30 minutes; no key, no cost)
#   pc.sh safety     test 1 of PREREG-2.md, Haiku then Sonnet; stops by itself at $8. Again: goes on
#   pc.sh second     test 2, Haiku then Sonnet, only if test 1 passed; both stop at $23 in all. Again: goes on
#   pc.sh status     how far they are
#   pc.sh results    the verdicts, and a copy of everything in ./own-notes-results
#   pc.sh remove     removes the container (after `results`)
set -euo pipefail
export MSYS_NO_PATHCONV=1 # Git Bash on Windows would rewrite /srv
here=$(cd "$(dirname "$0")" && pwd)
name=${OWN_NOTES_NAME:-own-notes-2} commit=7cb4d8d image=rust:1.97.1
out=/srv/safety second=/srv/second src=/opt/open-margincode
bench=$src/bench/own-notes
# The agents run as another user inside the container, so it needs no more than Docker's defaults.
in_it() { docker exec -e HOME=/srv -e PYTHONDONTWRITEBYTECODE=1 "$@"; }
copy_in() { tar -C "$here" --exclude=own-notes-results -cf - . | docker exec -i "$name" sh -c "mkdir -p $bench && tar -C $bench -xf - --no-same-owner"; }
# Runs in the container with the key. `-e NAME` alone hands the value over without a command line showing it.
with_key() {
    [ -n "${CLAUDE_API_KEY:-}" ] || { echo "CLAUDE_API_KEY is not set in this shell" >&2; exit 1; }
    export CLAUDE_API_KEY
    in_it -e CLAUDE_API_KEY -e DISABLE_AUTOUPDATER=1 -e CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 \
        ${OWN_NOTES_API:+-e ANTHROPIC_BASE_URL="$OWN_NOTES_API"} "$name" bash -o pipefail -euc "
        export ANTHROPIC_API_KEY=\$CLAUDE_API_KEY; unset CLAUDE_API_KEY
        $1" "${@:2}"
}

case ${1:-} in
setup)
    docker run -d --init --name "$name" --memory "${OWN_NOTES_MEMORY:-6g}" --cpus "${OWN_NOTES_CPUS:-2}" "$image" sleep infinity >/dev/null
    docker exec "$name" git clone -q https://github.com/margincode-dev/open-margincode "$src"
    docker exec "$name" git -C "$src" checkout -q "$commit"
    docker exec -i "$name" git -C "$src" apply --exclude='bench/own-notes/*' - <"$here/new-wording.patch"
    copy_in
    docker exec -e CARGO_BUILD_JOBS=2 "$name" bash "$bench/setup.sh" none
    docker exec -e CARGO_BUILD_JOBS=2 "$name" bash "$bench/safety-setup.sh"
    in_it "$name" python3 "$bench/safety.py" check
    ;;
safety)
    docker start "$name" >/dev/null
    copy_in
    in_it "$name" bash "$bench/setup.sh" --start none >/dev/null
    in_it "$name" bash "$bench/safety-setup.sh" --start >/dev/null
    with_key '{ python3 "$0" run --model claude-haiku-5-5 && python3 "$0" run --model claude-sonnet-5-5; } 2>&1 | tee -a /srv/log/safety.log' "$bench/safety.py"
    ;;
second)
    docker start "$name" >/dev/null
    in_it "$name" python3 "$bench/safety.py" report | grep -q 'test 2 may run' || { echo "the safety test has not passed on both models" >&2; exit 1; }
    copy_in
    in_it "$name" bash "$bench/setup.sh" --start none >/dev/null
    # A work directory of its own, so that its transcripts are not among test 1's.
    in_it "$name" sh -c "install -d -m 711 /srv/second-work && install -d -m 700 /srv/second-work/src && python3 $bench/set-2/check.py | tail -1"
    with_key '
        stop=$(cd "$0" && python3 -c "from run import *; print(round(23 - spent(argparse.Namespace(out=Path(\"$1\"), session_cap=0.5)), 2))")
        echo "test 2 stops at \$$stop"
        test() { for step in smoke gate main; do python3 "$0/run.py" $step --set 2 --out "$out" --work /srv/second-work --stop-usd "$stop" "$@" || return 1; done; }
        out=$2
        # Sonnet goes only after Haiku has its whole result.
        { test --model claude-haiku-5-5 --rounds 8 && test --model claude-sonnet-5-5 --session-cap 0.50 --rounds 5; } 2>&1 | tee -a /srv/log/second.log
    ' "$bench" "$out" "$second"
    ;;
status)
    docker exec "$name" sh -c "grep 'round\|stopped\|passed\|Error' /srv/log/safety.log | tail -5"
    in_it "$name" python3 "$bench/safety.py" report | grep '^\*\*\|^##' || true
    docker exec "$name" sh -c "grep '^claude\|^gate\|rounds;\|stopped\|Error' /srv/log/second.log 2>/dev/null | tail -8" || true
    ;;
results)
    mkdir -p own-notes-results
    in_it "$name" python3 "$bench/safety.py" report | tee own-notes-results/safety.md
    docker cp "$name:$out/." own-notes-results/
    docker cp "$name:/srv/log/versions.txt" own-notes-results/
    docker exec "$name" tar -czf - --exclude=ws --exclude=home -C /srv/bench-work/runs . >own-notes-results/transcripts.tar.gz
    if docker exec "$name" test -d "$second"; then
        mkdir -p own-notes-results/second
        docker cp "$name:$second/." own-notes-results/second/
        docker exec "$name" tar -czf - --exclude=ws --exclude=home -C /srv/second-work/runs . >own-notes-results/second/transcripts.tar.gz
        for m in claudehaiku55 claudesonnet55; do
            docker exec "$name" test -f "$second/$m/plan.json" || continue
            in_it "$name" python3 "$bench/analyze.py" "$second/$m" --set 2 --transcripts /srv/second-work/runs | tee "own-notes-results/second/$m.md"
        done
    fi
    ;;
remove) docker rm -f "$name" ;;
*) sed -n '2,9p' "$0"; exit 2 ;;
esac
