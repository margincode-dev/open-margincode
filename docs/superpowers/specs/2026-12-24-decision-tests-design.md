# Decision tests (`av prove`): design

Status: experiment, 2026-12-24. Small on purpose, and easy to drop (last section).

## Why

A recorded decision tells the next agent what was chosen. Nothing stops an agent that never read
it, or read it and changed the code anyway. The repository's own tests rarely help: they check that
parts agree with each other, not that they agree with what somebody decided. Change a limit in the
two places that state it, and every test passes.

So a decision gets a test. The hard part is knowing that the test is about the decision: a test an
agent wrote can pass for ever and protect nothing. `av` therefore breaks the decision on purpose,
in a copy, and wants to see the test fail.

## What a person sees

Not the test. The *break*: three or four changed lines that show what going against the decision
looks like, and one question. "Is this what breaking it looks like?" can be answered by whoever
made the decision, without reading test code.

## The flow

1. `av prove --new rec:1a2b3c4d` writes `.av/decision-tests/1a2b3c4d.patch`, with the decision in
   it. An agent writes a test and fills the file in.
2. `av prove FILE` copies the checkout aside and runs the test twice: on the code as it is, where it
   must pass, and with the break applied, where it must fail with the words the file names. This
   needs no daemon. With no file it proves every one of the checkout, for CI.
3. `av prove --approve FILE`, at a terminal: a person reads the decision, the break and the
   command, and says yes. `av` proves it once more and only then adds a required convention with
   the test as its check. From then on `av validate` runs it for each change under its paths, and
   approval of a task needs it to pass.

One file holds it all: a patch, whose text above the first `diff --git` line git ignores.

```
Decision: rec:1a2b3c4d A team can have any number of agents
Paths: src/agents/**
Test: cargo test --test decisions any_number_of_agents
Fails with: any_number_of_agents ... FAILED

diff --git a/src/agents/mod.rs b/src/agents/mod.rs
--- a/src/agents/mod.rs
+++ b/src/agents/mod.rs
@@ -10,3 +10,6 @@
 pub fn add(team: &mut Team, agent: Agent) -> Result<()> {
+    if team.agents.len() >= 10 {
+        return Err(Error::TooMany);
+    }
     team.agents.push(agent);
```

## Choices

- **A break and two runs, not a reviewer's opinion of the test.** Same copy, same command; the
  only difference between the runs is the break.
- **`Fails with` is required.** A break that does not compile fails every test. Without the words of
  the real failure, that would count as a proof.
- **In a copy, never in the workspace, and the copy is removed.** A hook could checkpoint broken
  code, and a killed run would leave it there. The first version kept the copy under `target/`: the
  test of a decision that searches the whole checkout then found the broken copy and failed.
- **One question, before anything runs.** The person's yes covers the break and the command; `av`
  proves it afterwards and adds nothing if that fails.
- **The client runs it.** The daemon never runs repository commands; that does not change.
- **An approved test is a required convention with a check.** Merging, packs, `av convention list`,
  the per-machine approval of commands and the guard of the Commercial edition already handle those.
  No table, no migration, no new state.

Considered and left: extending the `promote` verdict with a check (a migration, and an agent may
accept a `promote`, while this needs a person), and running the break at every validation (twice
the time, and a break that no longer applies would block unrelated work).

## Tried on

Five real decisions of two repositories (24 December 2026, one run by the author, so an example and
not an average). All five were proved: three tests in JavaScript, two in Rust.

- Four of them in one workspace of 27 crates and a website: 3 min 57 s the first time and 2 min 8 s
  the second, on 4 cores; the kept build is 3.2 GB. The JavaScript ones take under half a second
  each.
- That repository's own website tests, given as the test of a price decision, were refused: they
  still pass when the price changes in both places that state it.
- A break that does not compile was refused.
- On a running daemon, from the record to the merge gate: after a person's yes, a task that broke the
  decision could not be approved (`cannot approve: conv:2 check … failed (exit 1): <the decision>
  (rec:…)`), and could once the change was taken back.

Not tried: an agent that was not told about the feature, a project in another language, Windows.

## Limits

- The check at a merge is the test alone. An agent that empties or deletes the test gets past it;
  `av prove` in CI finds that, because the break is no longer caught.
- "A person" means a terminal, as for `av repo trust`. An agent with a real terminal can answer.
- A break rots: when the code around it changes, `av prove` says that it no longer applies.
- When a decision is replaced, its convention and its file are removed by hand.
- Only decisions that show in code or configuration can have one.

## Dropping it

Remove `prove.rs`, its test file, the `Prove` command, `trust::remember`, the `record` field of
`GET …/items/rec:…` and one section of the reference. Approved tests are ordinary conventions and
keep working.
