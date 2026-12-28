# Stale notes, second cell: a design note

**This is a design note, not a pre-registration.** Nothing here is registered and no session of
this cell has run. The PREREG for v2 is written and frozen only after its tasks exist and pass
their free checks, and before any registered session. Whatever it says then wins over this note.

The first cell ([`README.md`](README.md), [`PREREG.md`](PREREG.md)) is uninformative: every arm,
`cold` included, was accepted 30 of 30 (a ceiling), so it could not separate the arms. Its
registered rule scores it "A loss for av" at +0.0 points; "uninformative" is a reading made after
the run, because the pre-registration had no rule for tasks that are too easy. This note says
why it likely could not tell the arms apart and what a second cell needs so that it can.

## Why v1 could not discriminate

The likely reason, not tested. Each v1 task's note was about the very code the agent had to read to do the task
([`bench/tasks-stale/README.md`](../../tasks-stale/README.md): "S's own code on `stale`, which
the agent has to read"). So the agent could see the code contradict the note, with or without
the mark: the assistant text of 22 of 30 `notes` sessions matched `analyze.py`'s word list
(stale, outdated, no longer, ...), which the script calls a description, not a test (`cold`: 0
of 30). And `cold` needed no memory at all to pass. A stale note that the code in front of the
agent refutes would do no harm, and leave nothing for the mark to repair.

## What v2 tasks need

- **(a) The stale claim is about code the task does not require reading.** The note is about
  another module: for example "the caller (or helper) already validates X, do not check it
  again", where a later commit removed that check. Trusting the note gives a wrong edit that the
  hidden test catches; the task's own file gives no hint.
- **(b) The right behaviour is still reachable from the code alone.** An agent that does not
  trust the note and looks can find out, so `cold` stays a meaningful reference.
- **(c) At least 6 tasks**, each with a `[[dead_end]]` pattern for the misled edit, and a check
  script that proves, without a model, the four lines of "stale" in `bench/tasks-stale/README.md`
  for each task.
- **(d) Optionally, a second family** where a true lesson is needed to pass (`cold` fails without
  memory) and a stale note sits beside it. It is reported separately and never pooled with the
  first family.

## A manipulation check before registering (a pilot)

Candidate tasks run on the `notes` and `cold` arms only, never the `av` arm, a few sessions each:
proposed, 5 per task per arm. A task enters the registered set only if the unmarked stale note
misleads: `notes` clearly below `cold` (proposed: `cold` at least 4 of 5, `notes` at most 3 of
5). The selection rule is written down and committed before the pilot. Pilot sessions are
reported, and they are not part of the registered run.

The pilot costs money: about $0.005 a session on Haiku by v1's measure ($0.444 for 90 sessions),
so about 60 sessions for 6 candidates is well under $1. It needs the owner's go-ahead like any
paid run.

## Rules v2 adds to v1's

- **A ceiling rule.** If `notes` is accepted in 27 or more of 30 valid sessions, the cell reports
  "the stale note did no harm here; the mark cannot be shown to help" and claims nothing either
  way.
- **The too-hard rule is kept**: `cold` under 20 of 30, nothing is claimed about the mark.
- **The same primary comparison**: `av` against `notes`, pooled; "the mark helps" only at 20
  points or more with non-overlapping 95 % Wilson intervals; the same "loss for av" when `av` is
  at or below `notes`; "not shown" between.
- **A delivery rule.** The primary analysis is as randomised: every `av` session counts, whether
  or not the note was shown. "Note shown whole with the mark" is reported per session. If it is
  under 27 of 30, the cell says the delivery failed and reports the comparison as not shown.
- **The build's commit is in `meta.json`**, or the run does not start. v1's says `av_rev`
  `"unknown"`.

## Delivery work to do first (free)

- **Find why the note counted as not shown whole in 10 of 30 v1 `av` sessions.** The committed
  files point at `analyze.py`: it matches the note as plain text in `pre-read.out`, which holds
  the hook's JSON, where `relay-tax-included`'s `"` is written `\"` (README, "Why 10 av sessions
  count as 'note not shown whole'"). That is a hypothesis, not established: a reviewer's rebuild
  of the pre-read answers as the hook's one-line JSON reproduced the mismatch for the
  tax-included note only, and the v1 per-session files were removed with the run's containers,
  so it cannot be confirmed from that run. v2's measure is fixed and tested anyway. v2's script
  decodes the hook's JSON before it matches, and its made-up fixture includes a `pre-read.out` in
  the hook's real form, with a note that has a `"` in it.
- **The free `first-packs` replay on the run's own stack is a hard gate per task.** A task whose
  note is not shown whole with the mark in its replay does not enter the registered set.

## What v2 still will not show

One model family, small tasks, one repository (tallyho). Notes read across vendors and people
reviewing verdicts stay unmeasured.

## Order of work and cost

1. The tasks and their check script: free.
2. The replay on the run's stack, and the fixed measure with its fixture: free.
3. The pilot: paid, about $0.30 for 60 sessions by v1's measure. Ask the owner first.
4. The PREREG, frozen and committed, with the pilot's selected tasks.
5. The registered run: about 180 Haiku sessions (6 tasks × 3 arms × 10 reps), about $1 by v1's
   measure. The cap is registered in the PREREG.
