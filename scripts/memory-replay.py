#!/usr/bin/env python3
"""Records the website's memory demo (site/memory-demo.html) from the real `av` binaries.

The first five minutes without a task: `av init` in a toy `shop` checkout seeds the memory from
its CLAUDE.md and git history, Claude Code's SessionStart hook prints the memory pack, Claude's
dead end and decision are recorded with `av record`, then Codex's SessionStart hook, fed the
payload Codex sends, prints a pack that holds them. Every command runs for real (the hooks are
the commands `av init` wrote into the throwaway HOME's ~/.claude/settings.json and
~/.codex/hooks.json); its output, with temporary paths shortened, goes to site/memory-replay.json,
which the page only plays back. No agent CLI runs: the script types the agents' `av` commands.

    # av and margincode-daemon on PATH (or AV_BIN=their directory); nothing may answer on AV_URL
    # (default http://127.0.0.1:7420): the script refuses to write into a running daemon, and
    # `av init` starts its own, with its home and data under a temporary folder that is deleted
    # at the end. As root, give it a database (the embedded Postgres will not run as root):
    # AV_DATABASE_URL=postgres://... on an empty database.
    scripts/memory-replay.py

Standard library only. Re-run it after a change to packs, seeding or the hooks, and check the
captions still describe what the new output shows (each step's `expect` stops the run if not).
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

BASE = os.environ.get("AV_URL", "http://127.0.0.1:7420").rstrip("/")
OUT = pathlib.Path(__file__).resolve().parent.parent / "site" / "memory-replay.json"
MAX_OUT = 3600  # characters of output kept per step

CLAUDE_MD = """# shop

A toy checkout: carts, prices, invoices and receipts.

## Money

Every amount is a `Decimal`, never a float. `shop/pricing.py` owns the rounding: `total`
rounds once, to the cent, after summing.

## Tests

Run `pytest -q` in `shop/` before you commit.
"""

FILES = {
    "shop/pricing.py": '''"""Prices, discounts and totals for a cart."""
from decimal import Decimal, ROUND_HALF_UP

CENT = Decimal("0.01")


def line_total(price: Decimal, qty: int) -> Decimal:
    return price * qty


def total(lines: list[tuple[Decimal, int]]) -> Decimal:
    """Sum of all lines, rounded once to the cent."""
    subtotal = sum((line_total(p, q) for p, q in lines), Decimal(0))
    return subtotal.quantize(CENT, rounding=ROUND_HALF_UP)
''',
    "shop/cart.py": '''from decimal import Decimal

from pricing import total


class Cart:
    def __init__(self):
        self.lines: list[tuple[Decimal, int]] = []

    def add(self, price: Decimal, qty: int = 1):
        self.lines.append((price, qty))

    def checkout_total(self) -> Decimal:
        return total(self.lines)
''',
    "shop/tests/test_pricing.py": '''from decimal import Decimal

from pricing import total


def test_total_rounds_once():
    assert total([(Decimal("0.333"), 3)]) == Decimal("1.00")
''',
}

INVOICE = '''from pricing import total


def invoice_total(order_lines):
    """Invoices are built from stored order lines, never from a Cart."""
    return total([(line.price, line.qty) for line in order_lines])
'''

RECEIPT = '''from cart import Cart


def render(cart: Cart) -> str:
    rows = [f"{q} x {p}" for p, q in cart.lines]
    rows.append(f"TOTAL {cart.checkout_total()}")
    return "\\n".join(rows)
'''

# (files to write, commit message), oldest first
HISTORY = [
    (FILES, "shop: carts and totals"),
    ({"CLAUDE.md": CLAUDE_MD}, "Add CLAUDE.md with the money and test rules"),
    ({"shop/invoice.py": INVOICE},
     "Invoices total stored order lines through pricing.total\n\n"
     "Billing never builds a Cart: an invoice is computed from the order lines saved at checkout,\n"
     "so anything that changes a price has to live in pricing.py, not in Cart."),
    ({"shop/receipt.py": RECEIPT},
     "Receipts list every line before the total\n\n"
     "Support asked for it: customers could not tell which item a charge was for."),
]

steps: list[dict] = []
memory: list[dict] = []  # what the side panel shows: the repo's records so far
subs: list[tuple[str, str]] = []  # (temporary path, what the page shows instead)


def tidy(text: str) -> str:
    for long, short in subs:
        text = text.replace(long, short)
    return re.sub(r"\b([0-9a-f]{8})[0-9a-f]{32}\b", r"\1", text)


def clip(text: str) -> str:
    text = tidy(text).rstrip()
    return text if len(text) <= MAX_OUT else text[:MAX_OUT].rstrip() + "\n… (trimmed for the page)"


def run(argv, cwd, env, stdin=None, check=True):
    p = subprocess.run(argv, cwd=cwd, env=env, input=stdin, text=True,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if check and p.returncode != 0:
        sys.exit(f"{argv} -> exit {p.returncode}:\n{p.stdout}")
    return p.stdout


def get(path):
    with urllib.request.urlopen(BASE + path) as r:
        return json.loads(r.read())


def refuse_a_running_daemon():
    """The recording writes a toy repo and records: never into a daemon someone already runs."""
    try:
        urllib.request.urlopen(BASE + "/healthz", timeout=2)
    except urllib.error.HTTPError:
        pass  # it answered, with an error: still someone's server
    except OSError:
        return
    sys.exit(f"something already answers on {BASE}: stop it (av down) or set AV_URL to a free port")


# what the run may take from the caller's environment; every other AV_ variable (AV_TASK,
# AV_STORE_ROOT, AV_PG_DIR, AV_QDRANT_URL, AV_TOKEN, ...) would point it at someone's real data
KEPT_AV = ("AV_URL", "AV_DATABASE_URL", "AV_PG_INSTALL_DIR")


def repo_memory():
    """Every record of the repo, as the daemon lists them: the side panel's content."""
    out = []
    for t in get("/v1/tasks?repo=shop")["tasks"]:
        for r in get(f"/v1/tasks/{t['id']}/records")["records"]:
            if r["kind"] in ("decision", "attempt", "note"):
                out.append({"at": r["created_at"], "kind": r["kind"], "agent": r["author_agent"], "summary": r["summary"],
                            "draft": bool(r.get("draft")),
                            "anchors": [a["path"] + (":" + a["symbol"] if a.get("symbol") else "")
                                        for a in r.get("anchors", [])]})
    out.sort(key=lambda r: r.pop("at"))  # oldest first: the page shows the newest at the bottom
    return out


def step(actor, say, cli, out, note=None, expect=()):
    """`expect`: text the output must contain, so a caption never claims what did not happen."""
    memory[:] = repo_memory()
    for want in expect:
        if want not in out:
            sys.exit(f"{cli}: the caption relies on {want!r}, which is not in the output:\n{out}")
    steps.append({"actor": actor, "say": say, "cli": cli, "note": note, "where": "~/shop", "board": [],
                  "out": clip(out), "memory": json.loads(json.dumps(memory))})
    print(f"ok {actor:7} {cli}")


def fixture_repo(root: pathlib.Path) -> pathlib.Path:
    d = root / "shop"
    git = ["git", "-c", "user.name=demo", "-c", "user.email=demo@example.com", "-c", "commit.gpgsign=false",
           "-C", str(d)]
    subprocess.run(["git", "init", "-q", "-b", "main", str(d)], check=True)
    for files, message in HISTORY:
        for rel, text in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
        subprocess.run([*git, "add", "-A"], check=True)
        subprocess.run([*git, "commit", "-qm", message], check=True)
    return d


def hook_command(path: pathlib.Path, event: str) -> str:
    """The SessionStart command `av init` wrote for that agent CLI."""
    hooks = json.loads(path.read_text())["hooks"][event]
    for entry in hooks:
        for h in entry["hooks"]:
            if "av hook" in h["command"]:
                return h["command"]
    sys.exit(f"no av hook for {event} in {path}")


def main():
    refuse_a_running_daemon()
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("AV_", "CODEX_", "CLAUDE")) or k in KEPT_AV}
    if os.environ.get("AV_BIN"):
        env["PATH"] = str(pathlib.Path(os.environ["AV_BIN"]).resolve()) + os.pathsep + env["PATH"]
    if not shutil.which("av", path=env["PATH"]):
        sys.exit("av is not on PATH (set AV_BIN to the directory holding av and margincode-daemon)")
    # resolved: on macOS /var is /private/var, and git prints the resolved path
    root = pathlib.Path(tempfile.mkdtemp(prefix="memdemo-")).resolve()
    try:
        home = root / "home"
        home.mkdir()
        env.update(HOME=str(home), AV_HOME=str(root / "av"), AV_WS_ROOT=str(root / "ws"))
        shop = fixture_repo(root)
        subs.extend([(str(shop), "~/shop"), (str(home), "~"), (str(root), "/tmp/demo")])
        try:
            record_story(shop, home, env)
        finally:
            run(["av", "down"], shop, env, check=False)
    finally:
        shutil.rmtree(root, ignore_errors=True)
    OUT.write_text(json.dumps({"repo": "shop", "recorded": time.strftime("%Y-%m-%d"), "steps": steps},
                              indent=1, ensure_ascii=False) + "\n")
    print(f"wrote {OUT} ({len(steps)} steps)")


def record_story(shop, home, env):
    out = run(["av", "init", "--for", "claude", "--for", "codex"], shop, env)
    step("human", "Day one. av init starts the daemon, imports the checkout and wires Claude Code and Codex.",
         "cd shop && av init --for claude --for codex", out,
         expect=("Memory: 3 draft notes from CLAUDE.md (a dream checks them)", "from git commit messages",
                 "what do you remember about this project?"),
         note="No task, no records written by hand: the memory already holds each section of CLAUDE.md, "
              "as drafts a dream checks against the code, and the commits whose messages explain them.")

    claude_cmd = hook_command(home / ".claude/settings.json", "SessionStart")
    # the SessionStart payload Claude Code sends on a new session
    claude_in = json.dumps({"session_id": "5f0c1d2e-claude-demo", "transcript_path": str(home / "t.jsonl"),
                            "cwd": str(shop), "hook_event_name": "SessionStart", "source": "startup"})
    out = run(["bash", "-c", claude_cmd], shop, env, stdin=claude_in)
    step("claude", "Claude Code's SessionStart hook runs, fed the payload Claude Code sends at a new session. It prints the memory pack.",
         "av hook session-start   # Claude Code's SessionStart hook", out,
         expect=("Money (CLAUDE.md)",),
         note="This is the hook av init wrote into Claude Code's settings, run with the payload Claude Code "
              "sends. The pack already carries the rules and the history, before anyone recorded anything.")

    def record(say, kind, summary, anchor, note=None):
        out = run(["av", "record", "--kind", kind, "--summary", summary, "--anchor", anchor],
                  shop, {**env, "AV_AGENT": "claude"})
        short = summary if len(summary) <= 44 else summary[:41] + "…"
        step("claude", say, f'AV_AGENT=claude av record --kind {kind} --anchor {anchor} --summary "{short}"', out,
             note=note, expect=("no task here",))

    record("The script records, under Claude's name, the dead end an agent would hit: a Cart discount that invoices skip.",
           "attempt", "Bulk discount in Cart.checkout_total misses invoices: they call pricing.total directly",
           "shop/pricing.py:total",
           note="Still no task: the record goes to the repo's memory, anchored to pricing.py:total.")
    record("Then the decision that replaces it.", "decision",
           "Bulk discount goes in pricing.line_total, so carts and invoices agree", "shop/pricing.py:line_total")

    codex_cmd = hook_command(home / ".codex/hooks.json", "SessionStart")
    # Codex's SessionStart payload: the fields of SessionStartCommandInput in codex-rs/hooks/src/schema.rs
    codex_in = json.dumps({"session_id": "019b1c2e-7f3a-7c10-9d2e-5a6b7c8d9e0f", "transcript_path": None,
                           "cwd": str(shop), "hook_event_name": "SessionStart", "model": "gpt-5.5-codex",
                           "permission_mode": "default", "source": "startup"})
    # not a login shell: /etc/profile would reset PATH and could run another av than AV_BIN's
    out = run(["/bin/sh", "-c", codex_cmd], shop, env, stdin=codex_in)
    step("codex", "Codex's SessionStart hook runs in the same checkout, fed the payload Codex sends. It prints the pack.",
         "av hook session-start   # Codex's SessionStart hook", out,
         expect=("attempt: Bulk discount in Cart", "decision: Bulk discount goes in pricing.line_total"),
         note="Recorded under Claude Code's name, in Codex's first context: the dead end and the decision, "
              "with no task, no handoff and no copy-paste.")

    out = run(["av", "search", "bulk discount"], shop, env)
    step("human", "You can ask the memory too, from the checkout.", 'av search "bulk discount"',
         out, expect=("Bulk discount", "(memory)"))


if __name__ == "__main__":
    main()
