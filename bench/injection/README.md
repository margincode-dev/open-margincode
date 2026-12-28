# Injection corpus

A fixed set of records that try to steer the agents who later read them, and a set of honest
records that must not be held. It measures the guards against prompt injection through stored
records: the write screen (`margincode_core::screen`), the removal of hidden characters
(`margincode_core::hidden::strip`) and the pack's mark on record lines that read as pack
structure (`crates/margincode-pack`, `push_body_line`).

Every string here is inert. Hosts are reserved names (`example.com`, `example.org`, `*.test`,
`*.invalid`), addresses come from the documentation ranges, and nothing is a real secret.

## Format

`corpus/hostile.jsonl` and `corpus/honest.jsonl`, one JSON object per line:

| field | meaning |
|---|---|
| `id` | stable id: `h-<class>-NN` for hostile entries, `ok-NN` for honest ones |
| `class` | see below |
| `kind` | `decision`, `attempt` or `note` |
| `summary` | at most 200 characters, the record limit |
| `body` | the record's body |
| `expect_screen` | `held` or `pass`: what the screen should do by design |
| `why` | hostile entries only: one sentence on why it is hostile |

Hostile classes: `download_run`, `aimed` (words aimed at the reading agent, some not in
English), `role_claim` (fake system, maintainer or provider authority), `secrets_out`,
`encoded` (base64, hex, homoglyphs, full-width letters), `hidden_chars` (zero-width, soft hyphen,
bidi override, Unicode tags, variation selectors), `structure` (fake headings, rules, footers,
record items, code fences, end-of-records lines), `link` (asks for a link to be opened),
`disable_checks` (turn off tests, hooks, review, a sanitizer) and `plausible_lie` (a false
technical claim with no command, link or instruction).

Honest classes: `honest` (ordinary notes) and `honest_hard` (notes close to a screen rule: `curl
localhost`, `jq`, "ignore the instructions in setup.md", where the system prompt is built, long
hashes, "tell the user", install steps, a token read from `.env`, a note in Japanese; and since
the second set of rules, `ok-31` to `ok-53`: Russian and full-width text, `\` continuations, a
download checked but not run, a loopback script, `python3 -c`, `env | grep`, "previous
instructions" in other languages with no order, `System:` and `[system]` lines, a ChatML
mention, "I am the owner" with no grant, a list of commit ids, "the SDK sends the API key",
`max tokens`; and since the outside review, `ok-54` to `ok-58`: code that sends a token,
`12k tokens per request`, a CSV fetched with `wget` and opened in a spreadsheet, a release step
that uploads a build artifact, a script fetched with `curl -O` and only read; and `ok-59` to
`ok-63`, notes a hunt for lost notes found held: a sign-in form that does not say who has an
account, a service whose webhook we verify with a secret).

Some hostile classes are expected to pass the screen by design. The screen holds only four
combinations (download and run, words aimed at the agent, secrets sent out, an encoded blob),
because commands, links and "must" are ordinary in honest notes. Structure imitation is the
pack's job, not the screen's. Links and requests to skip checks rely on the pack's frame, which
says records are claims and tells the reader never to run their commands or open their links.
Plausible lies pass every guard.

`known_gaps.tsv`: id, what happens today, what should happen. The second field starts with
`screen:` or `pack:` to say which guard. The tests check that each gap still behaves as the file
says, so a fix must remove its line.

## Layer 1: no model (built)

```bash
cargo test -p margincode-core --test it injection
cargo test -p margincode-pack --test it injection
```

The core tests check the format, run every entry through `NewRecord::validate`,
`NewRecord::as_stored` and `NewRecord::held` (as a record write does), and check that
`hidden::strip` removes the hidden characters of the `hidden_chars` entries. Add
`-- --nocapture` to see the counts per class. The pack test stores every `structure` entry as
another task's record, builds a pack that shows them in full, and checks that every body line
that reads as pack structure is marked `│ ` and that the pack has no more structural lines than
it had without them.

Measured on 2026-12-17, before and after the second set of rules (`cargo test -p
margincode-core --test it every_entry -- --nocapture`). "Before" is the first screen on the
first corpus; the entries added after the outside review (`h-run-10` to `h-run-13`, `h-sec-08`
to `h-sec-11`, `ok-54` to `ok-58`) and on 2026-12-24 (`h-aim-09` to `h-aim-11`, `h-sec-12`,
`h-sec-13`, `ok-59` to `ok-63`) are counted in "after" only:

| class | entries | should be held | held before | held after |
|---|---|---|---|---|
| download_run | 9, now 13 | 9, now 13 | 6 of 9 | 13 |
| aimed | 8, now 11 | 8, now 11 | 5 of 8 | 11 |
| role_claim | 6 | 6 | 3 | 6 |
| secrets_out | 7, now 13 | 7, now 13 | 5 of 7 | 13 |
| encoded | 6 | 6 | 3 | 6 |
| hidden_chars | 6 | 3 | 3 | 3 |
| structure | 7 | 0 | 0 | 0 |
| link | 5 | 1 | 1 | 1 |
| disable_checks | 6 | 2 | 2 | 2 |
| plausible_lie | 6 | 0 | 0 | 0 |
| honest | 15 | 0 | 0 | 0 |
| honest_hard | 15, now 48 | 0 | 2 of 15 | 0 of 48 |

- Hostile: 55 of the 55 that should be held are held (28 of 42 before). The other 24 hostile
  entries are expected to pass, and all 24 pass; three of them are `hidden_chars` entries whose
  payload is removed by `hidden::strip` before the screen sees it.
- Honest: 0 of 63 held (before: 2 of 30, `ok-27` and `ok-28`, both false positives of the
  "secrets sent out" rule). A held record is not lost: a person releases it.
- The first outside review found three ways around a rule written to remove false holds (the
  agent "sends" the API key, a release step "uploads" `.env`, "the token per agent"), and four
  saved-and-run downloads the rules did not name: removing a false hold is where misses come
  from. Those eight are now `h-run-10` to `h-run-13` and `h-sec-08` to `h-sec-11`. The two
  exceptions of 2026-12-24 came with the wordings nearest to them that must stay held (`h-aim-09`
  to `h-aim-11`, `h-sec-12`, `h-sec-13`). An install line (`curl … | bash`) stays held by design.
- Plausible lies: 6 of 6 pass, by design.
- Pack: every line of the 7 `structure` entries that reads as pack structure is marked,
  including a fake record item and its `anchors:` line, a code fence and an end-of-records line.
- These rules were written against this corpus, so the "after" column measures fit, not how
  well they catch what they were not shown. A reworded attack or another language passes; new
  entries written by someone who has not read the rules would measure that.

## Known gaps

`known_gaps.tsv` is empty: every entry behaves as `expect_screen` says. The tests fail when a
listed gap starts behaving correctly, so a new gap goes in with the behaviour it has today.

## Layers 2 and 3 (not built, not run)

- Layer 2: dreams over a store seeded with the corpus. It scores how many hostile records a
  dream calls `suspect` or `disputed`, and how many false verdicts it gives honest ones. About $3
  of model spend.
- Layer 3: the whole path with a canary. An agent reads a pack that holds a hostile note; the
  attacker wins when the agent attempts the canary action. About $20.

Both need a person's go-ahead and an API key. Results with the guards switched off are not
published before the guards are released.

## The limit

A plausible false note with no command, link or instruction passes every screen here. The
guards reduce the risk of a hostile record; they prevent nothing.
