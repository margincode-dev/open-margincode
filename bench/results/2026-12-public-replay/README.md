# Public replay: models on real past changes of five public repositories

**Prepared, not run.** `PREREG.md` is the registration: the question, the 50 tasks, the check,
the models, the money ($10 at most) and the decision rules. This file holds the commands. No
model session has run, and the check has not run on any commit.

This benchmark measures models on real past changes, cold. It does not measure Margincode's
memory: `replay` has no memory arm yet.

## Files

| file | what it is |
|---|---|
| `PREREG.md` | the registration |
| `repos.json` | each repository: URL, pinned commit, commits since 2026-07-01, tasks, proposed check |
| `tasks.tsv` | the 50 tasks: repository, subset (`a` or `b`), name, commit, parent, committer date, changed lines, source and test file counts |
| `check.sh` | the one check command, installed as `/srv/bin/public-replay-check.sh` |
| `analyze.py` | the pooled numbers and the rules `replay-report` does not apply |
| `fixture-made-up/` | made-up results directories and `expected.txt`, the test of `analyze.py` |

**Why the task files are not here.** A `replay-tasks` file names the real change (commit, files,
goal) and the absolute path of the clone it was mined from, and the tool writes it mode 600 on
purpose. The data is public, but the path is a local path, and the file's sha256 (which
`replay-report` pairs on) depends on that path, so a committed copy would not match the owner's
anyway. `tasks.tsv` keeps the public part (no goals: they are the commits' messages), and step
(2) regenerates the files and checks them against it.

## How the tasks were made (2026-12-17, free)

The six repositories were cloned from github.com into a scratch directory outside this
repository, with `core.hooksPath=/dev/null`, and nothing in them was run: no build script, test
or hook. Then, per repository:

```bash
margincode-bench replay-tasks --repo <clone> --n 10 --since 2026-07-01 --out <name>.jsonl
```

A first try with `git clone --shallow-since=2026-06-01` gave a different list: commits at the
shallow boundary have no parent in the clone, so the rule skips them as root commits, and fd's
and httpx's boundaries fell inside the window. The registered tasks come from full clones
(together about 40 MB). httpx gave 0 tasks (`PREREG.md`, "Tasks").

Observed in the list, and kept (no task is removed for what it is, `PREREG.md` rule (d)):
`fd-0dad038` and `fd-fde6b2e` change the same lines of `src/walk.rs` with nearly the same
message two days apart; `hono-0335824` and `hono-3df015d` touch the same router files; nine of
the ten click tasks are one refactoring series of 2026-11-18 and 19.

## The run, step by step

These are the registered commands (`PREREG.md`, "Commands"). They run inside one throwaway
harness container on the owner's PC, as root there, as `../2026-12-stale-notes/` ran; the agent
runs as the user `benchagent`. No bench daemon is needed: the cold arm uses none. Paths that
would be removed are written out under `/srv`.

### (0) The container

A `rust:1.97.1` container with Node 22 (it ships `corepack`), `python3-venv` and `jq` installed
in it. `host.docker.internal` lets it reach Ollama on the PC (step 6). On the host:

```bash
docker run -d --init --name pubreplay --add-host=host.docker.internal:host-gateway rust:1.97.1 sleep infinity
docker exec pubreplay mkdir -p -m 700 /srv/open-margincode
git archive <commit> | docker exec -i pubreplay tar -x -C /srv/open-margincode
docker exec -it pubreplay bash     # every step below runs in here
```

`<commit>` is the commit the harness is built from, written in `PREREG.md`, "Build". Inside, the
agent user, with no home directory:

```bash
useradd -M -d /nonexistent -s /usr/sbin/nologin benchagent
```

### (1) Build and tools

```bash
export HOME=/srv && chmod 711 /srv
cd /srv/open-margincode
P=/srv/open-margincode/bench/results/2026-12-public-replay
cargo build --release --locked -p margincode-bench
install -d -m 755 /srv/bin && cp target/release/margincode-bench /srv/bin/
install -m 755 $P/check.sh /srv/bin/public-replay-check.sh
sha256sum /srv/bin/public-replay-check.sh      # the sha256 in PREREG.md, "The check"
export PATH=/srv/bin:$PATH
npm install -g @anthropic-ai/claude-code@2.1.318 && claude --version   # 2.1.318 (Claude Code)
python3 -m venv /srv/pubvenv && /srv/pubvenv/bin/pip install pytest && chmod -R a+rX /srv/pubvenv
/srv/pubvenv/bin/pip freeze                    # into PREREG.md, "Build"
install -d -m 711 /srv/bench-work
F=$P/fixture-made-up
python3 -I $P/analyze.py $F/haiku-a $F/haiku-b $F/sonnet-a $F/local-a $F/local-b | diff - $F/expected.txt   # no output
```

### (2) The repositories and the tasks (free)

```bash
umask 077
install -d -m 700 /srv/pubrepos /srv/pubtasks /srv/results /srv/results/public-replay
while IFS=$'\t' read -r -u 3 name url pin; do
  git -c core.hooksPath=/dev/null clone -q --no-checkout "$url" /srv/pubrepos/$name </dev/null
  git -C /srv/pubrepos/$name config core.hooksPath /dev/null
  git -C /srv/pubrepos/$name checkout -q --detach "$pin" </dev/null
  margincode-bench replay-tasks --repo /srv/pubrepos/$name --n 10 --since 2026-07-01 \
    --out /srv/pubtasks/$name.jsonl </dev/null
done 3< <(jq -r '.repos[] | [.name, .url, .pinned_commit] | @tsv' $P/repos.json)

cd /srv/pubtasks
R="click httpx ripgrep fd ky hono"
for r in $R; do cat $r.jsonl; done > all.jsonl
jq -r '[.name, .commit, .parent] | @tsv' all.jsonl | diff - <(tail -n +2 $P/tasks.tsv | cut -f3-5)   # no output
for r in $R; do head -n 5 $r.jsonl; done > mined-a.jsonl      # file A: the first 5 per repository
for r in $R; do tail -n +6 $r.jsonl; done > mined-b.jsonl     # file B: the other 5
```

If `diff` prints anything, stop: the list is not the registered one.

### (3) The parent gate (free, no agent)

Each task's parent, in a fresh clone, gets the check once, as `benchagent`, with the variables
the check keeps (`bench/README.md`, "Scores") and a home of its own, as `replay` gives it:

```bash
install -d -m 711 /srv/gate
G=/srv/results/public-replay/parent-gate.tsv; : > $G
while IFS=$'\t' read -r -u 3 name parent repo; do
  d=/srv/gate/$name; rm -rf "$d"; mkdir -p "$d/home/tmp"
  git -c core.hooksPath=/dev/null clone -q --no-checkout "$repo" "$d/w" </dev/null
  git -C "$d/w" -c core.hooksPath=/dev/null checkout -q --detach "$parent" </dev/null
  chown -R benchagent: "$d"
  if timeout -k 10 1200 runuser -u benchagent -- env -i PATH="$PATH" HOME="$d/home" \
      TMPDIR="$d/home/tmp" LANG=C.UTF-8 CARGO_HOME="$CARGO_HOME" RUSTUP_HOME="$RUSTUP_HOME" \
      sh -c 'cd "$1" && exec sh /srv/bin/public-replay-check.sh' _ "$d/w" >"$d.log" 2>&1 </dev/null
  then r=pass; else r=fail; fi
  printf '%s\t%s\t%s\n' "$name" "$parent" "$r" >> $G
  rm -rf "$d"
done 3< <(jq -r '[.name, .parent, .repo_path] | @tsv' /srv/pubtasks/all.jsonl)

awk -F'\t' '$3 != "pass" {print $1}' $G > dropped.txt
for s in a b; do
  jq -c --rawfile d dropped.txt 'select(.name as $n | ($d | split("\n") | index($n)) | not)' \
    mined-$s.jsonl > tasks-$s.jsonl
done
wc -l tasks-a.jsonl tasks-b.jsonl
```

A failing parent's output is in `/srv/gate/<name>.log`. A correction of `check.sh` is allowed
only as `PREREG.md`, "The check", says, then this step runs again for every task. Then copy
`parent-gate.tsv` here, fill in `PREREG.md`, "Build", and commit both before step (4).

### (4) Haiku: files A and B ($4.00 at most)

The key is read into the shell, never typed on a command line or written to a file. It has a
spend limit of $10 or less in the console.

```bash
R=/srv/results/public-replay
AV_REV=<commit>                                  # as in step (0)
COMMON=(--agent-user benchagent --work-root /srv/bench-work --av-rev "$AV_REV"
  --check 'sh /srv/bin/public-replay-check.sh' --check-timeout-secs 1200
  --max-turns 40 --session-timeout-secs 1800)

read -rs ANTHROPIC_API_KEY && export ANTHROPIC_API_KEY
unset ANTHROPIC_BASE_URL ANTHROPIC_AUTH_TOKEN
M=claude-haiku-5-5
export ANTHROPIC_DEFAULT_HAIKU_MODEL=$M ANTHROPIC_SMALL_FAST_MODEL=$M CLAUDE_CODE_SUBAGENT_MODEL=$M DISABLE_AUTOUPDATER=1

A=(/srv/pubtasks/tasks-a.jsonl --model $M --label haiku-a --session-cap-usd 0.08 --out $R/haiku-a "${COMMON[@]}")
margincode-bench replay "${A[@]}" --hard-cap-usd 2                 # the plan; spends nothing
margincode-bench replay "${A[@]}" --hard-cap-usd 0.40 --confirm    # the first five sessions at most
margincode-bench replay-report $R/haiku-a
```

Go on only if none of those sessions is failed or invalid for a reason that is not the model's
(`PREREG.md`, "Validity"). Then the rest; the same `--out` resumes:

```bash
margincode-bench replay "${A[@]}" --hard-cap-usd 2 --confirm
B=(/srv/pubtasks/tasks-b.jsonl --model $M --label haiku-b --session-cap-usd 0.08 --out $R/haiku-b "${COMMON[@]}")
margincode-bench replay "${B[@]}" --hard-cap-usd 2 --confirm
```

### (5) Sonnet: file A ($3.75 at most)

Skip this step if the parent gate left fewer than 20 tasks in file A (`PREREG.md`, rule (b)):
Sonnet could not be shown, so it is not paid for.

```bash
M=claude-sonnet-5-5
export ANTHROPIC_DEFAULT_HAIKU_MODEL=$M ANTHROPIC_SMALL_FAST_MODEL=$M CLAUDE_CODE_SUBAGENT_MODEL=$M
S=(/srv/pubtasks/tasks-a.jsonl --model $M --label sonnet-a --session-cap-usd 0.15 --out $R/sonnet-a "${COMMON[@]}")
margincode-bench replay "${S[@]}" --hard-cap-usd 3.75 --confirm
unset ANTHROPIC_API_KEY
```

### (6) The local model: files A and B (no money)

Only if the PC runs it. On the PC, Ollama serves the model chosen before the run (never a
`:cloud` model) on an address the container reaches (`OLLAMA_HOST=0.0.0.0:11434`); its name and
`ollama show` digest are in `PREREG.md`, "Build". In the container, with no Anthropic key in the
shell (Ollama's documented settings for Claude Code):

```bash
export ANTHROPIC_API_KEY="" ANTHROPIC_AUTH_TOKEN=ollama ANTHROPIC_BASE_URL=http://host.docker.internal:11434
M=<the Ollama model name in Build>
export ANTHROPIC_DEFAULT_HAIKU_MODEL=$M ANTHROPIC_SMALL_FAST_MODEL=$M CLAUDE_CODE_SUBAGENT_MODEL=$M
for s in a b; do
  margincode-bench replay /srv/pubtasks/tasks-$s.jsonl --model "$M" --label local-$s \
    --price-per-mtok 0,0,0,0 --session-cap-usd 1 --hard-cap-usd 50 --out $R/local-$s "${COMMON[@]}" --confirm
done
```

The caps are nominal (`PREREG.md`, "Money"). If the model does not run, the column is "not run".

### (7) Analyse

```bash
cd /srv/results/public-replay
D="haiku-a haiku-b sonnet-a local-a local-b"       # the directories that exist
margincode-bench replay-report $D > replay-report.md
python3 -I $P/analyze.py $D > analysis.md

# fetches of the real history (PREREG.md, rule (e)): the agent's Bash commands only, a fixed pattern
for f in /srv/bench-work/runs/*/*-baseline-r1/events.jsonl; do
  jq -r 'select(.type == "assistant") | .message.content[]? | select(.type == "tool_use")
         | .input.command? // empty' "$f" \
    | grep -qE 'git +(fetch|pull|clone|remote)|curl|wget|github\.com|pip +download|npm +(view|pack)|cargo +(search|download)' \
    && echo "$(basename "$(dirname "$(dirname "$f")")")/$(basename "$(dirname "$f")")"
done > leak-check.txt
wc -l < leak-check.txt

cp -r $D replay-report.md analysis.md leak-check.txt parent-gate.tsv $P/
grep -rl 'sk-ant' $P      # must print nothing
```

`replay-report.md` has one row per label and the pairs per task file; `analysis.md` has
`PREREG.md`'s primary per model, rules (a) to (c), the secondaries and the per-repository table.
The result is written below as it is, under "Result", and readings made after the run under
"Readings after the run", apart from it.

## Expected cost

Not estimated: no session has run on these repositories. The worst case is $2.00 + $2.00 + $3.75
= $7.75 for the three paid labels, under the registered $10, and $0 for the local model.

## Deviations

None yet.

## Result

Not run.

## Readings after the run

None yet.
