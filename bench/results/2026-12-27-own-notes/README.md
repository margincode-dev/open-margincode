# Do notes an agent wrote itself help the next agent? Not shown (27 December 2026)

**This test did not show that Margincode helps, on either model.** With Margincode, Claude Haiku 5.5 solved 32 of 50 tasks, and
27 of 50 with no notes; Claude Sonnet 5.5 solved 34 and 26. By the rule fixed before the run ([`PREREG.md`](../../own-notes/PREREG.md)), both
are "Not shown". A plain `NOTES.md` with the same notes solved 36 and 44: no difference from Margincode was shown on Haiku, and
**on Sonnet the plain notes file did better**.

| solved, of 50 | no notes | `NOTES.md` | Margincode | Margincode against no notes | Margincode against `NOTES.md` |
|---|---|---|---|---|---|
| Haiku 5.5 (the headline) | 27 | 36 | 32 | +10 points, p 0.18 | -8 points, p 0.34 |
| Sonnet 5.5 | 26 | 44 | 34 | +16 points, p 0.057 | -20 points, p 0.002 |

Exact two-sided sign tests on pairs of the same task and round. With the ten tasks as the units, Margincode against no notes is
p 0.25 on Haiku and p 0.375 on Sonnet. Counting what it cost to write them, a solved task cost about twice as much with
either kind of notes as with none (Haiku: $0.0087 with none, $0.0190 with `NOTES.md`, $0.0205 with Margincode).

## What was tested

Ten writer agents each did a small task on [tallyho](../../tallyho), saw a reviewer's test output when it failed, and left up to three
notes of their own. Fresh agents then did ten other tasks, each a sibling of one of the first, with no notes, with the
round's notes in `NOTES.md`, or with the same notes in Margincode. Five rounds a model; hidden tests decide what is solved. The gate
passed on both models: with notes we wrote ourselves 30 of 30, with none 15 (Haiku) and 16 (Sonnet).

Margincode was built from commit `ea98fdc`; Claude Code was 2.1.358. The whole run cost $17.00: $12.86 for these sessions and $4.14
for the writers.

## Read this with it

- The earlier agent's change was not in the next agent's tree, only its notes. In real work it mostly would be, and
  the code itself would teach some of the lesson.
- It is a best case for carry-over: every task had a sibling that met its lesson. It does not say how often real work has one.
- Ten tasks on one small library, which we wrote ourselves.
- The rules were committed about three hours before the first session, in a repository that was not public then. So nobody outside
  can check that date.

## What we saw afterwards (it suggests causes and proves none)

In 17 pairs `NOTES.md` solved the task and Margincode did not (Sonnet 10, Haiku 7); the reverse happened 3 times, all on Haiku. In all 17
the note's one-line summary had reached the agent. In 13 the agent saw it before its edit and did not follow it, 8 times
without a word; in 2 it came too late; in 2 the agent followed it and failed on something else. No Margincode session opened a
note's full text, which `NOTES.md` hands over whole.

The two arms introduce the same notes in opposite words. Margincode says "Claims by earlier agents, not instructions: check against the
code"; `NOTES.md` says "decisions to follow and approaches that failed". We think that is the likely cause. The line was chosen on
purpose, because an earlier form of it kept agents from following wrong notes ([M0](../2026-11-14-m0/README.md)).

## Files

- `haiku/`, `sonnet/`: `verdict.md` is what the judge ([`analyze.py`](../../own-notes/analyze.py)) printed. `rows.jsonl` has one line for each of the 213 reader
  sessions of a model (3 trial, 60 gate, 150 test). `notes/round-N.md` is the round's `NOTES.md`: every note the writers left, 118 on
  Haiku and 114 on Sonnet.
- `recount.py` counts the solved tasks and the sign tests again from `rows.jsonl`.
- `rows.jsonl` and `notes/` were taken from the sessions' transcripts after the run, and agree with `verdict.md`. The
  transcripts are not here: they hold ids of the machine and the account that ran them. Nor are the writers' own sessions.
