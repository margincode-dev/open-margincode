# A gap this set found: a changed note about a file the agent does not open

**A design note. Nothing here is built, measured with a model, or decided.**

## What the free replay showed

`first-packs/` is the replay of the seven `bench/tasks-stale2` tasks on this build, with no
semantic layer and no model. In every task the stale note is about a module the task does not
edit.

- At session start, none of the seven notes reached the agent whole. One (`relay-takings-csv`)
  arrived as a handle, cut before its advice, with "(changed since recorded)" on its line. Six
  were absent.
- The pre-read answer for the task's own file never shows the note. That is by design: the hook
  answers with the records anchored to the file being read, and the note is anchored to the
  other module.
- `first-packs-note-file/` is the control, with the other module added to the task's
  `relevant_files`: there all seven notes appear whole and marked, in the pre-read answer for
  that module.

So today an agent gets such a note, with its mark, in two cases: the semantic layer ranks the
note into the start pack (not tested here; this replay had no semantic layer), or the agent
opens the module the note is about. The second is the moment it also sees the changed code, when
the mark adds least.

## Why it matters

The mark says "the code under this note changed after it was written". It is worth most when the
agent will act on what the note says without looking: a note about a helper, a caller or a
store that the task uses and does not open. That is the case where the mark is not delivered.

The same holds for a note a later record contradicts or supersedes, when both are anchored
outside the files the task names.

This is a statement about delivery, read from the replay. Whether an undelivered mark costs
anything is what the cell's pilot and run are for: the notes arm must first show that the
unmarked note misleads.

## What the agent may already hold

The gap is not that the agent lacks the note. In the product the note reaches an agent by other
roads too: an earlier pack, `av why`, a search, a teammate's handoff, or a notes file as in this
cell's `notes` arm. The gap is that nothing tells it the note's code has moved unless it opens
that code.

## A fix to consider

Give the start pack a short, bounded list of records whose anchored code changed since they were
recorded, chosen by reach from the task and not by the file being read.

- **Which records.** Those that are "changed since recorded" at the task's base
  (`record_flags`, the same judgement the pack and the pre-read hook use), have no `confirmed`
  verdict since the change, and are anchored to a file that the task's relevant files refer to
  (the index's refs, one hop). A record anchored to a relevant file itself is left to the
  pre-read hook, as now.
- **What is shown.** The handle, the anchor, and the mark, one line each: "a note about
  `events.py::EventBus.publish` changed since it was recorded: check the code before you rely on
  it (`av expand rec:…`)". Not the note's advice: the advice is what may be wrong.
- **How much.** A fixed small cap (three to five lines) inside the History share, so it cannot
  push out the task or the code. Past the cap, one line with the count.
- **Order.** By how many of the task's files refer to the anchored symbol, then newest change.
- **No model call**, like the rest of the pack. Deterministic for golden tests.

Open questions before building it:

1. Reach by refs links by bare name to every same-named symbol (`margincode-index`), so common
   names will bring in notes that have nothing to do with the task. The cap bounds the cost, not
   the noise.
2. Whether a line with no advice changes what an agent does. That is measurable with this set:
   an arm whose start pack carries the lines, against `av` as it is.
3. Whether dreams should do this work instead: a nightly verdict on every changed note would
   clear or correct most of them before any session. The two are not exclusive; the list covers
   the hours between the change and the dream.
4. The pack's golden tests and the MCP tool list's size guard both move.

## What this means for the cell

V2-DESIGN's delivery rule (the note shown whole with the mark in at least 27 of 30 `av`
sessions) cannot be met by this set on a stack that delivers as the replay shows. Before the
registered run, either the replay on the run's own stack (with its semantic layer) shows the
notes arriving, or the PREREG says plainly that the `av` arm tests av as it delivers today and
reports delivery beside the outcome. That choice is made when the PREREG is written, after the
pilot, and before any registered session.

The pilot ran on 2026-12-13 (`cold` and `notes` only; no task entered, since `notes` was accepted
35 of 35); what that means for this note is in [`NEXT.md`](NEXT.md).
