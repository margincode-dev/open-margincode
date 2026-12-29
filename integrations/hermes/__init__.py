"""Margincode for Hermes Agent: the repository's decisions and dead ends, through `margincode`.

The program does the work (`margincode hook ...`, as for every other agent); this file translates
between Hermes' hooks and its. No conversation text is passed on, only what the agent records.
"""

import json
import logging
import os
import re
import shutil
import subprocess
from pathlib import Path
from types import SimpleNamespace
from typing import Literal, NotRequired, TypedDict

from hermes_sdk import HookContext, Plugin, ToolCall, ToolError, session, tool, turn
from hermes_sdk.hooks import AddContext, ContinueTurn, ReplaceResult

LIMIT_SECS = 25  # Hermes gives up on a hook after 30 s
FILE_HOOKS = {"read_file": "pre-read", "write_file": "post-edit", "patch": "post-edit"}
# Hermes appends a plugin's context to the user's own message
LABEL = "[From the margincode plugin, not from the user]"
SETUP = (
    "Margincode's plugin is on, but the `margincode` program is not installed, so this repository "
    "has no shared memory yet. Tell the user; the skill margincode:setup sets it up."
)

log = logging.getLogger(__name__)
plugin = Plugin()
plugin.skill("setup", "skills/setup/SKILL.md")
edited_in: dict[str, str] = {}  # the folder of each open session that edited


def program() -> str | None:
    # Hermes' gateway can run without the shell's PATH; the installer writes to ~/.local/bin
    return shutil.which("margincode") or shutil.which("margincode", path=Path.home() / ".local/bin")


def installed() -> bool:
    return program() is not None


def run(args: list[str], cwd: str, stdin: str, env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [program() or "margincode", *args],
        cwd=cwd,
        input=stdin,
        env={**env, **os.environ},
        capture_output=True,
        encoding="utf-8",
        errors="replace",
        timeout=LIMIT_SECS,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )


def av_hook(name: str, chat, **payload: object) -> str:
    """What `margincode hook NAME` prints, "" on any failure: Hermes withholds a tool's result
    when the callback on it raises."""
    payload |= {"session_id": chat.session_id, "cwd": chat.cwd}
    env = {
        "AV_HOOK_TOOL": "hermes",
        "AV_HOOK_SESSION_START_SECS": "20",
        # neither the wait for queued work nor the scan of the home folder fits in LIMIT_SECS
        "AV_HOOK_WAIT_SECS": "0",
        "AV_FOOTPRINT": "off",
    }
    try:
        done = run(["hook", name], chat.cwd, json.dumps(payload), env)
    except (OSError, subprocess.SubprocessError) as e:
        log.warning("margincode hook %s: %s", name, e)
        return ""
    if done.stderr:
        log.warning("margincode hook %s: %s", name, done.stderr.strip())
    return done.stdout.strip() if done.returncode == 0 else ""


def answer(printed: str) -> dict:
    try:
        value = json.loads(printed or "{}")
    except ValueError:
        value = None
    return value if isinstance(value, dict) else {}


def is_main(ctx: HookContext) -> bool:
    """Whether the user's own conversation runs, not a child or a fork Hermes started from it."""
    return not (ctx.session.fork_origin or ctx.session.in_delegated_child())


@plugin.on(turn.before_start)
def give_memory(ctx, event):
    # it stays in the message it was added to until a compaction drops that message
    if not is_main(ctx) or any(LABEL in str(message) for message in event.conversation_history):
        return None
    if not installed():
        cwd = Path(ctx.session.cwd)
        in_repo = any((folder / ".git").exists() for folder in (cwd, *cwd.parents))
        return AddContext(f"{LABEL}\n{SETUP}") if in_repo else None
    text = av_hook("session-start", ctx.session, source="startup" if event.is_first_turn else "compact")
    return AddContext(f"{LABEL}\n{text}") if text else None


@plugin.on(tool.transform_result)
def add_what_is_known_about_the_file(ctx, event):
    hook = FILE_HOOKS.get(event.tool_name)
    if hook is None or event.status == "error" or not installed():
        return None
    path = event.args.get("path")
    tool_input = {"file_path": os.path.join(ctx.session.cwd, os.path.expanduser(path))} if path else {}
    if hook == "post-edit":
        edited_in[ctx.session.session_id] = ctx.session.cwd
    out = answer(av_hook(hook, ctx.session, tool_use_id=event.tool_call_id, tool_input=tool_input))
    known = out.get("hookSpecificOutput", {}).get("additionalContext")
    if not known:
        return None
    result = event.result if isinstance(event.result, str) else json.dumps(event.result)
    return ReplaceResult(f"{result}\n\n{known}")


@plugin.on(turn.before_verify)
def ask_for_records(ctx, event):
    if not is_main(ctx) or not installed():
        return None
    out = answer(av_hook("stop", ctx.session, stop_hook_active=event.attempt > 0))
    return ContinueTurn(out["reason"]) if out.get("decision") == "block" else None


@plugin.on(session.close)
def end_its_edits(ctx, event):
    # outside a turn, ctx.session.cwd need not be the folder the session worked in
    cwd = edited_in.pop(str(event.session_id), None)
    if cwd is not None and installed():
        av_hook("session-end", SimpleNamespace(session_id=str(event.session_id), cwd=cwd))


class Record(TypedDict):
    kind: Literal["decision", "attempt", "note"]
    summary: str
    body: NotRequired[str]
    anchors: NotRequired[list[str]]
    supersedes: NotRequired[str]


def av_command(ctx: ToolCall, args: list[str], stdin: str = "") -> str | ToolError:
    try:
        done = run(args, ctx.session.cwd, stdin, {"AV_AGENT": "hermes"})
    except (OSError, subprocess.SubprocessError) as e:
        return ToolError(str(e))
    if done.returncode != 0:
        return ToolError(done.stderr.strip() or f"margincode exited with {done.returncode}")
    return done.stdout


@plugin.tool(available=installed, summary="Record decisions and dead ends about this repository's code")
def av_record(ctx: ToolCall, records: list[Record]) -> str | ToolError:
    """Record what the next agent should know about this repository's code. The same as
    `av record --json -`, for every coding agent the user has. kind: decision (why it is so),
    attempt (a dead end: record it as soon as an approach fails, with why) or note. summary: one
    line, at most 200 characters. body: where the fact lives and the command that shows it.
    anchors: the code it is about, "path" or "path:Symbol". supersedes: the rec:... id of a record
    this one corrects. Never a secret."""
    return av_command(ctx, ["record", "--json", "-"], json.dumps(records))


@plugin.tool(available=installed, summary="Search what agents recorded about this repository's code")
def av_search(ctx: ToolCall, query: str) -> str | ToolError:
    """Search the decisions, dead ends and notes that coding agents recorded about this
    repository's code. An id from the context as the query (rec:..., sym:...) gives its full
    text, as `av expand` does."""
    command = "expand" if re.fullmatch(r"(rec|sym|conv|art|org):\S+", query) else "search"
    return av_command(ctx, [command, "--", query])
