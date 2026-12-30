---
name: team
description: Set up several coding agents (Claude Code, Codex, Gemini CLI, Grok Build, Cursor Agent or any MCP client) to share one Margincode backlog. Connects each agent, records what each is good at and what it costs, posts the first work and starts each agent when work fits it. Use when the user wants agents to split work, review each other or work through a backlog without supervision.
---

# Set up a team of agents on Margincode

Margincode treats each agent CLI as a team. You post work to one backlog. Each agent takes the
items that fit it best, another agent reviews the result, and the reviewer merges it. All of them
share the same notes, so a dead end one agent found is in the next agent's brief.

## 1. Make sure Margincode is running

Run `curl -sf http://localhost:7420/healthz` and `av repo list`. If the first fails or the
repository is not listed, follow the `setup` skill (`/margincode:setup`) first.

## 2. Connect the agents

Check which agent CLIs are installed: `command -v claude codex gemini grok cursor-agent agy opencode`.
Connect each one the user wants, from inside the repository:

```bash
av init --claude-plugin --for claude --for codex --for gemini --for grok --for cursor --for antigravity --for opencode   # only the ones installed
av --agent NAME init --for mcp-json --path FILE   # any other client with an mcpServers JSON file
```

Each command keeps a `*.bak` copy of every config file it changes. Tell the user that before you
run it. `--claude-plugin` leaves Claude Code's hooks to this plugin, so `av init` writes none into
`~/.claude/settings.json` (and takes out ones an earlier run left there).

## 3. Describe each agent

Ask the user once, for all of the agents together:

- What is each agent **best** at, and what else **can** it do? Use short tags such as `code`,
  `tests`, `docs`, `ui`, `review` or `image`.
- What does each one **cost**, from 1 (cheapest) to 10?
- Optionally, the most tasks each one may hold open at once.

Suggest a starting point that matches the agents found, and let the user change it. Then run one
command per agent:

```bash
av agent set claude --best code,tests --can docs --cost 4
av agent set codex --best code --can tests --cost 3 --max-open 2
av agent list
```

Routing needs no model to decide. An item goes to an agent that has all of its tags among its
`best` and `can` tags. The best fit (most `best` tags, then the cheapest) has the item to itself
for 10 minutes; after that, any agent that fits may take it. Untagged work goes to the cheapest
agent.

## 4. Agents without hooks need instructions

Claude Code (through this plugin), Grok Build, Codex (once the user trusts the hooks in `/hooks`),
Gemini CLI and Cursor Agent get hooks, so they know to keep taking jobs. Cursor ends a turn after 5
follow-ups, and Cursor's hooks have not been run in a real Cursor session yet. Gemini's have, but
not yet with a second job. For Gemini, and for Codex or Cursor when the user wants the loop written down too,
offer to add the block under "Instructions for agents without hooks" from
https://raw.githubusercontent.com/margincode-dev/open-margincode/main/integrations/agents-instructions.md
to the repository's `AGENTS.md` (Codex, Cursor) or `GEMINI.md` (Gemini). Ask before you
edit those files.

## 5. Post the first work

Size each item as a whole job with a definition of done, not as a single step. Ask the user what
they want done, then post it:

```bash
av post --repo REPO --title "Add retry to the HTTP client" --goal "retry 5xx and timeouts with backoff; tests pass" --needs code
av post --repo REPO --title "Document retries" --goal "..." --needs docs --after add-retry-to-the-http-client
av backlog
```

`--after` holds an item back until the item it names has merged.

## 6. Start the agents

`av watch` starts an agent only when work fits it. Margincode never launches agents by itself.
Each agent needs its own long-running terminal, so give the user these commands to run rather
than starting them in the background yourself:

```bash
av --agent claude watch -- claude
av --agent grok watch --every 30 -- grok -p "take your next av job"
av --agent cursor watch -- cursor-agent -p --approve-mcps --trust "take your next av job"
```

For Codex and Gemini, use the same pattern with that CLI's own non-interactive command.
When the user wants only their own Claude Code or Codex to do the tasks and to review the results
themselves, `av watch` in the project's folder is enough: it needs no command and no profile.
`--agent` must match the profile name from step 3.

Tell the user to watch the work at `http://localhost:7420/ui`. The Teams panel shows each agent's
strengths, cost and open tasks, and which items are reserved for which agent.

## 7. Let each agent lead, not just execute

A session that takes one av task at a time, carried by the hooks, does the task but loses the
thread between tasks. Tell the user to ask each agent CLI to run the backlog as a lead instead:
*"take the av backlog: start a subagent per task, monitor them, review what comes back and keep
going"*. The session and its subagents count as one agent (the same `--agent` name on every
call), so it never reviews its own work; another agent does. This is how Margincode itself is
developed; it is not benchmarked.
