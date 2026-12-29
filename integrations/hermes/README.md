# Hermes Agent

One memory of your code for Hermes and every other coding agent you use. When Claude Code hits a
dead end on Monday, Hermes knows about it on Tuesday, and the other way round.

```bash
hermes plugins install margincode-dev/open-margincode/integrations/hermes --enable
```

Then, in a git repository, tell Hermes: *"set up Margincode for this repo"*. It asks before it
installs anything. When `margincode` is already on the machine and the repository is added
(`av init`), there is nothing to set up: start a new session.

Needs Hermes 1.1.0 or later. For an older one, see [MCP only](#mcp-only).

## What Hermes gets

| Hermes hook | `margincode hook` | What happens |
|---|---|---|
| `pre_llm_call` | `session-start` | the session's first message carries the repository's decisions and dead ends, cut to a token budget (in an `av` task, the task's pack). Sent again only when a compaction dropped it |
| `transform_tool_result` on `read_file` | `pre-read` | what was recorded about the file comes with the file, each record once per session |
| `transform_tool_result` on `write_file` and `patch` | `post-edit` | in an `av` task, a checkpoint |
| `pre_verify` | `stop` | after a turn that changed files and recorded nothing, Hermes is asked once to record its decisions and dead ends |
| `on_session_finalize` | `session-end` | the next session is not told that this one is still changing the files it edited |

It also has two tools, `av_record` and `av_search`, and the skill `margincode:setup`.

**Beside your other memory.** Hermes runs one external memory provider at a time (Honcho, Mem0,
Hindsight and others). This plugin is not one, so yours stays on. It does not read or change
Hermes' own `MEMORY.md` and `USER.md`: those are about you, Margincode is about the code.

**What leaves Hermes.** The plugin runs the `margincode` program on your machine with the session's
id, its folder, and the paths of the files Hermes reads and edits, never with the conversation. What
Hermes itself puts in a record or a search goes to your own daemon at `127.0.0.1:7420`, or to the
workspace the folder is connected to (`av login`). In a folder connected that way, `margincode` also
sends the names of the functions Hermes changes, a hash that stands for the folder, and the question
which tasks wait ([What Margincode does on your computer](../../docs/what-it-does-on-your-computer.md)).
The plugin has no dependencies and makes no network calls of its own.

**When something is missing.** Without the `margincode` program or with the daemon stopped, Hermes
is told in one line and works as usual; the reasons are in `~/.hermes/logs/agent.log`. Child agents
(`delegate_task`) and Hermes' own background forks get no pack and are not asked for records. The
disk footprint check and the wait for queued work are off: they take longer than Hermes lets a hook
run (30 s).

`AV_URL`, `AV_TOKEN` and the other `AV_*` variables are read from the environment of Hermes'
gateway, which runs the sessions, not from the shell you type `hermes` in. An address that belongs
to a folder is better kept with `av login`.

## Remove it

`hermes plugins remove margincode`. The memory stays, for your other agents.

## MCP only

Any Hermes with MCP support can use the daemon's tools without the plugin. In
`~/.hermes/config.yaml`:

```yaml
mcp_servers:
  av:
    url: http://127.0.0.1:7420/mcp
    headers:
      X-Av-Agent: hermes
```

`hermes mcp test av` lists the tools. Nothing happens by itself then: Hermes keeps MCP tools behind
its tool search, so put the text of [`../agents-instructions.md`](../agents-instructions.md) into the
repository's `AGENTS.md`. With the plugin you do not need the MCP server.

## Verified

Against Hermes 1.1.0 on Linux, 2026-12-24, with a scripted model in place of a real one, so what a
model makes of the memory was not measured:

- the plugin installed with `hermes plugins install` from a git folder; `hermes plugins validate
  --require-sdk` passes and its security scan says `safe`;
- a session that changed a file was asked for its records and stored a decision, and the next session
  started with it and found it with `av_search`;
- a resumed session, a compaction, the isolated mode (`plugins.isolation: host`), a stopped daemon
  and a machine without `margincode`;
- MCP only: a dead end recorded in one session was found in the next.

Not checked: macOS, and Windows, where the daemon runs in WSL and Hermes has to run there too.

The contract tests (`crates/margincode-cli/tests/cli/hermes.rs`) play Hermes' calls to the plugin and
a real daemon. They use a small stand-in for `hermes_sdk`; `AV_TEST_HERMES_PYTHON=<python>` runs them
on the real one.
