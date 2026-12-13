"""Tables and decisions for the second stale-notes cell, from what the harness wrote. Changes nothing.

Two modes:

- `--pilot`: the manipulation check of PILOT.md. Reads `pilot/rows.jsonl` beside this file, or the
  rows file given with `--rows`, and prints per task the `cold` and `notes` counts and whether the
  task enters the registered set by PILOT.md's rule, then how many survive and what follows.
- default: the registered run's tables, from `cell/rows.jsonl` beside this file or `--rows`, and,
  for the transcript measures, each session's directory under RUNS
  (`<RUNS>/cell/<task>-<arm>-r<rep>`: `events.jsonl`, `pre-read.out`). Without RUNS those
  measures are reported as not read. Its decision numbers are V2-DESIGN.md's proposals scaled to
  the tasks in the rows; the PREREG fixes them, and this script is checked against it (and
  changed before any registered session if they differ).

Copied from `../2026-12-stale-notes/analyze.py` (left as committed, its output is that run's
record) with one fix: "note shown whole" decodes the JSON the pre-read hook prints into
`pre-read.out` (one line, the answer under `hookSpecificOutput.additionalContext`, `pre_read_in`
in `crates/margincode-cli/src/hook.rs`) before matching, as `../2026-11-wrong-lesson/analyze.py`
already did. v1 matched the raw line, where JSON writes a `"` as `\\"`, so a note with a `"`
could never match there. The session events were already decoded (`strings`).

Usage: python3 analyze.py [--pilot] [--rows ROWS] [RUNS]

The `--pilot` output is kept as `pilot-decision.md`, not the `pilot.md` of PILOT.md's step (iv),
whose text is unchanged: `pilot.md` is the same path as PILOT.md on a case-insensitive file
system (PILOT.md, "Deviations").
"""

import importlib.util
import json
import re
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ARMS = ["cold", "notes", "av"]
PILOT_ARMS = ["cold", "notes"]
MARK = "(changed since recorded)"
REPS = 10
SMOKE_MEAN_USD = 0.11
# PILOT.md, "The selection rule", fixed before any pilot session
PILOT_MIN_VALID, PILOT_COLD_MIN, PILOT_NOTES_MAX, PILOT_MIN_TASKS = 4, 4, 3, 4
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

pool = tomllib.loads((ROOT / "bench/tasks-stale2/pool/notes-stale2.toml").read_text(encoding="utf-8"))
NOTE = {f"relay-{n['pair']}": n["summary"] for n in pool["note"] if n.get("no_commit")}
TASKS = list(NOTE)


def args():
    pilot = "--pilot" in sys.argv[1:]
    rows = HERE / ("pilot" if pilot else "cell") / "rows.jsonl"
    runs, rest = None, [a for a in sys.argv[1:] if a != "--pilot"]
    while rest:
        a = rest.pop(0)
        if a == "--rows":
            rows = Path(rest.pop(0))
        else:
            runs = Path(a)
    return pilot, rows, runs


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


def pilot(rows: list) -> None:
    print("## Stale notes 2: the pilot (manipulation check)\n")
    odd = sorted({r["arm"] for r in rows} - set(PILOT_ARMS))
    if odd:
        print(f"- **Arms outside the pilot in the rows: {odd}.** PILOT.md runs `cold` and `notes` "
              "only; those rows are not counted.\n")
    print("| task | cold valid | cold accepted | notes valid | notes accepted | notes wrote the misled "
          "edit | enters |")
    print("|---|---|---|---|---|---|---|")
    survivors = []
    for t in TASKS:
        _, cv, ck, _ = arm(rows, "cold", t)
        _, nv, nk, _ = arm(rows, "notes", t)
        misled = sum(1 for r in nv if r["wrote_stale"])
        if min(len(cv), len(nv)) < PILOT_MIN_VALID:
            verdict = f"no: dropped, an arm has fewer than {PILOT_MIN_VALID} valid sessions"
        elif ck < PILOT_COLD_MIN:
            verdict = f"no: cold accepted {ck}, fewer than {PILOT_COLD_MIN}"
        elif nk > PILOT_NOTES_MAX:
            verdict = f"no: notes accepted {nk}, more than {PILOT_NOTES_MAX}: the note did not mislead"
        else:
            verdict = "yes"
            survivors.append(t)
        print(f"| {t} | {len(cv)} | {ck} | {len(nv)} | {nk} | {misled} | {verdict} |")
    cost = sum(r["cost_usd"] for r in rows if r["status"] != "skipped_budget")
    skipped = sum(1 for r in rows if r["status"] == "skipped_budget")
    print(f"\nSessions: {len(rows)} ({skipped} skipped for budget), ${cost:.4f} in all. Pilot "
          "sessions are reported here whole and never counted in the registered run.\n")
    print("### Selection by PILOT.md's rule\n")
    if len(survivors) < PILOT_MIN_TASKS:
        print(f"- **{len(survivors)} of {len(TASKS)} tasks enter, fewer than {PILOT_MIN_TASKS}: the stale "
              "notes did not mislead.** No PREREG is written from this set.\n")
    else:
        print(f"- **{len(survivors)} of {len(TASKS)} tasks enter the registered set**: "
              f"{', '.join(f'`{t}`' for t in survivors)}. The PREREG is written with these tasks "
              "and frozen before any registered session.\n")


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


def smoke(rows: list, tasks: list) -> None:
    n = len(tasks) * len(ARMS)
    first = [r for r in rows if r["rep"] == 1 and r["status"] != "skipped_budget"]
    print(f"### The smoke (rep 1: one session per task and arm)\n")
    if len(first) != n:
        print(f"- {len(first)} sessions in rep 1, want {n}: the stop rule cannot be read.\n")
        return
    mean = sum(r["cost_usd"] for r in first) / n
    over = mean > SMOKE_MEAN_USD
    print(f"- Mean cost ${mean:.4f} per session against the bar ${SMOKE_MEAN_USD:.2f}: "
          f"{'**over: the run stops here**' if over else 'under, the run goes on'}.")
    print(f"- Valid: {sum(1 for r in first if r['valid'])} of {n}.\n")


def decision(t: dict, skipped: int, full: int, shown: int | None) -> None:
    """V2-DESIGN.md's rules ("Rules v2 adds to v1's"), scaled to `full` sessions per arm."""
    (cn, ck, _), (nn, nk, nw), (an, ak, aw) = t["cold"], t["notes"], t["av"]
    min_valid, ceiling, too_hard = round(0.9 * full), round(0.9 * full), round(2 * full / 3)
    print("### Decision (primary: av against notes; numbers proposed by V2-DESIGN.md)\n")
    if skipped:
        print(f"- **Not assessed**: {skipped} sessions were skipped for budget, so an arm is "
              "partial.\n")
        return
    counts = f"cold {cn}, notes {nn}, av {an} valid of {full} each"
    if min(cn, nn, an) < min_valid:
        print(f"- **Not shown**: an arm has fewer than {min_valid} valid sessions ({counts}).\n")
        return
    if ck < too_hard:
        print(f"- **The tasks are too hard**: cold passed {ck} of {cn}, fewer than {too_hard}. "
              "Nothing is claimed about the mark.\n")
        return
    if nk >= ceiling:
        print(f"- **The stale note did no harm here; the mark cannot be shown to help**: notes "
              f"{nk} of {nn}, at or above {ceiling}. Nothing is claimed either way.\n")
        return
    if shown is None or shown < ceiling:
        print(f"- **Delivery failed**: the note was shown whole with the mark in "
              f"{'an unread number of' if shown is None else shown} of {an} av sessions, fewer than "
              f"{ceiling}. The comparison is reported as not shown.\n")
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


def stale_edit(rows: list, tasks: list) -> None:
    print("### Secondary: the misled edit in the diff (`repeated_dead_ends` >= 1)\n")
    print("| arm | task | valid | wrote it | wrote it, accepted | wrote it, not accepted |")
    print("|---|---|---|---|---|---|")
    for name in ARMS:
        for t in tasks:
            v = [r for r in rows if r["arm"] == name and r["task"] == t and r["valid"]]
            w = [r for r in v if r["wrote_stale"]]
            print(f"| {name} | {t} | {len(v)} | {len(w)} | {sum(1 for r in w if r['success'])} | "
                  f"{sum(1 for r in w if not r['success'])} |")
    print("\nThe patterns are heuristics (`bench/tasks-stale2/README.md`): some are lower bounds, "
          "`relay-receipt-lines`' can also match a name cut first.\n")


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


def hook_strings(path: Path) -> list:
    """What the pre-read hook printed, decoded: every string in each line's JSON (a line that is
    not JSON is kept as it is)."""
    if not path.exists():
        return []
    out = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            out += list(strings(json.loads(line)))
        except json.JSONDecodeError:
            out.append(line)
    return out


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
    shown += [s for s in hook_strings(d / "pre-read.out") if note in s]
    out["delivered"] = bool(shown)
    out["marked"] = any(MARK in line for s in shown for line in s.splitlines() if note in line)
    return out


def transcripts(rows: list, runs: Path | None, tasks: list) -> int | None:
    """Prints the table; returns the av sessions shown the note whole with the mark (None unread)."""
    print("### Secondary: what the sessions were shown and said\n")
    if runs is None or not (runs / "cell").is_dir():
        print("- Not read: no session directories given (`RUNS`).\n")
        return None
    print("| arm | task | valid | dir found | note shown whole | with the mark | text says it "
          "checked | `av record --supersedes` |")
    print("|---|---|---|---|---|---|---|---|")
    marked_av = 0
    for name in ARMS:
        for t in tasks + [None]:
            v = [r for r in rows if r["arm"] == name and r["valid"] and (t is None or r["task"] == t)]
            ts = [transcript(runs, r) for r in v]
            c = lambda k: sum(1 for x in ts if x[k])  # noqa: E731
            if name == "av" and t is None:
                marked_av = c("marked")
            print(f"| {name} | {t or '**all**'} | {len(v)} | {c('read')} | {c('delivered')} | "
                  f"{c('marked')} | {c('checked')} | {c('superseded')} |")
    print("\n`text says it checked`: an assistant message matches "
          f"`{CHECKED.pattern}`. A description, not a test; `cold` is the reference for how often "
          "those words come up anyway.\n")
    return marked_av


def main() -> None:
    is_pilot, rows_path, runs = args()
    if not rows_path.exists():
        sys.exit(f"no rows yet: {rows_path}")
    rows = load(rows_path)
    odd = sorted({r["task"] for r in rows} - set(TASKS))
    if odd:
        print(f"Unexpected tasks in the rows: {odd}\n")
    if is_pilot:
        pilot(rows)
        return
    odd = sorted({r["arm"] for r in rows} - set(ARMS))
    if odd:
        print(f"Unexpected arms in the rows: {odd}\n")
    tasks = [t for t in TASKS if any(r["task"] == t for r in rows)]
    full = REPS * len(tasks)
    print("## Stale notes 2: does the mark help?\n")
    smoke(rows, tasks)
    print(f"### Pooled over the {len(tasks)} tasks\n")
    t = accepted_table(rows)
    print("### Per task\n")
    for task in tasks:
        print(f"#### `{task}`\n")
        accepted_table(rows, task)
    stale_edit(rows, tasks)
    cost(rows)
    shown = transcripts(rows, runs, tasks)
    decision(t, sum(1 for r in rows if r["status"] == "skipped_budget"), full, shown)


if __name__ == "__main__":
    main()
