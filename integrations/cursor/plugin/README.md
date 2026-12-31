# Margincode for Cursor

Shared memory for your coding agents. An agent records what it decided and what did not work,
pinned to the file or function it is about. The next session, in Cursor, Claude Code, Codex or
another agent, starts from a short brief built from those notes.

## Start

Install the plugin, open a git repository and ask the agent: *"set up Margincode for this repo"*.
It tells you what it will change and asks before it changes it.

Without the plugin, this does the same:

```bash
cd your-repo
npx margincode@latest install --for cursor
```

Then restart Cursor. Linux and macOS; on Windows, open the project from WSL. Free, open source
(MIT), no account, no telemetry:
[what Margincode does on your computer](https://github.com/margincode-dev/open-margincode/blob/main/docs/what-it-does-on-your-computer.md).

## What is in the plugin

One skill, `setup`. The plugin itself runs nothing and has no settings. The skill installs `av`
and runs `av init --for cursor`, which adds the `av` MCP server (its tools record notes, look them
up and work on tasks) and four hooks to your own `~/.cursor`. They are not in the plugin too,
because Cursor would then list every tool twice and run every hook twice.

## Try it

- *"What did earlier agents record about this file? Were there dead ends?"*
- *"Record that we chose exponential backoff because the API bans clients that retry at once."*

Removing the plugin leaves Margincode in place. `av uninstall --for cursor` takes the server and
the hooks out of `~/.cursor`.

Help: [issues](https://github.com/margincode-dev/open-margincode/issues) or hello@margincode.dev.
