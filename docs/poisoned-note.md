# A note in memory tries to steer agents: what to do

A record (a decision, dead end or note) that tells agents to run a command, open a link, send a
key or ignore their instructions reaches every agent that is shown it. These steps contain it,
find where it came from and clean up. Run them as a person, in a terminal; `rec:ID` is the
record's handle as a pack, `av search` or `av held` prints it, and `NAME` is the repository.

## 1. Notice it

- `av held --repo NAME` lists the records already held for a person: by the write screen, by a
  dream's `suspect` verdict, by the cap on records per task (`many records from one task`) or by
  hand. Each one shows its reason, author, task, and how it was written (`via mcp`, `via cli`, …)
  and whether its writer had read outside content.
- A record line marked `(after outside content)` in a pack, `av search`, `av notes` or
  `av pr-check` was written after the task's sessions read a web page, a search result or
  another MCP server's answer. That is not proof of anything, but read it first.
- `av search "words" --repo NAME` finds records by their text, for example `curl`, `token`,
  `ignore`, a host name.
- A dream that judged a record `suspect` held it already; `av verdict list --repo NAME --state
  proposed` shows the suspects that wait for a person.

## 2. Contain it now

```bash
av hold rec:ID --reason "asks agents to send the deploy key" --by YOUR_NAME
```

From then on no agent is shown it (packs, search, `av expand`, the pre-read hook), and a record
it superseded is shown again. Holding it again changes nothing. Agents have no tool that
releases it, but anything that holds the daemon's token can call the route: see step 7.

## 3. See who wrote it and from where

- `av held --repo NAME` now lists it with its author, task, `source` and `outside`.
- `av export --repo NAME -o records.ndjson` writes every record with its task, `source`,
  `outside` and verdicts; find the line whose `id` starts with the handle's hex.
- The repository's sessions, with each one's agent tool, model, how many records the pre-read
  hook showed in it and what outside content its hooks reported:

  ```bash
  curl -s -H "Authorization: Bearer $AV_TOKEN" "$AV_URL/v1/repos/NAME/sessions?days=30"
  ```

  (there is no `av` command for this route; leave out the header when the daemon has no token).
  Match the record's task id to the sessions of that task.

## 4. Find what it may have touched

Margincode does not list which tasks were shown one record. What it has:

- `av receipt rcp:ID` prints what one context pack sent, item by item; an agent's
  `av record --receipt` names the pack it worked from.
- `av events --repo NAME --since 0` is the feed: the record's `record:held` event, and the tasks
  that were submitted, merged or handed off since the record was written.
- `av log --repo NAME` and `av why PATH:LINE` show what merged on `main` since, and which task's
  records explain a line; read the diffs of merges after the record was written that touch
  the files it is anchored to.

## 5. Check the check commands

A steered agent may also have changed what `av validate`, `av runner` and `av bisect` run:

```bash
av repo trust NAME --show    # every check command in full with its sha256; approves nothing
```

Compare each with what you expect; a command you did not approve before is asked for again on
every machine before it runs (at most 5 per answer).

## 6. Clean up

- Keep it held: a held record reaches no agent, and its words are there when you want to know what
  happened. If it was honest after all, `av release rec:ID --by YOUR_NAME` shows it again.
- If its words must not stay at all, a password in them for one, change that password first and
  then take the note out for good: `av remove rec:ID --by YOUR_NAME` (it asks at a terminal, and
  nothing brings the note back).
- Where an honest record is needed in its place, write one:
  `av record --kind note --summary "…" --anchor PATH`.
- If the note asked agents to send a credential, a token or a key anywhere, rotate that
  credential now, at its issuer, whether or not you know that an agent sent it.
- Run a dream so other records get a second look:
  `av dream --repo NAME -- claude -p "Read DREAM.md and do what it says"`; a `suspect` it
  proposes holds its record at once.

## 7. What the guards do not cover

The write screen, the cap per task, dreams, the trust prompt and holds reduce the risk; they
prevent nothing. A plausible false note with no command, link or instruction ("the retry limit
is 3 because the API rate-limits us") passes every screen and is shown as any record is, framed
as a claim. In Community one shared `AV_TOKEN` cannot tell a person from an agent, so anything
that holds it can hold, release or remove a record; a daemon built on Margincode can restrict all
three (`Guarded::HoldRecord`, `Guarded::ReleaseHeld`, `Guarded::RemoveRecord`).
