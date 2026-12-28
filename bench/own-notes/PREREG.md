# Do notes an agent wrote itself help the next agent?

**Registered on 27 December 2026, before any session of the test ran.** The commit that adds this file is the registration;
any later change is a dated amendment at the end. The result is reported whatever it is.

## Why this test

The relay runs ([`../tasks-relay`](../tasks-relay/README.md)) already show that ten good notes help:
18 of 30 tasks solved with no notes, 30 of 30 with them. Three things weaken that as evidence:

1. **We wrote the notes**, knowing the tasks. Real notes come from an agent that does not know what is
   next. This is the main hole, and `trusted-memory-benchmark.md` names it.
2. The memory arms also had every note as a commit message, and in the first run agents given only the
   commit messages solved 30 of 30. So "Margincode helped" was never apart from "`git log` helped".
3. A `NOTES.md` did as well as Margincode.

Here the agent writes the notes itself, and they are in no commit message. `NOTES.md` is still an arm.

## Design

**Writer.** An agent gets one *first task* (`first/tasks.toml`) on tallyho. It has the trap or house
rule of one relay task, on another feature. After it stops, a reviewer's tests run. If they fail, it
sees their output and fixes its work, at most twice. Then, in the same session, it is asked what the
next agent should know (`ASK` in `run.py`). It is not told the next task, and none is an allowed answer.

**Readers.** Fresh agents do the ten relay tasks from the original tree, without the writer's code:

| arm | what it has |
|---|---|
| `cold` | the code |
| `notes` | the code, and every note of the round in `NOTES.md`, which `CLAUDE.md` says to read |
| `av` | the code, and the same notes as Margincode records, through its hooks |

One **round** is ten writers, their notes as one pool, and 30 readers. The test is five rounds, or as
many as the money (or the hours of a rented GPU) allows but at least three: `run.py` fixes the number in `plan.json` before the first
round, from what the trial's sessions cost. A task is solved when its hidden tests pass. The harness,
its isolation (`--agent-user`) and the hidden tests are those of the earlier runs, with one exception:
`relay-files/test_relay_customer_region.py` leaves out two checks that failed right work (the region
"U", a letter of any error text, and the region in lower case).

**Models**, each its own test with its own verdict:

- **Claude Haiku 5.5** (`claude-haiku-5-5`), the primary model, by the API.
- **Claude Sonnet 5.5** (`claude-sonnet-5-5`), by the API, with what money is left.
- **Qwen3.8-27B** (Apache 2.0, `qwen3.8:27b-q8_0` in Ollama), on a Google Colab GPU, so that anyone can
  repeat it for little.

A model writes the notes its own readers read. The verdict on Haiku is the headline. Another model's
verdict is reported beside it, never instead.

## Before the test: can it show anything?

`run.py gate` runs 60 sessions that count for nothing else: three `cold` ones on each task, and three
with the notes *we* wrote in `NOTES.md`. The test runs only if

- `cold` solves at most 24 of 30, with failures on at least three tasks. Otherwise the result is "these
  tasks are too easy for this model to show help"; and
- our notes solve at least three more than `cold`. Otherwise it is "even good notes do not help this
  model here", which is a result against memory, and is reported as one.

No task is dropped or changed after the gate.

## How the result is judged

`analyze.py` applies this, and prints no number before every session is in.

- **Primary: `av` against `cold`**, paired by task and round. An exact two-sided sign test on the pairs
  where one solved the task and the other did not.
  - **"Helps"**: p ≤ 0.05, at least 10 points more tasks solved, and more solved on at least 3 tasks.
  - **"Hurts"**: the same the other way round.
  - **"Not shown"**: anything else. The words are then "this test did not show that it helps".
- **A stricter view beside it**: a sign-flip test with the ten tasks as the units. The sign test speaks
  for these ten tasks only; readers of one round also share their notes. If the stricter view is above
  0.05, the report says "on these ten tasks", in the same sentence.
- **Secondary: `av` against `notes`**, by the same sign test. Unless `av` wins, the report says "no
  difference shown" or "a plain notes file did better", in the same paragraph as the primary. "No
  difference shown" is not "as good as".
- **Described, with no claim**: how many writers failed the first review, how many of the notes hold the
  lesson (a fixed pattern per task, `lesson` in `first/tasks.toml`), tokens, turns, cost per solved
  task with and without the writers' cost, and the table per task.

**A broken session** says nothing about the model: the API failed, a hook never fired, the tests could
not run. It is run once more, in any arm. Broken twice counts as not solved, and is listed. Running out
of time, turns or the session's money cap is the model's own result.

**What the test can see.** By simulation, with the `cold` rates of the earlier DeepSeek runs (Haiku's may
differ), chance of "Helps":

| the notes recover | 3 rounds | 4 rounds | 5 rounds |
|---|---|---|---|
| all of what `cold` misses | 100% | 100% | 100% |
| half | 45% | 60% | 73% |
| a quarter | 10% | 17% | 22% |
| nothing | 0.5% | 0.9% | 1.0% |

So "not shown" is not "does not help".

## Money

The API runs stop by themselves: nothing starts once what was spent plus one session's cap would pass
**$40**, all models and steps together. The order is smoke, gate and test for Haiku, then the same for
Sonnet, if Haiku's test ran to its end. `main` starts only if at least three whole rounds fit in what is left.

## What the headline must say

- That the earlier agent's *change* is not in the next agent's tree, only its notes. In real work it
  mostly would be, and the code itself would then teach some of the lesson.
- That this is a best case for carry-over: each round has a first task that meets the lesson its relay
  task needs. It does not say how often real work has one.
- The comparison with `NOTES.md`.

## What a skeptic will say, and what is true

- *"Your own repository, your own tasks."* Yes. tallyho is a small library written for this benchmark,
  and we wrote the first tasks to be siblings of the relay tasks.
- *"The writer was led to the lesson."* By a failing review, as in real work, and all it sees is
  pytest's output. Whether it understands the lesson, writes it down and says it usefully is what is
  tested.
- *"`NOTES.md` would do."* Perhaps. That is why it is an arm. At ten to thirty notes there is little
  reason to expect Margincode to win; its case is many notes, which this test does not cover.
- *"The model had seen the repository."* tallyho became public in late October 2026, after Qwen3.8
  (August 2026). For the Claude models we do not know. Every arm has the same model, so it would shrink
  the difference, not make one.
- *"The agent could fetch the answers."* The files are closed to it, the network is not. Every session's
  commands are searched for downloads, and a hit is reported.
- *"Search by meaning was off."* Yes. The notes reach the agent by the code they are about and by words.
