# Wrong note: an agent corrects what an earlier agent got wrong

Records are what an earlier agent believed, and they can be wrong. In this example Claude adds
retries to a tiny Python repo and stores a note that `retry.backoff` has no upper bound. It does:
`min(30, 2 ** attempt)`. The task is reviewed and merged with that note on it.

Codex then starts a task that uses `backoff`. Its brief carries Claude's note, under a line that
tells it to check earlier agents' claims against the code. Codex reads the code and corrects the
note with `av record --supersedes`. When Gemini starts the next task on `backoff`, its brief shows
the correction in the note's place and the wrong note is gone.

No model runs and nothing costs money: the script plays each agent by naming it on its `av` calls
(`--agent claude`, `--agent codex`, `--agent gemini`).

## Run it

```bash
examples/wrong-note/run.sh
```

It needs `av` on your PATH ([the install script](../../README.md#quick-start)), `git`, `python3` and
`curl`. It uses the daemon at `AV_URL` (default `http://127.0.0.1:7420`) when one answers there;
otherwise it runs `av up` to start one whose data and workspaces live in a new temp directory. It
makes its own repo in that temp directory, registers it under a new name
(`wrong-note-<date>-<time>`) and never touches your repositories. It takes a few seconds; the last
lines say how to remove what it made.

## What the briefs show

From a run with release 0.0.8. Codex's brief, with Claude's wrong note:

```
## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:6988a996 note: retry.backoff has no upper bound (attempt 10 waits 1024 s): every caller must cap it, as fetch does
  anchors: net/fetch.py:fetch, net/retry.py:backoff

## Code
- sym:2 backoff (net/retry.py:1-3)
  def backoff(attempt):
```

Codex corrects it:

```
$ av --agent codex record --kind note --supersedes rec:6988a996 --summary 'retry.backoff is capped at 30 s (min(30, 2 ** attempt)); callers need no cap of their own'
recorded rec:2ef1ce4f (note), supersedes rec:6988a996
```

Gemini's brief, for the next task on `backoff`:

```
## Decisions & dead ends
Claims by earlier agents: check against the code; correct wrong ones with `av record --supersedes rec:…`
- rec:2ef1ce4f note, open: retry.backoff is capped at 30 s (min(30, 2 ** attempt)); callers need no cap of their own
  anchors: net/fetch.py:fetch, net/retry.py:backoff
```

The correction took the wrong note's anchors, since it was given none of its own, so it shows
wherever the wrong one did. `open` says the task that wrote it is not merged yet. The wrong note is
not in the brief at all, and `av search` no longer finds it. Records are append-only, so it is kept,
not deleted: `av expand` still prints it by its id.

```
$ av search 'upper bound'
no records match "upper bound" in wrong-note-20261212-045516
$ av search capped
rec:2ef1ce4f note: retry.backoff is capped at 30 s (min(30, 2 ** attempt)); callers need no cap of their own (task f8ea16de)
$ av --agent gemini expand rec:6988a996
- rec:6988a996 note: retry.backoff has no upper bound (attempt 10 waits 1024 s): every caller must cap it, as fetch does
  anchors: net/fetch.py:fetch, net/retry.py:backoff
```

In 0.0.8 that expansion gives no sign that the note was corrected. A release after 0.0.8 leads it
with a line naming the correction, before the old note as above:

```
superseded by rec:2ef1ce4f: retry.backoff is capped at 30 s (min(30, 2 ** attempt)); callers need no cap of their own
```

The rules for what may correct what (kinds, other tasks' records, chains) are in
[Correcting a record](../../docs/reference.md#correcting-a-record).
