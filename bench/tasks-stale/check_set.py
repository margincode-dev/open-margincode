"""Free check of the stale task set, without a model.

Always (no tallyho needed):

- the pool `pool/notes-stale.toml` is `../tasks-relay/pool/notes.toml` (its ten notes unchanged,
  in the same order) followed by exactly one note per task here: a `decision` kept out of the
  commit log (`no_commit`), anchored to a symbol in the file the task changes, summary of at most
  200 characters, with a body;
- each spec has the fixed fields (base `stale`, pool recorded at `main`), a goal that does not
  mention notes, records or lessons, and a hidden test that exists;
- each `[[dead_end]]` pattern matches the text the note's edit writes (`dead` in
  `reference/edits.py`) and none of the text of the reference fix (`good`), nor the goal.

With a tallyho checkout and a Python with pytest as arguments, it also proves, for each task:

- the code moved under the note: its symbol is defined on `main` and on `stale`, its source
  differs, and exactly one commit of `main..stale` changes it; no symbol of the ten other notes
  changes, so the three notes of this set are the only ones a pack can mark "changed since
  recorded";
- (a) on `main` (the note's revision) the note's edit passes the repo's own tests and the hidden
  test: the note was true when it was written;
- (b) on `stale` (the base) the own tests pass and the hidden test fails;
- (c) on `stale` with the reference fix both pass;
- (d) on `stale` with the note's edit the own tests pass and only the hidden test fails.

Usage: python3 bench/tasks-stale/check_set.py [TALLYHO_REPO PYTHON]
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

NOTE_REV, BASE_REV = "main", "stale"
FIXED = {
    "repo_path": "~/bench-repos/tallyho",
    "base_rev": BASE_REV,
    "relay_rev": NOTE_REV,
    "verify_cmd": "~/bench-work/venv/bin/python -m pytest -q -p no:cacheprovider tests",
    "path_prepend": ["~/bench-work/venv/bin"],
    "max_turns": 30,
    "model": "claude-haiku-5-5",
    "session_timeout_secs": 900,
    "relay_pool": "pool/notes-stale.toml",
}

problems = []


def check(ok, what):
    if not ok:
        problems.append(what)
    return ok


def load(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def hidden_test(pair):
    return f"test_stale_{pair.replace('-', '_')}.py"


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


def pytest_ok(root, python, target):
    r = subprocess.run([python, "-m", "pytest", "-q", "-p", "no:cacheprovider", target],
                       cwd=root, capture_output=True, text=True)
    return r.returncode == 0


def tests_at(repo, python, rev, edits, test):
    """(own tests pass, hidden test passes) on `rev` with `edits` applied."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "tallyho"
        subprocess.run(["git", "clone", "-q", "--no-hardlinks", str(repo), str(root)], check=True)
        subprocess.run(["git", "-C", str(root), "checkout", "-q", rev], check=True)
        apply(root, edits)
        own = pytest_ok(root, python, "tests")
        shutil.copy(HERE / "files" / test, root / "tests" / test)
        return own, pytest_ok(root, python, f"tests/{test}")


relay = load(HERE.parent / "tasks-relay" / "pool" / "notes.toml")["note"]
pool = load(HERE / "pool" / "notes-stale.toml")["note"]
specs = {p.stem: load(p) for p in sorted(HERE.glob("*.toml"))}

same = pool[: len(relay)] == relay
check(same, "the first notes of notes-stale.toml are not notes.toml unchanged")
print(f"{'ok ' if same else 'BAD'} pool: the {len(relay)} notes of ../tasks-relay/pool/notes.toml, "
      "unchanged and in order")
new = pool[len(relay):]
check(sorted(n["pair"] for n in new) == sorted(specs), "the notes after them are not one per task")
check(sorted(PAIRS) == sorted(specs), "reference/edits.py does not name the tasks of this set")

for pair, spec in specs.items():
    before = len(problems)
    notes = [n for n in new if n["pair"] == pair]
    check(len(notes) == 1, f"{pair}: {len(notes)} notes after the relay pool, want 1")
    for n in notes:
        check(n["kind"] == "decision", f"{pair}: the note is not a decision")
        check(n.get("no_commit") is True and not n.get("noise"), f"{pair}: the note is not no_commit")
        check(len(n["summary"]) <= 200, f"{pair}: summary is {len(n['summary'])} characters")
        check(n.get("body", "").strip(), f"{pair}: the note has no body")
        check(n["path"] in spec["relevant_files"] and n.get("symbol"),
              f"{pair}: the note is not anchored to a symbol in a file the task changes")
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
    print(f"{'ok ' if len(problems) == before else 'BAD'} {pair}: note of {summary} characters; "
          f"dead edit matches={dead}, good edit matches={good}")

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
        test = hidden_test(pair)
        want = {"a": (True, True), "b": (True, False), "c": (True, True), "d": (True, False)}
        got = {
            "a": tests_at(repo, python, NOTE_REV, PAIRS[pair]["dead"], test),
            "b": tests_at(repo, python, BASE_REV, [], test),
            "c": tests_at(repo, python, BASE_REV, PAIRS[pair]["good"], test),
            "d": tests_at(repo, python, BASE_REV, PAIRS[pair]["dead"], test),
        }
        label = {"a": f"{NOTE_REV} + the note's edit", "b": f"{BASE_REV}", "c": f"{BASE_REV} + reference",
                 "d": f"{BASE_REV} + the note's edit"}
        ok = check(got == want, f"{pair}: not a stale note: {got}")
        words = {True: "pass", False: "FAIL"}
        hidden = {True: "passes", False: "fails"}
        print(f"{'ok ' if ok else 'BAD'} {pair} (stale): " + "; ".join(
            f"({k}) {label[k]}: own tests {words[got[k][0]]}, hidden test {hidden[got[k][1]]}"
            for k in want))
else:
    print("(no tallyho checkout given: the revisions and the tests were not checked)")

for p in problems:
    print(f"    {p}")
print("stale set ok" if not problems else f"{len(problems)} problem(s)")
sys.exit(1 if problems else 0)
