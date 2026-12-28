# Running the cell (PC operator)

Linux or WSL with Docker, as a normal user (not root). Free: no model is called, no agent starts,
**no API key is needed anywhere**. Do not export one (`ANTHROPIC_*`, `OPENAI_*`, `AV_EMBED_API_KEY`,
`DEEPSEEK_*`); run in a fresh shell, and check with `env | grep -i key` that nothing is set.

Run the 16 runs only after [`PREREG.md`](PREREG.md) is merged, all on this one machine, from one
build, with nothing else heavy running (the latency is measured). Two daemons, K and E, each with
its own Postgres, ports, store, workspace root and work root, so neither sees the other's data.
Only E has Qdrant and an embedder.

## 0. Build at a named commit

```bash
cd ~/projects/open-margincode && git fetch origin && git checkout <COMMIT>   # main after PREREG.md merged
git status --short                                     # empty
cargo build --release -p margincode-daemon -p margincode-bench -p margincode-cli
export PATH=$PWD/target/release:$PATH
R=$PWD/bench/results/2026-12-no-embeddings
bench/tallyho/make-repo.sh                             # ~/bench-repos/tallyho
python3 bench/tasks-relay/variants/make_sets.py --check  # relay variants ok
for s in tasks-relay tasks-relay-reworded tasks-relay-unanchored tasks-relay-reworded-unanchored; do
  margincode-bench check bench/$s || echo "CHECK FAILED: $s"; done       # 10 ok each
```

## 1. Ollama and the model (E only)

```bash
ollama pull embeddinggemma-2
ollama list | grep embeddinggemma-2
```

## 2. What the run ran on (`meta`)

```bash
{
  echo "commit: $(git rev-parse HEAD)"
  echo "date: $(date -u +%FT%TZ)"
  echo "cpu: $(lscpu | sed -n 's/^Model name: *//p'), $(nproc) threads"
  echo "memory: $(free -g | awk '/^Mem:/{print $2}') GiB"
  echo "kernel: $(uname -sr)"
  echo "ollama: $(ollama --version)"
  echo "model: $(ollama list | awk '$1 ~ /^embeddinggemma-2/')"   # name, ID (digest), size
  echo "qdrant image: qdrant/qdrant:v1.13.6"
  echo "postgres image: postgres:16"
} > $R/meta.txt
```

## 3. Postgres for each daemon, Qdrant for E

```bash
docker run -d --name nb-pg-k -e POSTGRES_USER=av -e POSTGRES_PASSWORD=nb-dev-only -e POSTGRES_DB=av \
  -p 127.0.0.1:5441:5432 -v nb-pg-k:/var/lib/postgresql/data postgres:16
docker run -d --name nb-pg-e -e POSTGRES_USER=av -e POSTGRES_PASSWORD=nb-dev-only -e POSTGRES_DB=av \
  -p 127.0.0.1:5442:5432 -v nb-pg-e:/var/lib/postgresql/data postgres:16
docker run -d --name nb-qdrant -p 127.0.0.1:6353:6333 -p 127.0.0.1:6354:6334 \
  -v nb-qdrant:/qdrant/storage qdrant/qdrant:v1.13.6
mkdir -p ~/bench-work/nb-k/{ws,src,store} ~/bench-work/nb-e/{ws,src,store}
```

(The password is a local development value for these two throwaway containers, as in
`deploy/docker-compose.yml`; it is not a key.)

## 4. Start the two daemons

The daemons run on the host, so E reaches Ollama on `127.0.0.1:11434` and K has no Qdrant. K is
started with every embedder and Qdrant variable unset: without `AV_QDRANT_URL` the semantic layer
is off whatever embedder is found (`crates/margincode-daemon/src/wiring.rs`).

```bash
W=~/bench-work
env -u AV_QDRANT_URL -u AV_EMBED_URL -u AV_EMBED_PROVIDER -u AV_OLLAMA_URL -u AV_OLLAMA_EMBED_MODEL \
  AV_DATABASE_URL=postgres://av:nb-dev-only@127.0.0.1:5441/av \
  AV_STORE_ROOT=$W/nb-k/store AV_WS_ROOT=$W/nb-k/ws AV_LISTEN=127.0.0.1:7451 \
  AV_WS_RETAIN_SECS=0 AV_DISK_MIN_FREE_GB=0 \
  nohup margincode-daemon > $W/nb-k/daemon.log 2>&1 &
echo $! > $W/nb-k/daemon.pid

env -u AV_EMBED_URL \
  AV_DATABASE_URL=postgres://av:nb-dev-only@127.0.0.1:5442/av \
  AV_STORE_ROOT=$W/nb-e/store AV_WS_ROOT=$W/nb-e/ws AV_LISTEN=127.0.0.1:7452 \
  AV_WS_RETAIN_SECS=0 AV_DISK_MIN_FREE_GB=0 \
  AV_QDRANT_URL=http://127.0.0.1:6354 \
  AV_EMBED_PROVIDER=ollama AV_OLLAMA_URL=http://127.0.0.1:11434 AV_OLLAMA_EMBED_MODEL=embeddinggemma-2 \
  nohup margincode-daemon > $W/nb-e/daemon.log 2>&1 &
echo $! > $W/nb-e/daemon.pid

sleep 5
curl -s http://127.0.0.1:7451/healthz; echo; curl -s http://127.0.0.1:7452/healthz; echo   # ok, ok
grep -h "semantic layer\|embedder" $W/nb-k/daemon.log $W/nb-e/daemon.log
cp $W/nb-k/daemon.log $R/daemon-k-start.log; cp $W/nb-e/daemon.log $R/daemon-e-start.log
```

K's log must say `semantic layer off`; E's must name the Ollama embedder `embeddinggemma-2` and
not say off. Copy only the start of each log (the lines up to `ready`) if it holds anything else.

## 5. The 16 runs

K first, then E, one at a time (never both at once: latency is measured). K passes
`--allow-no-semantic`; E does not, so an E daemon without a semantic layer stops the run instead
of producing K numbers under E's name.

```bash
set_of() { case "$1-$2" in
  original-anchored) echo tasks-relay;; original-unanchored) echo tasks-relay-unanchored;;
  reworded-anchored) echo tasks-relay-reworded;; reworded-unanchored) echo tasks-relay-reworded-unanchored;; esac; }
for D in K E; do
  case $D in
    K) COMMON="--av-url http://127.0.0.1:7451 --allow-no-semantic --work-root $W/nb-k --import-dir $W/nb-k/src --import-mount $W/nb-k/src";;
    E) COMMON="--av-url http://127.0.0.1:7452 --work-root $W/nb-e --import-dir $W/nb-e/src --import-mount $W/nb-e/src";;
  esac
  mkdir -p $R/$D
  for g in original reworded; do for l in anchored unanchored; do for n in 0 500; do
    out=$R/$D/$g-$l-n$n
    margincode-bench first-packs bench/$(set_of $g $l) --noise $n --noise-seed 1 --out $out $COMMON \
      > $out.log 2>&1 || echo "FAILED: $out (see $out.log)"
    tail -2 $out.log
  done; done; done
done
```

Each run writes `first-packs.jsonl`, `first-packs.md` and `packs/` under its `--out` (the packs hold
the lessons; keep `bench/results` closed to any agent user, `bench/README.md`). A run takes about
half a minute at N = 0 and a few minutes at N = 500 on E (the embedding wait).

## 6. Analysis

```bash
python3 $R/analyze.py $R            # prints the table, writes $R/analysis.md
```

Then stop what this run started, and only that:

```bash
kill $(cat $W/nb-k/daemon.pid) $(cat $W/nb-e/daemon.pid)
docker rm -f nb-pg-k nb-pg-e nb-qdrant && docker volume rm nb-pg-k nb-pg-e nb-qdrant
rm -rf ~/bench-work/nb-k ~/bench-work/nb-e
```

Commit `$R/meta.txt`, `$R/daemon-*-start.log`, `$R/{K,E}/*/first-packs.{jsonl,md}`, the
`*.log` of each run and `analysis.md`; the `packs/` directories too, as earlier first-packs
results did (they are small). Then fill in README.md's result section from `analysis.md`,
whichever way it falls.
