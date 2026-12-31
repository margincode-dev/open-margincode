# Margincode for Claude Code

Shared memory for your coding agents. Claude records what it decided and what did not work, pinned
to the file or function it is about. The next session, in Claude Code, Codex, Cursor or another
agent, starts from a short brief built from those notes instead of finding it all out again.

## Start

```
/plugin install margincode --marketplace margincode-dev/open-margincode
```

Then, in a git repository, ask Claude: *"set up Margincode for this repo"*, or run `/margincode:setup`.
It downloads the `av` program from this project's GitHub releases, checks its SHA-256, and starts a
daemon on your own machine. It tells you what it will change before it changes it. Linux and macOS;
on Windows, use WSL.

## Three things to try

- *"Set up Margincode for this repo and check that it works."*
- *"What did earlier agents record about this file? Were there dead ends?"*
- *"Record that we chose exponential backoff because the API bans clients that retry at once."*

`/margincode:team` lets several agents share one backlog and review each other's work.
`/margincode:doctor` finds and fixes a setup that is not working.

## What the plugin runs

| When | What it does |
|---|---|
| A session starts | Prints the brief for this repository, 800 tokens by default |
| You send a message | Outside a task, looks for notes about its first 2,000 characters and keeps none of them. Only with the daemon on your own machine. `AV_HOOK_PROMPT_SECS=0` turns it off |
| Claude opens or edits a file | Shows what other sessions recorded about it |
| Claude has edited a file | Checkpoints the edit, inside a Margincode task only |
| Claude has read outside content (a web page, a command's output, an MCP tool) | Notes that it did, so that later notes can carry that mark |
| Claude stops | Asks once for a note, if changes have none. In a task, it can save up to 4,000 characters of Claude's last message as a draft note; `AV_DRAFT_NOTES=0` turns that off |
| The session ends | Says so, so that the next session is not told of its edits as another agent's |
| A session starts and tasks are waiting | Tells you which; Claude takes one only when you say so |
| The window is idle and someone adds a task | Claude asks once whether to take it. `av hook idle --off` turns that off |

The hooks do nothing until `av` is installed, and they let Claude carry on when the daemon does not
answer. The plugin also connects the `av` MCP server, at `http://127.0.0.1:7420` unless you give it
another address.

## Your data

Notes, briefs and Margincode's copy of the repository stay in the daemon on your machine. There is no
account and no telemetry, and Margincode never sees your model keys. If you set the server address to a
shared daemon or to Margincode Cloud, your notes go there instead. More:
[Privacy](https://github.com/margincode-dev/open-margincode#privacy).

## Help

[Documentation](https://github.com/margincode-dev/open-margincode/blob/main/docs/reference.md) ·
[Questions and problems](https://github.com/margincode-dev/open-margincode/issues) ·
[Security reports](https://github.com/margincode-dev/open-margincode/blob/main/SECURITY.md) ·
MIT licence
