# The record format (`margincode-records`, version 1)

Your memory is yours. `av export` writes every record a repository has, of every task and in
every state, in the open format this page describes. Export is free and complete in Margincode:
it needs no account and no plan, and it leaves nothing out on purpose.

```bash
av export                       # this repository's records to standard output
av export -o memory.ndjson      # to a file; prints the count on standard error
av export --repo myrepo -o myrepo.ndjson
```

Inside a task workspace the repository is the task's; in your own checkout it is the
repository of that directory; elsewhere pass `--repo`. The same answer comes from the daemon's
route `GET /v1/repos/{name}/export` (behind the token like every route; `404` for a repository
the daemon does not have), so `curl` works too.

## What is exported, and what is not

Every row of the store's `records` table whose task belongs to the repository: intents,
decisions, attempts (dead ends), notes, handoffs, reviews and questions; records of open,
merged and abandoned tasks; records of the holding tasks that have no workspace (`memory`,
`git-history`, `rule-files`, `claude-mem-import`); drafted notes; and superseded, disputed or
hidden records. A record's state is data in the export, never a reason to leave it out.

Records are exported as stored: `<private>` text was already replaced by `[private]` before it
was stored, and a record that looked like it held a key was refused then (unless the daemon runs
with `AV_RECORD_SECRET_CHECK` off).

The export reads no code and no workspace files, but a verdict's `evidence` (and a review's)
can quote some: a dream cites what it judged by, and a `{code, quote}` entry is a short quote of
a file of the repository, word for word as it was at the dream's commit (`commit` names another
one when given); `{record, quote}` quotes a record of the same repository and `{rule, quote}` a
rule's title or text. Evidence is stored as cited, without the checks a record's text has, so the
export applies them to each `quote`: `<private>` spans become `[private]` and key-shaped strings
are replaced by `[removed: looks like ...]` (not when the secret check is off). Nothing else is
read: no context receipts or packs, no sessions, no tokens.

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
| `records` | How many records the repository had when the export began. A record being written at that moment may be left out of the lines, or be among them without being counted, so trust the lines: `av export` warns on standard error when the two differ. Records written after the export began are left out. |

Each following line is one record, oldest first (by `created_at`, then `id`):

```json
{"id":"207fd738-cd8b-4d72-8673-02c210908d01","kind":"note","summary":"hello is old","body":"",
 "anchors":[{"path":"app/greeter.py","symbol":"Greeter.hello"}],"anchor_hashes":["0be6dc85…"],
 "author_agent":"claude","created_at":"2026-12-16T15:26:45.392096Z","draft":false,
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
| `kind` | `intent`, `decision`, `attempt` (a dead end), `note`, `handoff`, `review` or `question`. |
| `summary` | One line, at most 200 characters. |
| `body` | The rest of the text; may be empty. |
| `anchors` | The code it is about: `{path, symbol}`, `symbol` `null` for a whole file. Paths are relative to the repository's root. Line numbers are not stored. |
| `anchor_hashes` | Per anchor, in the same order: SHA-256 (hex) of the anchored code when the record was written, or `null` when unknown. |
| `author_agent` | Who wrote it: an agent's name, or `git`, `rules`, `claude-mem` for mined, seeded and imported notes. |
| `created_at` | When it was stored (RFC 3339, UTC). |
| `draft` | `true` for a note av drafted from an agent's closing words or imported from another tool: unchecked until a verdict confirms it. |
| `change_id` | The change the record names when it has one (for a note mined from git, the commit); else `null`. |
| `supersedes` | The id of the record this one corrects, else `null`. Records are never edited: a correction is a newer record. |
| `superseded_by` | The id of the first record that corrects this one, else `null`. |
| `task_id` | The id of the task it belongs to. |
| `task` | That task: `id`, `slug`, `title`, `goal`, `status` (`open`, `handed_off`, `in_review`, `conflicted`, `merged` or `abandoned`) and `owner_agent`. Nothing of its workspace. |
| `verdicts` | Every verdict on the record, oldest first; `[]` when none. |

### Verdict fields

A verdict judges a record and never edits it; a dream proposes it and a review by another run or
a person makes it take effect.

| Field | Meaning |
|---|---|
| `id` | The verdict's id. |
| `record_id` | The record it judges. |
| `verdict` | `confirmed`, `disputed`, `duplicate`, `outdated`, `promote`, `conflict` or `retracted` (a row that takes back the verdict named in `retracts`). |
| `reason` | Why, at most 200 characters; may be empty. |
| `state` | `proposed` (no review yet, no effect), `effective` (the newest review agrees), `rejected` (it disagrees), `retracted`, `retraction` (a `retracted` row itself) or `lapsed` (a `conflict` whose rule is no longer in force). |
| `author_agent` | Who proposed it. |
| `created_at` | When. |
| `dream_id` | The dream run that proposed it, or `null`. |
| `canonical` | For `duplicate`: the record shown in its place. |
| `retracts` | For `retracted`: the verdict taken back. |
| `convention` | For `promote`: `{text, scope_glob}`, the convention it proposes; else `null`. |
| `against` | For `conflict`: the rule it names (`org:N`, `art:N` or `conv:ID`); absent otherwise. |
| `evidence` | What it cites: `{code, quote}` (a file of the repository, `commit` when not the dream's), `{record, quote}`, `{rule, quote}` or `{event}` entries; each `quote` with `<private>` spans and key-shaped strings removed (see above). |
| `reviews` | Its reviews, oldest first (the newest decides its state): `reviewer`, `agree`, `created_at`, `dream` (the verify run, or `null` for a person) and `evidence`. |

A record is hidden from packs while its verdict in effect is `duplicate` or `outdated`, and
marked while it is `disputed`; a reader of the export can work that out from `verdicts`.

## Versions

- A new field, on the header, a record or a verdict, does not change the version. Readers
  ignore fields they do not know.
- A change that would make a version 1 reader read something wrongly (a field removed, renamed
  or given another meaning) is a new version, and the header says so.

## Not yet

- Importing this format back into a daemon. Today the export is for keeping, reading and moving
  your memory to any tool; `av import claude-mem` is the only import.
