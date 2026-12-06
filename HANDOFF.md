# Handoff: 2026-11-20

Delete this once you've acted on the open items. It links; the detail lives in the files named.

## 0. Since 2026-11-12: the project is Margincode, and this repository is its new home

The project was Scholion until 2026-11-12. This repository, `margincode-dev/open-margincode`,
continues `vinhqbui/scholion` with its whole history; the old one still holds releases 0.0.1 to
0.0.3, the issues and the pull-request discussions. `CLAUDE.md` ("What this is") says which
names were kept on purpose.

Landed on `main` with the move (detail in `CHANGELOG.md`, `0.0.4`):

- correctable records (`av record --supersedes`), review follow-ups, and the summary limit said
  before an agent writes;
- tests use an installed PostgreSQL before downloading one;
- a record's standing: its origin in ranking and in its line (`margincode_core::standing`);
- dreams and verdicts (`dream.rs` in the daemon and in the CLI, migration 0031;
  `docs/reference.md`, "A second look at records");
- the wrong-lesson benchmark, three runs (`bench/results/2026-11-wrong-lesson*`): with a wrong
  note as a record an agent was accepted 12 of 30 times once it could correct records (2 of 30
  before), against 28 of 30 with the same note in a notes file.

None of it had a second reviewer: the tested tree became the base of the new repository. The
gate was green on it (fmt, clippy, 1160 tests) before the rename's last commit.

Measured since (2026-11-14 to 2026-11-18; each directory's README has the numbers):

- **M0** (`bench/results/2026-11-14-m0/`): correctable records help. On Claude Haiku 5.5 `av`
  with them was accepted 30 of 30 and `av` before them 11 of 30; the intervals are disjoint.
- **M1 Part 2** and **M2 stage B** (`bench/results/2026-11-13-standing-and-dreams/`): not shown
  at this size. Standing: 30 of 30 with it and without. Dreamed memory against raw: 21 of 30
  against 14 of 30, and the intervals overlap.
- A real model has dreamed (M2 stages A and B), and `DREAM.md` was revised from what it did (#63).
- **M2 stage B again, on the revised `DREAM.md`** (amendment 2, 2026-11-19, 90 sessions a side):
  dreamed 90 of 90 against raw 47 of 90, and the intervals are disjoint. In-sample: the text was
  revised on these same three tasks, so it shows the revision works where it was fitted.
- **On five held-out tasks** (amendment 3, 2026-11-19, 100 sessions a side): dreamed 100 of 100
  against raw 91 of 100, disjoint by a thin margin, and all of the gap on the one task closest to
  the fitted notes; raw had no room on the other four.

Built since and merged into `main` (#65; `CHANGELOG.md`, `0.0.4`): `av dream
--budget-usd`, `--also-read DIR` and `--every D`; Ctrl-C ends a dream's agent too; the `promote`
verdict (with `av dream --promote` a dream proposes a decision as a convention, and only `av
verdict accept` under a name the daemon does not know as an agent gives it effect; migration
0032); the E4-at-scale cost number in the README and on the site. Earlier: the guard for memory
writes (`Guarded::MemoryWrite` in `ext.rs`, asked before a verdict's review and before a
supersede).

Since 2026-11-19: the M3 gate's first step was counted (#86,
`bench/results/2026-11-20-m3-gate-step1/`). On the foundry 3 areas have 8 or more live
agent-written records, fewer than five, so pages (Plan 16 Phase 4) wait. Counting depth-one
directories as areas too gives exactly five; which reading counts is the owner's decision. Plan 16
Phase 3 ran once with real models on a throwaway stack in the Commercial repository
(margincode-cloud #38). Two changes here came from it: #87 (what a first pack shows of a disputed
record, pinned as designed) and #88 (a judged record loses the failed-origin term on the dream
worklist).

Next:

1. **Whether dreaming helps against a wrong note whose evidence is in another file.** Amendment 3
   (`bench/results/2026-11-13-standing-and-dreams/`, 2026-11-19) ran five held-out tasks: dreamed
   100 of 100 against raw 91 of 100, Wilson 0.963 to 1.000 against 0.838 to 0.952, so by the claim
   rule dreaming helps. But the whole gap is coupon-days-left (11/20 against 20/20), the task
   closest to the fitted notes; on the other four, the three cross-file ones included, raw was
   20 of 20, so the sessions did not test the cross-file case. The freeze disputed all 25 wrong
   notes and confirmed all 25 true lessons, beside the claim and under a confound (the notes'
   author had read `DREAM.md`). The M0 row the same day: raw 16/30, dreamed 30/30. Next: held-out
   tasks where raw fails without a dream (a cold arm passing and raw failing on each task), notes
   written by someone who has not read `DREAM.md`, ideally in another repository.
2. **What a model does with the `--promote` and `--also-read` text.** Read once each on Sonnet
   5.5 (`bench/results/2026-11-19-dream-promote-also-read/`, an observation): the model used
   neither appended section. It proposed no convention and left every rule-stating record out,
   and it printed `also-read.txt` but never opened the directory. Untested: real transcripts,
   other models, a text that asks for these more plainly.
3. **M0 on a second model.** Done on Claude Sonnet 5.5 (amendment 2, 2026-11-19, primary pair
   only): `av-phase0` 30 of 30 against `av-before` 10 of 30, disjoint (0.886 to 1.000 against
   0.192 to 0.512), so Phase 0 helps on both models; no `cold`, `notes` or guard ran on Sonnet.
4. **The first release here**, `release/0.0.4` (2026-11-21): the version, the changelog and the
   install paths (`scripts/install.sh`, the binstall metadata, the image
   `ghcr.io/margincode-dev/open-margincode`, the Homebrew tap, the plugin command, the docs and the
   site) point at this repository. The release is published: archives for four targets, each
   matching its `.sha256`, and `Formula/margincode.rb` has 0.0.4 and its sums. Left: the image
   was pushed private, and stays so until the organization's owner makes the package public.
   See "Release tags" below.
5. **Antigravity (`agy`) as one more agent** (the owner, 2026-11-19). Landed: `av init --for
   antigravity` writes `mcpServers.av` (`url`, and `headers` with `X-Av-Agent: antigravity` and,
   with `AV_TOKEN`, the literal bearer token; 2026-11-20, after `agy mcp add --help` showed
   `--header`) into `~/.gemini/config/mcp_config.json`, an empty or blank JSON config is read as
   `{}` for every agent, and `integrations/antigravity/README.md`, all from agy's help and the docs
   shipped with the CLI, `agy` never run on a task. Left: its hooks, which need an Antigravity
   output form in `av hook` (`docs/backlog.md`, "Antigravity's hooks need their own output"); a
   first real run to check the file and its headers are read; the Commercial edition's runner
   adapter (margincode-cloud).
6. **Plan 16 (hivemind).** Phases 0 to 2 are on `main`. Phase 4 (pages) waits on its gate, as
   above. Phase 5 (transcripts) is a position, not a build. The plan and its status live in
   margincode-cloud (`docs/superpowers/plans/2026-11-12-agentvcs-plan-16-hivemind-memory.md`).
   Open here, both in `docs/backlog.md`:
   - whether a cold start's best text hits should bring in the records anchored on them, as they
     bring in their neighbours (the entry for #87);
   - the dreamed-arm bench test passes in 0 s without `av` built or `jq`.

Left open on purpose:

- **Branches `loopback-default` and `wrong-lesson-cell`** (closed 2026-11-13): `loopback-default`'s
  daemon change and architecture review are on `main` (#3, #137), and its shorter `CLAUDE.md` was
  redone on the current one (module detail word for word in `docs/architecture.md`).
  `wrong-lesson-cell`'s files are all on `main` (squashed in earlier); both branches were deleted.
- **Release tags** start here with `release/0.0.4`, the first release from this repository:
  `scripts/install.sh`, the README, the Docker image and the plugin command name
  `margincode-dev/open-margincode`. The old repository still holds releases 0.0.1 to 0.0.3, its
  issues and its pull-request discussions.
- `scripts/install.sh` ran end to end against release 0.0.4 on Linux x86_64 (a clean Ubuntu
  24.04 container, through `av up` and `av task start`; 2026-11-21); macOS and arm64 were not
  run. `site/og.png` and the `demo-replay.png` images were not regenerated.

Sections 1 to 3 below are the state of 2026-11-03 and still hold where this section does not
say otherwise.

## 1. Merged

All on `main`; per-feature detail is in `CHANGELOG.md` (the `Unreleased` section, `0.0.8`, `0.0.7`, `0.0.6`, `0.0.5`, `0.0.4`, `0.0.3` and `0.0.2`).

- **Plan 7**, overlay index scopes: `bench/results/2026-10-30-e2-overlay/`.
- **Plan 8**, routing (backlog, agent profiles, `av next`) and **Plan 9**, the review loop (`next`
  offers reviews and merges first; `av watch`): `docs/superpowers/plans/2026-10-31-scholion-plan-8-routing.md`,
  `docs/superpowers/plans/2026-10-31-scholion-plan-9-review-loop.md`.
- **Plan 10 A1-A4** (the Community side of the editions plan: ordering with `after`, `max_open`,
  targets, office and timelines, `checkpoint` events, `margincode-agentrun`, the redesigned
  dashboard): `CHANGELOG.md`. The plan itself is in the agentvcs repo
  (`docs/superpowers/plans/2026-10-31-agentvcs-plan-10-editions-mvp.md`).
- **Plan 11**, lean disk (workspaces reclaimed, one cargo cache per repo, `av disk`/`av gc`, the
  session footprint): `docs/superpowers/plans/2026-11-02-scholion-plan-11-lean-disk.md`. Its
  shared per-repo target dir was unsafe and is replaced by Plan 12.
- **Plan 12** so far (#71–#83): one `target/` per task workspace with a lean profile (about 20 GB
  per Rust task down to 1.2 GB while open, 0 B once merged), build output removed at merge,
  dependencies built once per repo, one test binary per crate, `next --wait` woken by events,
  and per-host caps `av watch --max-agents` / `av validate --max-builds` (`margincode-agentrun::slots`).
- **Release 0.0.2** (tag `release/0.0.2`), the first to ship `margincode-daemon` with bundled Postgres.
- **Release 0.0.3** (tag `release/0.0.3`, 2026-11-06): proposals, `av attention`, `av repo advance`, `av notes`, cold start
  from git history, `embeddinggemma-2` as the default embedder, one approval per head and the redesigned dashboard.
- **Release 0.0.4** (tag `release/0.0.4`, 2026-11-21), the first from this repository: correctable records, a record's
  standing, dreams and verdicts, `av init --for antigravity`, and the rename to Margincode.
- **Release 0.0.5** (tag `release/0.0.5`, 2026-11-22): two security fixes, a token-less daemon refusing a foreign
  `Host` or `Origin` (`AV_ALLOWED_HOSTS`, #100) and a backup remote's credentials kept out of logs and answers (#99).
- **Release 0.0.6** (tag `release/0.0.6`, 2026-12-01): questions for a person (`ask`, `av answer`, #112-#114, #116),
  first packs that find the files a goal names (#123), hook budgets (#119, #120), `av uninstall` (#118), OpenCode
  (#103, #104), the constitution and conflict verdicts (#105, #109), pack outcomes (#106), `next` `skip_tasks` (#115)
  and the daemon's git without hooks or secrets (#111). Migrations 0033 to 0036.
- **Release 0.0.7** (tag `release/0.0.7`, 2026-12-05): `av init` against a daemon on another machine (#138), an MCP
  session that finds its checkout's task (#142), dreams that account for every item and let judged records wait
  (#128-#133, #136), `av dream --if-due` and `av watch --dream` (#139), the short id and the checkout's validation
  (#140), the caller told to the guard (#125, #126), the guard asked before a dream's writes, a profile or a
  repository's settings change (#137, #141), and `av` never printing the token (#127). No migration.
- **Release 0.0.8** (tag `release/0.0.8`, 2026-12-06): `av login` and `av logout` (#147, #161), paused profiles
  (#145), Antigravity's hooks (#153), the pre-read hook's flags (#154), verdict marks outside packs (#151), MCP summaries
  fitted (#156), a pack in a remote checkout naming it (#149), bounded waits (#152), Git Bash paths on Windows (#160),
  `margincode-daemon --version` (#157) and a pack ledger written once (#155). Migration 0037.

## 2. Open

Each item names what it waits on.

1. **Plan 12, lean builds** (`docs/superpowers/plans/2026-11-03-scholion-plan-12-lean-builds.md`).
   Tasks 1, 2 (`{crates}` in a check, #84), 3 (a task's builds in its own `target/`, #85), 5 and 6
   are merged. Task 4 was measured (#87): the test run, not the build, is the long pole, so
   workspace slots are deferred until a measurement says otherwise.
2. **Plan 6 evaluation**: E4-at-scale (the DeepSeek relay run, the product claim) and E5-E7
   (swarm against a git baseline, planted-defect review, Plan 5 features under load). They spend
   API money, so they wait on the owner's go.
   `docs/superpowers/plans/2026-10-25-scholion-plan-6-evaluation.md`; run guide `bench/README.md`.
3. **Plan 8 Grok evaluation**, written, never run. E-G0 (Grok as an `av` agent) was observed on
   2026-10-31 (`bench/results/2026-10-31-routing-grok/conformance.md`); the routing runs (G1 and
   later) spend money and wait on the owner's go.
   `docs/superpowers/plans/2026-10-31-plan-8-grok-evaluation.md`.
4. **Name fan-out cap**: built, off by default (`AV_INDEX_MAX_FANOUT=N`). E1 at caps 64 and 16
   left pack scores unchanged but for one task at one budget and cut edges 40% / 54%
   (`bench/results/2026-11-03-e1-fanout-cap/`). Waits on the owner's choice of N and of a
   default, and on a rust-lang/rust import under the cap (it stalled at ~4 GB uncapped).
5. **Sparse checkouts**: not planned; only if workspace disk or snapshot time becomes the limiter
   (build output, not checkouts, was 99.99% of a task's disk). **Checkpoint by patch** (remote
   workspaces, Plan 13 Phase 3) is Plan 14, on branch `remote-checkpoint`
   (`docs/superpowers/plans/2026-11-04-scholion-plan-14-remote-workspaces.md`).
6. **Adapter verification against the real CLIs.** `av init --for codex|gemini|cursor` is tested
   against fixtures only (`integrations/*/README.md`); it waits on those CLIs being installed.
   Muse Code's settings path is still unknown (`integrations/muse/README.md`). Grok is verified.
7. **Dashboard agent timeline** (Plan 10 A3 remainder): the owner's decision; the recommendation
   is to keep Community `/ui` read-only with its Teams panel.

## 3. Rules that bite

- Branch off `main`, one PR per change; fmt, clippy `-D warnings` and `cargo test --workspace`
  green first (`CLAUDE.md`).
- A merged migration is never edited; check `main`'s highest number before adding one.
- Code flows margincode to agentvcs, never back.
