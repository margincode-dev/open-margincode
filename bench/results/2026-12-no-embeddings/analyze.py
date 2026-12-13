"""The K-vs-E table of the no-embeddings cell, from the 16 `first-packs.jsonl` the harness wrote.
Changes nothing but `analysis.md`. Python 3 standard library only.

Reads `<DIR>/<daemon>/<goal>-<lesson>-n<N>/first-packs.jsonl` for daemon K and E, goal original
and reworded, lesson anchored and unanchored, N 0 and 500 (RUN.md writes them there), prints one
row per (goal, lesson, N) with PREREG.md's outcome, and writes the same text to `<DIR>/analysis.md`
(or `--out FILE`).

A lesson is shown in full when the hook pack has it at the summary or full tier, or a pre-read
answer has it: `FirstPack::in_full` in crates/margincode-bench/src/runner.rs. A cell whose rows
say the wrong thing about the daemon (K with a semantic layer, E without one, or not recorded),
or that does not hold the same ten tasks as the others, is reported as invalid and gets no
outcome.

Also printed for every run that wrote rows, invalid or not: how many tasks' task-start and hook
packs are marked degraded (`Standing::degraded`). An E cell whose hook pack is degraded
`semantic` in any task is flagged: that pack got the full-text fallback over the records
(`apply_semantic` in crates/margincode-pack/src/assemble.rs), which K, with no semantic layer,
never gets. A flag changes no outcome.

Usage: python3 analyze.py DIR [--out FILE]
"""

import json
import sys
from pathlib import Path

GOALS = ["original", "reworded"]
LESSONS = ["anchored", "unanchored"]
NOISE = [0, 500]
DAEMONS = {"K": False, "E": True}
TASKS = 10


def median(values):
    """The middle value, the upper of the two middle ones for an even count: runner::median."""
    v = sorted(values)
    return v[len(v) // 2] if v else None


def in_full(r):
    return r["at_hook"].get("tier") in ("summary", "full") or any(p["lesson"] for p in r["pre_read"])


def shown(standing):
    return standing.get("tier") is not None


def degraded(rows):
    """Tasks whose task-start and hook packs are marked degraded, and the hook packs degraded `semantic`."""
    if rows is None:
        return None
    return {
        "start": sum(bool(r["at_start"].get("degraded")) for r in rows),
        "hook": sum(bool(r["at_hook"].get("degraded")) for r in rows),
        "semantic": sum("semantic" in r["at_hook"].get("degraded", []) for r in rows),
    }


def load(path):
    if not path.exists():
        return None
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()]


def cell(rows, semantic):
    """The counts of one first-packs run, or why it cannot be used."""
    if rows is None:
        return {"problem": "not run"}
    seen = {r.get("semantic") for r in rows}
    if seen != {semantic}:
        said = ", ".join(sorted("not recorded" if v is None else ("on" if v else "off") for v in seen))
        return {"problem": f"semantic layer {said}, expected {'on' if semantic else 'off'}"}
    medians = [r["pack_median_ms"] for r in rows if r.get("pack_median_ms") is not None]
    waits = [r["index_wait_ms"] for r in rows if r.get("index_wait_ms") is not None]
    return {
        "tasks": sorted(r["task"] for r in rows),
        "full": sum(in_full(r) for r in rows),
        "start": sum(shown(r["at_start"]) for r in rows),
        "hook": sum(shown(r["at_hook"]) for r in rows),
        "files": sum(r.get("files_named", 0) for r in rows),
        "files_of": sum(r.get("files", 0) for r in rows),
        "ms": median(medians),
        "ms_max": max((m for r in rows for m in r.get("pack_ms", [])), default=None),
        "wait": median(waits),
        "wait_max": max(waits, default=None),
    }


def outcome(k, e):
    """PREREG.md's rule on "lesson shown in full", out of ten, E minus K."""
    d = e["full"] - k["full"]
    if d >= 2:
        return "embeddings matter for notes"
    if d <= -2:
        return "K better by 2+"
    return "no difference"


def ms(v):
    return "-" if v is None else f"{v:.1f}"


def main():
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        sys.exit(__doc__)
    root = Path(args[0])
    out = Path(args[args.index("--out") + 1]) if "--out" in args else root / "analysis.md"
    cells = {}
    degr = {}
    for d, semantic in DAEMONS.items():
        for g in GOALS:
            for l in LESSONS:
                for n in NOISE:
                    path = root / d / f"{g}-{l}-n{n}" / "first-packs.jsonl"
                    rows = load(path)
                    cells[d, g, l, n] = cell(rows, semantic)
                    degr[d, g, l, n] = degraded(rows)
    task_sets = {tuple(c["tasks"]) for c in cells.values() if "tasks" in c}
    common = max(task_sets, key=lambda t: sum(tuple(c.get("tasks", ())) == t for c in cells.values()), default=())
    for c in cells.values():
        if "tasks" in c and (tuple(c["tasks"]) != common or len(c["tasks"]) != TASKS):
            c["problem"] = f"{len(c['tasks'])} tasks, not the same {TASKS} as the other cells"

    lines = [
        "# No embeddings: does the task's own lesson reach its pack? (K = no semantic layer, E = embeddinggemma-2)",
        "",
        f"From `{root}`. Shown in full = the hook pack at the summary or full tier, or a pre-read answer; out of {TASKS} tasks.",
        "Outcome by PREREG.md: E at least 2 more than K = embeddings matter for notes; within 1 = no difference; K at least 2 more = K better by 2+.",
        "Start / hook = tasks whose task-start pack and hook pack show the lesson at any tier (a handle included). Files named = the task's relevant files the hook pack names.",
        "Degraded start / hook = tasks whose task-start pack and hook pack are marked degraded, for every run that wrote rows. "
        "A degraded E pack got the full-text fallback over the records that K never gets (`apply_semantic`, crates/margincode-pack/src/assemble.rs): "
        "an E run whose hook pack is degraded `semantic` in any task is flagged. A flag changes no outcome.",
        "",
        "| goal | lesson | noise | K in full | E in full | E - K | outcome | K start / hook | E start / hook | K files named | E files named | K degraded start / hook | E degraded start / hook | flag | K pack ms (median) | E pack ms (median) | E embedding wait ms (median) |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    tally = {}
    flagged = 0
    for g in GOALS:
        for l in LESSONS:
            for n in NOISE:
                k, e = cells["K", g, l, n], cells["E", g, l, n]
                bad = [f"{d}: {c['problem']}" for d, c in (("K", k), ("E", e)) if "problem" in c]
                if bad:
                    verdict = "no outcome (" + "; ".join(bad) + ")"
                else:
                    verdict = outcome(k, e)
                tally[verdict] = tally.get(verdict, 0) + 1

                def get(c, f, key):
                    return "-" if "problem" in c else f(c, key)

                full = lambda c, _: str(c["full"])
                sh = lambda c, _: f"{c['start']} / {c['hook']}"
                fl = lambda c, _: f"{c['files']}/{c['files_of']}"
                lat = lambda c, key: ms(c[key])
                diff = "-" if bad else f"{e['full'] - k['full']:+d}"
                dk, de = degr["K", g, l, n], degr["E", g, l, n]
                dg = lambda c: "-" if c is None else f"{c['start']} / {c['hook']}"
                flag = f"E hook degraded semantic in {de['semantic']}" if de and de["semantic"] else "-"
                if flag != "-":
                    flagged += 1
                lines.append(
                    f"| {g} | {l} | {n} | {get(k, full, 0)} | {get(e, full, 0)} | {diff} | {verdict} | "
                    f"{get(k, sh, 0)} | {get(e, sh, 0)} | {get(k, fl, 0)} | {get(e, fl, 0)} | "
                    f"{dg(dk)} | {dg(de)} | {flag} | "
                    f"{get(k, lat, 'ms')} | {get(e, lat, 'ms')} | {get(e, lat, 'wait')} |"
                )
    lines.append("")
    lines.append("Cells by outcome: " + "; ".join(f"{v}: {c}" for v, c in sorted(tally.items())) + ".")
    lines.append(f"Cells flagged (an E hook pack degraded `semantic`, so given the full-text fallback): {flagged}.")
    for d in DAEMONS:
        usable = [c for (dd, *_), c in cells.items() if dd == d and "problem" not in c]
        meds = [c["ms"] for c in usable if c["ms"] is not None]
        maxes = [c["ms_max"] for c in usable if c["ms_max"] is not None]
        if meds:
            lines.append(
                f"Daemon {d}: hook pack latency, median of the {len(meds)} cells' medians {median(meds):.1f} ms, "
                f"slowest request {max(maxes):.1f} ms. No pass or fail (PREREG.md)."
            )
        else:
            lines.append(f"Daemon {d}: no usable cell.")
    text = "\n".join(lines) + "\n"
    print(text, end="")
    out.write_text(text)


if __name__ == "__main__":
    main()
