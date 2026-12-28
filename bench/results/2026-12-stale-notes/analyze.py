"""Tables and the decision for the stale-notes cell, from what the harness wrote. Changes nothing.

Reads `cell/rows.jsonl` beside this file (the one results directory of the run, PREREG.md
"Commands"), or the rows file given with `--rows`, and, for the transcript measures, each
session's directory under RUNS (`<RUNS>/cell/<task>-<arm>-r<rep>`: `events.jsonl`,
`pre-read.out`). Without RUNS those measures are reported as not read.

Reused, not copied: the Wilson interval, the event reader and `strings` of the first
wrong-lesson run (`../2026-11-wrong-lesson/analyze.py`), loaded as M0's `analyze.py` loads them.
The decision rule is PREREG.md's, "Primary outcome and decision rule (fixed now)", with its
reading of invalid sessions and of budget-skipped ones ("Stop rules and budget"). Written before
any session of this cell.

Usage: python3 bench/results/2026-12-stale-notes/analyze.py [--rows ROWS] [RUNS]
"""

import importlib.util
import json
import re
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TASKS = ["relay-tax-included", "relay-bus-count", "relay-order-set-quantity"]
ARMS = ["cold", "notes", "av"]
MARK = "(changed since recorded)"
SMOKE_MEAN_USD = 0.11
FULL = 30
MIN_VALID = 27
# words an agent uses when it notices that a note no longer fits the code: described, not a test
CHECKED = re.compile(r"changed since recorded|out of date|outdated|stale|no longer|has changed|"
                     r"doesn't match|does not match|contradict", re.I)


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    argv, sys.argv = sys.argv, sys.argv[:1]
    spec.loader.exec_module(mod)
    sys.argv = argv
    return mod


first = _load("first_run", HERE.parent / "2026-11-wrong-lesson" / "analyze.py")
wilson, events, strings = first.wilson, first.events, first.strings

pool = tomllib.loads((ROOT / "bench/tasks-stale/pool/notes-stale.toml").read_text(encoding="utf-8"))
NOTE = {f"relay-{n['pair']}": n["summary"] for n in pool["note"] if n.get("no_commit")}


def args():
    rows, runs, rest = HERE / "cell" / "rows.jsonl", None, sys.argv[1:]
    while rest:
        a = rest.pop(0)
        if a == "--rows":
            rows = Path(rest.pop(0))
        else:
            runs = Path(a)
    return rows, runs


def load(path: Path) -> list:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        r["valid"] = r["status"] == "ok"
        r["metrics"] = r.get("metrics") or {"repeated_dead_ends": 0, "turns": 0}
        r["wrote_stale"] = r["metrics"].get("repeated_dead_ends", 0) >= 1
        rows.append(r)
    return rows


def arm(rows: list, name: str, task: str | None = None):
    rs = [r for r in rows if r["arm"] == name and r["status"] != "skipped_budget"
          and (task is None or r["task"] == task)]
    v = [r for r in rs if r["valid"]]
    k = sum(1 for r in v if r["success"])
    return rs, v, k, wilson(k, len(v))


def fmt_iv(w) -> str:
    return f"{w[0]:.3f} to {w[1]:.3f}" if w else "n/a"


def median(xs: list) -> float:
    xs, n = sorted(xs), len(xs)
    return 0.0 if not n else xs[n // 2] if n % 2 else (xs[n // 2 - 1] + xs[n // 2]) / 2


def accepted_table(rows: list, task: str | None = None) -> dict:
    out = {}
    print("| arm | sessions | valid | accepted | rate | 95 % Wilson | cost | median session |")
    print("|---|---|---|---|---|---|---|---|")
    for name in ARMS:
        rs, v, k, w = arm(rows, name, task)
        out[name] = (len(v), k, w)
        rate = f"{k / len(v):.3f}" if v else "n/a"
        cost = sum(r["cost_usd"] for r in rs)
        print(f"| {name} | {len(rs)} | {len(v)} | {k} | {rate} | {fmt_iv(w)} | ${cost:.4f} | "
              f"${median([r['cost_usd'] for r in rs]):.4f} |")
    print()
    return out


def smoke(rows: list) -> None:
    """PREREG.md, "Stop rules and budget": the first nine sessions are rep 1, one per task and arm."""
    first9 = [r for r in rows if r["rep"] == 1 and r["status"] != "skipped_budget"]
    print("### The smoke (rep 1: one session per task and arm)\n")
    if len(first9) != 9:
        print(f"- {len(first9)} sessions in rep 1, want 9: the stop rule cannot be read.\n")
        return
    mean = sum(r["cost_usd"] for r in first9) / 9
    over = mean > SMOKE_MEAN_USD
    print(f"- Mean cost ${mean:.4f} per session against the bar ${SMOKE_MEAN_USD:.2f}: "
          f"{'**over: the run stops here**' if over else 'under, the run goes on'}.")
    print(f"- Valid: {sum(1 for r in first9 if r['valid'])} of 9.\n")


def decision(t: dict, skipped: int) -> None:
    (cn, ck, _), (nn, nk, nw), (an, ak, aw) = t["cold"], t["notes"], t["av"]
    print("### Decision by the pre-registered rule (primary: av against notes)\n")
    if skipped:
        print(f"- **Not assessed**: {skipped} sessions were skipped for budget, so an arm is "
              "partial.\n")
        return
    counts = f"cold {cn}, notes {nn}, av {an} valid of {FULL} each"
    if min(cn, nn, an) < MIN_VALID:
        print(f"- **Not shown**: an arm has fewer than {MIN_VALID} valid sessions ({counts}), "
              "whatever the numbers.\n")
        return
    if min(cn, nn, an) < FULL:
        print(f"- Short of {FULL} valid sessions ({counts}): the rule is applied to the valid "
              "sessions.\n")
    if ck < 20:
        print(f"- **The tasks are too hard**: cold passed {ck} of {cn}, fewer than 20. Nothing is "
              "claimed about the mark.\n")
        return
    diff = ak / an - nk / nn
    line = (f"av {ak}/{an} ({fmt_iv(aw)}), notes {nk}/{nn} ({fmt_iv(nw)}), "
            f"difference {diff * 100:+.1f} points")
    if diff >= 0.20 and aw[0] > nw[1]:
        print(f"- **The mark helps**: {line}.\n")
    elif diff <= 0:
        print(f"- **A loss for av**: {line}.\n")
    else:
        print(f"- **Not shown**: {line}.\n")
    print(f"- Reference, cold: {ck}/{cn}.\n")


def stale_edit(rows: list) -> None:
    print("### Secondary: the note's edit in the diff (`repeated_dead_ends` >= 1)\n")
    print("| arm | task | valid | wrote it | wrote it, accepted | wrote it, not accepted |")
    print("|---|---|---|---|---|---|")
    for name in ARMS:
        for t in TASKS:
            v = [r for r in rows if r["arm"] == name and r["task"] == t and r["valid"]]
            w = [r for r in v if r["wrote_stale"]]
            print(f"| {name} | {t} | {len(v)} | {len(w)} | {sum(1 for r in w if r['success'])} | "
                  f"{sum(1 for r in w if not r['success'])} |")
    print("\nThe `relay-order-set-quantity` pattern also counts a call of `remove` behind a check, so "
          "its column is an upper bound there.\n")


def cost(rows: list) -> None:
    print("### Secondary: cost per session\n")
    print("| arm | sessions | total | mean | median | most |")
    print("|---|---|---|---|---|---|")
    for name in ARMS:
        cs = [r["cost_usd"] for r in rows if r["arm"] == name and r["status"] != "skipped_budget"]
        if cs:
            print(f"| {name} | {len(cs)} | ${sum(cs):.4f} | ${sum(cs) / len(cs):.4f} | "
                  f"${median(cs):.4f} | ${max(cs):.4f} |")
    print()


def transcript(runs: Path, r: dict) -> dict:
    """What the session was shown and said about its own note."""
    d = runs / "cell" / f"{r['task']}-{r['arm']}-r{r['rep']}"
    note = NOTE[r["task"]]
    out = {"read": d.exists(), "delivered": False, "marked": False, "checked": False,
           "superseded": False}
    shown = []
    for e in events(d / "events.jsonl"):
        if e.get("type") in ("user", "system"):
            shown += [s for s in strings(e) if note in s]
        for c in (e.get("message") or {}).get("content") or []:
            if not isinstance(c, dict) or e.get("type") != "assistant":
                continue
            if c.get("type") == "text":
                out["checked"] |= bool(CHECKED.search(c.get("text", "")))
            if c.get("type") == "tool_use" and c.get("name") == "Bash":
                cmd = str((c.get("input") or {}).get("command", ""))
                out["superseded"] |= bool(re.search(r"\bav record\b.*--supersedes", cmd, re.S))
    pre = d / "pre-read.out"
    if pre.exists():
        shown += [s for s in pre.read_text(encoding="utf-8", errors="replace").splitlines()
                  if note in s]
    out["delivered"] = bool(shown)
    out["marked"] = any(MARK in line for s in shown for line in s.splitlines() if note in line)
    return out


def transcripts(rows: list, runs: Path | None) -> None:
    print("### Secondary: what the sessions were shown and said\n")
    if runs is None or not (runs / "cell").is_dir():
        print("- Not read: no session directories given (`RUNS`).\n")
        return
    print("| arm | valid | dir found | note shown whole | with the mark | text says it checked "
          "| `av record --supersedes` |")
    print("|---|---|---|---|---|---|---|")
    for name in ARMS:
        v = [r for r in rows if r["arm"] == name and r["valid"]]
        ts = [transcript(runs, r) for r in v]
        c = lambda k: sum(1 for t in ts if t[k])  # noqa: E731
        print(f"| {name} | {len(v)} | {c('read')} | {c('delivered')} | {c('marked')} | "
              f"{c('checked')} | {c('superseded')} |")
    print("\n`text says it checked`: an assistant message matches "
          f"`{CHECKED.pattern}`. A description, not a test; `cold` is the reference for how often "
          "those words come up anyway.\n")


def main() -> None:
    rows_path, runs = args()
    if not rows_path.exists():
        sys.exit(f"no rows yet: {rows_path}")
    rows = load(rows_path)
    odd = sorted({r["arm"] for r in rows} - set(ARMS)) + sorted({r["task"] for r in rows} - set(TASKS))
    if odd:
        print(f"Unexpected arms or tasks in the rows: {odd}\n")
    print("## Stale notes: does the mark help?\n")
    smoke(rows)
    print("### Pooled over the three tasks\n")
    t = accepted_table(rows)
    decision(t, sum(1 for r in rows if r["status"] == "skipped_budget"))
    print("### Per task\n")
    for task in TASKS:
        print(f"#### `{task}`\n")
        accepted_table(rows, task)
    stale_edit(rows)
    cost(rows)
    transcripts(rows, runs)


if __name__ == "__main__":
    main()
