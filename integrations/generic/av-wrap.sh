#!/usr/bin/env bash
# Runs any agent command inside Margincode: writes the task's context pack to $AV_CONTEXT_FILE
# (default: a file in $TMPDIR, outside the workspace so it is never snapshotted), runs the command
# with AV_CONTEXT_FILE exported (the command reads the pack from there), then checkpoints. Exits
# with the command's status. Example: av-wrap.sh sh -c 'my-agent --prompt-file "$AV_CONTEXT_FILE"'
set -uo pipefail
if [ $# -eq 0 ]; then
    echo "usage: av-wrap.sh <command> [args...]" >&2
    exit 2
fi
export AV_CONTEXT_FILE="${AV_CONTEXT_FILE:-${TMPDIR:-/tmp}/av-context-$$.md}"
# In a cargo workspace, builds go to the task workspace's own target/ (the nearest dir with a
# .av-task), whatever CARGO_TARGET_DIR the caller had: a dir shared by two workspaces of one repo
# makes `cargo test` in one run the other's test binary.
root="$PWD"
while [ "$root" != / ] && [ ! -f "$root/.av-task" ]; do root="$(dirname "$root")"; done
if [ -f "$root/.av-task" ] && [ -f "$root/Cargo.toml" ]; then
    export CARGO_TARGET_DIR="$root/target"
    unset CARGO_BUILD_TARGET_DIR
fi
timeout="${AV_WRAP_TIMEOUT_SECS:-${AV_TIMEOUT_SECS:-15}}"
case "$timeout" in
    ''|*[!0-9]*|0) timeout=15 ;;
esac
skip_checkpoint=0
if ctx_err="$(AV_TIMEOUT_SECS="$timeout" av context --budget "${AV_CONTEXT_BUDGET:-800}" 2>&1 >"$AV_CONTEXT_FILE")"; then
    [ -n "$ctx_err" ] && printf '%s\n' "$ctx_err" >&2
else
    detail="$(printf '%s' "$ctx_err" | tr '\n' ' ' | sed 's/  */ /g; s/^ //; s/ $//')"
    case "$ctx_err" in
        *"timed out"*)
            echo "av-wrap: av context failed (${detail:-no answer from ${AV_URL:-http://127.0.0.1:7420} within ${timeout}s}); continuing without a context pack and skipping av checkpoint" >&2
            skip_checkpoint=1
            ;;
        *)
            echo "av-wrap: av context failed (${detail:-no answer from ${AV_URL:-http://127.0.0.1:7420}}); continuing without a context pack" >&2
            ;;
    esac
fi
"$@"
status=$?
if [ "$skip_checkpoint" -eq 0 ]; then
    if cp_err="$(AV_TIMEOUT_SECS="$timeout" av checkpoint 2>&1 >/dev/null)"; then
        [ -n "$cp_err" ] && printf '%s\n' "$cp_err" >&2
    else
        detail="$(printf '%s' "$cp_err" | tr '\n' ' ' | sed 's/  */ /g; s/^ //; s/ $//')"
        echo "av-wrap: av checkpoint failed (${detail:-no answer from ${AV_URL:-http://127.0.0.1:7420} within ${timeout}s})" >&2
    fi
fi
exit "$status"
