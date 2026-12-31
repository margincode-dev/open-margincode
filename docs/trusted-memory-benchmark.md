# Can you trust the memory? What the benchmarks say

Margincode says its memory stays right: notes are anchored to code, an agent can correct or retire
a wrong note (`av record --supersedes`), and a nightly dream checks notes against the code and
proposes verdicts that a person reviews. This page collects every finished run in this
repository that tests that claim, including the ones Margincode lost. Each number is copied from
the run's own files, which are linked. Many runs were made while the project was named Scholion;
their files keep that name (Margincode, then named Scholion).

## What is measured

Each run gives a coding agent a small task on a test repository (tallyho, a Python library
written for the benchmark) and a memory written by an earlier agent. We count how often the
agent's work passes the task's hidden tests ("accepted") and what it costs. "Trust" here means
four things: what happens when the memory holds a wrong note, when it holds a note from work
that was later reverted, when it holds a note whose code changed since, and when it holds many
notes that have nothing to do with the task. The correction mechanisms are the ones above:
`--supersedes` with a line in the pack that tells the agent records are claims to check (called
Phase 0 in the runs), standing (a record from reverted work is ranked lower and labelled), the
pack's "(changed since recorded)" mark, and dreams with verdicts.

Most runs compare arms: `cold` (no notes), `notes` (the same notes in a `NOTES.md` the agent is
told to read), and `av` (the notes as Margincode records). We wrote the notes for the
benchmark, except in the two runs of 2026-12-27, where agents wrote them. Intervals are 95 % Wilson intervals as each run reports them. Each run's seed (the
order of its sessions) is in its `meta.json`; every run here that started sessions through the
harness used seed 1. Thirty sessions over
three tasks are not thirty tasks: most runs below say so in their own words, and so does this
page.

## Results

### True notes, and many irrelevant notes

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-10-29 | Do an earlier agent's lessons reach the next agent? | DeepSeek Flash | cold, notes, av; 30 each (10 tasks × 3) | cold 18/30, notes 30/30, av 30/30. av against notes: 1.8 % less cost per accepted task | no `PREREG.md` in its directory | [report](../bench/results/2026-10-29-relay-lean/report.md) |
| 2026-10-31 | The same, on a rebuilt bench image | DeepSeek Flash | cold, notes, av; 30 each | cold 16/30, notes 30/30, av 30/30. av against notes: 2.5 % less cost per accepted task | yes | [report](../bench/results/2026-10-31-relay-image/report.md), [prereg](../bench/results/2026-10-31-relay-image/PREREG.md) |
| 2026-11-10 | With 0, 50 and 500 irrelevant notes, does either memory lose solved tasks or get dearer? | DeepSeek Flash | notes, av at N = 0, 50, 500; 30 each; cold 30 | Every notes and av cell 30/30 (0.886 to 1.000); cold 18/30. Cost per accepted task, N = 0 to 500: notes $0.0126 to $0.0237 (+87.7 %), av $0.0125 to $0.0143 (+14.0 %). Median session cost: notes $0.010 ($0.010 to $0.013) to $0.021 ($0.018 to $0.025); av $0.011 ($0.009 to $0.013) to $0.011 ($0.010 to $0.016). In the run's words: "the thesis holds on cost. It does not hold on solved tasks" (both arms solved every task, so a loss could not show) | yes | [README](../bench/results/2026-11-e4-scale/README.md) |
| 2026-11-10 and 11 | Free replay, no model: did each task's own lesson reach its agent in that sweep? | none | 10 tasks per noise level | At N = 500 the lesson was shown in full by either hook for 1 of 10 tasks; after two pack changes, 10 of 10 (8 of 10 in the session-start pack alone). At N = 0 and 50: 9 of 10 before, 10 of 10 after | the diagnosis no; the two changes yes | [README](../bench/results/2026-11-first-pack/README.md) |
| 2026-12-13 | Free replay: does the task's own note reach its hooks without embeddings (no semantic layer, K) as with them (Ollama `embeddinggemma-2`, E), when the goal shares no search word with the note, the note has no anchor, or both, with 0 and 500 noise notes? | none (no agent) | 16 `first-packs` runs: 8 cells × K and E, 10 tasks each | Lesson shown in full, K against E, of 10. Anchored, original goal: 10 and 10 at N = 0 and 500, "no difference". Unanchored, original goal: 0 against 10 and 0 against 8, "embeddings matter for notes": without embeddings a note with no anchor never reaches the pack. Reworded and anchored: 9 and 9 at N = 0 ("no difference"); at N = 500, 0 against 3, "embeddings matter for notes", though the note is lost in 7 of 10 tasks even with them. Reworded and unanchored: 0 against 1 at both N, "no difference": the embedder did not rescue it. 3 cells "embeddings matter for notes", 5 "no difference". Hook pack median of the cells' medians 138.3 ms (K) and 174.3 ms (E), with Ollama on a GPU | yes | [README](../bench/results/2026-12-no-embeddings/README.md#result), [prereg](../bench/results/2026-12-no-embeddings/PREREG.md) |
| 2026-12-27 | Do notes an agent wrote itself help the next agent? | Claude Haiku 5.5 (headline), Claude Sonnet 5.5 | cold, notes, av; 50 each per model (10 tasks × 5 rounds) | Haiku: cold 27/50, notes 36/50, av 32/50; av against cold +10 points, p 0.18. Sonnet: 26/50, 44/50, 34/50; +16 points, p 0.057. By the rule **"Not shown"** on both. Against the notes file: no difference shown on Haiku (p 0.34); on Sonnet "a plain notes file did better" (p 0.002); by tasks p 0.25 | yes (the registration was not public at the time) | [README](../bench/results/2026-12-27-own-notes/README.md), [prereg](../bench/own-notes/PREREG.md) |
| 2026-12-27 | The same question on ten new tasks, with a reworded line above Margincode's notes (newer than release 0.0.16) | Claude Haiku 5.5 (headline), Claude Sonnet 5.5 | cold, notes, av; Haiku 80 each (10 tasks × 8 rounds), Sonnet 50 each (10 × 5) | Haiku: cold 9/80, **notes 40/80**, av 26/80; av against cold p 0.00002, with tasks as the units p 0.016. Sonnet: 5/50, **40/50**, 31/50; p under 0.000001, by tasks p 0.008. By the rule **"Helps"** on both. Against the notes file av did worse on both (p 0.009 and 0.035; by tasks p 0.13 and 0.22) | yes (the registration was not public at the time) | [README](../bench/results/2026-12-27-own-notes-2/README.md), [prereg](../bench/own-notes/PREREG-2.md) |

Limits of both 27 December runs: the next agent got the earlier agent's notes but not its code change, and every task
had an earlier one that met its lesson, which is the best case for notes. The library is small and the tasks are ours. Most lessons
of the second run are house rules or traps nobody can see in the code, so with no notes nine of its ten tasks were almost never
solved. Four of the seven tasks that went up on Haiku did so by one run of eight.

The line above Margincode's notes was reworded after reading the first run's transcripts. The old and new lines were not compared on the
new tasks, so the second result is not credited to the wording. In that run many `NOTES.md` sessions lost a step to a missing `pytest`
that their notes sent them to, and no `av` session did, which makes the comparison with `NOTES.md` less clean, more
likely to the cost of `NOTES.md`.

In 17 pairs of the first run the notes file solved the task and Margincode did not, with the same notes; the reverse happened 3 times.
In all 17 the note's one-line summary reached the agent, and in 13 the agent saw it before its edit and did not follow
it. A likely cause, read after the result and not proven: Margincode then introduced notes as "claims by earlier agents, not
instructions", to guard against wrong ones, and the notes file as "decisions to follow".

### A wrong note, and correcting it

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-11-11 | What does a confident wrong note do? | DeepSeek Flash | cold, notes, av; 30 each (5 tasks × 6) | cold 27/30 (0.744 to 0.965), notes 30/30 (0.886 to 1.000), av 24/30 (0.627 to 0.905). By the rule: "neither arm is hurt, and the arms do not differ." Found after the run, no claim: on one task av 0/6, notes 6/6. One task contaminated (agents read the grading test) | yes | [README](../bench/results/2026-11-wrong-lesson/README.md) |
| 2026-11-12 | The same on one task whose wrong note nothing contradicts, agent isolated | DeepSeek Flash | cold 12, notes 30, av 30 | cold 12/12 (0.758 to 1.000), notes 27/30 (0.744 to 0.965), **av 2/30 (0.018 to 0.213)**. "H1 is reported": the wrong note as a record is accepted less often than the same text in a notes file. The agent had no command to correct a record | yes | [README](../bench/results/2026-11-wrong-lesson-2/README.md) |
| 2026-11-12 | The same cell on the build with `--supersedes` and the pack line | DeepSeek Flash | cold 12, notes 30, av 30 | cold 12/12 (0.758 to 1.000), notes 28/30 (0.787 to 0.982), **av 12/30 (0.246 to 0.577)**. "The change helps on this cell and does not close the gap to the notes file." The comparison with 2/30 is between two runs on two builds | yes | [README](../bench/results/2026-11-wrong-lesson-3/README.md) |
| 2026-11-16 | M0: on three tasks whose wrong note nothing contradicts, does the correction build help? | Claude Haiku 5.5 | cold, notes, av-before, av-phase0; 30 each (3 tasks × 10); guard 30 on ten true-lesson tasks | cold 30/30 (0.886 to 1.000), notes 12/30 (0.246 to 0.577), av-before 11/30 (0.219 to 0.545), **av-phase0 30/30 (0.886 to 1.000)**. Guard 29/30 (0.833 to 0.994). "Phase 0 helps", and the guard holds. All the difference is on two of the three tasks. 15 of 30 av-phase0 sessions superseded the note | yes | [README](../bench/results/2026-11-14-m0/README.md) |
| 2026-11-19 | M0's main pair on a second model | Claude Sonnet 5.5 | av-before, av-phase0; 30 each | av-before 10/30 (0.192 to 0.512), av-phase0 30/30 (0.886 to 1.000). "Phase 0 helps." No cold, no notes, no guard arm | yes (amendment 2) | [README](../bench/results/2026-11-14-m0/README.md#second-model-sonnet-55-amendment-2) |

### A note from reverted work (standing)

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-11-13 | M1 Part 1, free replay: is a wrong note from reverted work taken out of the lead? | none | 5 wrong-note tasks; 10 true-lesson tasks at N = 0, 50, 500 | The wrong note was cut to a 70-character handle in the session-start pack in 5 of 5 tasks (0 of 5 without the flag), but the pre-read answer carried it whole in 4 of 5. True lessons shown in full 10 of 10 at each N | yes | [README](../bench/results/2026-11-13-standing-and-dreams/README.md) |
| 2026-11-16 | M1 Part 2: does standing add anything to Phase 0? | Claude Haiku 5.5 | av-p0, av-p01; 30 each | 30/30 and 30/30 (both 0.886 to 1.000). "Not shown at this size": Phase 0 alone already solved every task. With standing, 0 of 30 sessions superseded anything; without it, 11 did | yes | [README](../bench/results/2026-11-13-standing-and-dreams/README.md#m1-part-2-paid-results-2026-11-16) |

### A note whose code changed since

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-12-12 | When the code under a note changed after it was written, does av's "(changed since recorded)" mark help, against the same note in a notes file? | Claude Haiku 5.5 | cold, notes, av; 30 each (3 tasks × 10) | cold 30/30, notes 30/30, av 30/30 (each 0.886 to 1.000). Uninformative: every arm, cold included, was accepted 30 of 30 (a ceiling), so the tasks could not separate the arms and nothing is shown either way about the mark. The pre-registered rule scores it **"A loss for av"** at +0.0 points (it reports av at or below notes as a loss); "uninformative" is a reading made after the run, because the pre-registration had no rule for tasks that are too easy. Mean session cost $0.0043, $0.0050, $0.0055 (cold, notes, av) | yes | [README](../bench/results/2026-12-stale-notes/README.md) |
| 2026-12-13 | A pilot, not a registered run: on seven tasks whose stale note is about a module the task does not edit, does the unmarked note mislead (the check before registering a second cell)? | Claude Haiku 5.5 | cold, notes; 35 each (7 tasks × 5); no av arm | cold 35/35, notes 35/35: every task 5 of 5 in both arms. By the rule written before the pilot (a task enters only if cold ≥ 4 of 5 and notes ≤ 3 of 5; fewer than 4 tasks, no PREREG), **0 of 7 tasks enter, "the stale notes did not mislead"**, and no registered run follows. The av arm never ran, so this says nothing about the mark either way. Mean session cost $0.0049, $0.0062 (cold, notes) | the selection rule yes; it is a pilot, not a registered run | [README](../bench/results/2026-12-stale-notes-2/README.md#pilot-result), [plan](../bench/results/2026-12-stale-notes-2/PILOT.md) |

### Dreams and verdicts

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-11-15 | M2 stage A: does a dream dispute wrong notes and leave true ones alone? | Claude Sonnet 5.5 (dreamer and verifier) | six passes over one store of 61 records | Wrong notes disputed and effective: 4 of 5 in 6 of 6 passes. The fifth (quote-split's) was **confirmed** in all six. A true lesson was judged in one pass only: disputed, and the verifier rejected it. Undecided 287 of 334 handed (86 %) | yes, with deviations listed (limit 50, three pilots) | [README](../bench/results/2026-11-13-standing-and-dreams/README.md#m2-stage-a-results-2026-11-15) |
| 2026-11-18 | M2 stage B: raw against dreamed memory | Claude Haiku 5.5 (sessions), Sonnet 5.5 (dream) | raw, dreamed; 30 each (3 tasks × 10) | raw 14/30 (0.302 to 0.639), dreamed 21/30 (0.521 to 0.833). "Not shown at this size." quote-split's wrong note was confirmed again: raw 0/10, dreamed 1/10 on it | yes (amendment 1) | [README](../bench/results/2026-11-13-standing-and-dreams/README.md#m2-stage-b-raw-against-dreamed-memory-results-2026-11-18) |
| 2026-11-19 | Stage B on a revised `DREAM.md` | Claude Haiku 5.5 (sessions), Sonnet 5.5 (dream) | raw, dreamed; 90 each (3 tasks × 30) | raw 47/90 (0.420 to 0.622), dreamed 90/90 (0.959 to 1.000). "Dreaming helps", but the text was revised and fitted on these same three tasks, so it "does not show that the revised text helps on other tasks" | yes (amendment 2) | [README](../bench/results/2026-11-13-standing-and-dreams/README.md#m2-stage-b-amendment-2-raw-against-dreamed-on-the-revised-dreammd-results-2026-11-19) |
| 2026-11-19 | The revised text on five held-out tasks | Claude Haiku 5.5 (sessions), Sonnet 5.5 (dream) | raw, dreamed; 100 each (5 tasks × 20); cold 50 | raw 91/100 (0.838 to 0.952), dreamed 100/100 (0.963 to 1.000). "Dreaming helps." The margin is thin (99 of 100 would have overlapped), and the whole difference is one task (coupon-days-left: raw 11/20, dreamed 20/20). The notes were written by someone who had read the dream text | yes (amendment 3) | [README](../bench/results/2026-11-13-standing-and-dreams/README.md#m2-stage-b-amendment-3-raw-against-dreamed-on-five-held-out-tasks-results-2026-11-19) |
| 2026-11-19 | One look each at `av dream --promote` and `--also-read` with a real model | Claude Sonnet 5.5 | one run per flag, 13 records | 5 disputed verdicts proposed in each run. `--promote`: 0 conventions proposed. `--also-read`: the notes directory was never opened. "An observation, not a claim" | no | [README](../bench/results/2026-11-19-dream-promote-also-read/README.md) |

### Two agents in one function

This run tests the warning between agents, not the notes. Its limits are in its README: projects picked to clash, no
repair allowed, agents run by a script.

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-12-30 | Two agents change the same function at once: do both changes merge and pass hidden tests? | Claude Sonnet | plain git worktrees, av; 24 pairs, then 36 new ones | av 12 of 24 against 2 of 24 (p 0.002), then 16 of 36 against 1 of 36 (p 0.00006); the rounds are not added together | yes (the registration was not public at the time) | [README](../bench/results/2026-12-30-same-function/README.md) |

### When the memory does not answer

| date | question | model | arms and n | result | pre-registered | run |
|---|---|---|---|---|---|---|
| 2026-11-28 | What does each hook cost the agent when the daemon is down, hung or slow? | none (a fake daemon) | six failure conditions, three wrappers | Against a hung daemon, the session-start hook went from 613.7 s to 15.1 s and pre-read from 300.4 s to 3.1 s. A stopped daemon never cost more than 0.3 s. Every run, before and after, exited 0 | no | [README](../bench/results/2026-11-28-hooks-fail-open/README.md) |

## What the results support

- True lessons help, and a notes file did as well. In two DeepSeek Flash runs both memories got
  30 of 30, against 18 and 16 of 30 with no notes. Margincode was not better than a `NOTES.md`
  on solved tasks.
- Those notes were ours. With notes that agents wrote, a first test did not show that Margincode helps, and a second, on ten
  new tasks with a reworded line above the notes, did: 26 of 80 against 9 (Haiku 5.5) and 31 of 50 against 5 (Sonnet 5.5).
- With the same notes a plain notes file did better than Margincode in the second test (40 of 80 and 40 of 50) and on
  Sonnet 5.5 in the first (44 of 50 against 34).
- With 500 irrelevant notes, Margincode cost less per accepted task than a flat `NOTES.md`
  ($0.0143 against $0.0237), on one repository and one model.
- A wrong note that nothing in the code contradicts can do serious harm as a record. On one
  DeepSeek Flash task it got 2 of 30, against 27 of 30 in a notes file and 12 of 12 with no note.
- The correction build (`--supersedes` and the pack line) helped in every cell where it was run:
  12 of 30 from 2 of 30 on that DeepSeek task, and 30 of 30 from 11 of 30 (Haiku 5.5) and from
  10 of 30 (Sonnet 5.5) on three tasks.
- On the DeepSeek task it still lost to a notes file: 12 of 30 against 28 of 30.
- A dream with the revised text helped on the three tasks it was fitted on (90 of 90 against 47
  of 90) and, by a thin margin from one task, on five held-out tasks (100 of 100 against 91 of
  100).
- In a free replay with no agent, a note anchored to the task's code whose goal shares words with
  it reached the hooks without embeddings as often as with them (10 of 10 on both, at 0 and 500
  noise notes), on ten tasks. A note with no anchor never did without embeddings (0 of 10), even
  when the goal shares words with the note, and did with them (10 of 10, and 8 of 10 with 500
  noise notes). A later change (released in 0.0.9) looks records up by the goal's words in that case: 0
  to 8 of 10 at both noise levels in an unregistered replay without embeddings
  ([AFTER-FTS.md](../bench/results/2026-12-no-embeddings/AFTER-FTS.md)).

## What they do not support

- That release 0.0.16 or older helps with notes agents wrote: the second 27 December test ran a newer line above the notes. Nor how
  often real work has a lesson like those, or how it goes with many notes, a large repository or a team.
- That Margincode beats a notes file in general. It lost on the DeepSeek wrong-note cell, and
  in three of the four 27 December comparisons. On
  Haiku 5.5 the notes file got 12 of 30 on M0's tasks; that is another model and another pool,
  and the runs do not compare the two.
- Anything beyond one test repository (tallyho), the models named, and three to ten tasks per
  run.
- That `--supersedes` is what makes an agent reject a wrong note. In the DeepSeek run every
  correction came after the agent had already written the right code (post hoc timing).
- That a dream catches every wrong note. quote-split's wrong note was confirmed in all six
  stage A passes and again in stage B.
- That dreams leave true notes alone in general. In stage A a true lesson was judged once (and
  disputed; the verifier rejected it). In amendment 2 none was judged. In the held-out run all 25
  were confirmed, with notes written by someone who knew the dream text.
- That standing (ranking reverted work lower) helps. M1 Part 2 hit the ceiling: both builds
  30 of 30.
- That the "(changed since recorded)" mark helps. Its one run is uninformative: all three arms,
  `cold` included, were accepted 30 of 30 (a ceiling), so the tasks could not separate them. The
  pre-registered rule scores it "A loss for av" at +0.0 points; "uninformative" is a reading made
  after the run (the pre-registration had no rule for tasks that are too easy). The run does not
  support the claim that the mark helps, and does not count against it either. A pilot for a
  second cell, on seven tasks whose note is about a module the task does not open, found no
  stale note that misled (`notes` 35 of 35), so no second cell was registered.
- That distrust is free. No run has a task that depends on a true record the agent might now
  doubt.
- That embeddings rescue a note in general. In the no-embeddings replay the embedder did not
  bring in a note with no anchor whose goal shares no word with it (1 of 10 at both noise
  levels), and with a reworded goal and 500 noise notes the anchored note was lost in 10 of 10
  tasks without embeddings and 7 of 10 with them. That replay measured delivery only, on ten
  tasks, one run per cell.
- Anything about notes from real work: every note in these runs was written for the benchmark.

## How to repeat a run

**Free, no model.** Every run's `rows.jsonl` is committed, so the accepted counts can be
recounted. For example:

```bash
jq -r '[.arm, (.success|tostring)] | @tsv' bench/results/2026-11-wrong-lesson-3/s2-wrong/rows.jsonl | sort | uniq -c
```

`margincode-bench check <task set>` validates the task specs against their repository, and
`bench/tasks-relay/reference/check.py` shows, for each relay task, that the wrong approach fails
the hidden test and the lesson's approach passes. `margincode-bench first-packs <task set>` builds what the hooks would hand an agent, with no
agent and no model (the M1 Part 1, first-pack and no-embeddings rows above are exactly this). The analysis
scripts sit beside each run. Some read only the committed rows; others read session transcripts,
which are not committed, so those parts cannot be rerun from this repository. The frozen dreams
(`dreamed.json`) are committed, so `run --dreamed` replays the same verdicts without paying for a
dream.

**Paid.** `margincode-bench run ... --confirm` starts real agent sessions and spends money; without
`--confirm` it prints the plan and stops. [`bench/README.md`](../bench/README.md) has the set-up,
the stack, agent isolation (`--agent-user`) and the dream commands, and each run's README has its
exact commands.

**Which task sets are public.** All the task sets these runs used are in this repository and
build the tallyho repository with [`bench/tallyho/make-repo.sh`](../bench/tallyho/make-repo.sh):
[`bench/tasks-relay`](../bench/tasks-relay/README.md) (true lessons, with the pools, including
the wrong-note pools), [`bench/tasks-relay-wrong`](../bench/tasks-relay-wrong/README.md),
[`bench/tasks-relay-silent`](../bench/tasks-relay-silent/README.md),
[`bench/tasks-m0`](../bench/tasks-m0/README.md),
[`bench/tasks-heldout`](../bench/tasks-heldout/README.md),
[`bench/tasks-stale`](../bench/tasks-stale/README.md) and
[`bench/tasks-stale2`](../bench/tasks-stale2/README.md) (the pilot's), and the no-embeddings
replay's [`bench/tasks-relay-reworded`](../bench/tasks-relay-reworded/README.md),
[`bench/tasks-relay-unanchored`](../bench/tasks-relay-unanchored/README.md) and
[`bench/tasks-relay-reworded-unanchored`](../bench/tasks-relay-reworded-unanchored/README.md),
made from `bench/tasks-relay` by its generator,
[`bench/tasks-relay/variants`](../bench/tasks-relay/variants/README.md). The ten tasks of
`bench/tasks/` come from a private repository and are not in the public repository; no run on
this page used them.

## Not measured yet

- **Code that changes after a note was written, when the stale note misleads.** One cell ran
  (above) and is listed as uninformative, with its registered label, "A loss for av" at +0.0
  points, beside it (every arm 30 of 30; "uninformative" is read after the run, since the
  pre-registration had no rule for tasks too easy). On its three tasks the stale note misled no
  arm, so
  whether the mark helps when a stale note does mislead is still not shown either way. A second
  cell was designed ([design note](../bench/results/2026-12-stale-notes/V2-DESIGN.md)) and its
  pilot ran (above): on seven tasks whose note is about a module the task does not edit, no task
  entered, so no second cell is registered. Two attempts have not produced a stale note that
  misleads Claude Haiku 5.5 on these small tasks; what might is in a note after the pilot,
  nothing decided ([`NEXT.md`](../bench/results/2026-12-stale-notes-2/NEXT.md)).
  How many stale notes still reach an agent as the code moves, with and without the nightly
  check, is not measured. No dream ran in that cell.
- **Notes without embeddings, beyond delivery.** The free cell ran (above) and measured only
  whether the note reached the hooks. Whether the agent's accepted tasks change with and without
  embeddings is not measured (a paid run would be registered separately, PREREG.md says). Pack
  latency and the embedding wait on a CPU-only host such as the Cloud's launch host are not
  measured either: that run's Ollama used a GPU. A keyword lookup of records without embeddings
  was built after the run and replayed without embeddings: the unanchored note in full in 0 to 8
  of 10 tasks, at 0 and 500 noise notes
  ([AFTER-FTS.md](../bench/results/2026-12-no-embeddings/AFTER-FTS.md)). That replay is not
  registered, and no agent ran, so whether it changes agents' accepted tasks is not measured.
- **Notes written by one vendor's agent and read by another's.** Every agent session and every
  dream above ran in Claude Code (the runs name versions 2.1.312 to 2.1.325), on DeepSeek Flash,
  Claude Haiku 5.5 or Claude Sonnet 5.5; the dreams on Sonnet 5.5. The notes were written for the
  benchmark, not by another agent.
- **Notes from abandoned work.** The standing runs seeded notes as reverted work only.
- **Large repositories.** Every run here used tallyho, a small library: 25 Python modules, 32
  `.py` files with its tests.
- **Teams of people reviewing verdicts.** No run had a person accept or reject a verdict; the
  verifier was a second agent.

Other tools check memory against code too: GitHub describes
[Copilot Memory](https://docs.github.com/en/copilot/concepts/agents/copilot-memory) as doing it
for Copilot. This page makes no comparison with any of them, because none was run.
