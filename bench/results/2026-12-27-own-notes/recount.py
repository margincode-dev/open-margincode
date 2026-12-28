"""Counts the result again from `*/rows.jsonl`: solved per arm and the exact sign test. No other file is needed."""

import json
from math import comb
from pathlib import Path


def sign_test(up, down):
    n = up + down
    return min(1.0, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2**n)


for model in ("haiku", "sonnet"):
    text = (Path(__file__).parent / model / "rows.jsonl").read_text()
    rows = [r for r in map(json.loads, text.splitlines()) if r["step"] == "test"]
    solved = {(r["task"], r["round"], r["arm"]): r["solved"] for r in rows}
    print(model, {arm: f"{sum(v for k, v in solved.items() if k[2] == arm)}/50" for arm in ("cold", "notes", "av")})
    for other in ("cold", "notes"):
        diff = [v - solved[t, r, other] for (t, r, arm), v in solved.items() if arm == "av"]
        up, down = diff.count(1), diff.count(-1)
        print(f"  av against {other}: {up} solved with av only, {down} with {other} only, p {sign_test(up, down):.4f}")
