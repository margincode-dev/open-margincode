# Margincode Memory

Shared memory for your coding agents. An agent records what it decided and what did not work,
pinned to the file or function it is about. The next session, in Claude Code, Codex, Cursor or
another agent, starts from those notes instead of finding it all out again.

## Start

1. Install Margincode, a free, open source program, in your project's folder. The one-line command is
   in the [quick start](https://github.com/margincode-dev/open-margincode#quick-start). Linux and
   macOS; on Windows, use WSL.
2. Restart Claude Code there and ask: *"what do you remember about this project?"*

If you have the program already, ask Claude: *"set up Margincode for this repo"*. It says what will
change, and asks before it changes it.

## Try it

- *"Why is this function the way it is? Were there dead ends?"*
- *"Record that we chose exponential backoff because the API bans clients that retry at once."*
- *"Check that Margincode works here."*

## What is in the plugin

Two skills, and nothing that runs by itself: no hooks, no server, no settings, no downloads.
It guides you to a separate program, `av`, which adds hooks to your Claude Code settings when you run
its setup.

- `setup` connects a repository to the Margincode program you installed, and checks it.
- `notes` looks notes up and records them, with the program's `av` command.

## What the program does

The plugin needs the program, and the program does more than the plugin. You install it yourself, and
it works without this plugin too. Connecting a repository, by its install command or with `av init`:

- starts a program in the background on your computer, which only your computer can reach, with its
  data in `~/.margincode`, and gives it a copy of the repository. Tasks, if you use them, get their
  own copies of the code under `~/ws`;
- adds the `av` MCP server to Claude Code, for all your projects;
- adds hooks to your Claude Code settings, for all your projects, and keeps the old settings as
  `settings.json.bak`.

The hooks show Claude the notes when a session starts, when you send a message and when it opens a
file. They note which files it edits and that it read something from outside. When it stops, they can
ask it for a note, save a draft from its last message inside a Margincode task, warn it about build
folders and containers it left behind, and give it the next task of a list you made. Every detail, and what can be turned off:
[what Margincode does on your computer](https://github.com/margincode-dev/open-margincode/blob/main/docs/what-it-does-on-your-computer.md).

Removing the plugin leaves the program in place. `av uninstall` takes the server and the hooks out of
your settings, and `av down` stops the program.

## Your data

The notes stay on your computer. There is no account and no telemetry. Only if you connect the
program to a shared server or to Margincode Cloud yourself do notes and code go there, and new
commits of a project you sent there follow when a session starts.

Help: [issues](https://github.com/margincode-dev/open-margincode/issues) or hello@margincode.dev.
MIT licence.
