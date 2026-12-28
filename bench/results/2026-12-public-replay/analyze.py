"""The registered numbers of the public replay (PREREG.md), from `replay --out` directories.
Changes nothing.

`replay-report` gives one row per results directory and pairs directories that ran the same task
file. This adds what it does not: each model pooled over its directories (Haiku and the local
model run two task files), cost per passed task, the paired comparison summed over the task
files two models share, a table per repository, and PREREG.md's rules (a) to (c) applied.

A session counts as replay-report counts it (`margincode_bench::replay`): only `ok` rows are the
model's results; `failed`, `invalid` and `skipped` (not run) are shown beside them and left out
of every rate and mean; total cost holds every row. A pass is `check_passed` with
`changed_any`. Written before any session.

Usage: python3 -I analyze.py DIR [DIR ...]
"""

import itertools
import json
import math
import sys
from pathlib import Path

MIN_VALID = 20
CEILING = 0.90
FLOOR = 0.10
MIN_PAIRED = 10
ALPHA = 0.05
STATUSES = ["ok", "failed", "invalid", "skipped"]


def wilson(passed, n):
    """95% Wilson interval, the formula of `margincode_bench::stats::wilson_interval`."""
    if n == 0:
        return None
    z = 1.959963984540054
    p = passed / n
    denom = 1 + z * z / n
    center = (p + z * z / (2 * n)) / denom
    margin = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    lo = 0.0 if passed == 0 else max(0.0, center - margin)
    hi = 1.0 if passed == n else min(1.0, center + margin)
    return lo, hi


def sign_test(b, c):
    """Exact two-sided binomial test of b against c discordant tasks (McNemar's exact test)."""
    n = b + c
    if n == 0:
        return 1.0
    tail = sum(math.comb(n, i) for i in range(min(b, c) + 1)) / 2**n
    return min(1.0, 2 * tail)


def load(d):
    d = Path(d)
    meta = json.loads((d / "replay-meta.json").read_text())
    rows = [json.loads(l) for l in (d / "replay.jsonl").read_text().splitlines() if l.strip()]
    for r in rows:
        r.setdefault("status", "ok")
    return {"dir": d.name, "meta": meta, "rows": rows}


def passed(r):
    if r["status"] != "ok" or r.get("check_passed") is None:
        return None
    return bool(r["check_passed"] and r.get("changed_any"))


def mean(values):
    v = [x for x in values if x is not None]
    return sum(v) / len(v) if v else None


def pct(v):
    return "n/a" if v is None else f"{v * 100:.0f}%"


def usd(v):
    return "n/a" if v is None else f"${v:.3f}"


def frac(v):
    return "n/a" if v is None else f"{v:.2f}"


def repo_of(task):
    return task.rsplit("-", 1)[0]


def model_summary(runs):
    rows = [r for run in runs for r in run["rows"]]
    ok = [r for r in rows if r["status"] == "ok"]
    checks = [p for p in map(passed, ok) if p is not None]
    n_pass = sum(checks)
    total = sum(r.get("cost_usd", 0.0) for r in rows)
    count = {s: sum(r["status"] == s for r in rows) for s in STATUSES}
    shown = count["ok"] >= MIN_VALID
    return {
        "rows": len(rows),
        "count": count,
        "passed": n_pass,
        "checked": len(checks),
        "rate": n_pass / len(checks) if checks else None,
        "interval": wilson(n_pass, len(checks)),
        "shown": shown,
        "recall": mean(r.get("recall") for r in ok),
        "precision": mean(r.get("precision") for r in ok),
        "mean_cost": mean(r.get("cost_usd", 0.0) for r in ok),
        "total_cost": total,
        "cost_per_pass": total / n_pass if n_pass else None,
    }


def paired(runs_a, runs_b):
    """Tasks both models ran (`ok`, checked) in directories with the same task file and check."""
    both = only_a = only_b = neither = 0
    for ra, rb in itertools.product(runs_a, runs_b):
        ma, mb = ra["meta"], rb["meta"]
        if ma["tasks_sha256"] != mb["tasks_sha256"] or not ma.get("check") or ma["check"] != mb["check"]:
            continue
        by_task = {r["task"]: passed(r) for r in rb["rows"]}
        for r in ra["rows"]:
            x, y = passed(r), by_task.get(r["task"])
            if x is None or y is None:
                continue
            both += x and y
            only_a += x and not y
            only_b += y and not x
            neither += not x and not y
    return both, only_a, only_b, neither


def main(dirs):
    runs = [load(d) for d in dirs]
    models = {}
    for run in runs:
        models.setdefault(run["meta"]["model"], []).append(run)
    out = []
    w = out.append

    w("## Per results directory (the counts replay-report shows)\n")
    w("| directory | label | model | task file | valid | failed | invalid | not run | passed / checked |")
    w("|---|---|---|---|---|---|---|---|---|")
    for run in runs:
        rows = run["rows"]
        checks = [p for p in map(passed, rows) if p is not None]
        c = {s: sum(r["status"] == s for r in rows) for s in STATUSES}
        m = run["meta"]
        w(f"| {run['dir']} | {m['label']} | {m['model']} | {m['tasks_sha256'][:12]} | {c['ok']} | "
          f"{c['failed']} | {c['invalid']} | {c['skipped']} | {sum(checks)} / {len(checks)} |")

    summary = {m: model_summary(rs) for m, rs in models.items()}
    w("\n## Primary: check passed with a change, per model\n")
    w("| model | sessions | valid | failed | invalid | not run | passed / checked | share | 95% interval |")
    w("|---|---|---|---|---|---|---|---|---|")
    for m, s in summary.items():
        c = s["count"]
        if s["shown"]:
            lo_hi = s["interval"]
            share = pct(s["rate"])
            interval = "n/a" if lo_hi is None else f"{pct(lo_hi[0])} to {pct(lo_hi[1])}"
        else:
            share, interval = f"not shown (under {MIN_VALID} valid)", "-"
        w(f"| {m} | {s['rows']} | {c['ok']} | {c['failed']} | {c['invalid']} | {c['skipped']} | "
          f"{s['passed']} / {s['checked']} | {share} | {interval} |")

    shown = {m: s for m, s in summary.items() if s["shown"] and s["rate"] is not None}
    if len(shown) < 2:
        verdict = "no ranking: fewer than two models shown"
    elif all(s["rate"] >= CEILING for s in shown.values()):
        verdict = f"cannot discriminate: every model shown passes {pct(CEILING)} or more"
    elif all(s["rate"] <= FLOOR for s in shown.values()):
        verdict = f"cannot discriminate: every model shown passes {pct(FLOOR)} or less"
    else:
        verdict = "the tasks discriminate; rankings only as the paired comparisons below say"
    w(f"\nRule (a), ceiling and floor: **{verdict}**.")

    w("\n## Paired comparisons (rule (c): same task file, same check, tasks both ran)\n")
    w("| A | B | tasks | both | only A | only B | neither | p (exact) | reading |")
    w("|---|---|---|---|---|---|---|---|---|")
    for a, b in itertools.combinations(models, 2):
        both, only_a, only_b, neither = paired(models[a], models[b])
        n = both + only_a + only_b + neither
        if n == 0:
            w(f"| {a} | {b} | 0 | - | - | - | - | - | not compared: no shared task file and check |")
            continue
        p = sign_test(only_a, only_b)
        if not (summary[a]["shown"] and summary[b]["shown"]):
            reading = "not compared: a model is not shown"
        elif not verdict.startswith("the tasks discriminate"):
            reading = "no ranking (rule (a))"
        elif n < MIN_PAIRED:
            reading = f"inconclusive: under {MIN_PAIRED} paired tasks"
        elif p < ALPHA:
            reading = f"{a if only_a > only_b else b} ranks above"
        else:
            reading = "no difference shown"
        w(f"| {a} | {b} | {n} | {both} | {only_a} | {only_b} | {neither} | {p:.3f} | {reading} |")

    w("\n## Secondary, per model (valid sessions; total cost holds every session)\n")
    w("| model | mean recall | mean precision | mean cost | total cost | cost per passed task |")
    w("|---|---|---|---|---|---|")
    for m, s in summary.items():
        w(f"| {m} | {frac(s['recall'])} | {frac(s['precision'])} | {usd(s['mean_cost'])} | "
          f"{usd(s['total_cost'])} | {usd(s['cost_per_pass'])} |")

    repos = sorted({repo_of(r["task"]) for run in runs for r in run["rows"]})
    w("\n## Per repository, passed / checked (descriptive, no rule)\n")
    w("| model | " + " | ".join(repos) + " |")
    w("|---|" + "---|" * len(repos))
    for m, rs in models.items():
        cells = []
        for repo in repos:
            checks = [p for run in rs for r in run["rows"] if repo_of(r["task"]) == repo
                      for p in [passed(r)] if p is not None]
            cells.append(f"{sum(checks)} / {len(checks)}")
        w(f"| {m} | " + " | ".join(cells) + " |")
    print("\n".join(out))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
