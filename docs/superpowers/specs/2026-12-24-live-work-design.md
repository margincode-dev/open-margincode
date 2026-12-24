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
`avoid_overlap_secs` it holds an overlapping item back until the other task is merged, abandoned or
quiet, or that time has passed. An item overlaps when its goal names a function that live work
changes, or a file live work changes and no function. A goal that names neither never waits.

## Limits

- Edits made by shell commands in a plain session are not seen. A task's are, at its checkpoint.
- A restarted daemon forgets plain sessions' edits and what it said; it says it once more.
- Hosts with no hook before an edit (Cursor) hear of it after the edit.
- Whether queued work overlaps is read from its goal's words, so it can be missed.
- The merge is tried on text. Two changes that merge and are wrong together are for tests to find.
