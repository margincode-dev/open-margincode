"""Counts the tables of README.md again from rows.jsonl: python3 recount.py"""
import json
from collections import defaultdict
from math import comb
from pathlib import Path
from statistics import median

rows = [json.loads(line) for line in (Path(__file__).parent / "rows.jsonl").open()]
for number in (1, 2, 3):
    # Round 1's control has its two jobs in different functions, so it is not counted here.
    of_round = [r for r in rows if r["round"] == number and r["project"] != "control"]
    good, seconds, total = defaultdict(set), defaultdict(list), defaultdict(int)
    for r in of_round:
        total[r["setup"]] += 1
        seconds[r["setup"]] += r["seconds"]
        if r["good"]:
            good[r["setup"]].add((r["project"], r["start"]))
    ours, plain = good["margincode"], good["worktrees"]
    only_ours, only_plain = len(ours - plain), len(plain - ours)
    n = only_ours + only_plain
    p = min(1, 2 * sum(comb(n, k) for k in range(min(only_ours, only_plain) + 1)) / 2**n)
    print(f"round {number}: Margincode {len(ours)} of {total['margincode']}, worktrees {len(plain)} of {total['worktrees']}, "
          f"only one good {only_ours} to {only_plain}, sign test p = {p:.5f}, "
          f"median seconds {median(seconds['margincode'])} and {median(seconds['worktrees'])}")
