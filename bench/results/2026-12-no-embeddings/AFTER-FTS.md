# After the fix: records by their words without a semantic layer (K side only, a replay)

Written 2026-12-14. **Not registered, and not part of this cell's result.** A replay made after
the registered run ([`PREREG.md`](PREREG.md), [`RUN.md`](RUN.md)), on a development container,
of the K side only (no semantic layer), to see what one packer change does. The machine, the
Postgres and the build differ from the registered run's, so compare before with after here, not
these numbers with the registered ones. Free: no model, no agent, no key.

## The change

With no semantic layer, a pack used to bring in another task's record only by its anchor
(`gather` and `apply_semantic` in `crates/margincode-pack/src/assemble.rs`; DESIGN.md, "What the
code does without a semantic layer"). Now it also asks Postgres full-text for the records that
share any one of the goal's search words (`IntentStore::search_records_any_word`; at most
`score::record_hit_limit`, 32 here; never the task's own records), and ranks them with the rest
(`lead_goal_matches`). The existing full-text fallback (`search_records_fts`) could not be reused
as it is: `plainto_tsquery` needs every word of the goal, and on this cell's ten goals it matched
no lesson at all (only each task's own intent, which restates the goal).

## What ran

- Before: `origin/main` at `f1cf5b3`. After: the commit that adds this file.
- Both release builds (`cargo build --release -p margincode-daemon -p margincode-bench -p margincode-cli`),
  one build each, on the same machine, one after the other.
- Machine: Intel Xeon @ 2.10GHz, 4 threads, 15 GiB, Linux 6.18; PostgreSQL 16.15 installed in
  the container (no Docker), one server, one fresh database per side; no Qdrant, no embedder
  (the daemon's log: `semantic layer off`).
- tallyho made fresh by `bench/tallyho/make-repo.sh` into a scratch directory; the four task
  sets pass `margincode-bench check`.
- One run per cell, per side.

## Results (out of 10 tasks; "in full" as in `analyze.py`)

| goal | lesson | noise | in full before | in full after | start / hook before | start / hook after | files named before | files named after | hook pack ms, median, before | after |
|---|---|---|---|---|---|---|---|---|---|---|
| original | anchored | 0 | 10 | 10 | 4 / 4 | 10 / 10 | 14/14 | 14/14 | 34.9 | 49.3 |
| original | anchored | 500 | 10 | 10 | 4 / 4 | 9 / 9 | 14/14 | 14/14 | 252.6 | 315.9 |
| original | unanchored | 0 | 0 | 8 | 0 / 0 | 10 / 10 | 14/14 | 14/14 | 30.8 | 33.2 |
| original | unanchored | 500 | 0 | 8 | 0 / 0 | 9 / 9 | 14/14 | 14/14 | 263.8 | 313.4 |
| reworded | anchored | 0 | 9 | 9 | 2 / 2 | 2 / 2 | 12/14 | 12/14 | 29.3 | 37.1 |
| reworded | anchored | 500 | 0 | 0 | 0 / 0 | 0 / 0 | 12/14 | 12/14 | 150.9 | 217.0 |
| reworded | unanchored | 0 | 0 | 0 | 0 / 0 | 3 / 3 | 12/14 | 12/14 | 26.2 | 27.5 |
| reworded | unanchored | 500 | 0 | 0 | 0 / 0 | 0 / 0 | 12/14 | 12/14 | 162.1 | 240.5 |

Hook pack latency, median of the 8 cells' medians: 150.9 ms before, 217.0 ms after; slowest
request 512.0 ms before, 554.8 ms after. No pack in either run was marked degraded. The before
column has the registered K run's counts exactly (in full and files named, all eight cells).
Records shown in the hook pack (median per cell): 0 to 3 before, 3 in every cell after.

A first build of the change asked for 8 records (`score::SEMANTIC_LIMIT`, the fallback's number)
instead of 32: original/unanchored 8 (N = 0) and 7 (N = 500), latency median 179.4 ms. At
N = 500 `ts_rank`, which has no document frequency, ranked about twenty template notes that
repeat "errors" level with refund-event's lesson, and the cut at 8 left it out; asked for 32, the
pack's own word ranking (`relevance::word_scores`, document frequency over the candidates) puts
it first. The 32 cost about 40 ms more at N = 500.

## What did not reach the pack in full, and why (after)

- **order-ids** (original, unanchored, both N): the lesson shares one search word with the goal,
  `order`, and every record the lookup finds has it (that is how they were found), so its word
  score is about 0 and it stays a handle. `id`/`ids`, which it also shares, are under the three
  letters `lexical::goal_terms` keeps.
- **money-plain** (original, unanchored, both N): the lesson is the second goal lead, but the
  800-token budget runs out before its handle is upgraded; the first lead and two weaker word
  matches (handles) take the History share.
- **Reworded, anchored, N = 0**: the count held at 9, but in two tasks the hook pack itself lost
  the anchored lesson (ledger-refund: summary to omitted; order-ids: full to handle). Other tasks'
  lessons that share words with the reworded goal now lead History (`goal-lead`, score 2.02)
  above the anchored lesson; the pre-read answer then shows it, since the session has not seen it.
  The 500 noise notes did not do this: no task's lesson tier fell in any N = 500 cell.
- Reworded cells cannot gain by construction (the goal shares no search word with its lesson);
  the 3 handles in reworded/unanchored N = 0 come from Postgres's English stemming, which joins
  words the packer's tokenizer keeps apart.

## Commands

`BIN` is a side's `target/release`, `REPOS` the directory holding the fresh `tallyho`, `W` a
scratch work root per side, `SIDE` `before` or `after` (database `nb_$SIDE`, port 7461 or 7462).

```bash
bash bench/tallyho/make-repo.sh $REPOS/tallyho
for s in tasks-relay tasks-relay-reworded tasks-relay-unanchored tasks-relay-reworded-unanchored; do
  $BIN/margincode-bench check bench/$s --repos $REPOS; done
# Postgres 16 from the container's packages, as user postgres, trust on 127.0.0.1:5461
initdb -D $PGDATA -U av --auth=trust
pg_ctl -D $PGDATA -o '-p 5461 -c listen_addresses=127.0.0.1' start
psql -h 127.0.0.1 -p 5461 -U av -d postgres -c "create database nb_before" -c "create database nb_after"

# per side, AWS_* and every embedder variable unset
mkdir -p $W/ws $W/src $W/store $OUT/K
env -u AV_QDRANT_URL -u AV_EMBED_URL -u AV_EMBED_PROVIDER -u AV_OLLAMA_URL -u AV_OLLAMA_EMBED_MODEL \
  AV_DATABASE_URL=postgres://av@127.0.0.1:5461/nb_$SIDE \
  AV_STORE_ROOT=$W/store AV_WS_ROOT=$W/ws AV_LISTEN=127.0.0.1:$PORT \
  AV_WS_RETAIN_SECS=0 AV_DISK_MIN_FREE_GB=0 \
  nohup $BIN/margincode-daemon > $W/daemon.log 2>&1 &
set_of() { case "$1-$2" in
  original-anchored) echo tasks-relay;; original-unanchored) echo tasks-relay-unanchored;;
  reworded-anchored) echo tasks-relay-reworded;; reworded-unanchored) echo tasks-relay-reworded-unanchored;; esac; }
COMMON="--av-url http://127.0.0.1:$PORT --allow-no-semantic --work-root $W --import-dir $W/src --import-mount $W/src --repos $REPOS --av-bin $BIN/av"
for g in original reworded; do for l in anchored unanchored; do for n in 0 500; do
  $BIN/margincode-bench first-packs bench/$(set_of $g $l) --noise $n --noise-seed 1 \
    --out $OUT/K/$g-$l-n$n $COMMON > $OUT/K/$g-$l-n$n.log 2>&1
done; done; done
```

The counts were taken from each cell's `first-packs.jsonl` with `analyze.py`'s own `load`,
`cell`, `in_full` and `degraded` (imported; `analyze.py` itself needs the E side too). The rows
and packs are kept outside the repository.
