# Relay: one task, two agents, nothing lost at the handoff

Claude starts a task on a tiny Python repo, fixes the bug, records one decision and one dead end,
and hands off. Codex claims the task and asks for its context. Codex has not opened a file, yet
its brief already carries what Claude decided and what Claude ruled out, anchored to the function
they are about. Then Codex adds a test, validates, submits, Gemini reviews and Codex merges, so you
see the whole lifecycle: a task with no recorded why cannot be submitted, and an owner cannot
approve its own work.

No model runs and nothing costs money: the script plays each agent by naming it on its `av` calls
(`--agent claude`, `--agent codex`, `--agent gemini`), which is what a real agent's calls carry.

## Run it

```bash
examples/relay/run.sh
```

It needs `av` on your PATH ([the install script](../../README.md#quick-start)), `git`, `python3` and
`curl`. It uses the daemon at `AV_URL` (default `http://127.0.0.1:7420`) when one answers there;
otherwise it runs `av up` to start one whose data and workspaces live in a new temp directory. It
makes its own repo in that temp directory, registers it under a new name (`relay-<date>-<time>`)
and never touches your repositories. It takes a few seconds; the last lines say how to remove what
it made.

## What Codex gets

From a run with release 0.0.8:

```
== Codex claims the task and asks for its context (no model picks it)
$ av --agent codex claim c8a7d977-025c-43f4-be75-8fa8671052dc
$ av --agent codex context --budget 1200
av: receipt rcp:cfb43d7d
## Task
# Keep punctuated words in slugs · keep-punctuated-words-in-slugs · open
Goal: slugify("Hello, World!") gives "hello-world", not ""
Workspace: /tmp/av-relay.BJmQVY/ws/relay-20261212-045531/keep-punctuated-words-in-slugs
Changed (1): slugs/slug.py

## Map
- slugs/slug.py
  L1: def slugify(title):
- slugs/test_slug.py
  L6: class SlugTest(unittest.TestCase):
  L7: def test_words(self):
- repo map (3 files):
  .gitignore
  slugs/ (2 files)

## Decisions & dead ends
- rec:ca0a8038 attempt: Dead end: re.sub(r"\W+", "-", title) keeps underscores and leaves a trailing hyphen ("hello-world-")
  anchors: slugs/slug.py:slugify
- rec:0d676509 handoff: a test for punctuated titles
  {"done":"slugify strips punctuation inside words","remaining":"a test for punctuated titles","broken":"","questions":""}
- rec:f179a88f decision: Strip punctuation per character with str.isalnum; slug.py stays stdlib-only, no regex
  anchors: slugs/slug.py:slugify

## Code
- sym:4 slugify (slugs/slug.py:1-4)
  def slugify(title):
- sym:3 SlugTest.test_words (slugs/test_slug.py:7-8)
  def test_words(self):
- sym:2 SlugTest (slugs/test_slug.py:6-8)
  class SlugTest(unittest.TestCase):

---
tokens: 370/1200
```

The brief is built by the daemon from the task's records and the repo's index, with no model in
the loop, and stays inside the token budget (370 of 1,200). The claim also moved the task to a new
generation, so a late write from Claude's session would be refused.

The rest of the run:

```
== Codex adds the test, validates and submits; Gemini reviews; Codex merges
$ av --agent codex checkpoint
head: 0f875ede0fe6
changed (2): slugs/slug.py, slugs/test_slug.py
$ av --agent codex validate -- python3 -m unittest discover -s slugs
..
----------------------------------------------------------------------
Ran 2 tests in 0.000s

OK
validation passed at head 0f875ede0fe6 (exit 0)
$ av --agent codex submit
submitted (in_review) · head 0f875ede0fe6 · 2 changed
in review: a reviewer approves it or asks for changes; nothing else to do
$ av --agent gemini review --verdict approve c8a7d977-025c-43f4-be75-8fa8671052dc
approve at head 0f875ede0fe6 · task in_review
$ av --agent codex merge
merged · main fdc73dabfbc1 · 2 files
```

The merge moves the daemon's own `main` for this repo, not any checkout of yours.
