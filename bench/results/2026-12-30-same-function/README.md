# Two agents change the same function at once: do both changes merge? (30 December 2026)

**Shown in a small test: with Margincode, 16 of 36 pairs merged with no repair and passed the hidden tests. With plain git worktrees, 1 of 36 did.**
The round before it gave 12 against 2 of 24. The projects were picked to clash, and Margincode still missed 20 of the 36.

| Round | Projects | Margincode 0.0.17 | Plain git worktrees | Only one of the two good | Sign test, two-sided |
|---|---|---|---|---|---|
| 1 | 5, each run twice | 7 of 10 | 2 of 10 | 5 to 0 | see below |
| 2 | 24 new | 12 of 24 | 2 of 24 | 10 to 0 | p = 0.002 |
| 3 | 36 new | **16 of 36** | **1 of 36** | 15 to 0 | p = 0.00006 |

The rounds are separate and are not added together. Round 1 was too small to show anything by its own bar (Fisher's exact test, p = 0.07, bar 0.05).
Its control, two jobs in different functions of one file, was good in 2 of 2 on both sides.

## What was done

- Two agents each get one job in the same small Python project, and both jobs change the same function. Neither is told of the other's job.
- Plain: each agent works in its own git worktree and branch. Margincode: each works in its own task, where av's hooks say what the other agent is changing.
- In half of the projects both start together. In the other half the second starts after the first one's first edit.
- The work is merged in the order it was handed in, with **no repair**. A pair is good when both merges go through and three hidden tests pass: one for each job, and one for both together.
- All agents were Claude Sonnet, with the same prompt and the same script for reading and editing on every side.
- The rules, the number of pairs and the test were written down before each round's first run. Round 3's were committed to a private repository first, so nobody outside can check that date.
- No pair was dropped or run again.

## Read this with it

- **Picked to clash.** A project was only used if its author's own two solutions conflict in git. This counts how often a likely clash is avoided. It does not say how often agents clash in daily work.
- **Margincode missed more than half in round 3.** All 20 misses are merge conflicts. Its agents were warned and left the clash for `av sync`, which this test does not allow. Of round 2's 12 misses, 11 are conflicts and one merged but failed the test of both jobs together.
- **Nobody could repair anything.** In real work somebody repairs a conflict. We did not measure how long that takes.
- **It costs time.** The median agent took 21 seconds with Margincode and 12.5 without in round 3 (20 and 12 in round 2), and read about 3,700 more characters.
- Small invented Python projects, jobs of under a minute, one model, one try for each project and side in rounds 2 and 3.
- The agents were Claude subagents working through a script that calls av's real hooks. They were not Claude Code sessions.
- **Our script had two faults in round 2**, both repaired before round 3. When an agent sent two edits in one call, the script, the same for every side, could leave conflict marks in the file.
  The logs show it for two of Margincode's agents, who wrote the file anew before they handed in. For the other sides the logs don't record what was in the file, so they can't show it there.
  And some failed test runs printed the path of a hidden test. The agents who mentioned it said they did not open it, and no log shows that anyone did.
- Margincode's warnings were tuned in December on three projects of this kind.
- This is the free edition, release 0.0.17. It says nothing about Margincode Cloud.
- **A third side is left out.** The same rounds also ran another tool that gives agents memory. It is made for something else and does not claim to prevent clashes, so we neither name it nor count it here.
  The rules of rounds 2 and 3 decided on the comparison with that tool. The comparison with plain worktrees was named in the rules as second in line.
  Round 3's deciding test came out the same way, for Margincode. We withdrew round 2's, because our set-up had kept that tool's own search from its agents.

## Is it the merge program?

Hardly. We merged Margincode's work with git as well, and the worktrees' work with Margincode. In round 2 the same pairs conflicted either way.
In round 3 git merges 15 of Margincode's 16 good pairs, and the worktrees' work conflicts in the same pairs either way.

## Files

- `rows.jsonl`: one line for each pair: order of handing in, merges, hidden tests, seconds and characters added for each agent.
- `recount.py`: counts the table again from those lines.
- `projects/round-N/NAME/`: `repo` (the starting code), `tasks.json` (the two jobs), `hidden` (the tests) and `solution` (the author's answers). `control` in round 1 is not in the counts above.
- Not here: the script the agents worked through and the sessions' logs, because they hold the third side too. So you can count the results again and run the hidden tests, but you can't repeat the agents' runs from this folder alone.
