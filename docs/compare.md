# Margincode compared with other agent memory

Several good tools give coding agents a memory, and for some people one of them is the better
choice. This page says which, and why. We make Margincode, so check us: every statement about
another tool comes from its own page, linked below and read on **2026-12-23**. "Not stated" means
that page does not say. Something wrong or out of date?
[Open an issue](https://github.com/margincode-dev/open-margincode/issues) and we will fix it.

## Which one to pick

| If you want | Pick |
|---|---|
| Notes as plain files inside the repo, no daemon, native Windows | [projectmem](#projectmem) |
| Memory as markdown in a git repo you own, with user, team and org levels | [krimto](#krimto) |
| Everything captured without the agent being asked, on the widest list of agents | [claude-mem](#claude-mem) |
| Nothing to install, and your team works only in GitHub Copilot | [Copilot Memory](#github-copilot-memory) |
| One agent, one person, a small project | A `CLAUDE.md` or `NOTES.md` you keep by hand |
| Agents from several vendors on one codebase, notes tied to symbols, small briefs, and a second agent reviewing the work | Margincode |

## Side by side

| | Margincode | projectmem | krimto | claude-mem | Copilot Memory |
|---|---|---|---|---|---|
| **Who writes a note** | the agent, asked by a hook; also rule files and git history on day one | the agent; `git` backfill | the agent, when asked or by a standing rule | a second "observer" agent, on its own | Copilot, on its own |
| **Agents** | hooks: Claude Code, Codex, Grok Build, Cursor, Antigravity, OpenCode; MCP only: Gemini CLI, any other client | edit hook: Claude Code, Codex; MCP: Cursor, Antigravity, Claude Desktop | auto-connect: Claude Code, Cursor; by hand: Codex, Gemini CLI | Claude Code, Codex, Cursor, OpenCode and many more | Copilot only |
| **Tied to code** | a file or a symbol (`path:Symbol`) | a file | not stated | not stated | citations to code |
| **When the code changes** | the note is marked, by comparing the code | the note is flagged as possibly stale, from git history | not stated | not stated | Copilot checks the citations before it uses a fact |
| **Dead ends kept as their own kind** | yes | yes, and failed attempts are shown before an edit and at commit | not stated | not stated | not stated |
| **Retiring a wrong note** | a newer note supersedes it | a newer decision supersedes it | a newer fact supersedes it; facts can expire | not stated | Copilot votes on its own; people can delete; facts expire after 90 days by default |
| **What a session starts with** | a brief cut to 800 tokens by default, no model call | about 3,700 to 7,600 tokens, measured by its author on nine projects | recall on request | a compact index, details on request | not stated |
| **Where it lives** | Postgres run by a local daemon; `av export` writes open NDJSON | plain files in the repo | markdown in a git repo, with a SQLite index | SQLite and a local worker | GitHub |
| **Sharing with a team** | one daemon the team signs in to | commit the files | a shared server or a shared git remote | TeamBrain, an optional shared workspace | shared with the repository's collaborators |
| **Telemetry** | none | none | not stated | on by default, can be turned off | not stated |
| **Windows** | CLI only; the daemon needs WSL or Docker | yes | not stated | yes | yes |
| **Licence** | MIT | MIT | Apache-2.0 | Apache-2.0 | commercial, in paid Copilot plans |

## projectmem

[riponcm/projectmem](https://github.com/riponcm/projectmem) is the closest to Margincode in spirit:
typed notes about issues, attempts and decisions, instead of chat logs.

**Better than Margincode:**

- Nothing to run in the background. Memory is plain files in `.projectmem/`, so it travels with
  `git clone` and you can read it in any editor.
- It warns at `git commit` as well as before an edit.
- It runs natively on Windows, and it carries lessons from one project to another.

**Where Margincode differs:** notes attach to a symbol and not only a file, the starting brief is
smaller, more agents get hooks, and there is a shared backlog in which one agent reviews another's
work. Margincode also publishes task benchmarks, [losses included](trusted-memory-benchmark.md).

## krimto

[krimto-labs/krimto](https://github.com/krimto-labs/krimto) keeps facts as markdown in a git
repository you own.

**Better than Margincode:**

- No database to trust or back up: `git log` is the audit trail, and a pull request is the review.
- Levels for a person, a team and the whole organisation, with the most specific one winning.
- It is not tied to one codebase, so it also suits personal facts and habits.

**Where Margincode differs:** its notes are about code, attached to it, and marked when it changes,
and the brief arrives at session start without a question. Krimto's latest npm release is 0.2.47,
of 2026-06-02.

## claude-mem

[thedotmack/claude-mem](https://github.com/thedotmack/claude-mem) is by far the most used of these (about 124,000 GitHub stars).

**Better than Margincode:**

- Nobody has to write a note. A second agent watches the session and writes the observations.
- It supports many more agents, has a search interface, and runs natively on Windows.
- It has a very large community, so your question has probably been answered.

**Where Margincode differs:** the observer is a model call that you pay for or that uses your plan;
Margincode adds none. Margincode's notes are fewer, are attached to code, and can be corrected by any
agent. Already using it? `av import claude-mem` brings your observations over, read-only.

## GitHub Copilot Memory

[Copilot Memory](https://docs.github.com/en/copilot/concepts/agents/copilot-memory) comes with every
paid Copilot plan and stores facts about a repository for everyone who works in it.

**Better than Margincode:**

- Nothing to install or run, and the whole team shares it from the first day.
- Each fact cites the code behind it, and Copilot is told to check those citations against the
  current branch before using it. GitHub calls this a judgment and not a guarantee.
- Old facts expire, and administrators can view and delete them.

**Where Margincode differs:** Copilot Memory works inside Copilot. Margincode is for a codebase that
Claude Code, Codex, Cursor and others take turns on, and it runs on your own machine.

## What Margincode does not do well

- **It needs a daemon** with its own Postgres. projectmem, krimto and a `NOTES.md` do not.
- **It is new and small.** Expect rough edges.
- **One agent working alone is not shown to cost less.** In one measured run it cost 7% more.
- **A hand-kept `NOTES.md` did as well** when only ten notes mattered. The gain appeared with 500
  unrelated notes in memory: 39.9% cheaper per accepted task, at the same solve rate.
- **Large repositories are not measured yet.**

The runs behind these are in [Does it help?](../README.md#does-it-help). Claude Code's own memory,
Beads, Entire and a hand-kept file are in the
[reference's table](reference.md#how-it-compares-full-table).

## Sources

All read on 2026-12-23:
[projectmem](https://github.com/riponcm/projectmem) (README, and version 0.3.7 on
[PyPI](https://pypi.org/project/projectmem/)),
[krimto](https://github.com/krimto-labs/krimto) (README and changelog,
[npm](https://www.npmjs.com/package/@krimto-labs/krimto)),
[claude-mem](https://github.com/thedotmack/claude-mem) (README) and its
[telemetry page](https://docs.claude-mem.ai/telemetry),
[About GitHub Copilot Memory](https://docs.github.com/en/copilot/concepts/agents/copilot-memory).
Product names belong to their owners; none of them reviewed this page.
