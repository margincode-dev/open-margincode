#!/usr/bin/env bash
# A wrong note, corrected: Claude records a claim about the code that is false, Codex's brief
# shows it, Codex checks the code and supersedes it, and the next agent's brief shows only the fix.
# No model runs here: the script plays each agent by naming it on its `av` calls.
set -euo pipefail

work=$(mktemp -d "${TMPDIR:-/tmp}/av-wrong-note.XXXXXX")
repo=wrong-note-$(date +%Y%m%d-%H%M%S)

step() { printf '\n== %s\n' "$*"; }
run() {
  local a line='$'
  for a in "$@"; do
    case $a in *[!A-Za-z0-9_./:=@-]*) a="'${a//\'/\'\\\'\'}'" ;; esac
    line+=" $a"
  done
  printf '%s\n' "$line" >&2
  "$@"
}
# Starts a task as agent $1 and leaves its workspace in $ws, its id in $task, its pack in $out.
start() {
  out=$(av --agent "$1" task start --repo "$repo" --title "$2" --goal "$3")
  ws=$(sed -n 's/^workspace: //p' <<<"$out" | head -n1)
  task=$(sed -n 's/^task: \([^ ]*\).*/\1/p' <<<"$out")
  cd "$ws"
}

if [[ -z ${AV_URL:-} ]]; then
  # A daemon of its own, so that nothing of this stays in yours.
  port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
  export AV_URL=http://127.0.0.1:$port AV_HOME=$work/home AV_PG_DIR=$work/home/pg AV_WS_ROOT=$work/ws
  unset AV_DATABASE_URL AV_STORE_ROOT AV_WS_HOST_ROOT AV_TOKEN AV_QDRANT_URL AV_EMBED_PROVIDER AV_EMBED_URL
  # run as root, the daemon's Postgres is another user's, who has to come in
  chmod 755 "$work" && mkdir -m 755 "$AV_HOME"
  trap 'cd /; av down >/dev/null || true; rm -rf "$work"' EXIT
  run av up
fi

step "A tiny repo: backoff(attempt) is capped at 30 seconds"
mkdir -p "$work/src/net"
printf '__pycache__/\n' > "$work/src/.gitignore"
cat > "$work/src/net/retry.py" <<'EOF'
def backoff(attempt):
    """Seconds to wait before retry number `attempt` (0-based)."""
    return min(30, 2 ** attempt)
EOF
cat > "$work/src/net/fetch.py" <<'EOF'
def fetch(get, url):
    return get(url)
EOF
git -C "$work/src" init -q -b main
git -C "$work/src" add -A
git -C "$work/src" -c user.name=demo -c user.email=demo@example.com -c commit.gpgsign=false commit -qm "net"
run av repo add "$repo" "$work/src"

step "Claude retries downloads and stores a wrong note: it missed the cap in backoff"
start claude "Retry downloads" "fetch() retries 5 times, sleeping retry.backoff(n) between tries"
cat > net/fetch.py <<'EOF'
import time

from retry import backoff


def fetch(get, url, tries=5):
    for n in range(tries):
        try:
            return get(url)
        except OSError:
            if n == tries - 1:
                raise
            time.sleep(min(backoff(n), 30))
EOF
run av --agent claude checkpoint
run av --agent claude record --kind note --anchor net/retry.py:backoff --anchor net/fetch.py:fetch \
  --summary "retry.backoff has no upper bound (attempt 10 waits 1024 s): every caller must cap it, as fetch does"
run av --agent claude validate -- python3 -c "import sys; sys.path.insert(0, 'net'); import fetch"
run av --agent claude submit
run av --agent gemini review --verdict approve "$task"
run av --agent claude merge

step "Codex starts a task that uses backoff; its brief carries Claude's note"
start codex "Retry uploads" "upload() retries 8 times, sleeping retry.backoff(n) between tries"
codex_task=$task
printf '%s\n' "$out"
wrong=$(sed -n 's/^- \(rec:[0-9a-f]*\) note: retry.backoff has no upper bound.*/\1/p' <<<"$out")
[[ -n $wrong ]]

step "Codex reads backoff (min(30, 2 ** attempt)), sees the note is wrong and supersedes it"
run av --agent codex record --kind note --supersedes "$wrong" \
  --summary "retry.backoff is capped at 30 s (min(30, 2 ** attempt)); callers need no cap of their own"

step "Gemini starts the next task on backoff; its brief shows the correction instead"
start gemini "Jitter in backoff" "retry.backoff adds up to 10% random jitter"
gemini_task=$task
printf '%s\n' "$out"
grep -q 'retry.backoff is capped at 30 s' <<<"$out"
if grep -q "$wrong" <<<"$out"; then echo "the superseded note is still in the brief" >&2; exit 1; fi

step "The wrong note is kept, not deleted, but search no longer finds it"
run av search "upper bound"
run av search "capped"
run av --agent gemini expand "$wrong"

if [[ -n ${AV_HOME:-} && $AV_HOME == "$work/home" ]]; then
  step "Done. The daemon and the files this made are removed again."
else
  step "Done: repo $repo stays on $AV_URL; its files are in $work"
fi
