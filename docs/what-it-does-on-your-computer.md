# What Margincode does on your computer

You are about to run a program from people you don't know, next to your code. Here is every file it
changes, every address it contacts, what we can't promise, and how to check each point yourself.

**The short version**

- Everything stays on your computer. After the install, Margincode contacts nothing on the internet
  unless you set that up. Pull the network cable and it still works.
- It has no telemetry, no account and no automatic updates.
- It doesn't open your keys, passwords, browser data or `.env` files.
- If you sign in to a server, it sends that server what [this list](#if-you-connect-to-margincode-cloud) says.
- `av uninstall`, `av down` and three deletes remove it.

This describes version 0.0.21. We recorded every file and every connection of version 0.0.14 during real
installs, agent sessions, sign-ins and removals on Linux. What is new since then comes from its code and from
tries of each new part, not from a new recording. We have not recorded macOS or Windows.

## What it contacts

| When | Address | Why |
|---|---|---|
| Install with `npx` | `registry.npmjs.org`, `github.com`, `release-assets.githubusercontent.com` | npm fetches the installer, the installer fetches the program and its checksum |
| Install with the script | `open.margincode.dev`, `raw.githubusercontent.com`, `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | the script, the latest version's number, the program and its checksum |
| After that | `127.0.0.1` (your own computer) only | `av` talks to its own background program and database |

It goes further only when you ask it to: `av login` (see [below](#if-you-connect-to-margincode-cloud)),
`av repo backup --remote`, a pull request number given to `av notes` or `av pr-check`, or the address of
a search model you run. `av start` talks to the website your
line came from, can fetch your project from there, and, after your yes, runs Claude Code's own installer from
`claude.ai`. `av dream`, `av start`, `av watch` and, after your yes to `av checks on`, the checks of new notes start your own coding agent,
which contacts its own provider.
Your coding agent (Claude Code, Codex and so on) keeps its own connections. Those are not ours.

## What it changes

| Step | Files |
|---|---|
| Install | `margincode`, `av` and `margincode-daemon` in `~/.local/bin`, and one line in the start-up file of zsh or bash (`~/.zshrc`, `~/.bashrc` or, on a Mac, bash's login file) when a new terminal would not find `av`. `MARGINCODE_NO_MODIFY_PATH=1` leaves that file alone |
| `av init` | `~/.margincode` (its database, its log and a copy of your repository's committed files), `~/ws` (where tasks get their own copy of the code), and the settings of the agents you name. From 0.0.20 on, when the server at this computer's address cannot read your folder, because it runs in Docker or as another user, `av init` asks before it sends the project there, as `av send` does |
| `av start`, with a line from a website you signed in to | the same settings, and, when the line is for a project this computer doesn't have, a new folder with that project and its whole history. Before that it looks for a copy you have (see "Where it looks"). It shows the folder and asks first, and it never writes into a folder that has files in it. When Claude Code is missing, it offers to run Claude Code's own installer (`https://claude.ai/install.sh`, on Windows `https://claude.ai/install.ps1`), and only after your yes. That installer leaves its folder out of the `PATH` on Windows, so `av` then adds `%USERPROFILE%\.local\bin` at the end of your user `PATH`, unless `MARGINCODE_NO_MODIFY_PATH=1`, and says so. `av uninstall` leaves that entry: it is Claude Code's |
| Working | more in those two folders, and edits your agent makes itself |

The agents' settings, and only for the agents you choose with `--for`:

| Agent | Files |
|---|---|
| Claude Code (the default) | `~/.claude/settings.json`, `~/.claude.json` |
| Codex | `~/.codex/config.toml`, `~/.codex/hooks.json` |
| Gemini CLI | `~/.gemini/settings.json` (the av tools, and two hooks: at the start of a session and when the agent finishes) |
| Cursor | `~/.cursor/mcp.json`, `~/.cursor/hooks.json` |
| Grok Build | `~/.grok/config.toml`, `~/.grok/hooks/av.json` |
| Antigravity | `~/.gemini/config/hooks.json`, `~/.gemini/config/mcp_config.json` |
| OpenCode | `~/.config/opencode/opencode.json`, `~/.config/opencode/plugins/av.js` |

A settings file you already had is first copied to the same name with `.bak`. Your project's own files aren't
changed by `av`. When a server on another machine holds the project, a task's copy of it goes into
`.av/tasks` inside your project folder, and one line in git's own `info/exclude` keeps it out of your commits. Nothing asks for an administrator password.

**What it reads.** Your repository's committed files and its commit messages. Files git ignores, such as
`.env`, are not copied. If your agent starts a task, its changes in that task's folder are saved too.

**Your old conversations, only when you ask.** `/margincode:learn` in the Claude Code plugin looks through the
conversations Claude Code keeps of this project in `~/.claude/projects`. A script prints your messages and the agent's
last words before each to Claude, without what looks like a key, a password or an email address (by their shape, so it
can miss one). It keeps no copy. Only the notes you pick are saved.

**What its hooks see.** Your agent runs `av` when a session starts, when it opens or edits a file, when
it finishes, and when the session ends. `av` then learns which file it was. Claude Code and Codex also run it when
you send a message: outside a task, `av` looks for notes about the message's first 2,000 characters, and keeps none
of them (`AV_HOOK_PROMPT_SECS=0` turns that off). It does this only with its own server on your computer, so it sends
nothing you write to Margincode Cloud. If you set up search by meaning yourself, up to 16 of the words go to the
service you chose. When your agent uses the web, downloads something with a shell
command or uses another tool server (MCP), the hook notes only that it did, and the name of that server's tool: not
the address, the command or the result. A check run with `av validate` is different, see
[below](#if-you-connect-to-margincode-cloud). If a task changed code and
nobody wrote down why, `av` saves up to 4,000 characters of the agent's last message as a draft note
(`AV_DRAFT_NOTES=0` turns that off).

**Where it looks.** At the start and end of a session it measures build folders, such as `node_modules` or
`target`, in your project and in the temporary folder, and asks Docker, if you have it, for the names of
your containers. That is how it warns your agent about leftovers. The list stays on your computer;
`AV_FOOTPRINT=off` stops it. Up to version 0.0.13 this also listed file names across the home folder,
`~/.ssh` included, without opening them, and sent the list of build folders to the server you were signed
in to. We found that while writing this page and fixed it.

When the line of `av start` is for a project from GitHub or another address, and the folder you are in is not it,
`av` looks for your copy: a folder with the project's name, and the same address in its git settings, right in your
home folder or in `Documents`, `Documents/GitHub`, `GitHub`, `Desktop`, `projects`, `Projects`, `code`, `Code`,
`dev`, `src`, `repos`, `git`, `source/repos`, and in OneDrive's `Documents`, `Documents/GitHub` and `Desktop`. It asks
for that one name and lists none of these folders. A Mac may still ask whether your terminal may look into
Documents or Desktop: if you say no, `av` takes it that no copy is there. What it finds is not sent.

**What it remembers for itself.** `~/.margincode/last-notes.json` says which agent last got its notes, from which
address and when, so that `av doctor` can tell you when an agent gets none. It is never sent. When an agent's own
av tools use another key than your login, a starting session asks the server that key is for, once a day, whether it
still takes the key, so that it can tell you when it does not; `~/.margincode/key-asked.json` keeps when it last asked.
To find that key it reads the tool's own settings file, such as `~/.claude.json`.

**Checks of your notes, only after your yes.** `av checks on` shows what it costs and asks. From then on, when a session starts
or ends in that project, `av` starts your own Claude Code in the background. It reads the notes and the code they are about,
so both go to your agent's provider, as in your own sessions, and it uses your plan or your key. It can read
what `av` keeps of your projects and write its answer, and nothing else. `~/.margincode/checks.json` keeps your yes and the counts, `~/.margincode/checks.log` what was
said, `~/.margincode/dreams` the files of each run. This works only with the server on your computer. `av checks off` ends it.

## If you connect to Margincode Cloud

Without `av login`, none of this applies. With it, your team's memory is on our servers, so this leaves
your computer:

- when you sign in: your computer's name, so you can recognise it in the list;
- for the project you connect: the path of each file your agent opens or edits, which agent and model it is, and
  the notes it writes;
- there too: **the names of the functions your agent changed**, an id for the conversation and a hash that stands
  for the folder, so that two agents on the same code can be told of each other, and that id once more when the
  conversation ends;
- there too: when your agent opens or is about to edit a file with nothing uncommitted, a mark that says so;
- in a task: the code changes, and the draft note described above;
- in a task: **the checks your agent runs with `av validate`**, which is how it shows that its tests pass: the
  command as it was typed, whether it passed, and the last 20 lines it printed. The same goes for the checks your
  project requires, and for a check that `av runner` runs (30 lines). Those lines can hold names, paths, or a secret
  that a test prints;
- in a task: that your agent used the web, a download or another tool server, and the name of that server's tool;
- in a task: **pictures and texts of the finished work**, if your agent put any in the task's folder
  `target/av-show`: the first four, up to 2 MB a picture and the last 16 KB of a text. Everybody in your workspace
  can see them. `av` takes no picture itself. `AV_SHOW=off` turns this off;
- **a question whether tasks wait for you**: when an agent session starts, every 20 to 60 seconds while a Claude
  Code window is doing nothing (for up to 50 minutes), and as long as you run `av watch`. So the server knows which
  tool is open on which project. To see that a window is doing nothing, `av` looks at the time and size of the
  conversation's file, never at its text. `AV_HOOK_WAITING=0` turns the first two off, `av hook idle --off` only the second;
- in any folder, a request for the list of your workspace's projects, to see whether that folder is one
  of them.

**If you send a project** (`av start`, `av send`, or, from 0.0.20 on, a yes to `av init` beside a server in Docker), its main branch goes with its whole history: old versions
of files, deleted files, and the names and email addresses of the people who made its commits. A password that was
once committed is in there, so change it first. New commits of that branch follow when a later agent session starts.
Files git ignores, changes you have not committed and other branches stay here. `av send --stop` ends the sending,
and `--notes-only` sends no code at all.

**If `av start` stops**, it tells the website your line came from where, in one word: `git` or `tool` (not
installed), `folder` (it cannot be used), `no` (you said no) or `failed`. The website then shows what to do.
The name of the folder and the error's text are not sent.

The hooks do not send the web addresses, shell commands or results they see, and `av` does not send your model keys.
But a check run with `av validate` is sent as described above, and a note says what the agent writes in it, so an
agent can put any of that in a note, or in a text it shows with finished work.

On your computer, `av login` adds `~/.margincode/credentials.json`, which only your user can read, and writes
the server's address into your agents' settings; Claude Code, Cursor, Antigravity and OpenCode also keep the
sign-in token there. `av logout` cancels the token.

## Check it yourself

**See its connections** (macOS and Linux, while your agent works). Every address should be `127.0.0.1`, plus the
server's if you signed in to one:

```bash
lsof -nP -i | grep -Ei '^(margin|av |postgres)'
```

**Turn the network off** after installing and run `av status`, `av record` or `av context`. They work.

**See what it would change** in your agents' settings, without changing it:

```bash
av uninstall --dry-run
```

**Compare a settings file** with the copy from before:

```bash
diff ~/.claude/settings.json.bak ~/.claude/settings.json
```

**Read the code.** All of it is [here](https://github.com/margincode-dev/open-margincode), under the MIT
licence, and you can build it yourself with `cargo build --release`. Or ask your own coding agent to look
for anything that sends data out.

**Check that the download is ours.** Each file on the
[releases page](https://github.com/margincode-dev/open-margincode/releases) has a `.sha256` beside it, and
the installers refuse a file that doesn't match. In a project that has the npm package,
`npm audit signatures` checks that it was built from this repository.

## Remove it

```bash
av uninstall        # takes our entries out of your agents' settings and the PATH line, leaves yours
av down             # stops the background program
rm ~/.local/bin/{margincode,av,margincode-daemon}
rm -rf ~/.margincode ~/ws     # deletes the memory and the task folders, for good
rm -rf /var/lib/margincode    # only if you ran av as root: its database is here
```

Look in `~/ws` first if an agent has unfinished work there. The `.bak` copies stay, and a few empty folders.
Homebrew, Scoop, Windows and Docker: see [Uninstall](install.md#uninstall).

## What we can't promise

- **The programs aren't signed** with an Apple or a Microsoft certificate, so your system can't name us as
  the maker.
- **No outside company has audited the code.** Most of it is written by AI coding agents, with one person
  steering and reviewing.
- **We recorded these runs on Linux only**, with a stand-in for the AI model. macOS and Windows use the same
  code, but we haven't watched them the same way.
- **It runs as you.** Like any program you start, it could read what you can read. The list above is what it
  does, not what your system prevents.
- **The port on your computer has no password** unless you set `AV_TOKEN`. Without one, any program or user on
  this computer can read and change the memory. Web pages of other sites are refused.
- **The memory is not encrypted** in `~/.margincode`. Anyone who can read your home folder can read it.

Found something that doesn't match this page? That is a bug: tell us the way
[SECURITY.md](../SECURITY.md) says.
