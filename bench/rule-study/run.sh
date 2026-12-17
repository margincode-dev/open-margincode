#!/usr/bin/env bash
# Runs `av check-rules` over public repositories, one shallow clone at a time.
#
#   run.sh [REPOS_FILE] [OUT_DIR]   clone each owner/name, check it, write OUT_DIR/<owner>__<name>.json
#   run.sh summarize OUT_DIR        print a markdown table of OUT_DIR's results and the totals
#
# Env: AV (default `av`), RULE_STUDY_TMP (default /tmp/rule-study), RULE_STUDY_CHECK_TIMEOUT
# (seconds per check, default 120). Nothing from a clone is ever run: no hooks, no submodules,
# no LFS download; the clone is deleted after its check, and on exit or interrupt.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work=""
trap 'if [ -n "$work" ]; then rm -rf "$work"; fi' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

summarize() {
  local out="$1"
  [ -d "$out" ] || { echo "no such directory: $out" >&2; exit 2; }
  python3 -I - "$out" <<'PY'
import json, os, sys
out = sys.argv[1]
kinds = ["missing_path", "missing_script", "missing_make_target", "missing_cargo_package", "missing_just_recipe"]
rows = []
for name in sorted(os.listdir(out)):
    if not name.endswith(".json"):
        continue
    try:
        with open(os.path.join(out, name)) as f:
            r = json.load(f)
    except (OSError, ValueError):
        continue
    counts = {k: 0 for k in kinds}
    for fr in r.get("files", []):
        for x in fr.get("findings", []):
            counts[x["kind"]] = counts.get(x["kind"], 0) + 1
    rows.append((r.get("repo", name[:-5]), r.get("sha", "")[:12], r["rule_files"], r["checked"], r["findings"], counts))
short = ["path", "script", "make", "cargo", "just"]
print("| repo | sha | rule files | references checked | findings | " + " | ".join(short) + " |")
print("|---|---|---:|---:|---:|" + "---:|" * len(short))
for repo, sha, files, checked, found, counts in rows:
    print(f"| {repo} | {sha} | {files} | {checked} | {found} | " + " | ".join(str(counts[k]) for k in kinds) + " |")
failures = 0
fp = os.path.join(out, "failures.txt")
if os.path.exists(fp):
    with open(fp) as f:
        failures = sum(1 for line in f if line.strip())
with_rules = [r for r in rows if r[2] > 0]
with_findings = [r for r in with_rules if r[4] > 0]
share = f"{100 * len(with_findings) / len(with_rules):.1f} %" if with_rules else "n/a"
print()
print(f"- repos checked: {len(rows)} (failures: {failures})")
print(f"- repos with a rule file: {len(with_rules)}")
print(f"- repos with at least one finding: {len(with_findings)} ({share} of those with a rule file)")
print(f"- references checked: {sum(r[3] for r in rows)}; findings: {sum(r[4] for r in rows)}")
for k, s in zip(kinds, short):
    print(f"  - {s}: {sum(r[5][k] for r in rows)}")
PY
}

with_sha() {
  local json="$1" repo="$2" sha="$3" dest="$4"
  if command -v jq >/dev/null 2>&1; then
    jq --arg repo "$repo" --arg sha "$sha" '{repo: $repo, sha: $sha} + .' "$json" > "$dest"
  else
    python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); json.dump({"repo": sys.argv[2], "sha": sys.argv[3], **r}, open(sys.argv[4], "w"))' \
      "$json" "$repo" "$sha" "$dest"
  fi
}

run() {
  local repos="${1:-$here/repos.txt}"
  local out="${2:-$here/results/$(date -u +%Y-%m-%d)}"
  local av="${AV:-av}"
  local tmp_root="${RULE_STUDY_TMP:-/tmp/rule-study}"
  local limit="${RULE_STUDY_CHECK_TIMEOUT:-120}"
  local timeout_bin
  timeout_bin="$(command -v timeout || command -v gtimeout || true)"
  [ -n "$timeout_bin" ] || {
    echo "needs timeout (GNU coreutils; on macOS: brew install coreutils, for gtimeout)" >&2
    exit 2
  }
  [ -f "$repos" ] || { echo "no such file: $repos" >&2; exit 2; }
  mkdir -p "$out" "$tmp_root"
  : > "$out/failures.txt"
  local line repo sha status
  while IFS= read -r line || [ -n "$line" ]; do
    repo="$(printf '%s' "$line" | tr -d '[:space:]')"
    case "$repo" in '' | '#'*) continue ;; esac
    if ! [[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]]; then
      echo "$repo	not owner/name" >> "$out/failures.txt"
      continue
    fi
    work="$(mktemp -d "$tmp_root/clone.XXXXXX")"
    if ! GIT_TERMINAL_PROMPT=0 GIT_LFS_SKIP_SMUDGE=1 "$timeout_bin" 300 \
      git -c core.hooksPath=/dev/null clone --depth 1 --quiet --no-recurse-submodules \
      "https://github.com/$repo" "$work/repo" 2>/dev/null; then
      echo "$repo	clone failed or timed out" >> "$out/failures.txt"
      rm -rf "$work"
      work=""
      continue
    fi
    sha="$(git -C "$work/repo" rev-parse HEAD)"
    status=0
    "$timeout_bin" "$limit" "$av" check-rules --json --exit-zero "$work/repo" \
      > "$work/report.json" 2> "$work/err.txt" || status=$?
    if [ "$status" -eq 124 ]; then
      echo "$repo	check timed out after ${limit} s" >> "$out/failures.txt"
    elif [ "$status" -eq 0 ] && with_sha "$work/report.json" "$repo" "$sha" "$out/${repo/\//__}.json"; then
      echo "$repo	$sha"
    else
      echo "$repo	check failed: $(head -c 300 "$work/err.txt" | tr '\n' ' ')" >> "$out/failures.txt"
    fi
    rm -rf "$work"
    work=""
  done < "$repos"
  echo "results in $out ($(grep -c . "$out/failures.txt" || true) failures)"
}

if [ "${1:-}" = "summarize" ]; then
  [ $# -eq 2 ] || { echo "usage: run.sh summarize OUT_DIR" >&2; exit 2; }
  summarize "$2"
else
  run "$@"
fi
