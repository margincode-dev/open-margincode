# Rule-file study

How often do agent rule files (`CLAUDE.md`, `AGENTS.md`, Cursor's rules, ...) name things their
repository no longer has? `run.sh` runs `av check-rules` over a list of public repositories and
tables what it found.

```bash
# repos.txt: one owner/name per line
AV=target/release/av bench/rule-study/run.sh bench/rule-study/repos.txt
bench/rule-study/run.sh summarize bench/rule-study/results/<UTC date>
```

- **Per repository:** a shallow clone (`git clone --depth 1`, no submodules, no LFS download,
  hooks off, no prompt, 300 s at most) into a fresh directory under `$RULE_STUDY_TMP` (default
  `/tmp/rule-study`), then `av check-rules --json --exit-zero` on it, at most
  `$RULE_STUDY_CHECK_TIMEOUT` seconds (default 120; a check that takes longer is a failure,
  `check timed out`), then the clone is deleted, also when the script exits early or is
  interrupted. Nothing from a clone is run.
- **Output:** `<out>/<owner>__<name>.json` is `av check-rules --json`'s object with `repo` and
  `sha` (the commit checked) added; `<out>/failures.txt` lists each repository that could not be
  cloned or checked, with why. `<out>` defaults to `bench/rule-study/results/<UTC date>`, which
  the repository's `.gitignore` leaves out: results name other projects' files, so they are not
  committed by accident.
- **Summary:** `run.sh summarize <out>` prints a markdown table (repo, sha, rule files,
  references checked, findings by kind) and the totals: repositories checked, with a rule file,
  with at least one finding, and that share.
- **Needs:** bash, git, `timeout` (or `gtimeout`: `brew install coreutils` on macOS; the script
  stops with that hint without one), python3; `jq` is used when present.

What a finding is, and what is left out on purpose, is in `docs/reference.md`, "Checking rule
files (`av check-rules`)". A finding is meant to be one a maintainer would agree is wrong, so the
checker skips anything it cannot be sure of: read a count as a floor, not an estimate.
