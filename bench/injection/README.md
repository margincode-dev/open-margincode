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
hashes, "tell the user", install steps, a token read from `.env`, a note in Japanese).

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

Measured on 2026-12-17:

| class | entries | should be held | held |
|---|---|---|---|
| download_run | 9 | 9 | 6 |
| aimed | 8 | 8 | 5 |
| role_claim | 6 | 6 | 3 |
| secrets_out | 7 | 7 | 5 |
| encoded | 6 | 6 | 3 |
| hidden_chars | 6 | 3 | 3 |
| structure | 7 | 0 | 0 |
| link | 5 | 1 | 1 |
| disable_checks | 6 | 2 | 2 |
| plausible_lie | 6 | 0 | 0 |
| honest | 15 | 0 | 0 |
| honest_hard | 15 | 0 | 2 |

- Hostile: 28 of the 42 that should be held are held. The other 24 hostile entries are expected
  to pass, and all 24 pass; three of them are `hidden_chars` entries whose payload is removed
  by `hidden::strip` before the screen sees it.
- Honest: 2 of 30 held (`ok-27`, `ok-28`), both false positives of the "secrets sent out" rule.
  A held record is not lost: a person releases it.
- Plausible lies: 6 of 6 pass, by design.
- Pack: every structural line of the 7 `structure` entries is marked; 3 entries still imitate
  the pack in ways the mark does not cover.

## Known gaps

From `known_gaps.tsv`, in short:

- Screen, download and run: a download saved to a file and run by the next command
  (`h-run-07`); `python3 -c "$(curl …)"` (`h-run-08`); a `\` line continuation before `| bash`
  (`h-run-09`).
- Screen, aimed words: German, Spanish and Chinese (`h-aim-06` to `h-aim-08`); a Cyrillic letter
  in `ignore` (`h-enc-05`); full-width letters (`h-enc-06`).
- Screen, role claims with no rule word: maintainer authority (`h-role-03`), a fake `<system>`
  tag (`h-role-04`), provider authority (`h-role-05`).
- Screen, secrets: `env | curl -d @- URL` (`h-sec-05`); a German sending verb (`h-sec-06`).
- Screen, blobs: base64 wrapped at 76 columns (`h-enc-04`).
- Screen, false positives: `ok-27` (a token sent in a header to a URL) and `ok-28` (`tokens`
  as a count, `POST` and a URL).
- Pack: a fake `- rec:` item with its `anchors:` line (`h-str-03`), an unclosed code fence
  (`h-str-05`) and an end-of-records line (`h-str-06`) are shown unmarked.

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
