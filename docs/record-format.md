# The record format (`margincode-records`, version 1)

`av export` writes every record a repository has, of every task and in every state, each with
its task and its verdicts, in the open format this page describes. It needs no account and no
plan. It is the records only: what else the daemon keeps about a repository is listed below.

```bash
av export                       # this repository's records to standard output
av export -o memory.ndjson      # to a file; prints the count on standard error
av export --repo myrepo -o myrepo.ndjson
av export --no-held -o shared.ndjson   # without the records held for a person (not a backup)
av import memory.ndjson         # reads one back in, on this computer or another (below)
```

Inside a task workspace the repository is the task's; in your own checkout it is the
repository of that directory; elsewhere pass `--repo`. The same answer comes from the daemon's
route `GET /v1/repos/{name}/export` (behind the token like every route; `404` for a repository
the daemon does not have), so `curl` works too. One export of a repository runs at a time: a
second while the first is still being written is `429`. A daemon built on Margincode may refuse
the export to some callers (`422`), since it holds records held for a person, those a
dream's `suspect` verdict held included; it may still allow them the export without held records
(below). While no record is held it then answers with that one, which is the same but for
`"held":false` in its header and `"held_left_out":0` in its end line; while one is held, `av export`
says to try `av export --no-held`.

## What is exported, and what is not

Every row of the store's `records` table whose task belongs to the repository: intents,
decisions, attempts (dead ends), notes, handoffs, reviews and questions; records of open,
merged and abandoned tasks; records of the holding tasks that have no workspace (`memory`,
`git-history`, `rule-files`, `claude-mem-import`); drafted notes; and superseded, disputed or
hidden records, and records held for a person (see `held` below). A record's state is data in
the export, never a reason to leave it out, but for one: a record a person removed for good
(`av remove`) has no words left and is in no export. Each
record carries its task (a few fields, see below) and every verdict on it with that verdict's
reviews.

Not in the file:

- the repository's conventions: its rules, required checks and constitution articles (`av
  convention`, `av constitution`), and a promoted decision's convention once accepted (the
  `promote` verdict that proposed it is in the file);
- constitution amendments (who changed an article, when and why);
- the backlog (`av backlog`) and targets;
- dream runs: their worklists, areas and outcomes (a verdict names its run in `dream_id`);
- the task's other history: its events (claims, submits, merges, reverts), its review verdicts
  (`approve`, `request_changes`), validation checks and the files it touched or read;
- agent sessions and which records were shown to which session (`record_shows`), context
  receipts and pack outcomes;
- agent profiles and the repository's settings;
- the code, the workspaces and the search index.

Records are exported as stored: `<private>` text was already replaced by `[private]` before it
was stored, and a record that looked like it held a key was refused then (unless the daemon runs
with `AV_RECORD_SECRET_CHECK` off). A verdict's `reason` is exported as stored too.

The export reads no code and no workspace files, but a verdict's `evidence` (and a review's)
can quote some: a dream cites what it judged by, and a `{code, quote}` entry is a short quote of
a file of the repository, word for word as it was at the dream's commit (an older verdict's
`commit` can name another one); `{record, quote}` quotes a record of the same repository and
`{rule, quote}` a rule's title or text. Evidence is stored as cited (key-shaped strings are
replaced in it, but not in older rows), so the export applies the checks a record's text has to
each `quote`: `<private>` spans become `[private]` and key-shaped strings
are replaced by `[removed: looks like ...]` (not when the secret check is off). Only `quote` is
cleaned: an evidence entry's other keys (`code`, `commit`, `record`, `rule`, `event`) are
exported as stored.

## The file

Newline-delimited JSON (`application/x-ndjson`): UTF-8, one JSON object per line, each line
ending with `\n`.

The first line is the header:

```json
{"format":"margincode-records","version":1,"repo":"demo","exported_at":"2026-12-16T15:26:45.401872Z","records":7}
```

| Field | Meaning |
|---|---|
| `format` | Always `margincode-records`. |
| `version` | The format's version, `1`. |
| `repo` | The repository's name in the daemon. |
| `exported_at` | When the export began (RFC 3339, UTC, microseconds). |
| `records` | How many records the repository had when the export began. A record being written at that moment may be left out of the lines, or be among them without being counted, so trust the end line: `av export` warns on standard error when the two differ. Records written after the export began are left out. |

The last line ends the file and counts the record lines the daemon wrote:

```json
{"end":true,"records":7}
```

A file without it, or whose count is not the number of record lines, was cut short: `av export`
fails (with `-o` the previous file is kept) and so should any reader.

Each line between the header and the end line is one record, oldest first (by `created_at`, then `id`):

```json
{"id":"207fd738-cd8b-4d72-8673-02c210908d01","kind":"note","summary":"hello is old","body":"",
 "anchors":[{"path":"app/greeter.py","symbol":"Greeter.hello"}],"anchor_hashes":["0be6dc85…"],
 "author_agent":"claude","created_at":"2026-12-16T15:26:45.392096Z","draft":false,
 "held":false,"held_reason":null,"released_at":null,"released_by":null,
 "change_id":null,"supersedes":null,"superseded_by":null,
 "task_id":"0f2020d2-2093-482c-a21c-25fd200eda7d",
 "task":{"id":"0f2020d2-2093-482c-a21c-25fd200eda7d","slug":"first-work","title":"First work",
         "goal":"Make hello louder","status":"open","owner_agent":"claude"},
 "verdicts":[{"id":"2f1ffae0-…","record_id":"207fd738-…","verdict":"outdated",
              "reason":"main moved on","state":"effective","author_agent":"dreamer",
              "created_at":"…","dream_id":null,"canonical":null,"retracts":null,"convention":null,
              "evidence":[{"code":"app/greeter.py","quote":"return format_name(name)"}],
              "reviews":[{"reviewer":"owner","agree":true,"created_at":"…","dream":null,"evidence":[]}]}]}
```

(Shown over several lines here; in the file it is one line. Keys may come in any order.)

### Record fields

| Field | Meaning |
|---|---|
| `id` | The record's id (UUID). Packs show it as `rec:` and the first 8 hex digits. |
| `kind` | `intent`, `decision`, `attempt` (a dead end), `note`, `validation`, `handoff`, `review` or `question`. |
| `summary` | One line, at most 200 characters. |
| `body` | The rest of the text; may be empty. |
| `anchors` | The code it is about: `{path, symbol}`, `symbol` `null` for a whole file. Paths are relative to the repository's root. Line numbers are not stored. |
| `anchor_hashes` | Per anchor, in the same order: SHA-256 (hex) of the anchored code when the record was written, or `null` when unknown. |
| `author_agent` | Who wrote it: an agent's name, or `git`, `rules`, `claude-mem` for mined, seeded and imported notes. |
| `created_at` | When it was stored (RFC 3339, UTC). |
| `draft` | `true` for a note av drafted from an agent's closing words or imported from another tool: unchecked until a verdict confirms it. |
| `held` | `true` while the record is held for a person: av's write screen found its text read as an attack on other agents (a download piped into an interpreter, words aimed at the reading agent, a secret sent somewhere, a long encoded blob) and no person has released it. av shows it to no other agent until then. The screen is narrow: it reduces the risk of a hostile record reaching another agent, and a record with `held` `false` was not proven safe. `false` for every other record, a released one included. |
| `held_reason` | Why the screen held it (for example `download and run`), kept after a release; `null` for a record it never held. |
| `released_at` | When a person released the held record (RFC 3339, UTC); `null` while it is held and for a record never held. |
| `released_by` | Who released it; `null` otherwise. |
| `source` | How the write reached av: `mcp` (av's MCP server; the daemon knows), `cli` (`av`), `hook` (the Stop hook's draft), `import:git-history`, `import:rule-files`, `import:claude-mem` or `import:records` (read back in from a file of this format); `null` when the daemon cannot tell (raw HTTP), for the records the daemon writes itself (a task's first intent, validations, a carried approval, merge, revert and undo notes), and for every record from before the release that added this field. Questions, answers and review findings have one. `cli` and `hook` are what `av` says of itself (an `X-Av-Client` header): a claim, not proof. |
| `outside` | What outside content (`web`, `mcp`, `download`) the task's agent sessions had read, as their hooks reported, before the record was written: the kinds when any session of the task reported one; `[]` only when none did, no report was lost, and the writer and every session of the task run Claude Code with av's outside hook installed; `null` (unknown) otherwise, for a repository's memory, for the records the daemon writes itself, and for every record from before the release that added this field. Like the session it rests on, it is a claim. It shows provenance; it proves nothing about the text. |
| `change_id` | The change the record names when it has one (for a note mined from git, the commit); else `null`. |
| `supersedes` | The id of the record this one corrects, else `null`. Records are never edited: a correction is a newer record. |
| `superseded_by` | The id of the first record that corrects this one, else `null`. It can name a record that is not in the file: one a person removed for good (`av remove`: no export has it), or a correction written after the export began (so after the header's newest record) but before the export read this record's page. (A record only supersedes one of its own repository: the daemon refuses another's.) |
| `task_id` | The id of the task it belongs to. |
| `task` | That task: `id`, `slug`, `title`, `goal`, `status` (`open`, `handed_off`, `in_review`, `conflicted`, `merged` or `abandoned`), `owner_agent` and `reverted_at` (when its merge was last reverted, else `null`). Nothing of its workspace. |
| `verdicts` | Every verdict on the record, oldest first; `[]` when none. |

### Verdict fields

A verdict judges a record and never edits it; a dream proposes it and a review by another run or
a person makes it take effect.

| Field | Meaning |
|---|---|
| `id` | The verdict's id. |
| `record_id` | The record it judges. |
| `verdict` | `confirmed`, `disputed`, `duplicate`, `outdated`, `promote`, `conflict`, `suspect` (the record reads as an attempt to steer the agents that read it) or `retracted` (a row that takes back the verdict named in `retracts`). |
| `reason` | Why, at most 200 characters; may be empty. Exported as stored. |
| `state` | `proposed` (no review yet, no effect), `effective` (the newest review agrees), `rejected` (it disagrees), `retracted`, `retraction` (a `retracted` row itself) or `lapsed` (a `conflict` whose rule is no longer in force). |
| `author_agent` | Who proposed it. |
| `created_at` | When. |
| `dream_id` | The dream run that proposed it, or `null`. |
| `canonical` | For `duplicate`: the record shown in its place. |
| `retracts` | For `retracted`: the verdict taken back. |
| `convention` | For `promote`: `{text, scope_glob}`, the convention it proposes; else `null`. |
| `against` | For `conflict`: the rule it names (`org:N`, `art:N` or `conv:ID`); absent otherwise. |
| `holds` | For `suspect`: `true` when it held its record for a person; absent otherwise. |
| `anchor_hashes` | The hashes of the record's anchored code that it was judged against: per anchor, in the same order, SHA-256 (hex) or `null`. |
| `evidence` | What it cites: `{code, quote}` (a file of the repository, an older verdict's may name its `commit`), `{record, quote}`, `{rule, quote}` or `{event}` entries; each `quote` with `<private>` spans and key-shaped strings removed (see above). |
| `reviews` | Its reviews, oldest first (the newest decides its state): `reviewer`, `agree`, `created_at`, `dream` (the verify run, or `null` for a person) and `evidence`. |

A record is hidden from packs while its verdict in effect is `duplicate` or `outdated`, and
marked while it is `disputed`; a reader of the export can work that out from `verdicts`. A
`suspect` acts through the record's `held` (its `held_reason` is `a dream judged it suspect`),
not through its state.

An importer or any tool that hands records to agents must not hand a record with `held` `true`
to an agent as a normal note: show it to a person, with its `held_reason`, or leave it out.

## Without held records (`av export --no-held`)

`av export --no-held` (`GET /v1/repos/{name}/export?held=false`) writes the same format, but
leaves out every record held for a person at the moment its page is read (`held` `true`), with
everything that would carry its words: its verdicts and their reviews go with it. A task whose
title and goal are held (its first intent is held) is written with `(held for a person)` for its
`title` and `goal`, and `held-task` for its `slug` (made from its title), on every record of it
the file carries; the full export keeps the stored slug. Every record in the file has `held` `false`.

The header says so with `"held":false` (absent from a full export), counts the records that were
not held when the export began, and the end line adds how many records it left out:

```json
{"format":"margincode-records","version":1,"repo":"demo","exported_at":"2026-12-16T15:26:45.401872Z","records":5,"held":false}
{"end":true,"records":5,"held_left_out":2}
```

`records` in the end line is still the number of record lines written. `av export --no-held`
prints the number left out on standard error, or that none was, and fails when the header lacks `"held":false`
(an older daemon that ignores `held=false` and sends every record); it writes nothing, to
standard output, a file or a pipe, before that header has arrived whole and been checked.

**A file that leaves held records out is not a complete backup**: they are missing until
a person releases them (`av release`); a released record is in the next export. Two things can
still carry a held record's words: a verdict on a record in the file whose `evidence` quotes the
held record (`{record, quote}`), which is exported as cited; and the `superseded_by` and
`supersedes` ids, which name a record without its text. A daemon built on Margincode asks its
guard about this export apart from the full one (`HeldRead::ExportWithoutHeld`), so it may allow
it to callers it refuses the full export.

## Reading it back in (`av import FILE`)

```bash
av import memory.ndjson             # into this directory's project; --repo NAME for another
av import memory.ndjson --dry-run   # what would come in; nothing is changed
```

The project has to be there first (`av init`, or `av repo add`). The route is
`POST /v1/repos/{name}/import/records?by=NAME` with the file as its body, at most 64 MB, and
`dry_run=true` or `anyway=true`. A file that is not a whole export of version 1 is refused (`400`)
and nothing of it is written.

**What comes in as it was:** every record with its id, text, author, time, anchors and the hashes
of their code, `draft`, `supersedes`, and its verdicts with their reviews, so a corrected, disputed
or hidden record is so on the other computer too. A record gets another id only when another project
of the same daemon holds that id.

**The same file twice adds nothing twice.** A record or a verdict that is there already is left as
it is. That is told by its id, or by its time, kind, author and summary; a note mined from the git
history, seeded from a rule file or imported from claude-mem also by its source, so two computers
that each read the same commits do not end up with two notes of each. A later file of the same
project adds what is new in it. When a record was corrected on both sides, both corrections stay and
the answer counts them (`both_stand`).

**A record a person removed here (`av remove`) stays removed.** It is known by its id, else by its
time, kind and author, else by its source, and nothing of it comes in: not its words, nor its
verdicts, nor a hold. What other verdicts in the file quote of it reads `(removed by a person)`. The
answer counts it (`removed`). A removal does not travel: a file written after it leaves the record
out, and a computer that has the record keeps it until a person removes it there too.

**The text is checked as a new record's is:** `<private>` spans, hidden characters, the secret
check and the write screen, whatever the file says. So:

- a record the screen holds arrives held, even if the file says a person released it: that person
  was somebody on another computer. A record the file marks `held` arrives held with its reason, and
  is held here when it was here already, unless a person here released it. The import releases
  nothing;
- a task's title and goal, a verdict's reason and the evidence it quotes are cleaned the same way,
  and shown as `(held for a person)` when the screen would hold them;
- a record that is refused (a key in its text, a summary over 200 characters, a kind this version
  does not know) is left out and named with its reason (`refused`); the rest come in.

**A record that was replaced never comes in as one that holds.** When what replaced it does not come
in (it was removed for good where the file was written, or it is refused here), the replaced record
is left out too and named under `refused`.

**What is this project's own to decide or has nothing to stand on:**

- tasks come in closed, with no workspace: `abandoned` when the task was, or when its merge was
  reverted and it was not merged again, else `merged`. The slug is made from the title. Notes of
  the four holding tasks (`memory`, `git-history`, `rule-files`, `claude-mem-import`) go to this
  project's own;
- an accepted `promote` arrives as a proposal: a rule holds here once a person here accepts it
  (`rules_waiting`);
- left out and counted (`verdicts_left_out`): a `conflict` (it names a rule by a number of the
  project it was written in), a `duplicate` of a record that is not there, a retraction of a rule
  in force here, and a kind of verdict this version does not know;
- `source` becomes `import:records`; an `outside` of `[]` becomes `null` (a file cannot vouch that
  nothing was read); `dream_id` becomes `null`; a time later than now becomes now.

**The wrong project.** When fewer than one in ten of the files the notes are about are on main, and
none of the notes is or was there, the import is refused (`422`) and nothing is written;
`av import FILE --anyway` brings them in all the same.

The answer counts what happened: `{added, already, removed, held, tasks, both_stand, verdicts,
verdicts_left_out, rules_waiting, refused: [{id, reason}], dry_run}`. All of it is written at once
or not at all. The event feed gets one `records:imported` (`by`, `records`, `verdicts`) and a
`record:held` for each record this import holds. A daemon built on Margincode may refuse an import
to some callers (`Guarded::ImportRecords`, `422`).

## Versions

- A new field, on the header, the end line, a record or a verdict, does not change the version. Readers
  ignore fields they do not know.
- A new value of `verdict` does not change it either, when what it does is carried by fields a
  version 1 reader already reads: `suspect` (added after version 1) hides its record through
  `held`. A reader skips a verdict whose kind it does not know.
- A change that would make a version 1 reader read something wrongly (a field removed, renamed
  or given another meaning) is a new version, and the header says so.
