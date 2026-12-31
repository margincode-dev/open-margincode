# Cursor Agent (CLI and editor)

`av init --for cursor` (in the git repository to add) writes the `av` MCP server into
`~/.cursor/mcp.json` and four hooks into `~/.cursor/hooks.json`, keeping the rest of each file.
When a file was there before av, the first `av init` that changes it keeps it as `*.bak`; a later
run leaves the `.bak` alone, so it stays the file as it was before av. A file av made from nothing
(or one that already holds av's entries) gets no `.bak`, since there is no earlier version to keep.
The Cursor editor reads the same files, so it gets the server and the hooks too.
With `--cursor-project`, the hooks also go into the repository's `.cursor/hooks.json` (see
[Project hooks](#project-hooks)).

```json
{
  "mcpServers": {
    "av": {
      "url": "http://localhost:7420/mcp",
      "headers": {
        "X-Av-Agent": "cursor",
        "Authorization": "Bearer <the token>"
      }
    }
  }
}
```

MCP over streamable HTTP (`url`). The file holds the token (`av login`'s, or `AV_TOKEN`) and is then
readable by its owner only; without a token that line is left out. Cursor also expands
`${env:NAME}` in headers, but opened from the desktop it does not see what a shell exports. `X-Av-Agent` names it `cursor` for routing
(`av agent set cursor --best … --can … --cost N`).

Checked against `cursor-agent` 2026.10.22 on 2026-10-31:
- `cursor-agent mcp list` shows `av: ready`; `cursor-agent mcp list-tools av` lists the 26 tools.
- The server's instructions reach the model verbatim (as the `av` namespace's instructions), so it
  knows how to work a task, take its next job (`start_task` with no title or goal) and review,
  with no setup.
- A headless run (`-p`) needs the server approved: `cursor-agent mcp enable av` once, or
  `--approve-mcps` per run.

## The plugin

[`plugin/`](plugin/) is a Cursor plugin, listed by `.cursor-plugin/marketplace.json` at the
repository's root. It holds one skill, `setup`, which installs `av` and runs
`av init --for cursor`. It has no MCP server or hooks of its own: beside the ones `av init` writes,
each tool would be listed twice. To try it from a clone, copy the folder to
`~/.cursor/plugins/local/margincode`. Both manifests were checked on 2026-12-31 against the schemas in
`cursor/plugins`, and the skill's commands were run on Linux with av 0.0.18; the plugin was **not
run in Cursor**.

## Hooks

Checked against Cursor's hooks documentation on 2026-12-12 (cursor.com/docs/hooks, which now
redirects to docs.grok.com/build/agents-window/hooks, and cursor.com/docs/reference/third-party-hooks),
**not run in a real Cursor session**. `av uninstall --for cursor` takes them out of
`~/.cursor/hooks.json` again; the repository's copy only with `--cursor-project` (see
[Project hooks](#project-hooks)).

```json
{
  "version": 1,
  "hooks": {
    "sessionStart": [
      { "command": "command -v av >/dev/null 2>&1 && AV_AGENT='cursor' av hook session-start; exit 0", "timeout": 65 }
    ],
    "postToolUse": [
      { "command": "command -v av >/dev/null 2>&1 && AV_AGENT='cursor' av hook post-edit; exit 0", "timeout": 30, "matcher": "Write|Delete" }
    ],
    "stop": [
      { "command": "command -v av >/dev/null 2>&1 && AV_AGENT='cursor' av hook stop; exit 0", "timeout": 660 }
    ],
    "sessionEnd": [
      { "command": "command -v av >/dev/null 2>&1 && AV_AGENT='cursor' av hook session-end; exit 0", "timeout": 3 }
    ]
  }
}
```

| `av hook` | Cursor event | What the agent gets |
|---|---|---|
| `session-start` | `sessionStart` | the start pack as `additional_context`, which Cursor adds to the conversation's initial system context; a fresh pack session per conversation |
| `post-edit` | `postToolUse`, matcher `Write\|Delete` | a checkpoint of the task; notices about other tasks changing the same files as `additional_context`, which Cursor injects after the tool result |
| `stop` | `stop` | the stop check as `followup_message`, which Cursor submits as the next user message: once per session it asks for the records of changes no record explains, then, when av has work that fits, hands it the next task. Stops with `status` `aborted` or `error` are left alone, and a follow-up's own stop (`loop_count` above 0) is not asked again for records |
| `session-end` | `sessionEnd` | nothing: it tells `av` that the conversation ended, so that the next one is not told of its edits as another agent's. Cursor may send it only when the window closes |
| `pre-read` | **not available in Cursor** | other tasks' records about a file when it is opened. `beforeReadFile` names the file but may only allow or deny; `preToolUse` may only allow, deny or rewrite the input; `postToolUse` passes text to the agent, but Cursor documents no `tool_input` fields for `Read`. No event both names the file read and gives text to the agent, so av installs none. The agent can still ask for them with the `why` and `get_context` MCP tools |

What av relies on, from that documentation:
- The user file is `~/.cursor/hooks.json`, a project's is `<project>/.cursor/hooks.json` (read
  from the workspace root only); hooks from both run. av writes the user file, and the project
  file only with `--cursor-project`. `version` must be `1`; `hooks` maps event names to lists of flat
  definitions (`command`, `type`, `timeout` in seconds, `matcher`, `failClosed`, `loop_limit`).
  Other keys and other tools' hooks are kept.
- Every payload has `conversation_id`, `generation_id`, `hook_event_name`, `cursor_version` and
  `workspace_roots`; `postToolUse` adds `tool_name`, `tool_input`, `tool_use_id` and `cwd`;
  `sessionStart` adds `session_id`; `stop` adds `status` and `loop_count`. Cursor runs a user hook
  in `~/.cursor`, so `av hook` finds the task from `cwd`, else the first of `workspace_roots`.
  `av hook` knows Cursor's payload by `cursor_version` and answers in Cursor's format.
- Exit code 0 means Cursor reads the JSON on stdout; a crash, a timeout or another exit code is
  logged and the agent goes on (`failClosed` is false by default, and av does not set it). The
  command also ends in `exit 0` and does nothing where `av` is not on `PATH`. `av hook` prints
  `{}` when it has nothing to say.
- In the user file each command first puts the directory of the `av` that wrote it at the end of
  `PATH` (`export PATH="$PATH":'<directory>'; …`), since Cursor opened from the desktop may not
  have it there.
- `sessionStart` is fire-and-forget: the agent loop does not wait for it. Whether a pack that
  takes long still reaches the first turn is not documented.
- Cursor caps `stop` follow-ups at `loop_limit`, 5 by default for its own hooks; av does not change
  it. After 5 the turn ends even when av has more work; av's own cap is `AV_HOOK_MAX_CONTINUES`.
- The documentation page now carries Grok Build branding and points at a separate Terminal UI
  page (`~/.grok/hooks/`, PascalCase events). It does not say whether `cursor-agent` reads
  `~/.cursor/hooks.json`. The CLI's changelog (cursor.com/docs/cli/changelog) lists hooks,
  including stop follow-ups, Claude Code's `settings.json` hooks and Claude Code-format answers.

Timeouts: `sessionStart` 65 s (its budget on the daemon, up to 35 s, the 20 s footprint snapshot,
10 s spare), `postToolUse` 30 s (5 s on the daemon plus a remote checkout's git steps), `stop` 660 s
(the 600 s wait for work plus 60 s). Each follows `AV_HOOK_*_SECS`, `AV_FOOTPRINT_SECS` and
`AV_HOOK_WAIT_SECS` when `av init` runs. Cursor's own default is "platform default", not given.

`AV_AGENT` names the hook as the MCP entry names the session: `cursor`, or the `--agent` name
`av init` was given.

**Windows.** Cursor runs hooks through PowerShell there and pipes the payload into the command, so on Windows
`av init` writes

```powershell
$env:AV_AGENT = 'cursor'; $OutputEncoding = [System.Text.UTF8Encoding]::new($false); $input | av hook session-start; exit 0
```

It works in Windows PowerShell 5.1 (no `&&` there, and without `$OutputEncoding` a `José` in a path
becomes `Jos?`) and in PowerShell 7. Checked on 2026-12-30 with both ways `cursor-agent` 2026.12.29 pipes the
payload in, in PowerShell 7 on Linux; not in a Cursor session on Windows.

## Project hooks

`av init --for cursor --cursor-project` writes the same four hooks into the repository's
`.cursor/hooks.json` as well as into `~/.cursor/hooks.json`, by the same rules: other keys and
hooks kept, an earlier entry of av's replaced (so a second run changes nothing), a `.bak` only of
a file from before av, the same timeouts. Its commands are the same on every system, without this machine's path to
`av`: `av hook stop --agent 'cursor'; exit 0` works in `sh` and in PowerShell. It is off by default because that
file is usually committed, so it reaches everyone who clones the repository; a teammate without
`av` on `PATH` gets hooks that do nothing. `av init` names each file it wrote; when it wrote only
the user file it prints one line naming this option. Once the file is committed, `av init` keeps
no `.bak` beside it: git holds the earlier version.

Each committed command carries `--agent '<name>'`, the `--agent` name `av init` ran with
(default `cursor`), so a custom name travels to every teammate. When the user file and the
project file carry different names, which copy does an event's work is not determined (the first
to claim it, below), so the name that event acts under is not either.

`av uninstall` leaves the project file alone, since it is shared: it prints one line naming the
file when it holds av's hooks. `av uninstall --for cursor --cursor-project` takes av's hooks out
of it (other hooks and keys kept); add `--dry-run` to see what it would change first.

Why: a user report on Cursor's forum (topic 177989, "Cursor CLI 2026.11.05 (macOS): user-level
~/.cursor/hooks.json is never loaded; project-level .cursor/hooks.json works", 2026-11-10) says
`cursor-agent` on macOS fired no hook from the user file, interactive or with `-p`, while the
project file's hooks fired. A Cursor team member answered that the CLI reads the user file the
same way, but skips it without a message when it cannot read it at the path it resolves, and
asked for `echo "$HOME"; ls -la ~/.cursor/hooks.json`; the outcome is not in the thread. The same
reply says headless mode (`-p`) does not run `stop` (nor `beforeSubmitPrompt` or
`afterAgentResponse`) yet, a known issue, so in a `-p` run the stop check does not happen from
either file. None of this is confirmed here.

With both files, Cursor runs both copies of each hook with one payload; `av hook` lets the first
copy do the work and the other exits at once (see below), so an event is handled once.

**Claude Code's hooks too.** Cursor also runs the hooks in `~/.claude/settings.json` and a
project's `.claude/settings*.json` when "Include Third-Party Plugins, Skills, and Other Configs"
is on (Cursor Settings → Agents → Third-Party Imports; on by default). With `av init --for claude`
as well, both copies of a hook fire for one event. `av hook` keeps one when both copies are
handed the same conversation and event: the first copy to claim it (by `tool_use_id` after a tool
call, by the generation and loop count at a stop, once per conversation at session start) does
the work, the other exits at once. The documentation does not say which fields Cursor gives
Claude Code's hooks, so whether the two copies' payloads match is not checked. Claude Code's
`PreToolUse` copy of `pre-read` has no Cursor copy and runs as it did before.
When both copies do fire, whichever claims the event first decides the name the hook acts under:
Cursor's copy acts as `cursor` (`AV_AGENT`) and is refused when the task's `.av-task` names another
owner. The Claude Code copy has no `AV_AGENT`, so it acts as `agent` (av's default name), is never
refused for its name, and asks the stop check as the owner `.av-task` names, else as `agent`.

To make an agent without a backlog loop keep taking jobs, put the loop from
[`../agents-instructions.md`](../agents-instructions.md) in `AGENTS.md` or the prompt (the CLI
reads `AGENTS.md` and `CLAUDE.md` at the project root as rules). To start it only when work fits
it:

```bash
av --agent cursor watch --repo pantry -- cursor-agent -p --approve-mcps --trust "take your next av job"
```

`-p` gives the agent every tool, shell and writes included (see `cursor-agent --help`).
