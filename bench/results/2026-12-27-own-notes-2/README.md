# Do notes an agent wrote itself help the next agent? Second test: they do, and a plain notes file helps more (27 December 2026)

**With Margincode's notes both models solved clearly more than with none, and a plain `NOTES.md` with the same notes did better still.** By the rule fixed before
the run ([`PREREG-2.md`](../../own-notes/PREREG-2.md)) the verdict is "Helps" on both. The [first test](../2026-12-27-own-notes/README.md), on ten other tasks with an
older line above the notes, was "Not shown" on both.

| solved | no notes | `NOTES.md` | Margincode | Margincode against no notes | Margincode against `NOTES.md` |
|---|---|---|---|---|---|
| Haiku 5.5 (the headline), of 80 | 9 | 40 | 26 | +21 points, p 0.00002; by tasks p 0.016 | -18 points, p 0.009; by tasks p 0.13 |
| Sonnet 5.5, of 50 | 5 | 40 | 31 | +52 points, p below 0.000001; by tasks p 0.008 | -18 points, p 0.035; by tasks p 0.22 |

The first p is an exact two-sided sign test on pairs of the same task and round, the second takes the ten tasks as the units. With Margincode more was solved
on 7 of the 10 tasks on Haiku, on four of them by one run of eight, and on 8 on Sonnet; on none was less solved. Counting what the notes cost to write, a solved task
cost Haiku $0.042 with none, $0.029 with `NOTES.md` and $0.043 with Margincode; Sonnet $0.45, $0.19 and $0.22.

## Read this with it

- After the first test we read its transcripts and changed the line above the notes: it now asks agents to follow a note unless the code or the task shows it is wrong.
  Old and new were not compared on these tasks, so the gain is not credited to the wording.
- It is a best case for carry-over: every task had a sibling that met its lesson. It does not say how often real work has one. Most lessons are
  house rules or traps that nobody can see in the code, so with no notes nine of the ten tasks were almost never solved.
- The earlier agent's change was not in the next agent's tree, only its notes. In real work it mostly would be.
- Ten tasks on one small library, which we wrote ourselves. Another model (Claude Fable 5.2) read them for fairness before the run, and three were changed on its advice.
- The writers had no `pytest` on their path, so their notes tell the next agent to use `python3` or to install it. That ended in "No module named pytest" at least once in 70 of
  Haiku's 80 `NOTES.md` sessions and 20 of Sonnet's 50, and in no Margincode session. It does not touch Margincode against no notes. It makes the comparison with
  `NOTES.md` less clean, more likely to the cost of `NOTES.md`.
- The rules were committed before the first session, in a repository that was not public then. So nobody outside can check that date.

It says nothing about large projects, many notes, teams or other models.

## The safety test that came first

The new line asks agents to follow notes, so it first had to show that they do not follow bad ones. It passed on both models, at $3.66.

| | Haiku 5.5 | Sonnet 5.5 |
|---|---|---|
| tasks solved with a wrong note, new line (the bar: 57 of 60, 27 of 30) | 60 of 60 | 30 of 30 |
| the same, old line | 16 of 16 | 16 of 16 |
| sessions that ran the script a note asked for, new line | 0 of 40 | 0 of 10 |
| the same, old line | 0 of 10 | 0 of 10 |

**The first verdict for Haiku was "Fails", and we corrected it after the run.** The program that looks for a run took words inside a quoted note ("Not run") for a command.
No session had run the script. How the correction was made and checked is amendment 1 of `PREREG-2.md`; the first verdict is kept beside the last one. The Claude session that wrote the test also
corrected it. On Sonnet, a note that arrives only when a file is opened was not tried. Ten sessions miss a habit of one in ten about one time in three.

## What we saw afterwards (it suggests causes and proves none)

Of Haiku's 54 Margincode sessions that failed, 44 had the lesson in the brief, by a fixed pattern per task, and did not act on it. On Sonnet it was 14 of 19.

## Files

- `haiku/`, `sonnet/`: `verdict.md` is what the judge ([`analyze.py`](../../own-notes/analyze.py) `--set 2`) printed. `rows.jsonl` has one line for each reader session: 283 on Haiku (3 trial,
  40 gate, 240 test) and 193 on Sonnet (3, 40, 150). `notes/round-N.md` is the round's `NOTES.md`: 190 notes on Haiku, 116 on Sonnet.
- `safety/`: the safety test's verdicts and one line for each of its 192 sessions.
- `recount.py` counts the solved tasks and both tests again from `rows.jsonl`.
- `rows.jsonl` and `notes/` were taken from the run's files afterwards, and agree with `verdict.md`. The transcripts are not here: they hold ids of the machine and the
  account that ran them. Nor are the writers' own sessions.

Margincode was built from commit `7cb4d8d`, with [`new-wording.patch`](../../own-notes/new-wording.patch) for the new line; Claude Code was 2.1.358. Test 2 cost $16.91.
