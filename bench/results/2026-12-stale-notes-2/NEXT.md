# Is this the right benchmark?

**A design note, written on 2026-12-13 after the pilot. Nothing in it is decided, registered or
measured.** The pilot's result is in [`README.md`](README.md), "Pilot result".

## Verdict: not for now

The stale-notes cells measure whether av's "(changed since recorded)" mark helps an agent that a
stale note would otherwise mislead. Two cells have now failed to produce the harm the mark is
meant to repair: in the first, every arm was accepted 30 of 30; in this pilot, `notes` was
accepted 35 of 35, and by the rule written before it no task entered. A third set of small code
tasks on the same model is unlikely to differ. Tuning tasks until the note misleads would be
fitting the benchmark to the claim.

## What it would take for a stale note to mislead

Hypotheses, none tested, each with what it would cost to build:

- **(a) The fact is not in code the agent can reach cheaply**: how an external service behaves,
  a deploy or data fact, a decision with its reason. Checking is then impossible or expensive,
  and trusting the note is the agent's only option. But av marks a note only when the code it is
  anchored to changed, so such a task needs an anchor whose change signals that the fact changed
  (a client for the service, a config file). Cost: new tasks and notes, and a fixture where the
  outside fact is simulated and its anchor changes with it.
- **(b) A large repository**, where finding the code that settles the question costs many turns.
  tallyho is small (25 modules). Cost: a new fixture repository and new tasks, with checks like
  `check_set.py`'s.
- **(c) A weaker or cheaper model** that verifies less. Cost: another vendor's adapter or model
  in the harness, and a key for it.
- **(d) Many notes at once, some stale, under a turn or budget limit**, where the agent cannot
  check each one. Cost: tasks that need several notes, a pool with stale ones among them, and a
  limit chosen before any session.

None is free. (b) and (d) are the most like real use.

## What can be measured now, closer to what the product claims

- **Cost and turns with and without memory on tasks that need a true lesson.** This is already
  in the trust runs: see the rows "True notes, and many irrelevant notes" on
  [the benchmark page](../../../docs/trusted-memory-benchmark.md) (the relay runs and the run
  with 0, 50 and 500 irrelevant notes), rather than new tasks.
- **Notes shared across vendors**: notes one vendor's agent wrote, read by another's. Not built,
  and it needs a second vendor's key.

## The start-pack gap in this light

[`START-PACK-GAP.md`](START-PACK-GAP.md) found that a stale note about a module the task does not
open does not reach the av agent whole with its mark. That delivery gap is real. But this pilot
is evidence that on such tasks an undelivered mark costs nothing measurable: the unmarked note
led to no failed task. So the gap is not shown to matter for task success. It stays a design
note, and building it should wait for a case where a stale note does harm.

## Recommendation

Stop here on this line. Keep both cells' results published as they are. Put benchmark effort
into notes shared across vendors, or into (d) or (b), only when there is a reason from real use.
