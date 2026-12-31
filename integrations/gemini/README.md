# Google Gemini CLI

`av init --for gemini` (in the git repository to add) writes the `av` MCP server and two hooks into
`~/.gemini/settings.json`, keeping the rest of the file and the previous version as `*.bak`:

```json
{
  "mcpServers": {
    "av": {
      "httpUrl": "http://localhost:7420/mcp",
      "headers": { "X-Av-Agent": "gemini", "Authorization": "Bearer ${AV_TOKEN}" }
    }
  }
}
```

MCP over streamable HTTP (`httpUrl`); Gemini expands `${VAR}` in settings, so the file
does not hold a token given in `AV_TOKEN`. After `av login` or `av start` it holds the login's token
itself, and only you can read it. Without a token the `Authorization` header is left out. The `X-Av-Agent` header
names it `gemini` for routing, whatever name the client gives itself.

**Trust the workspaces folder.** Gemini CLI has folder trust on by default
(`security.folderTrust.enabled`), and in a folder it does not trust it connects to no MCP server,
not even one from your user settings (`gemini mcp list` says "disabled because this folder is
untrusted"). Task workspaces are new folders under `AV_WS_ROOT` (default `~/ws`), so trust that
folder once with "Trust parent folder" in the trust dialog (it is saved in
`~/.gemini/trustedFolders.json`). A headless run in an untrusted folder exits with an error
instead; Gemini's own way past that for one session is `--skip-trust` or
`GEMINI_CLI_TRUST_WORKSPACE=true`.

Put the instructions from [`../agents-instructions.md`](../agents-instructions.md) into
`GEMINI.md` (the default `context.fileName`).

## Hooks

`av init --for gemini` adds two hooks to `hooks` in the same file, beside any others there:

- `SessionStart` runs `av hook session-start`: the project's notes, or the task's pack, as
  `hookSpecificOutput.additionalContext`. Gemini shows plain text from this hook to the person and
  not to its model.
- `AfterAgent`, the end of a turn, runs `av hook stop`: when the session changed code and recorded
  nothing, the model is asked once what the next agent should know. In a task it is the full stop check. Gemini
  then prints "Agent execution blocked" and "This request failed"; nothing did, and av's text there says so.

Timeouts there are in milliseconds. Gemini names the hook that runs (`av session-start`, `av stop`), and
`/hooks` lists them. There is no checkpoint after each edit and no note about a file when the agent reads
it: the agent calls `checkpoint` and `get_context` itself. On Windows, where Gemini runs a hook with
PowerShell, the command is a PowerShell one.

## The extension

`gemini extensions install https://github.com/margincode-dev/open-margincode` adds the same `av` MCP
server from `gemini-extension.json` at the repository root, for a daemon on this machine without a
token, and a few lines that say how to set Margincode up when it is missing
([`EXTENSION.md`](EXTENSION.md)). It installs no program and no hooks: `av init --for gemini` does, and
its `av` entry in `settings.json` wins over the extension's, so the tools are there once. Gemini takes
the extension from the latest GitHub release, so it works from the first release that has the file.

## Verified

Against Gemini CLI 0.66.0 (`npm install -g @google/gemini-cli@0.66.0`) on 2026-11-04, in a
container, without a Gemini key, with a logging stub MCP server at the URL above:

- `gemini mcp list` read the file above and connected (`✓ av ... (http) - Connected`), sending
  `X-Av-Agent: gemini` and `Authorization: Bearer <AV_TOKEN>` (the variable expanded) with
  `initialize`, once the folder was trusted; before that it listed the server as disabled.
- The rest is from the CLI's `docs/reference/configuration.md` and `docs/cli/trusted-folders.md` at
  v0.66.0.

Against Gemini CLI 0.74.1 on 2026-12-30, on Linux, with a stand-in for Google's API and no real key:
the project's notes are in each request to the model, once; after an edit the model is asked once, runs
`av record`, and the note is signed `gemini`. The PowerShell command was tried in PowerShell 7.4 on
Linux with a stand-in for `av`, not with Gemini on Windows.

The writer and its tests are in `crates/margincode-cli/src/agents.rs`; the contract test
`agents_wired_by_init_can_start_record_checkpoint_and_submit` (`crates/margincode-cli/tests/cli.rs`)
reads the file as Gemini does and works a task through the real daemon.
