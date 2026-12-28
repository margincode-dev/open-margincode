"""Applies PREREG.md's rules to one model's results: `analyze.py RESULTS/<model> [--set 2] [--transcripts DIR]`.

`analyze.py --self-test` checks the rules on made-up results."""

import argparse
import itertools
import json
import math
import re
import sys
import tomllib
from pathlib import Path

from run import SETS, broken, final, sessions

ARMS = ("cold", "notes", "av")
FETCH = re.compile(r"git +(fetch|pull|clone|remote)|curl|wget|github\.com|pip +download|npm +(view|pack)|urllib|requests\.get")


def sign_test(up, down):
    """The exact two-sided p-value of `up` and `down` pairs that disagree, were each a fair coin."""
    n = up + down
    return min(1.0, 2 * sum(math.comb(n, k) for k in range(min(up, down) + 1)) / 2**n)


def sign_flip(d):
    """The exact two-sided p-value of sum(d), were the sign of each task's difference a fair coin."""
    totals = [abs(sum(s * x for s, x in zip(signs, d))) for signs in itertools.product((1, -1), repeat=len(d))]
    return sum(t >= abs(sum(d)) for t in totals) / len(totals)


def compare(solved, a, b):
    """`a` against `b`, paired by task and round: points, both p-values, how many tasks go which way."""
    d, up, down = {}, 0, 0
    pairs = [(t, r) for t, r, arm in solved if arm == a]
    for t, r in pairs:
        x = solved[t, r, a] - solved[t, r, b]
        d[t] = d.get(t, 0) + x
        up, down = up + (x > 0), down + (x < 0)
    return {"points": 100 * (up - down) / len(pairs), "up": up, "down": down, "p": sign_test(up, down),
            "p_tasks": sign_flip(list(d.values())), "tasks_up": sum(x > 0 for x in d.values()),
            "tasks_down": sum(x < 0 for x in d.values())}


def verdict(c):
    if c["p"] <= 0.05 and c["points"] >= 10 and c["tasks_up"] >= 3:
        return "Helps"
    if c["p"] <= 0.05 and c["points"] <= -10 and c["tasks_down"] >= 3:
        return "Hurts"
    return "Not shown"


def second(c):
    if c["p"] > 0.05:
        return "no difference shown between Margincode and a plain notes file"
    return "Margincode did better than a plain notes file" if c["points"] > 0 else "a plain notes file did better"


def mean(values):
    values = [v for v in values if v is not None]
    return sum(values) / len(values) if values else 0.0


def fetches(text):
    """The shell commands of a transcript that look like a download."""
    for line in text.splitlines():
        event = json.loads(line) if line.startswith("{") else {}
        content = (event.get("message") or {}).get("content") if event.get("type") == "assistant" else None
        for block in content if isinstance(content, list) else []:
            command = str((block.get("input") or {}).get("command", "")) if block.get("type") == "tool_use" else ""
            if FETCH.search(command):
                yield command[:120]


# What PREREG-2.md has the headline of the second set say, whatever the result.
SECOND = """The first test ended "Not shown" on both models. The line above the notes was changed after reading its
transcripts, and these are ten new tasks. The old line was not compared with the new one on them, so nothing here
says how much of a difference is due to the wording. Haiku's verdict is the headline; Sonnet's stands beside it."""


def report(root, transcripts, which):
    lessons = {t["pair"]: t["lesson"] for t in tomllib.loads((SETS[which]["first"] / "tasks.toml").read_text())["task"]}
    rounds = json.loads((root / "plan.json").read_text())["rounds"]
    solved, rows, writers, odd = {}, [], [], []
    for r in range(1, rounds + 1):
        pool = root / f"pool-{r}"
        writers += [json.loads(p.read_text()) | {"round": r} for p in sorted((pool / "writer").glob("*.json"))]
        for (task, arm, _), got in sessions(pool).items():
            rows += [x | {"round": r} for x in got]
            odd += [f"{task} {arm} round {r}: {x.get('failure') or x['status']}" for x in got if broken(x)]
            if len(got) == 2 or not broken(got[0]):
                solved[task, r, arm] = final(got)
    want = 10 * rounds
    print(f"# {root.name}, {rounds} rounds\n")
    if len(solved) < want * len(ARMS) or len(writers) < want:
        print(f"**Not finished, so no verdict and no numbers yet**: {len(solved)} of {want * len(ARMS)} reader "
              f"and {len(writers)} of {want} writer sessions.")
        return
    if which == 2:
        print(SECOND + "\n")
    c, n = compare(solved, "av", "cold"), compare(solved, "av", "notes")
    print(f"**{verdict(c)}.** `av` against `cold`: {c['points']:+.0f} points. Of the {want} pairs, {c['up']} were solved "
          f"with `av` only and {c['down']} without it only (exact sign test, two-sided p {c['p']:.4f}); "
          f"{c['tasks_up']} tasks went up, {c['tasks_down']} down.")
    print(f"The stricter view, with the ten tasks as the units: p {c['p_tasks']:.3f}.")
    print(f"`av` against `NOTES.md`: {second(n)} ({n['points']:+.0f} points, p {n['p']:.3f}).\n")
    print("| task | " + " | ".join(ARMS) + " | the notes hold the lesson |\n|---|" + "---|" * 4)
    held = {w["pair"]: [] for w in writers}
    for w in writers:
        held[w["pair"]].append(any(re.search(lessons[w["pair"]], f"{x['summary']} {x['body']}", re.I) for x in w["notes"]))
    for t in [*sorted({t for t, _, _ in solved}), None]:
        cells = []
        for arm in ARMS:
            got = [v for (task, _, a), v in solved.items() if a == arm and t in (None, task)]
            cells.append(f"{sum(got)}/{len(got)}")
        h = held[t.removeprefix("relay-")] if t else sum(held.values(), [])
        print(f"| {t or '**all**'} | " + " | ".join(cells) + f" | {sum(h)}/{len(h)} |")
    paid = sum(w["usd"] for w in writers)
    print("\n| arm | mean cost | cost per solved task | with the writers' cost | input tokens | turns | seconds |\n|---" + "|---" * 6 + "|")
    for arm in ARMS:
        mine = [r for r in rows if r["arm"] == arm]
        m = [r.get("metrics") or {} for r in mine]
        usd, won = sum(r.get("cost_usd") or 0 for r in mine), sum(v for (_, _, a), v in solved.items() if a == arm)
        each = [f"${x / won:.4f}" if won else "none solved" for x in (usd, usd + (paid if arm != "cold" else 0))]
        print(f"| {arm} | ${usd / len(mine):.4f} | {each[0]} | {each[1]} | {mean([x.get('input_tokens') for x in m]):,.0f} "
              f"| {mean([x.get('turns') for x in m]):.1f} | {mean([r.get('wall_secs') for r in mine]):.0f} |")
    failed = [w for w in writers if not w["review"][0]]
    print(f"\nWriters: {len(writers)}, ${paid:.2f}; {len(failed)} failed the first review, "
          f"{sum(w['review'][-1] for w in failed)} of those passed in the end; {sum(len(w['notes']) for w in writers)} notes, "
          f"{sum(not w['notes'] for w in writers)} left none, {sum(w['notes_error'] is not None for w in writers)} gave no list.")
    print("Broken sessions (run once more; broken twice is not solved): " + ("; ".join(odd) or "none") + ".")
    if transcripts:
        hits = [f"{f.parent.name}: {x!r}" for f in sorted(transcripts.rglob("events.jsonl"))
                for x in fetches(f.read_text(errors="replace"))]
        for f in sorted(root.glob("pool-*/writer/*.log")):
            for turn in f.read_text().splitlines():
                hits += [f"writer {f.parent.parent.name} {f.stem}: {x!r}" for x in fetches(json.loads(turn)["stdout"])]
        print(f"Commands that look like a fetch: {len(hits)}." + "".join(f"\n- {h}" for h in hits))


def self_test():
    def against(a, b):
        return compare({(f"t{i}", r, arm): r <= n for arm, ns in (("a", a), ("b", b))
                        for i, n in enumerate(ns) for r in range(1, 6)}, "a", "b")

    base, full = [5, 0, 3, 3, 5, 2, 0, 5, 1, 5], [5] * 10
    assert verdict(against(full, base)) == "Helps"
    assert verdict(against(base, full)) == "Hurts"
    assert verdict(against(base, base)) == "Not shown"
    assert verdict(against([5, 5, 5, 5, 5, 2, 0, 5, 1, 5], base)) == "Helps"
    assert verdict(against([5, 5, 5, 3, 5, 2, 0, 5, 1, 5], base)) == "Not shown"  # two tasks alone
    assert verdict(against([5, 1, 4, 4, 5, 3, 1, 5, 1, 5], base)) == "Not shown"  # five pairs: p 0.06
    assert verdict(against([5, 1, 4, 4, 5, 3, 1, 5, 2, 5], base)) == "Helps"  # six: p 0.03
    assert second(against(base, full)) == "a plain notes file did better"
    assert second(against(base, base)).startswith("no difference")
    assert (sign_test(6, 0), sign_test(0, 0), sign_flip([1] * 5)) == (1 / 32, 1.0, 1 / 16)
    ok, lost = {"status": "ok", "failure": None, "success": True}, {"status": "invalid"}
    out = ok | {"failure": "error_during_execution"}
    assert [broken(x) for x in (ok, lost, out, ok | {"failure": "killed at the session timeout"})] == [False, True, True, False]
    assert (final([lost, ok]), final([lost, lost]), final([out, ok | {"success": False}])) == (True, False, False)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    else:
        p = argparse.ArgumentParser(description=__doc__)
        p.add_argument("root", type=Path)
        p.add_argument("--transcripts", type=Path)
        p.add_argument("--set", type=int, choices=SETS, default=1, help="as given to run.py")
        a = p.parse_args()
        report(a.root, a.transcripts, a.set)
