#!/usr/bin/env bash
# Two agents, one task: Claude starts it and hands off; Codex picks it up from the record.
# No model runs here: the script plays each agent by naming it on its `av` calls.
set -euo pipefail

work=$(mktemp -d "${TMPDIR:-/tmp}/av-relay.XXXXXX")
repo=relay-$(date +%Y%m%d-%H%M%S)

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

step "A tiny repo: slugify drops every word that has punctuation in it"
mkdir -p "$work/src/slugs"
printf '__pycache__/\n' > "$work/src/.gitignore"
cat > "$work/src/slugs/slug.py" <<'EOF'
def slugify(title):
    """Lower-case words joined by hyphens, for URLs."""
    words = title.lower().split()
    return "-".join(w for w in words if w.isalnum())
EOF
cat > "$work/src/slugs/test_slug.py" <<'EOF'
import unittest

from slug import slugify


class SlugTest(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")


if __name__ == "__main__":
    unittest.main()
EOF
git -C "$work/src" init -q -b main
git -C "$work/src" add -A
git -C "$work/src" -c user.name=demo -c user.email=demo@example.com -c commit.gpgsign=false commit -qm "slugify"
run av repo add "$repo" "$work/src"

step "Claude starts a task and gets its own workspace"
out=$(av --agent claude task start --repo "$repo" --title "Keep punctuated words in slugs" \
  --goal 'slugify("Hello, World!") gives "hello-world", not ""')
ws=$(sed -n 's/^workspace: //p' <<<"$out" | head -n1)
task=$(sed -n 's/^task: \([^ ]*\).*/\1/p' <<<"$out")
head -n2 <<<"$out"
cd "$ws"

step "Claude fixes slugify in the workspace and checkpoints it"
cat > slugs/slug.py <<'EOF'
def slugify(title):
    """Lower-case words joined by hyphens, for URLs."""
    words = ("".join(c for c in w if c.isalnum()) for w in title.lower().split())
    return "-".join(w for w in words if w)
EOF
run av --agent claude checkpoint

step "Claude records why, and the dead end it hit first"
run av --agent claude record --kind decision --anchor slugs/slug.py:slugify \
  --summary "Strip punctuation per character with str.isalnum; slug.py stays stdlib-only, no regex"
run av --agent claude record --kind attempt --anchor slugs/slug.py:slugify \
  --summary 'Dead end: re.sub(r"\W+", "-", title) keeps underscores and leaves a trailing hyphen ("hello-world-")'

step "Claude runs out of context and hands off"
run av --agent claude handoff --done "slugify strips punctuation inside words" \
  --remaining "a test for punctuated titles" >/dev/null

step "Codex claims the task and asks for its context (no model picks it)"
run av --agent codex claim "$task" >/dev/null
printf '$ av --agent codex context --budget 1200\n' >&2
brief=$(av --agent codex context --budget 1200)
printf '%s\n' "$brief"
grep -q 'decision: Strip punctuation' <<<"$brief"
grep -q 'attempt: Dead end: re.sub' <<<"$brief"
cat <<'EOF'

Codex has not opened a file yet. Before any code, its brief gives Claude's decision, its dead
end and its handoff, anchored to slugify, so Codex will not try re.sub again.
EOF

step "Codex adds the test, validates and submits; Gemini reviews; Codex merges"
cat >> slugs/test_slug.py <<'EOF'


class PunctuationTest(unittest.TestCase):
    def test_punctuated_title(self):
        self.assertEqual(slugify("Hello, World!"), "hello-world")
EOF
run av --agent codex checkpoint
run av --agent codex validate -- python3 -m unittest discover -s slugs
run av --agent codex submit
run av --agent gemini review --verdict approve "$task"
run av --agent codex merge

if [[ -n ${AV_HOME:-} && $AV_HOME == "$work/home" ]]; then
  step "Done. The daemon and the files this made are removed again."
else
  step "Done: repo $repo stays on $AV_URL; its files are in $work"
fi
