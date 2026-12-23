# Google Antigravity CLI (`agy`)

`av init --for antigravity` (in the git repository to add) writes the `av` MCP server into
`~/.gemini/config/mcp_config.json`, Antigravity's global MCP config, keeping the rest of the file
and the previous version as `*.bak`:

```json
{
  "mcpServers": {
    "av": {
      "url": "http://127.0.0.1:7420/mcp",
      "headers": {
        "X-Av-Agent": "antigravity"
      }
    }
  }
}
```

MCP over streamable HTTP (`url`). Antigravity ships that file empty (0 bytes); `av init` reads an
empty or blank file as `{}`, as it does for every agent's config.

**Headers.** `X-Av-Agent: antigravity` names the MCP session, so work routes to the agent profile
`antigravity` whatever `clientInfo.name` Antigravity sends. With `AV_TOKEN` set, `av init` also
writes `"Authorization": "Bearer <the token>"`: the token itself, not `${AV_TOKEN}`, because
Antigravity's docs give no environment-variable expansion for this file (for a plugin's MCP
config they say a `${X}` is substituted only when the plugin declares `X` in `variables`, and is
otherwise sent as it stands). That is what
Claude Code gets too (`claude mcp add --header`, written into `~/.claude.json`). On Linux and
macOS `av init` then makes the file and its `*.bak` readable by you alone. When the token changes,
run `av init --for antigravity` again.

Where this comes from: `agy mcp add --help` (1.5.13) offers `--header "Key: Value"` (repeatable),
with the example `--header "Authorization: Bearer TOKEN"`, and the `migrate-agent-settings` skill
shipped with the CLI lists `headers` (a name-to-value map) among an MCP server's keys, together
with the rule on `${X}` above. The `mcp_servers.md` shipped with it shows only `url` (or the
legacy `serverUrl`). Not yet seen with a real `agy`: that it sends these headers from
`~/.gemini/config/mcp_config.json` (the skill describes a plugin's `mcp_config.json`), whether it
expands `${X}` there, whether `agy mcp add` writes that same file (and with what mode), and the
`clientInfo.name` it sends.

Put the instructions from [`../agents-instructions.md`](../agents-instructions.md) into the
repository's `AGENTS.md` (or `GEMINI.md`). Antigravity loads those files from the working
directory up to the repository root (`rules.md`, at most 24,000 bytes each); committed, they are in
every task workspace. Not checked: where that walk stops in a task workspace, which is a jj
workspace without `.git`. The file in the workspace's own root is found either way.

## Hooks

`av init --for antigravity` installs `SessionStart`, `PostToolUse` (matching Antigravity's edit and
write tools), and `Stop` under top-level `"av"` in `~/.gemini/config/hooks.json` (Antigravity's
global configuration directory, beside `mcp_config.json`), keeping any other named hooks and a
`*.bak`. On Windows it writes a `cmd /c`-compatible `where av >nul 2>&1 && av hook … || echo {}`
command; on Unix it writes `command -v av >/dev/null 2>&1 && av hook … || echo '{}'`, after an
`export PATH="$PATH":'<directory of av>';` for an Antigravity started without it.

`av hook` detects Antigravity's camelCase stdin payload (`conversationId` / `hookEventName`) and
emits Antigravity's JSON contract:

| Antigravity event | av command | What it does |
|---|---|---|
| `SessionStart` | `av hook session-start` | Starts a fresh pack session (Antigravity sends no `source`), injects the pack, record reminder, scratch path and container note via `{"injectSteps": [{"systemMessage": {"systemMessage": "…"}}]}`, or `{}` with nothing to say. Installed with `timeout` 65 s. |
| `PostToolUse` | `av hook post-edit` | Resolves the task from `toolCall.args.Path`/`TargetFile`/`path`, `cwd`, or `workspacePaths[0]`, checkpoints (debounced), and prints `{}`. |
| `Stop` | `av hook stop` | Uses `conversationId` and `continuationActive`, allows `USER_CANCELED` and `ERROR` stops with `{}`, and blocks/continues with `{"decision": "continue", "reason": "…"}` for footprint warnings, claim takeovers, unrecorded edits, or waiting work. Installed with `timeout` matching `AV_HOOK_WAIT_SECS` + 60 s (default 660 s). |
| `PreToolUse` | not installed | Antigravity requires a permission `decision` (`allow`/`deny`/`ask`/`force_ask`) with no context-only channel, so `av init --for antigravity` leaves `PreToolUse` out rather than overriding the user's permission rules. |

`av uninstall --for antigravity` removes `"av"` from `~/.gemini/config/hooks.json` (deleting the
file if no other hooks remain) and clears `mcpServers.av` from `~/.gemini/config/mcp_config.json`.

## Verified

Not run: `agy` was never started on a task here (it spends the owner's Google quota); only
`agy --version`, `agy mcp --help` and `agy mcp add --help` were. Everything above is from that
help and the docs shipped with the Antigravity CLI (`builtin/skills/agy-customizations/docs/`:
`mcp_servers.md`, `hooks.md`, `rules.md`, `json_configs.md`; `builtin/skills/migrate-agent-settings/SKILL.md`)
in the install of 2026-11-19, version 1.5.13; the 0-byte `mcp_config.json` is that install's.

The writer and its tests are in `crates/margincode-cli/src/agents.rs`. The CLI test
`antigravity_is_wired_into_its_empty_config_and_named_by_its_header`
(`crates/margincode-cli/tests/cli.rs`) runs `av init --for antigravity` on an empty file, reads
the URL and headers from it, and starts a task over MCP under a stand-in client name; the task's
owner is `antigravity`, from the header. `agents_wired_by_init_can_start_record_checkpoint_and_submit`
does the same against a daemon with a token.
