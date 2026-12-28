#!/usr/bin/env bash
# Sets up one throwaway machine (a Colab runtime, a container) for run.py: the harness, `av` and the
# daemon built from this checkout, Postgres, the agent user, tallyho, Claude Code and Ollama with the
# model. Run it as root. Running it again skips what is there and starts what has stopped.
# Usage: setup.sh [--start] MODEL      (an Ollama model name, e.g. qwen3.8:27b-q8_0; `none` for no local model)
#   --start        after a restart: only start Postgres, the daemon and Ollama
#   SKIP_BUILD=1   use target/release as it is        OLLAMA_CONTEXT_LENGTH   default 98304
set -euo pipefail
start=; [ "${1:-}" != --start ] || { start=1; shift; }
model=${1:?usage: setup.sh MODEL}
src=$(cd "$(dirname "$0")/../.." && pwd)
CLAUDE_CODE=2.1.358 OLLAMA=0.40.26
[ "$(id -u)" = 0 ] || { echo "setup.sh: run it as root" >&2; exit 1; }
say() { echo "== $*"; }

if [ -z "$start" ]; then
say "tools"
export DEBIAN_FRONTEND=noninteractive
need=()
for p in postgresql zstd python3-venv build-essential pkg-config git curl; do
    dpkg -s "$p" >/dev/null 2>&1 || need+=("$p")
done
if [ ${#need[@]} -gt 0 ]; then apt-get update -q >/dev/null; apt-get install -y -q "${need[@]}" >/dev/null; fi
if ! node -e 'process.exit(+process.versions.node.split(".")[0] < 20)' 2>/dev/null; then
    curl -fsSL https://deb.nodesource.com/setup_22.x | bash - >/dev/null
    apt-get install -y -q nodejs >/dev/null
fi
[ "$(claude --version 2>/dev/null | cut -d' ' -f1)" = "$CLAUDE_CODE" ] ||
    npm install -g --silent "@anthropic-ai/claude-code@$CLAUDE_CODE"
if [ "$model" != none ] && ! command -v ollama >/dev/null; then
    curl -fsSL "https://github.com/ollama/ollama/releases/download/v$OLLAMA/ollama-linux-amd64.tar.zst" |
        tar --zstd -x -C /usr/local
fi

fi

# Everything lives under /srv, which the agent user may pass through but not list.
export HOME=/srv
install -d -m 711 /srv /srv/bench-work /srv/bench-work/ws
install -d -m 755 /srv/bin
install -d -m 700 /srv/log /srv/bench-work/src /srv/store

if [ -z "$start${SKIP_BUILD:-}" ]; then
    say "margincode, built from this checkout (several minutes)"
    command -v rustup >/dev/null || {
        export CARGO_HOME=/srv/cargo RUSTUP_HOME=/srv/rustup PATH=/srv/cargo/bin:$PATH
    }
    command -v rustup >/dev/null || curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --default-toolchain none --profile minimal
    (cd "$src" && cargo build --release --locked -p margincode-bench -p margincode-cli -p margincode-daemon) \
        >/srv/log/build.log 2>&1 || { tail -20 /srv/log/build.log; exit 1; }
fi
if [ -z "$start" ]; then
pkill -x margincode-daem || true # the kernel keeps 15 characters of a name
install -m 755 "$src"/target/release/{margincode-bench,margincode,av,margincode-daemon} /srv/bin/
ln -sf /srv/bin/{margincode-bench,av} /usr/local/bin/

say "the agent user, tallyho and its Python"
id benchagent >/dev/null 2>&1 || useradd -M -d /nonexistent -s /usr/sbin/nologin benchagent
[ -d /srv/bench-repos/tallyho ] || { mkdir -p /srv/bench-repos; "$src/bench/tallyho/make-repo.sh" >/dev/null; }
[ -x /srv/bench-work/venv/bin/pytest ] ||
    { python3 -m venv /srv/bench-work/venv && /srv/bench-work/venv/bin/pip -q install pytest; }
chmod 700 /srv/bench-repos "$src"
python3 "$src/bench/own-notes/first/check.py" | tail -1
/srv/bench-work/venv/bin/python "$src/bench/tasks-relay/reference/check.py" | tail -1

fi

say "Postgres and the daemon"
service postgresql start >/dev/null
for _ in $(seq 30); do su postgres -c 'psql -qtc "select 1"' >/dev/null 2>&1 && break; sleep 1; done
su postgres -c "psql -qtc \"select 1 from pg_roles where rolname='av'\"" | grep -q 1 ||
    su postgres -c "psql -qc \"create role av login superuser password 'av-dev-only'\" -c 'create database av owner av'"
# No search by meaning (no Qdrant, no embedder): the notes reach the agent by their code and words.
curl -fs http://127.0.0.1:7430/healthz >/dev/null ||
env AV_EMBED_PROVIDER=api AV_EMBED_URL=http://127.0.0.1:1 AV_DATABASE_URL=postgres://av:av-dev-only@127.0.0.1:5432/av AV_STORE_ROOT=/srv/store \
    AV_WS_ROOT=/srv/bench-work/ws AV_WS_HOST_ROOT=/srv/bench-work/ws AV_LISTEN=127.0.0.1:7430 \
    setsid nohup /srv/bin/margincode-daemon >>/srv/log/daemon.log 2>&1 </dev/null &
for _ in $(seq 60); do curl -fs http://127.0.0.1:7430/healthz >/dev/null && break; sleep 1; done
curl -fs http://127.0.0.1:7430/healthz >/dev/null || { tail -20 /srv/log/daemon.log; exit 1; }

if [ "$model" != none ]; then
    say "Ollama and $model"
    if ! curl -fs http://127.0.0.1:11434/api/version >/dev/null; then
        env OLLAMA_CONTEXT_LENGTH="${OLLAMA_CONTEXT_LENGTH:-98304}" OLLAMA_KEEP_ALIVE=-1 OLLAMA_NUM_PARALLEL=1 \
            setsid nohup ollama serve >>/srv/log/ollama.log 2>&1 </dev/null &
        for _ in $(seq 60); do curl -fs http://127.0.0.1:11434/api/version >/dev/null && break; sleep 1; done
    fi
    ollama show "$model" >/dev/null 2>&1 || ollama pull "$model" >/srv/log/pull.log 2>&1
    curl -fs http://127.0.0.1:11434/api/generate -d "{\"model\":\"$model\",\"prompt\":\"hi\",\"options\":{\"num_predict\":1}}" >/dev/null
fi
{
    echo "commit $(git -c safe.directory="$src" -C "$src" rev-parse HEAD)"
    echo "claude $(claude --version)"
    if [ "$model" != none ]; then ollama --version; ollama list; ollama ps; fi
    nvidia-smi --query-gpu=name,memory.total,memory.used --format=csv 2>/dev/null || echo "no GPU"
} | tee /srv/log/versions.txt
echo "ready"
