"""Runs the own-notes test (PREREG.md; with --set 2 test 2 of PREREG-2.md): a writer agent works on ten first tasks and leaves its own
notes, then fresh agents do the ten relay tasks with no notes (`cold`), with those notes in a
NOTES.md (`notes`), and with those notes in Margincode (`av`).

  run.py smoke  one pair, one round: does everything work, and what does a session cost?
  run.py gate   60 (set 2: 40) throwaway sessions: are the tasks hard enough, and can good notes help, for this model?
  run.py main   the test itself: rounds of ten writers and 30 readers, as many as the money allows

then `analyze.py OUT/<model>`. smoke and gate come first: main refuses to start without them.

Every finished session in --out is kept, so the same command goes on after an interruption. Run as root;
the agents run as --agent-user, which cannot read the review tests or the results.

Money: nothing starts once what was spent under --out, whatever the model or step, plus that
session's cap would pass --stop-usd. Every writer turn is in costs.jsonl, every reader session in
its rows.jsonl. A session cut off before it told its cost counts as its cap. With --local (a model on this machine)
nothing costs money and there is no stop.
"""

import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import time
import tomllib
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
RELAY = HERE.parent / "tasks-relay"
# The first test's tasks (PREREG.md) and the second's (PREREG-2.md, test 2): the first tasks and the relay
# tasks, the pair `smoke` tries, the gate (sessions per task and arm, the most `cold` may solve, how many more our
# own notes must), and the room `rounds` leaves for a writer and a reader dearer than those seen.
SETS = {1: {"first": HERE / "first", "relay": RELAY, "smoke": "customer-region", "gate": (3, 24, 3), "room": (1.5, 1.3)},
        2: {"first": HERE / "set-2/first", "relay": HERE / "set-2/relay", "smoke": "web-config", "gate": (2, 16, 2), "room": (1.2, 1.2)}}
TOOLS = "Read,Edit,Write,MultiEdit,Glob,Grep,LS,Bash"
REVIEW_ROUNDS = 2
FINISHED = ("success", "error_max_turns", "error_max_budget_usd", "timeout")  # the model's own doing
MODEL_ENV = ("ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY", "ANTHROPIC_DEFAULT_HAIKU_MODEL",
             "ANTHROPIC_SMALL_FAST_MODEL", "CLAUDE_CODE_SUBAGENT_MODEL", "DISABLE_AUTOUPDATER",
             "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "SSL_CERT_FILE", "NODE_EXTRA_CA_CERTS")

REVIEW = """A reviewer ran their own tests on your change, and they do not pass. Their output:

{output}

Fix the change. The reviewer's tests are not in your working copy."""

ASK = """Your work on this is over. Another agent will work on this code next, on something else, and \
will see neither this conversation nor your change. Leave it what it should know: the decisions \
and dead ends of this session that it could not see from the code alone. If there are none, leave none.

Answer with JSON only, a list of 0 to 3 objects:
[{"kind": "decision" or "attempt" (a dead end) or "note",
  "path": the file it is about, "symbol": the class or function it is about, or null,
  "summary": at most 200 characters, "body": where the fact lives and how to check it}]"""


def sh(*args, **kw):
    return subprocess.run([str(a) for a in args], check=True, **kw)


def as_agent(args, cmd, cwd, home, timeout, key=False):
    """Runs `cmd` as the agent user with a home of its own; its output, or None on a timeout.

    The environment goes by `env`, never on a command line, where any user could read a key."""
    keep = ["PATH", "LANG"] + (list(MODEL_ENV) if key else [])
    env = {k: os.environ[k] for k in keep if k in os.environ}
    env |= {"HOME": str(home), "CLAUDE_CONFIG_DIR": f"{home}/claude", "TMPDIR": str(home), "PYTHONDONTWRITEBYTECODE": "1"}
    full = ["timeout", "-k", "10", str(timeout), "runuser", "-u", args.agent_user, "--", *cmd]
    run = subprocess.run(full, cwd=cwd, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
    return None if run.returncode in (124, 137) else run


def book(args, what, usd):
    """What `what` cost, in costs.jsonl. Later lines replace earlier ones, so a session is booked at its
    cap before it starts, and stays there if this program is killed."""
    with (args.out / "costs.jsonl").open("a") as f:
        f.write(json.dumps({"what": what, "usd": usd}) + "\n")


def spent(args):
    """Dollars spent under --out so far: the writers' turns and the readers' rows."""
    turns, total = {}, 0.0
    if (args.out / "costs.jsonl").exists():
        for line in (args.out / "costs.jsonl").read_text().splitlines():
            t = json.loads(line)
            turns[t["what"]] = t["usd"]
    total += sum(turns.values())
    for rows in args.out.rglob("rows.jsonl"):
        for line in rows.read_text().splitlines():
            row = json.loads(line)
            if row["status"] != "skipped_budget":
                total += max(row.get("cost_usd") or 0, row.get("claude_cost_usd") or args.session_cap)
    return total


def left(args):
    """What may still be spent; stops the run when not even one session fits."""
    rest = args.stop_usd - spent(args)
    if rest < args.session_cap:
        raise SystemExit(f"stopped: ${spent(args):.2f} spent, and one more session could pass ${args.stop_usd:.2f}")
    return rest


def claude(args, prompt, ws, home, log, session, resume=True):
    """One turn of the writer: its result event, {"subtype": "timeout"}, or {} when there was none."""
    cmd = ["claude", "-p", prompt, "--output-format", "json", "--model", args.model, "--max-turns", "30",
           "--permission-mode", "acceptEdits", "--allowedTools", TOOLS, "--setting-sources", "project",
           "--strict-mcp-config"]
    turn = f"{log.parent.parent.parent.name} {log.parent.parent.name} {log.stem} {time.time_ns()}"
    if not args.local:
        left(args)
        book(args, turn, args.session_cap)
        cmd += ["--max-budget-usd", str(args.session_cap)]
    run = as_agent(args, cmd + ["--resume" if resume else "--session-id", session], ws, home, args.session_timeout, key=True)
    text = run.stdout if run else ""
    with log.open("a") as f:
        f.write(json.dumps({"prompt": prompt, "stdout": text, "stderr": run.stderr if run else "timeout"}) + "\n")
    if run is None:
        return {"subtype": "timeout"}
    try:
        result = json.loads(text)
    except ValueError:
        return {}
    if not args.local and result.get("total_cost_usd"):
        book(args, session, result["total_cost_usd"])  # a resumed session reports its cost from the start
        book(args, turn, 0)
    return result


def review(args, pair, ws, home):
    """The review tests on the writer's tree: (passed, the end of pytest's output)."""
    test = f"test_first_{pair.replace('-', '_')}.py"
    dest = ws / "tests" / test
    dest.unlink(missing_ok=True)
    shutil.copy(args.tasks["first"] / "files" / test, dest)
    dest.chmod(0o644)
    cmd = [str(args.python), "-m", "pytest", "-q", "-p", "no:cacheprovider", "tests"]
    run = as_agent(args, cmd, ws, home, 120)
    dest.unlink()
    out = run.stdout if run else "the tests did not finish"
    return bool(run and run.returncode == 0), "\n".join(out.splitlines()[-60:])


def parse_notes(text, ws):
    """The writer's notes as pool notes: (notes, what was wrong with the answer or None)."""
    found = re.search(r"\[.*\]", text or "", re.S)
    try:
        raw = json.loads(found.group(0))
    except (AttributeError, ValueError):
        return [], "not a JSON list"
    notes = []
    for n in raw[:3]:
        if not isinstance(n, dict) or not str(n.get("summary") or "").strip():
            continue
        summary, body = " ".join(str(n["summary"]).split()), str(n.get("body") or "").strip()
        if len(summary) > 200:  # as `av record` does: the rest goes to the body
            body = f"...{summary[199:]}\n{body}".strip()
            summary = summary[:199] + "…"
        path = str(n.get("path") or "").removeprefix("./").removeprefix(f"{ws}/")
        # A file only the writer's own change has is no anchor in the reader's tree.
        known = subprocess.run(["git", "-c", f"safe.directory={ws}", "cat-file", "-e", f"HEAD:{path}"],
                               cwd=ws, capture_output=True).returncode == 0
        note = {"kind": n["kind"] if n.get("kind") in ("decision", "attempt", "note") else "note",
                "path": path if path and known else "", "summary": summary, "body": body}
        symbol = str(n.get("symbol") or "").removesuffix("()")
        base = subprocess.run(["git", "-c", f"safe.directory={ws}", "show", f"HEAD:{path}"], cwd=ws,
                              capture_output=True, text=True).stdout if note["path"] else ""
        if symbol and re.search(rf"(def|class)\s+{re.escape(symbol.split('.')[-1])}\b", base):
            note["symbol"] = symbol
        notes.append(note)
    return notes, None


def tidy(args):
    """Nothing of one session is left for the next: its processes and its files in shared places."""
    subprocess.run(["pkill", "-9", "-u", args.agent_user])
    sh("find", "/tmp", "/var/tmp", "/dev/shm", "-user", args.agent_user, "-delete")


def writer_session(args, task, pool_dir):
    """One writer on one first task: its outcome, or None when the model never answered."""
    pair = task["pair"]
    log = pool_dir / "writer" / f"{pair}.log"
    top = args.work / "writer" / pool_dir.parent.name / pool_dir.name / pair
    shutil.rmtree(top, ignore_errors=True)
    home, ws = top / "home", top / "tallyho"
    home.mkdir(parents=True)
    sh("git", "clone", "-q", "--no-hardlinks", "--single-branch", "--branch", "main", args.repo, ws)
    sh("git", "-C", ws, "remote", "remove", "origin")
    sh("chown", "-R", f"{args.agent_user}:", top)
    start, rounds, before = time.time(), [], spent(args)
    session, prompt = str(uuid.uuid4()), task["goal"]
    while len(rounds) <= REVIEW_ROUNDS and not (rounds and rounds[-1]):
        result = claude(args, prompt, ws, home, log, session, resume=bool(rounds))
        if result.get("subtype") not in FINISHED:
            return None
        passed, output = review(args, pair, ws, home)
        rounds.append(passed)
        prompt = REVIEW.format(output=output)
    for prompt in (ASK, "That was not a JSON list. Answer again with the JSON list only."):
        result = claude(args, prompt, ws, home, log, session)
        if result.get("subtype") not in FINISHED:
            return None
        notes, wrong = parse_notes(result.get("result"), ws)
        if wrong is None:
            break
    tidy(args)
    shutil.rmtree(top)
    return {"pair": pair, "review": rounds, "notes": notes, "notes_error": wrong,
            "usd": round(spent(args) - before, 6), "seconds": round(time.time() - start)}


def write_notes(args, task, pool_dir):
    """The notes of one first task, in `<pool>/writer/<pair>.json`. A model that does not answer is
    tried once more and then stops the run: a missing answer is no writer who left no notes."""
    done = pool_dir / "writer" / f"{task['pair']}.json"
    if done.exists():
        return
    done.parent.mkdir(parents=True, exist_ok=True)
    out = writer_session(args, task, pool_dir) or writer_session(args, task, pool_dir)
    if out is None:
        raise SystemExit(f"the model gave no answer to {task['pair']} twice; see {done.with_suffix('.log')}")
    done.write_text(json.dumps(out, indent=1))
    print(f"  writer {out['pair']}: review {out['review']}, {len(out['notes'])} notes, "
          f"{out['seconds']} s, ${out['usd']:.3f}", flush=True)


def make_set(args, out, pairs, notes):
    """The relay tasks of `pairs` with `notes` (pair, note) as their pool, as a task set of its own."""
    shutil.rmtree(out, ignore_errors=True)
    (out / "pool").mkdir(parents=True)
    shutil.copytree(args.tasks["relay"] / "files", out / "files")
    if args.set == 1:
        shutil.copytree(HERE / "relay-files", out / "files", dirs_exist_ok=True)

    def q(text):
        return json.dumps(text).replace("\x7f", "\\u007f")

    text = "" if notes else "note = []\n"
    for pair, n in notes:
        text += f"[[note]]\npair = {q(pair)}\nno_commit = true\n"
        text += "".join(f"{k} = {q(n[k])}\n" for k in ("kind", "path", "symbol", "summary", "body") if k in n)
    (out / "pool" / "notes.toml").write_text(text)
    for pair in pairs:
        spec = (args.tasks["relay"] / f"{pair}.toml").read_text()
        spec = re.sub(r'(?m)^relay_pair = .*\n', "", spec)
        spec = re.sub(r'(?m)^model = .*$', lambda _: f"model = {q(args.model)}", spec)
        spec = re.sub(r'(?m)^session_timeout_secs = .*$', f"session_timeout_secs = {args.session_timeout}", spec)
        tomllib.loads(spec)
        (out / f"{pair}.toml").write_text(spec)


def readers(args, step_dir, pairs, arms, reps):
    """Every reader session of a step. Each launch gets a results directory of its own, because the
    harness names its repositories after it. A broken session is run once more, in any arm."""
    want = [(f"relay-{p}", a, r) for r in range(1, reps + 1) for p in pairs for a in arms]
    launches = len(list((step_dir / "rows").glob("*/meta.json")))
    while True:
        rows = sessions(step_dir)
        todo = {}
        for task, arm, rep in want:
            got = rows.get((task, arm, rep), [])
            if not any(not broken(r) for r in got) and len(got) < 2:
                todo.setdefault((rep, task), []).append(arm)
        if not todo:
            return
        rep = min(r for r, _ in todo)
        missing = {t: tuple(a) for (r, t), a in todo.items() if r == rep}
        which = max(set(missing.values()), key=len)
        only = [t for t, a in missing.items() if a == which]
        launches += 1
        name = f"{step_dir.parent.name}-{step_dir.name}-r{rep}-n{launches}-{int(time.time())}"
        cmd = ["margincode-bench", "run", step_dir / "tasks", "--only", ",".join(only), "--arms", ",".join(which),
               "--jit-hooks", "--reps", 1, "--seed", args.seed + rep, "--av-url", args.av_url, "--allow-no-semantic",
               "--agent-user", args.agent_user, "--work-root", args.work, "--import-dir", args.work / "src",
               "--import-mount", args.work / "src", "--av-ws-root", args.av_ws_root,
               "--out", step_dir / "rows" / name, "--confirm"]
        if args.local:
            cmd += ["--price-per-mtok", "0,0,0,0", "--session-cap-usd", 1, "--budget-usd", 1000]
        else:
            cap = round(left(args), 4)
            cmd += ["--session-cap-usd", args.session_cap, "--budget-usd", cap, "--hard-cap-usd", cap]
        tidy(args)
        for run in (args.work / "runs").glob("*"):  # a killed run leaves its directory open to the agent user
            run.chmod(0o700)
        if not args.local:
            book(args, name, args.session_cap)  # sessions run one at a time
        sh(*cmd, *(["--av-rev", args.av_rev] if args.av_rev else []))
        book(args, name, 0)
        save(args)


def broken(row):
    """A session that says nothing about the model: the API failed, the hooks never fired, the tests
    could not run. Running out of time, turns or its cap is the model's own result."""
    return row["status"] == "invalid" or not (row.get("failure") or "killed").startswith("killed")


def sessions(step_dir):
    """`(task, arm, rep)` to its rows, oldest first. The rep is the launch's: each one runs one."""
    rows = {}
    for path in sorted((step_dir / "rows").glob("*/rows.jsonl"), key=lambda p: int(p.parent.name.rsplit("-", 1)[1])):
        rep = int(re.search(r"-r(\d+)-n\d+-\d+$", path.parent.name).group(1))
        for line in path.read_text().splitlines():
            row = json.loads(line)
            if row["status"] != "skipped_budget":
                rows.setdefault((row["task"], row["arm"], rep), []).append(row)
    return rows


def save(args):
    """A copy of the results where they outlive the machine (Google Drive), if one was given."""
    if args.save_to:
        args.save_to.mkdir(parents=True, exist_ok=True)
        sh("cp", "-r", f"{args.out}/.", args.save_to)
        runs = args.work / "runs"
        if runs.exists():
            sh("tar", "-czf", args.save_to / f"transcripts-{socket.gethostname()}.tar.gz", "--exclude=ws", "--exclude=home", "-C", runs, ".")


def final(rows):
    """What a cell's rows count as: solved or not. Broken twice is not solved, in every arm."""
    good = [r for r in rows if not broken(r)]
    return bool(good and good[-1]["success"])


def gate(args, here, pairs):
    ours = tomllib.loads((args.tasks["relay"] / "pool" / "notes.toml").read_text())["note"]
    make_set(args, here / "gate" / "tasks", pairs, [(n["pair"], n) for n in ours])
    args.seed = 100
    reps, most, more = args.tasks["gate"]
    readers(args, here / "gate", pairs, ["cold", "notes"], reps)
    solved = {k: final(v) for k, v in sessions(here / "gate").items()}
    cold = sum(v for (_, a, _), v in solved.items() if a == "cold")
    ours = sum(v for (_, a, _), v in solved.items() if a == "notes")
    hard = len({t for (t, a, _), v in solved.items() if a == "cold" and not v})
    word = "go"
    if cold > most or hard < 3:
        word = "too easy: these tasks cannot show help for this model"
    elif ours - cold < more:
        word = "no headroom: even the notes we wrote do not help this model"
    (here / "gate" / "gate.json").write_text(json.dumps(
        {"cold": cold, "our_notes": ours, "of": reps * len(pairs), "tasks_cold_failed": hard, "verdict": word}, indent=1))
    print(f"gate: cold {cold}/{reps * len(pairs)}, with our own notes {ours}/{reps * len(pairs)}, {hard} tasks failed cold at least once: {word}")


def rounds(args, here):
    """How many rounds the test has: fixed before its first session, from what sessions really cost."""
    plan = here / "plan.json"
    if plan.exists():
        return json.loads(plan.read_text())["rounds"]
    try:
        verdict = json.loads((here / "gate" / "gate.json").read_text())["verdict"]
        writer = json.loads((here / "smoke" / "writer" / f"{args.tasks['smoke']}.json").read_text())
    except FileNotFoundError as e:
        raise SystemExit(f"run smoke and gate first ({e.filename} is missing)") from None
    if verdict != "go":
        raise SystemExit(f"the gate said: {verdict}. The test does not run.")
    # A round is ten writers and 30 readers.
    w, x = args.tasks["room"]
    seen, n = [r for v in sessions(here / "gate").values() for r in v], args.rounds
    usd = 10 * writer["usd"] * w + 30 * sum(r["cost_usd"] for r in seen) / len(seen) * x
    hours = (10 * writer["seconds"] * w + 30 * sum(r["wall_secs"] for r in seen) / len(seen) * x) / 3600
    if not args.local:
        n = min(n, int((left(args) - args.session_cap) / usd))
    if args.hours:
        n = min(n, int(args.hours / hours))
    said = f"a round takes at most about {hours:.1f} hours" + ("" if args.local else f" and ${usd:.2f}")
    if n < 3:
        raise SystemExit(f"{said}: fewer than 3 rounds fit, so the test does not start")
    plan.write_text(json.dumps({"rounds": n, "usd_a_round": round(usd, 2), "hours_a_round": round(hours, 2)}))
    print(f"{n} rounds; {said}", flush=True)
    return n


def play(args, here, name, first):
    """One round: the writers, then the readers with their notes."""
    pool = here / name
    print(f"{here.name} {name}: the writers", flush=True)
    for task in first:
        write_notes(args, task, pool)
    save(args)
    got = [json.loads((pool / "writer" / f"{t['pair']}.json").read_text()) for t in first]
    make_set(args, pool / "tasks", [t["pair"] for t in first], [(g["pair"], n) for g in got for n in g["notes"]])
    print(f"{here.name} {name}: the readers", flush=True)
    readers(args, pool, [t["pair"] for t in first], ["cold", "notes", "av"], 1)
    print(f"{here.name} {name}: done" + ("" if args.local else f", ${spent(args):.2f} spent in all"), flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("step", choices=["smoke", "gate", "main"])
    p.add_argument("--model", required=True)
    p.add_argument("--set", type=int, choices=SETS, default=1, help="1: the first test's tasks, 2: the ten new ones")
    p.add_argument("--out", type=Path, required=True, help="one directory for every model and step: the stop counts it all")
    p.add_argument("--save-to", type=Path)
    p.add_argument("--stop-usd", type=float, default=40.0)
    p.add_argument("--session-cap", type=float, default=0.25, help="dollars one session may cost at most")
    p.add_argument("--local", action="store_true", help="the model runs on this machine and costs nothing")
    p.add_argument("--work", type=Path, default=Path("/srv/bench-work"))
    p.add_argument("--repo", type=Path, default=Path.home() / "bench-repos/tallyho")
    p.add_argument("--python", type=Path, default=Path.home() / "bench-work/venv/bin/python")
    p.add_argument("--av-url", default="http://127.0.0.1:7430")
    p.add_argument("--av-ws-root", type=Path, default=Path("/srv/bench-work/ws"))
    p.add_argument("--av-rev")
    p.add_argument("--agent-user", default="benchagent")
    p.add_argument("--rounds", type=int, default=5)
    p.add_argument("--hours", type=float, help="how long `main` may take; fewer rounds when five do not fit")
    p.add_argument("--session-timeout", type=int, default=1200)
    args = p.parse_args()
    args.tasks = SETS[args.set]
    args.out.mkdir(parents=True, exist_ok=True, mode=0o700)
    here = args.out / re.sub(r"[^A-Za-z0-9]", "", args.model)
    here.mkdir(exist_ok=True)
    first = tomllib.loads((args.tasks["first"] / "tasks.toml").read_text())["task"]
    args.seed = 0
    try:
        if args.step == "smoke":
            play(args, here, "smoke", [t for t in first if t["pair"] == args.tasks["smoke"]])
        elif args.step == "gate":
            gate(args, here, [t["pair"] for t in first])
        else:
            for r in range(1, rounds(args, here) + 1):
                args.seed = r
                play(args, here, f"pool-{r}", first)
    finally:
        save(args)


if __name__ == "__main__":
    main()
