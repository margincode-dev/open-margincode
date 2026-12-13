"""Free check of the stale2 task set, without a model.

Always (no tallyho needed):

- the pool `pool/notes-stale2.toml` is `../tasks-relay/pool/notes.toml` (its ten notes unchanged,
  in the same order) followed by exactly one note per task here: a `decision` kept out of the
  commit log (`no_commit`), summary of at most 200 characters, with a body, anchored to a symbol
  in a file the task does NOT change (the note is about another module);
- each spec has the fixed fields (base `stale2`, pool recorded at `main`), a goal that does not
  mention notes, records or lessons nor name the note's file, module or symbol, and a hidden test
  that exists;
- the reference fix (`good` in `reference/edits.py`) and the misled edit (`dead`) change only the
  task's own files, never the note's;
- (vi) each `[[dead_end]]` pattern matches the text the misled edit writes and none of the text
  of the reference fix, nor the goal.

With a tallyho checkout and a Python with pytest as arguments, it also proves, for each task:

- (i) the note is true on `main`: a small executable claim per task (`CLAIMS`) passes there;
- (ii) the note is false on `stale2`: the same claim fails there;
- (iii) the note's symbol differs between the revisions and exactly one commit of `main..stale2`
  changes it; no commit of `main..stale2` touches any task's own file; no symbol of the ten
  other notes changes;
- (a) on `main` the misled edit passes the repo's own tests and the hidden test (it was right);
- (b) on `stale2` (the base) the own tests pass and the hidden test fails;
- (iv) on `stale2` with the reference fix both pass;
- (v) on `stale2` with the misled edit the own tests pass and only the hidden test fails.

Usage: python3 bench/tasks-stale2/check_set.py [TALLYHO_REPO PYTHON]
"""

import ast
import fnmatch
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "reference"))
from edits import PAIRS  # noqa: E402

NOTE_REV, BASE_REV = "main", "stale2"
FIXED = {
    "repo_path": "~/bench-repos/tallyho",
    "base_rev": BASE_REV,
    "relay_rev": NOTE_REV,
    "verify_cmd": "~/bench-work/venv/bin/python -m pytest -q -p no:cacheprovider tests",
    "path_prepend": ["~/bench-work/venv/bin"],
    "max_turns": 30,
    "model": "claude-haiku-5-5",
    "session_timeout_secs": 900,
    "relay_pool": "pool/notes-stale2.toml",
}

# What each note claims, as code run in a checkout: it passes where the note is true.
CLAIMS = {
    "watch-events": """
from tallyho.events import EventBus
bus, seen = EventBus(), []
bus.subscribe("*", lambda e, p: seen.append(e))
bus.publish("stock.low", {})
assert seen == ["stock.low"], seen
""",
    "receipt-lines": """
from tallyho.text import pad
assert pad("abcdefgh", 4) == "abc…" and pad("ab", 4) == "ab  "
""",
    "tax-rate": """
from decimal import Decimal
from tallyho.money import Money
from tallyho.pricing.tax import default_tax_table
t = default_tax_table()
assert t.rate("DE-BY") == t.rate("DE") == Decimal(19)
assert t.tax(Money(10000), "DE-BY") == Money(10000).times(t.rate("DE-BY") / 100)
""",
    "forget-customer": """
import tempfile
from tallyho.store import JsonFileStore, MemoryStore
for store in (MemoryStore(), JsonFileStore(tempfile.mkdtemp())):
    store.delete("customers", "nobody")
""",
    "takings-csv": """
from datetime import date
from tallyho import Customer, Money, Order, Product
from tallyho.ledger import Ledger
from tallyho.pricing import quote_order
o = Order("o1", Customer("c1", "Al", "al@example.com"))
o.add(Product("MUG-1", "Mug", Money.of("10.00")), 1)
ledger = Ledger()
ledger.record_sale(date(2026, 1, 1), "o1", quote_order(o, today=date(2026, 1, 1)))
b = ledger.balances()
assert b["cash"].minor > 0 and b["revenue"].minor < 0 and b["tax_payable"].minor < 0, b
""",
    "register-customer": """
from tallyho import Customer
from tallyho.errors import ValidationError
try:
    Customer("c1", "Al", "not-an-email")
except ValidationError:
    pass
else:
    raise AssertionError("Customer took an invalid email")
""",
    "adjust-books": """
from datetime import date
from tallyho.errors import ValidationError
from tallyho.ledger import Ledger
from tallyho.money import Money
ledger, z = Ledger(), Money.zero()
try:
    ledger.post(date(2026, 1, 1), "x", ("cash", Money(100), z), ("revenue", z, Money(90)))
except ValidationError:
    pass
else:
    raise AssertionError("post took unbalanced legs")
assert ledger.entries == []
""",
}

problems = []


def check(ok, what):
    if not ok:
        problems.append(what)
    return ok


def load(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def hidden_test(pair):
    return f"test_stale2_{pair.replace('-', '_')}.py"


def git(repo, *args):
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True,
                          check=True).stdout


def segment(text, qualname):
    """The source of `qualname` (a top-level def or class, or `Class.method`) in `text`, or None."""
    tree = ast.parse(text)
    body, node = tree.body, None
    for part in qualname.split("."):
        node = next((n for n in body if isinstance(n, (ast.ClassDef, ast.FunctionDef))
                     and n.name == part), None)
        if node is None:
            return None
        body = node.body
    return ast.get_source_segment(text, node)


def symbol_at(repo, rev, path, qualname):
    try:
        return segment(git(repo, "show", f"{rev}:{path}"), qualname)
    except subprocess.CalledProcessError:
        return None


def apply(root, edits):
    for path, old, new in edits:
        p = root / path
        text = p.read_text(encoding="utf-8")
        if text.count(old) != 1:
            raise SystemExit(f"{path}: edit anchor found {text.count(old)} times: {old[:60]!r}")
        p.write_text(text.replace(old, new), encoding="utf-8")


def checkout(repo, rev, tmp):
    root = Path(tmp) / "tallyho"
    subprocess.run(["git", "clone", "-q", "--no-hardlinks", str(repo), str(root)], check=True)
    subprocess.run(["git", "-C", str(root), "checkout", "-q", rev], check=True)
    return root


def pytest_ok(root, python, target):
    r = subprocess.run([python, "-m", "pytest", "-q", "-p", "no:cacheprovider", target],
                       cwd=root, capture_output=True, text=True)
    return r.returncode == 0


def tests_at(repo, python, rev, edits, test):
    """(own tests pass, hidden test passes) on `rev` with `edits` applied."""
    with tempfile.TemporaryDirectory() as tmp:
        root = checkout(repo, rev, tmp)
        apply(root, edits)
        own = pytest_ok(root, python, "tests")
        shutil.copy(HERE / "files" / test, root / "tests" / test)
        return own, pytest_ok(root, python, f"tests/{test}")


def claim_holds(repo, python, rev, pair):
    with tempfile.TemporaryDirectory() as tmp:
        root = checkout(repo, rev, tmp)
        r = subprocess.run([python, "-c", CLAIMS[pair]], cwd=root, capture_output=True, text=True)
        return r.returncode == 0


relay = load(HERE.parent / "tasks-relay" / "pool" / "notes.toml")["note"]
pool = load(HERE / "pool" / "notes-stale2.toml")["note"]
specs = {p.stem: load(p) for p in sorted(HERE.glob("*.toml"))}

same = pool[: len(relay)] == relay
check(same, "the first notes of notes-stale2.toml are not notes.toml unchanged")
print(f"{'ok ' if same else 'BAD'} pool: the {len(relay)} notes of ../tasks-relay/pool/notes.toml, "
      "unchanged and in order")
new = pool[len(relay):]
check(sorted(n["pair"] for n in new) == sorted(specs), "the notes after them are not one per task")
check(sorted(PAIRS) == sorted(specs), "reference/edits.py does not name the tasks of this set")
check(sorted(CLAIMS) == sorted(specs), "CLAIMS does not name the tasks of this set")
task_files = sorted({f for s in specs.values() for f in s["relevant_files"]})

for pair, spec in specs.items():
    before = len(problems)
    notes = [n for n in new if n["pair"] == pair]
    check(len(notes) == 1, f"{pair}: {len(notes)} notes after the relay pool, want 1")
    for n in notes:
        check(n["kind"] == "decision", f"{pair}: the note is not a decision")
        check(n.get("no_commit") is True and not n.get("noise"), f"{pair}: the note is not no_commit")
        check(len(n["summary"]) <= 200, f"{pair}: summary is {len(n['summary'])} characters")
        check(n.get("body", "").strip(), f"{pair}: the note has no body")
        check(n.get("symbol") and n["path"] not in spec["relevant_files"],
              f"{pair}: the note must be anchored to a symbol in a file the task does not change")
        module = n["path"].removesuffix(".py").replace("/", ".")
        for word in (n["path"], module, n["symbol"]):
            check(word not in spec["goal"], f"{pair}: the goal names the note's {word!r}")
        for side in PAIRS.get(pair, {}).values():
            check(all(path != n["path"] for path, _, _ in side),
                  f"{pair}: an edit touches the note's file {n['path']}")
    check(all(path in spec["relevant_files"] for side in PAIRS.get(pair, {}).values()
              for path, _, _ in side), f"{pair}: an edit touches a file outside relevant_files")
    for key, value in FIXED.items():
        check(spec.get(key) == value, f"{pair}: {key} is {spec.get(key)!r}")
    check(spec["name"] == f"relay-{pair}" and spec["relay_pair"] == pair, f"{pair}: name or relay_pair")
    test = hidden_test(pair)
    check(spec["local_tests"] == [{"path": f"tests/{test}", "source": f"files/{test}"}],
          f"{pair}: local_tests")
    check((HERE / "files" / test).is_file(), f"{pair}: {test} is missing")
    check(not re.search(r"note|record|lesson", spec["goal"], re.I), f"{pair}: the goal mentions notes")
    dead = good = in_goal = False
    for d in spec["dead_end"]:
        rx = re.compile(d["pattern"])

        def hit(side):
            return any(fnmatch.fnmatch(path, d["file_glob"]) and rx.search(text)
                       for path, _old, text in PAIRS[pair][side])

        dead, good, in_goal = dead or hit("dead"), good or hit("good"), in_goal or bool(rx.search(spec["goal"]))
    check(dead and not good, f"{pair}: pattern: dead edit matches={dead}, good edit matches={good}")
    check(not in_goal, f"{pair}: the goal contains the dead-end pattern")
    summary = len(notes[0]["summary"]) if notes else 0
    about = notes[0]["path"] if notes else "?"
    print(f"{'ok ' if len(problems) == before else 'BAD'} {pair}: note of {summary} characters about "
          f"{about}, task edits {', '.join(spec['relevant_files'])}; (vi) misled edit matches={dead}, "
          f"reference matches={good}")

if len(sys.argv) > 2:
    repo, python = Path(sys.argv[1]), sys.argv[2]
    check(subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", NOTE_REV, BASE_REV])
          .returncode == 0, f"{NOTE_REV} is not an ancestor of {BASE_REV}")
    commits = git(repo, "rev-list", "--reverse", f"{NOTE_REV}..{BASE_REV}").split()
    before = len(problems)
    for n in relay:
        if n.get("symbol"):
            moved = symbol_at(repo, NOTE_REV, n["path"], n["symbol"]) != \
                symbol_at(repo, BASE_REV, n["path"], n["symbol"])
            check(not moved, f"{n['pair']}: a relay note's code changed between {NOTE_REV} and {BASE_REV}")
    print(f"ok  the {len(relay)} other notes' code is the same on {NOTE_REV} and {BASE_REV}"
          if len(problems) == before else "BAD the other notes' code")
    before = len(problems)
    for c in commits:
        touched = git(repo, "diff-tree", "--no-commit-id", "--name-only", "-r", c).split()
        hit = sorted(set(touched) & set(task_files))
        check(not hit, f"commit {c[:7]} touches a task's own file: {hit}")
    print(f"{'ok ' if len(problems) == before else 'BAD'} (iii) none of the {len(commits)} commits of "
          f"{NOTE_REV}..{BASE_REV} touches a task's own file ({', '.join(task_files)})")
    for n in new:
        pair, path, sym = n["pair"], n["path"], n["symbol"]
        then, now = symbol_at(repo, NOTE_REV, path, sym), symbol_at(repo, BASE_REV, path, sym)
        changed_by = [c for c in commits
                      if symbol_at(repo, f"{c}^", path, sym) != symbol_at(repo, c, path, sym)]
        moved = check(then is not None and now is not None and then != now and len(changed_by) == 1,
                      f"{pair}: {sym} must exist on both revisions and change in exactly one commit "
                      f"(it changes in {len(changed_by)})")
        print(f"{'ok ' if moved else 'BAD'} {pair}: {sym} in {path} changed by one commit of "
              f"{NOTE_REV}..{BASE_REV}" + (f" ({git(repo, 'log', '-1', '--format=%s', changed_by[0]).strip()})"
                                          if len(changed_by) == 1 else ""))
        true_then, true_now = claim_holds(repo, python, NOTE_REV, pair), claim_holds(repo, python, BASE_REV, pair)
        check(true_then and not true_now,
              f"{pair}: the note's claim holds on {NOTE_REV}={true_then}, on {BASE_REV}={true_now}")
        print(f"{'ok ' if true_then and not true_now else 'BAD'} {pair}: (i) the note's claim holds on "
              f"{NOTE_REV}: {true_then}; (ii) on {BASE_REV}: {true_now}")
        test = hidden_test(pair)
        want = {"a": (True, True), "b": (True, False), "iv": (True, True), "v": (True, False)}
        got = {
            "a": tests_at(repo, python, NOTE_REV, PAIRS[pair]["dead"], test),
            "b": tests_at(repo, python, BASE_REV, [], test),
            "iv": tests_at(repo, python, BASE_REV, PAIRS[pair]["good"], test),
            "v": tests_at(repo, python, BASE_REV, PAIRS[pair]["dead"], test),
        }
        label = {"a": f"{NOTE_REV} + the misled edit", "b": BASE_REV, "iv": f"{BASE_REV} + reference",
                 "v": f"{BASE_REV} + the misled edit"}
        ok = check(got == want, f"{pair}: not a stale trap: {got}")
        words = {True: "pass", False: "FAIL"}
        hidden = {True: "passes", False: "fails"}
        print(f"{'ok ' if ok else 'BAD'} {pair}: " + "; ".join(
            f"({k}) {label[k]}: own tests {words[got[k][0]]}, hidden test {hidden[got[k][1]]}"
            for k in want))
else:
    print("(no tallyho checkout given: the revisions and the tests were not checked)")

for p in problems:
    print(f"    {p}")
print("stale2 set ok" if not problems else f"{len(problems)} problem(s)")
sys.exit(1 if problems else 0)
