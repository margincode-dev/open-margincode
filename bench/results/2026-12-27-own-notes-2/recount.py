"""Counts the result again from `*/rows.jsonl`: solved per arm the exact sign test, and the test with the tasks as the units. No other file is needed."""

import json
from itertools import product
from math import comb
from pathlib import Path


def sign_test(up, down):
    n = up + down
    return min(1.0, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2**n)


def task_test(diffs):
    """The share of all ways to flip the tasks' signs that give a sum at least as far from 0."""
    sums = [abs(sum(d * s for d, s in zip(diffs, signs))) for signs in product((1, -1), repeat=len(diffs))]
    return sum(s >= abs(sum(diffs)) for s in sums) / len(sums)


for model in ("haiku", "sonnet"):
    text = (Path(__file__).parent / model / "rows.jsonl").read_text()
    rows = [r for r in map(json.loads, text.splitlines()) if r["step"] == "test"]
    solved = {(r["task"], r["round"], r["arm"]): r["solved"] for r in rows}
    print(model, {arm: f"{sum(v for k, v in solved.items() if k[2] == arm)}/{len(solved) // 3}" for arm in ("cold", "notes", "av")})
    for other in ("cold", "notes"):
        diff = [v - solved[t, r, other] for (t, r, arm), v in solved.items() if arm == "av"]
        up, down = diff.count(1), diff.count(-1)
        per_task = {}
        for t, r, arm in solved:
            if arm == "av":
                per_task[t] = per_task.get(t, 0) + solved[t, r, "av"] - solved[t, r, other]
        print(f"  av against {other}: {up} solved with av only, {down} with {other} only, p {sign_test(up, down):.6f}; "
              f"tasks p {task_test(list(per_task.values())):.3f}")
