# Two agents, one function: say it while it can still be avoided

Asked by the owner on 2026-12-24 ("how can we prevent 2 agents modify the same files?", then "can
you do it now"). Built with this document; where they disagree, the code wins.

## What happens today

- Every task has its own workspace, so two agents never overwrite each other's files.
- One owner at a time holds a task (claim generation, lease).
- A clash is found at `merge`: the task becomes `conflicted`, its owner syncs, resolves, resubmits.
- A task's pack has a `live:` line for each unmerged task that touches the same files, but only for
  files this task already changed or whose functions its goal names. A fresh task whose goal names
  no function is told nothing, and the line names files, not functions.
- The pre-read hook shows what others *recorded* about a file, not that somebody is changing it.
- Agents in one ordinary folder (no task) are told nothing about each other.

So nothing gets lost, but the second agent's work can be wasted, and in one shared folder an agent
may take another's half-done lines for a mistake and revert them.

## Goal

An agent learns, before or right after it touches a function, that another agent is changing that
function now: who, which functions, what for. A clash is reported at the edit that causes it.
Queued work that would overlap can wait. No locks, no model calls, no migration, and an agent whose
work overlaps nobody's reads nothing new.

## Approaches

1. **Locks per file.** A crashed or slow agent stops everyone, most work in one file does not
   clash, and an agent refused an edit finds a worse way around it. Rejected by the owner's brief.
2. **Warn per file.** Cheap, but in a busy file it is noise, and noise gets ignored.
3. **Warn per function, and try the merge at every checkpoint (chosen).** Different functions in
   one file say nothing after an edit; the same lines are caught by the merge itself, run in memory.

## Design

**What is "being changed now".** Unmerged tasks (an open one whose lease ran out does not count, so
an agent that died is in nobody's way), and edits that sessions without a task reported in the last
30 minutes. The first come from the database as today; the second are kept in memory only.

**Which function.** `margincode_core::definitions` names the definitions around given lines from the
text alone (keywords and indentation), so it works in the CLI, for any language, on a file no index
has. The tree-sitter index stays the source for packs and anchors.

**Before an edit** (the pre-read hook, tasks and plain sessions): one line in front of the records,
for each other agent changing that file. Said once per session, again when it changes more
functions.

**After an edit in a task** (the checkpoint): `margincode_vcs::clash` merges this task's version
with each overlapping task's, and with `main`'s, the way jj will, and reports the lines that do not
merge. The older task (or the one already in review) has right of way: it is told to carry on, the
other to fit around it. So two agents do not both back off. Same function without a conflict: only
the later one is told. Said once; again if it goes away and comes back.

**After an edit without a task**: the hook reports the path and the function names (no code, no
prompt) to `POST /v1/repos/{name}/edits`. In the same folder the other agent is told those lines are
not its own: do not revert, reformat or commit them. In another checkout only the same function is
worth a line.

**At the start of a task**: the `live:` line names functions, and also covers files the goal names.

**The queue**: `next` gives out work that overlaps nobody first, within one priority. With
`overlap_wait_secs` it holds an overlapping item back until the other task is merged, abandoned or
quiet, or that time has passed. An item overlaps when its goal names a function that live work
changes, or a file live work changes and no function. A goal that names neither never waits.

## The same next number (added 2026-12-25)

Two tasks that each add the next migration add two files, `0042_orders.sql` and `0042_teams.sql`. Git
merges them, and the database refuses to start, or skips one, later. The same goes for decision
records and numbered specs.

**What is compared.** A name is what stands before the number, the number, `_` or `-`, and a name up to
the first dot, for a file or any folder it is in. Two names with one number in one folder clash; one
name with two endings (`.up.sql`, `.down.sql`) does not. Contents are not read, so it works for any
tool and language.

**When a folder counts.** From its files on `main`: each number has one name, at least three quarters
of the numbers from the first to the last are there, at least half of the names differ, and there are
three or more; fewer do when the new number is written `001`. A timestamp (12 digits or more) needs
only the first and the third. A year or a date (four digits beginning with 19 or 20, eight to eleven
digits) never counts. Otherwise nothing is said.

**Who is told.** The one that does not go first, by the rule above, with the first number after
everybody's, quiet tasks included. So one of the two moves, to a number no third one has.

**Measured** on 2026-12-25 with the built rule: every pull request of this repository (255) and of the
private one built on it (400) replayed as a live task, commit by commit, against the others open at
that moment and `main` as it was then. 1,881 pairs were open together. It warned 22 times, each
about two migrations that did take one number, all in the private repository; no warning was wrong.
Without the test of the folder it would have been 124, 102 of them about dates in file names or
names of benchmark runs. In the folders of installed packages
(crates, Ruby, Node, `/usr`), 25 of 1,666 groups of numbered names pass that test: 23 folders of
migrations, one of numbered chapters and one gallery of icons.

**Not done.** Nothing is refused, so an agent can still ignore it and the merge goes through. A task is
not told of a number only a session without a task has. Numbers inside one file are the merge's to find.

## Limits

- Edits made by shell commands in a plain session are not seen. A task's are, at its checkpoint.
- A restarted daemon forgets plain sessions' edits and what it said; it says it once more.
- A plain session's edits are told until it ends or commits them. One that was killed, or whose host
  tells no end (OpenCode, Antigravity), is still named for the 30 minutes.
- Hosts with no hook before an edit (Cursor) hear of it after the edit.
- Whether queued work overlaps is read from its goal's words, so it can be missed.
- The merge is tried on text. Two changes that merge and are wrong together are for tests to find.
