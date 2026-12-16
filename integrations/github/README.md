# GitHub pull requests: the task's records where reviewers read

A task's decisions, dead ends, notes and review findings, plus what earlier tasks recorded about
the files it changes, as one comment on the pull request:

```bash
av notes                    # print the block for the task of this workspace (Markdown)
av notes --pr               # post it on the current branch's pull request, or update it
av notes --pr 123           # a given pull request
av notes demo/atomic-save --pr 123 --gh-repo owner/name   # any task, from anywhere
av notes --format json      # the block plus the task id, record ids and files
```

`av notes` only reads the daemon (`GET /v1/tasks/{id}`, `/records`, and `/records/at` for each
changed file, with no session, so nothing is marked as sent). `--pr` goes through the
[GitHub CLI](https://cli.github.com/) (`gh`, logged in, or `GH_TOKEN`; `AV_GH` names another
program): it lists the pull request's comments, edits the one that already holds this task's
block, and posts a new one only when there is none. A block that has not changed is not sent
again, so running it after every submit, review or merge is safe. The task is `--task`, the
nearest `.av-task`, or the first argument: an id, a slug (`--repo` when two repos share it), or
`repo/slug`.

Exit codes: `0` printed, posted, updated or already up to date; `1` the daemon could not be
reached, the task was not found (or the slug is ambiguous), or `gh` failed (its message is
printed); `2` a usage error.

## Memory on any pull request: `av pr-check`

`av notes` needs a task. `av pr-check` needs none: on any branch, from CI or a laptop, it posts
what the repository's memory says about the files the change touches, so a reviewer sees the
dead ends, decisions and notes before approving.

```bash
av pr-check --base origin/main                          # print the block (Markdown)
av pr-check --base origin/main --pr 123 --gh-repo owner/name
av pr-check --base origin/main --json                   # the records, files and block
```

The CLI runs `git diff --name-status -M --diff-filter=ACMR BASE...HEAD` in the checkout (a
renamed file is looked up at its old path too, where main's records sit), and for the first 20
files asks `GET /v1/repos/{name}/records/at?path=` with no session, so nothing counts as sent.
No model is called. The repository is `--repo`, else the one this checkout is (as `av record`
outside a task finds it). With `--pr`, the block is posted or replaced in place the same way as
`av notes`; when memory has nothing to say, no comment is made, and an earlier block is replaced
by a one-line "nothing recorded" so it does not go stale. Exit code `0` unless the request
failed (`1`: git, the daemon or `gh`; `2`: usage): the check never fails a pull request.

**From GitHub Actions**: copy [`margincode-pr-check.yml`](margincode-pr-check.yml) to
`.github/workflows/` and set the secrets `AV_URL` (and `AV_TOKEN`). It installs av with
`npx margincode@latest install --no-init`, checks out with `fetch-depth: 0` (the merge base
must be there) and needs `pull-requests: write`. The runner must reach the daemon: Margincode
Cloud, or a self-hosted daemon on a reachable address. A daemon on a laptop is out of a
GitHub-hosted runner's reach. Pull requests from forks get no secrets, so the job skips them.

**From GitLab CI** (untested; the shape of GitLab's merge request notes API, which makes a new
note each run rather than replacing one):

```yaml
memory:
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
  script:
    - npx --yes margincode@latest install --no-init && export PATH="$HOME/.local/bin:$PATH"
    - git fetch origin "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME"
    - av pr-check --base "origin/$CI_MERGE_REQUEST_TARGET_BRANCH_NAME" --repo "$AV_REPO" > check.md
    - >
      curl --fail -sS -X POST -H "PRIVATE-TOKEN: $GITLAB_TOKEN"
      --data-urlencode "body@check.md"
      "$CI_API_V4_URL/projects/$CI_PROJECT_ID/merge_requests/$CI_MERGE_REQUEST_IID/notes"
```

### The block's format

```markdown
<!-- margincode:check v1 -->
### Margincode: what memory says about these files

Memory has 3 records about 2 of the 3 files this change touches: 1 dead end, 1 decision, 1 note.

**Dead ends recorded here**

`app/greeter.py`
- tried caching greetings; stale after a rename (`rec:ee8529f3`, codex) · `Greeter.hello`

**Decisions**

`app/greeter.py`
- hello returns the name as given (`rec:c6650f35`, claude) · `Greeter.hello`

**Notes**

`INTRO.md`
- the README is the package's long description (`rec:5c1aed58`, claude)

<sub>Written by `av pr-check` from the repository's memory. If this change makes one wrong, correct it: `av record --kind note --summary "…" --supersedes rec:…`; `av expand rec:…` prints one in full.</sub>
<!-- /margincode:check -->
```

Records come from every task of the repository and its memory (open and merged tasks, notes
mined from git history, imported drafts), as the `pre-read` hook shows them: superseded records
and those a verdict hides (`outdated`, `duplicate`, or `disputed` on a draft) are left out, a
draft no verdict confirmed is marked `(draft, unchecked)` and a disputed record `(disputed)`;
review findings and handoffs are not listed. Each file
shows what fits the `records/at` answer's 400-token cap. A record anchored to several changed
files is shown once. Record text is sanitised as in `av notes` (markers escaped, `@name`
quiet, home directories as `~`). One block per pull request: the markers carry no task.

## Why the CLI posts, not a GitHub Action

The daemon runs on the developer's machine (`av up`, `127.0.0.1:7420`), so a GitHub-hosted
runner cannot reach it. Whoever can reach it posts: the developer after `av submit` (or an
agent, as the last step of its task), or a self-hosted runner on that machine or its network.
The comment is plain Markdown, so the pull request keeps it after the daemon is gone.

**By hand or from an agent** (no CI at all):

```bash
av submit
av notes --pr               # gh finds the pull request of the current branch
```

How a task's change reaches a pull request is up to you: push the task's work as a branch, or
let the daemon push main to its own branch and open the pull request from that
(`av repo backup NAME --remote URL --branch av-main`). To have GitHub open one pull request from
`av-main` whenever it is pushed and none is open, copy [`av-main-pr.yml`](av-main-pr.yml) to
`.github/workflows/`. The whole path (credentials in lite mode and in Docker, merge commits only,
taking the merge back with `av repo advance`, and a merge gate without GitHub Actions) is
"Getting main to GitHub (self-hosted)" in `docs/reference.md`.

For the workflow below, name the branch after the task's slug or put `Margincode-Task: <id or
repo/slug>` lines in the description, one per task. The rolling `av-main` pull request carries
several merges and its opening description has no such lines: add them as tasks land, or post
each task's block by hand with `av notes TASK --pr N`.

**From CI on a self-hosted runner** that can reach the daemon and has `av` and `gh` installed:
copy [`margincode-notes.yml`](margincode-notes.yml) to `.github/workflows/`, label the runner
`margincode`, and set the repository variable `AV_URL` (and the secret `AV_TOKEN` when the daemon
requires one). It runs on every push to the pull request and on description edits, posts or
updates one comment per task, and skips pull requests from forks: never run a fork's code on a
self-hosted runner. A branch that names no task (and no `Margincode-Task:` line) gives a notice,
not a failure.

## The block's format

```markdown
<!-- margincode:notes v1 task=3f0c2b1a-0000-4000-8000-000000000001 -->
### Margincode: why this change

**Atomic save** (`pantry/atomic-save`, in review; approved by codex, owner claude)

> Write pantry.json atomically so a crash cannot truncate it.

**Decisions**
- Write to a temp file in the same dir, then os.replace (`rec:b2000000`, claude) · `pantry/store.py:save`
  > os.replace is atomic on POSIX and Windows

**Dead ends**
- tried os.rename; fails on Windows if the target exists (`rec:c3000000`, claude) · `pantry/store.py`

<details><summary>Recorded earlier about the changed files (1 of 3, 1 record)</summary>
...
</details>

<sub>Written by `av notes` from the task's records. Records: rec:b2000000 rec:c3000000. ...</sub>
<!-- /margincode:notes -->
```

- The block starts with `<!-- margincode:notes v1 task=<task uuid> -->` and ends with
  `<!-- /margincode:notes -->`. One block per task: a comment is found by its task's start marker,
  and only the text between the markers is replaced, so text around it and other tasks' blocks
  stay. `v1` changes only if the markers do.
- Sections, each only when it has records: Decisions, Dead ends (`attempt`), Notes, Review
  findings, Handoffs (done / remaining / broken / questions), Checks (`validation`). Superseded
  records are left out, and so is a check that failed at an older head once the same command
  has passed at the task's head. A home directory in its common forms (`/home/NAME`, `/Users/NAME`,
  `C:\Users\NAME`, …) is written `~`: a pattern, not a guarantee. A body shows as quoted lines,
  clipped to 600 characters (`av expand rec:…` prints the rest).
- "Recorded earlier about the changed files" is what other tasks anchored to the files this task
  changes (the first 20 files), the same lines the Claude Code `PreToolUse` hook shows an agent
  opening that file.
- The footer lists the record ids shown.
- Record text cannot close the markers (`<!--` and `-->` are escaped) and a `@name` in it does
  not notify anyone (a word joiner follows the `@`).
- The full example is `crates/margincode-cli/tests/golden/notes.md`.

## `av why` and pull requests

`av why path:line` is a blame of main: it answers once the task is merged, naming the task, its
goal and its decisions. Before the merge, a pull request's lines are not on main yet, so the
block's pre-merge answer to "why is this file the way it is" is the records earlier tasks
anchored to the changed files.
