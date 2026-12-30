//! `av init --for NAME`: wires an agent CLI to the daemon's MCP server (`/mcp`). Claude Code
//! gets hooks in `~/.claude/settings.json` (`local::install_claude_hooks`). Grok Build gets the
//! same SessionStart and Stop hooks in `~/.grok/hooks/av.json` unless that settings file already
//! loads them (Grok runs both). OpenCode gets four from a plugin in its config dir
//! (`plugins/av.js`, [`install_opencode_plugin`]). Codex gets them in `$CODEX_HOME/hooks.json`
//! (`local::install_codex_hooks`), Cursor four of them in `~/.cursor/hooks.json`
//! (`local::install_cursor_hooks`). Gemini CLI gets the MCP server only, and its agent calls
//! `start_task` and `context` itself (or runs under `integrations/generic/av-wrap.sh`).
//! Antigravity's and OpenCode's files hold the token itself when there is one. `mcp-json` merges
//! the same server into any JSON file that has an `mcpServers` object (`--path`). Each writer
//! merges into the CLI's own config file, keeps everything else in it, replaces an earlier `av`
//! entry, and keeps the file as it was before av as `*.bak` ([`write_with_backup`]). Each entry's `X-Av-Agent` header is the caller's agent name (`--agent`, `AV_AGENT`),
//! else that CLI's own (`codex`, `grok` and so on).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::client::{CliError, Result};

/// The MCP server's name in every agent's config.
pub const SERVER: &str = "av";

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Agent {
    /// Claude Code: hooks in $CLAUDE_CONFIG_DIR/settings.json (default ~/.claude), MCP through
    /// `claude mcp add`.
    Claude,
    /// OpenAI Codex CLI: MCP in $CODEX_HOME/config.toml (default ~/.codex), hooks in hooks.json.
    Codex,
    /// xAI Grok Build: MCP in ~/.grok/config.toml.
    Grok,
    /// Google Gemini CLI: MCP in ~/.gemini/settings.json.
    Gemini,
    /// Cursor Agent CLI (`cursor-agent`): MCP in ~/.cursor/mcp.json and hooks in hooks.json, shared
    /// with the Cursor editor.
    Cursor,
    /// Google Antigravity CLI (`agy`): MCP in ~/.gemini/config/mcp_config.json.
    Antigravity,
    /// OpenCode 2.x: MCP in $XDG_CONFIG_HOME/opencode/opencode.json (default ~/.config).
    Opencode,
    /// Any client that reads `mcpServers` JSON. The file is `--path`, not a home path.
    McpJson,
}

impl Agent {
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Grok => "Grok Build",
            Agent::Gemini => "Gemini CLI",
            Agent::Cursor => "Cursor Agent",
            Agent::Antigravity => "Antigravity",
            Agent::Opencode => "OpenCode",
            Agent::McpJson => "mcp-json",
        }
    }

    /// The name its MCP session acts under, unless `av init` was given another.
    pub fn session_name(self) -> Option<&'static str> {
        match self {
            Agent::Claude => Some("claude-code"),
            Agent::Codex => Some("codex"),
            Agent::Grok => Some("grok"),
            Agent::Gemini => Some("gemini"),
            Agent::Cursor => Some("cursor"),
            Agent::Antigravity => Some("antigravity"),
            Agent::Opencode => Some("opencode"),
            Agent::McpJson => None,
        }
    }

    /// The config file `av init` writes for this agent, under `home`.
    /// [`Agent::McpJson`] has none: that file is `--path`.
    pub fn config_path(
        self,
        home: &Path,
        codex_home: Option<PathBuf>,
        xdg_config_home: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let path = match self {
            Agent::Claude => crate::local::claude_dir(home).join("settings.json"),
            Agent::Codex => codex_home
                .unwrap_or_else(|| home.join(".codex"))
                .join("config.toml"),
            Agent::Grok => home.join(".grok/config.toml"),
            Agent::Gemini => home.join(".gemini/settings.json"),
            Agent::Cursor => home.join(".cursor/mcp.json"),
            Agent::Antigravity => home.join(".gemini/config/mcp_config.json"),
            // on Windows too: OpenCode does not use %APPDATA%
            Agent::Opencode => xdg_config_home
                .unwrap_or_else(|| home.join(".config"))
                .join("opencode/opencode.json"),
            Agent::McpJson => return None,
        };
        Some(path)
    }
}

fn local(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

/// The token of an entry that names `AV_TOKEN` instead of holding its value: Grok Build and Gemini
/// CLI expand it in a header, Codex has `bearer_token_env_var`. A login's token is in no agent's
/// environment, so its entry holds the token and the file is then owner-only.
pub const ENV_TOKEN: &str = "${AV_TOKEN}";

fn held(token: Option<&str>) -> bool {
    token.is_some_and(|t| t != ENV_TOKEN)
}

/// Codex: `[mcp_servers.av] url = …` (streamable HTTP). Codex calls itself `codex-mcp-client` in `initialize`, so a static `http_headers` entry names it `agent`
/// for routing (checked against Codex CLI 0.166.0 on 2026-11-04, `integrations/codex/README.md`).
pub fn install_codex(path: &Path, mcp_url: &str, agent: &str, token: Option<&str>) -> Result<()> {
    edit_toml(path, held(token), |doc| {
        let mut server = toml_edit::Table::new();
        server["url"] = toml_edit::value(mcp_url);
        let mut headers = toml_edit::InlineTable::new();
        headers.insert("X-Av-Agent", agent.into());
        if let Some(t) = token.filter(|t| *t != ENV_TOKEN) {
            headers.insert("Authorization", format!("Bearer {t}").into());
        }
        server["http_headers"] = toml_edit::value(headers);
        if token == Some(ENV_TOKEN) {
            server["bearer_token_env_var"] = toml_edit::value("AV_TOKEN");
        }
        mcp_servers(doc)?.insert(SERVER, toml_edit::Item::Table(server));
        Ok(())
    })
}

/// Grok Build: `[mcp_servers.av] url = …`; it expands [`ENV_TOKEN`] in headers when it starts.
pub fn install_grok(path: &Path, mcp_url: &str, agent: &str, token: Option<&str>) -> Result<()> {
    edit_toml(path, held(token), |doc| {
        let mut server = toml_edit::Table::new();
        server["url"] = toml_edit::value(mcp_url);
        // Grok sends `grok-shell-av` as its client name; the header names it for routing.
        let mut headers = toml_edit::InlineTable::new();
        if let Some(t) = token {
            headers.insert("Authorization", format!("Bearer {t}").into());
        }
        headers.insert("X-Av-Agent", agent.into());
        server["headers"] = toml_edit::value(headers);
        mcp_servers(doc)?.insert(SERVER, toml_edit::Item::Table(server));
        Ok(())
    })
}

/// Gemini CLI: `mcpServers.av.httpUrl` (streamable HTTP); it expands [`ENV_TOKEN`] in headers.
pub fn install_gemini(path: &Path, mcp_url: &str, agent: &str, token: Option<&str>) -> Result<()> {
    let mut server = json!({ "httpUrl": mcp_url, "headers": { "X-Av-Agent": agent } });
    if let Some(t) = token {
        server["headers"]["Authorization"] = json!(format!("Bearer {t}"));
    }
    put_mcp_server(path, server, held(token))
}

/// Cursor and Antigravity: `mcpServers.av.url` (streamable HTTP) with `headers`, in
/// `~/.cursor/mcp.json` or Antigravity's file (`agy mcp add --header`, its
/// `migrate-agent-settings` skill). The token is the literal, as `claude mcp add --header` writes
/// it, and the file is then owner-only: Antigravity's docs give no environment-variable expansion
/// there, and Cursor expands `${env:…}` (cursor.com/docs/mcp) but, opened from the desktop, does
/// not see a shell's `AV_TOKEN`.
pub fn install_url_server(
    path: &Path,
    mcp_url: &str,
    agent: &str,
    token: Option<&str>,
) -> Result<()> {
    let mut server = json!({ "url": mcp_url, "headers": { "X-Av-Agent": agent } });
    if let Some(t) = token {
        server["headers"]["Authorization"] = json!(format!("Bearer {t}"));
    }
    put_mcp_server(path, server, token.is_some())
}

/// OpenCode 2.x: `mcp.servers.av = {type: remote, url, headers}`, the shape
/// `opencode mcp add --url --header` writes (1.x used `mcp.av`, left alone here). OpenCode expands
/// `{env:…}` in its server process, by default its background service, which does not see the
/// shell's `AV_TOKEN`; so the token is the literal and the file is then owner-only (seen with
/// OpenCode 2.3.2 on 2026-11-22, `integrations/opencode/README.md`).
pub fn install_opencode(
    path: &Path,
    mcp_url: &str,
    agent: &str,
    token: Option<&str>,
) -> Result<()> {
    let mut server = json!({
        "type": "remote",
        "url": mcp_url,
        "headers": { "X-Av-Agent": agent },
    });
    if let Some(t) = token {
        server["headers"]["Authorization"] = json!(format!("Bearer {t}"));
    }
    read_json_object(path).map_err(|e| {
        local(format!(
            "{e}. OpenCode allows comments and trailing commas in this file; av cannot edit them. \
             Add the entry by hand (integrations/opencode/README.md)"
        ))
    })?;
    edit_json(path, token.is_some(), |settings| {
        let mcp = settings
            .as_object_mut()
            .expect("checked by edit_json")
            .entry("mcp")
            .or_insert_with(|| json!({}));
        if !mcp.is_object() {
            *mcp = json!({});
        }
        let servers = mcp
            .as_object_mut()
            .expect("an object")
            .entry("servers")
            .or_insert_with(|| json!({}));
        if !servers.is_object() {
            *servers = json!({});
        }
        servers[SERVER] = server;
        Ok(())
    })
}

/// The OpenCode plugin that runs `av hook …` from OpenCode's plugin API.
pub const OPENCODE_PLUGIN: &str = include_str!("../../../integrations/opencode/av.js");

/// [`OPENCODE_PLUGIN`] running `av_bin`: its `AV_BIN` line holds that path as a JSON string.
pub fn opencode_plugin(av_bin: &Path) -> String {
    let bin = serde_json::to_string(&av_bin.to_string_lossy()).expect("serializable");
    OPENCODE_PLUGIN.replacen(
        "const AV_BIN = \"av\";",
        &format!("const AV_BIN = {bin};"),
        1,
    )
}

/// Writes [`opencode_plugin`] to `<config_dir>/plugins/av.js` and returns that path. OpenCode
/// loads every plugin in that folder and reloads a changed one, so the file is replaced whole
/// (written beside it, then renamed) and no `.bak` is kept there.
pub fn install_opencode_plugin(config_dir: &Path, av_bin: &Path) -> Result<PathBuf> {
    let dir = config_dir.join("plugins");
    std::fs::create_dir_all(&dir)
        .map_err(|e| local(format!("cannot create {}: {e}", dir.display())))?;
    let path = dir.join("av.js");
    let tmp = dir.join("av.js.tmp");
    std::fs::write(&tmp, opencode_plugin(av_bin))
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| local(format!("cannot write {}: {e}", path.display())))?;
    Ok(path)
}

/// For a file that is about to hold the token itself: `path`, made empty if it is absent, and its
/// `.bak` become readable by the owner alone (Unix; elsewhere nothing changes).
fn restrict_to_owner(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let failed =
            |p: &Path, e: std::io::Error| local(format!("cannot restrict {}: {e}", p.display()));
        if !path.exists() {
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .mode(0o600)
                .open(path)
                .map_err(|e| failed(path, e))?;
        }
        for p in [backup_of(path).as_path(), path] {
            if p.exists() {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600))
                    .map_err(|e| failed(p, e))?;
            }
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn backup_of(path: &Path) -> PathBuf {
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    PathBuf::from(bak)
}

/// Any `mcpServers` JSON file: `mcpServers.av` is `{type: http, url, headers: {X-Av-Agent}}`.
/// `agent` is the caller's `--agent` name. With a token, the client is expected to expand
/// `${AV_TOKEN}` in the `Authorization` header.
pub fn install_mcp_json(path: &Path, mcp_url: &str, agent: &str, token: bool) -> Result<()> {
    let mut server = json!({
        "type": "http",
        "url": mcp_url,
        "headers": { "X-Av-Agent": agent },
    });
    if token {
        server["headers"]["Authorization"] = json!("Bearer ${AV_TOKEN}");
    }
    put_mcp_server(path, server, false)
}

/// Sets `mcpServers.av` in a JSON config file to `server`, keeping everything else.
fn put_mcp_server(path: &Path, server: Value, private: bool) -> Result<()> {
    edit_json(path, private, |settings| {
        let servers = settings
            .as_object_mut()
            .expect("checked by edit_json")
            .entry("mcpServers")
            .or_insert_with(|| json!({}));
        if !servers.is_object() {
            *servers = json!({});
        }
        servers[SERVER] = server;
        Ok(())
    })
}

fn mcp_servers(doc: &mut toml_edit::DocumentMut) -> Result<&mut toml_edit::Table> {
    let item = doc
        .entry("mcp_servers")
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()));
    let table = item
        .as_table_mut()
        .ok_or_else(|| local("`mcp_servers` is not a table; nothing changed"))?;
    table.set_implicit(true);
    Ok(table)
}

fn edit_toml(
    path: &Path,
    private: bool,
    change: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>,
) -> Result<()> {
    let text = read_text(path)?;
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| {
        local(format!(
            "{} is not valid TOML ({e}); nothing changed",
            path.display()
        ))
    })?;
    change(&mut doc).map_err(|e| local(format!("{}: {e}", path.display())))?;
    write_config(path, &doc.to_string(), private)
}

/// `path`'s text; an absent file is empty. Any other read error is an error, so a file av cannot
/// read is never taken for an empty one and written over.
fn read_text(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(local(format!(
            "cannot read {}: {e}; nothing changed",
            path.display()
        ))),
    }
}

/// Reads `path` as a JSON object; an absent, empty or blank file is `{}`.
pub fn read_json_object(path: &Path) -> Result<Value> {
    let text = read_text(path)?;
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| {
        local(format!(
            "{} is not valid JSON ({e}); nothing changed",
            path.display()
        ))
    })?;
    if !v.is_object() {
        return Err(local(format!(
            "{} is not a JSON object; nothing changed",
            path.display()
        )));
    }
    Ok(v)
}

/// Reads `path` with [`read_json_object`], changes it, writes it back ([`write_config`]).
pub fn edit_json(
    path: &Path,
    private: bool,
    change: impl FnOnce(&mut Value) -> Result<()>,
) -> Result<()> {
    let mut v = read_json_object(path)?;
    change(&mut v)?;
    write_config(
        path,
        &(serde_json::to_string_pretty(&v).expect("serializable") + "\n"),
        private,
    )
}

/// What `av uninstall` does to one file.
#[derive(Debug, PartialEq, Eq)]
pub enum Undo {
    /// No file, or nothing of av's in it.
    Unchanged,
    Rewrite(String),
    /// Nothing but av's entries was in it (a directory: nothing but av's files).
    Delete,
}

/// Writes `text` into the file at `path`, which keeps its link, owner and mode. A full disk would
/// leave half of it there, so it is tried beside the file first.
pub(crate) fn write_into(path: &Path, text: &str) -> std::io::Result<()> {
    let unchanged = |e| std::io::Error::other(format!("{e}; nothing changed"));
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(dir) = real.parent() {
        match tempfile::NamedTempFile::new_in(dir) {
            Ok(trial) => trial
                .as_file()
                .write_all(text.as_bytes())
                .map_err(unchanged)?,
            Err(e) if e.kind() == std::io::ErrorKind::StorageFull => return Err(unchanged(e)),
            Err(_) => {} // a folder nothing can be added to
        }
    }
    std::fs::write(path, text)
}

/// Applies `undo` to `path`. No `.bak` is made: the one `av init` kept may be the only copy of the
/// file as it was before av.
pub fn apply_undo(path: &Path, undo: &Undo) -> Result<()> {
    let done = match undo {
        Undo::Unchanged => Ok(()),
        Undo::Rewrite(text) => write_into(path, text),
        Undo::Delete if path.is_dir() => std::fs::remove_dir(path),
        Undo::Delete => std::fs::remove_file(path),
    };
    done.map_err(|e| local(format!("cannot change {}: {e}", path.display())))
}

/// Without `<keys…>.av`, in the JSON object of `path`; an object it leaves empty goes too.
pub fn json_without_server(path: &Path, keys: &[&str]) -> Result<Undo> {
    let mut v = read_json_object(path)?;
    if !remove_server(&mut v, keys) {
        return Ok(Undo::Unchanged);
    }
    Ok(json_undo(&v))
}

/// [`Undo::Delete`] for an empty object, else the object as `av init` writes it.
pub fn json_undo(v: &Value) -> Undo {
    if v.as_object().is_some_and(|o| o.is_empty()) {
        Undo::Delete
    } else {
        Undo::Rewrite(serde_json::to_string_pretty(v).expect("serializable") + "\n")
    }
}

// `retain`, not `remove`: with serde_json's `preserve_order`, `remove` moves the last key into
// the removed one's place.
fn remove_server(v: &mut Value, keys: &[&str]) -> bool {
    let Some(obj) = v.as_object_mut() else {
        return false;
    };
    let Some((first, rest)) = keys.split_first() else {
        let had = obj.contains_key(SERVER);
        obj.retain(|k, _| k != SERVER);
        return had;
    };
    let Some(child) = obj.get_mut(*first) else {
        return false;
    };
    if !remove_server(child, rest) {
        return false;
    }
    if child.as_object().is_some_and(|o| o.is_empty()) {
        obj.retain(|k, _| k != first);
    }
    true
}

/// Without `[mcp_servers.av]` (Codex, Grok); an `mcp_servers` it leaves empty goes too. The rest
/// of the file keeps its bytes, but comments directly above `[mcp_servers.av]` belong to it.
pub fn toml_without_server(path: &Path) -> Result<Undo> {
    let text = read_text(path)?;
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| {
        local(format!(
            "{} is not valid TOML ({e}); nothing changed",
            path.display()
        ))
    })?;
    let Some(servers) = doc
        .get_mut("mcp_servers")
        .and_then(toml_edit::Item::as_table_like_mut)
    else {
        return Ok(Undo::Unchanged);
    };
    if servers.remove(SERVER).is_none() {
        return Ok(Undo::Unchanged);
    }
    if servers.is_empty() {
        doc.remove("mcp_servers");
    }
    let text = doc.to_string();
    Ok(if text.trim().is_empty() {
        Undo::Delete
    } else {
        Undo::Rewrite(text)
    })
}

/// `<config_dir>/plugins/av.js`, when its first line is the one [`OPENCODE_PLUGIN`] starts with.
/// A file that is not text is not av's; one that cannot be read is an error.
pub fn opencode_plugin_undo(config_dir: &Path) -> (PathBuf, Result<Undo>) {
    let path = config_dir.join("plugins/av.js");
    let first = OPENCODE_PLUGIN
        .lines()
        .next()
        .expect("a first line")
        .as_bytes();
    let undo = match std::fs::read(&path) {
        Ok(bytes)
            if bytes
                .split(|b| *b == b'\n')
                .next()
                .map(|l| l.trim_ascii_end())
                == Some(first) =>
        {
            Ok(Undo::Delete)
        }
        Ok(_) => Ok(Undo::Unchanged),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Undo::Unchanged),
        Err(e) => Err(local(format!("cannot read {}: {e}", path.display()))),
    };
    (path, undo)
}

/// Writes `text` to `path`, keeping the file as it was before av first wrote it as `<path>.bak`.
/// So a `.bak` is made only from a file with nothing of av's in it ([`holds_avs`]), and an
/// existing one is never written over: either way it would hold av's own output, and for a file
/// av made from nothing there is no earlier version to keep.
pub fn write_with_backup(path: &Path, text: &str) -> Result<()> {
    write_config(path, text, false)
}

/// [`write_with_backup`]; with `private`, `text` holds a token, and the file is its owner's alone
/// before the first byte is written.
fn write_config(path: &Path, text: &str, private: bool) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| local(format!("cannot create {}: {e}", dir.display())))?;
    }
    let bak = backup_of(path);
    if !bak.exists()
        && let Ok(before) = std::fs::read_to_string(path)
        && !holds_avs(&before)
    {
        std::fs::copy(path, &bak)
            .map_err(|e| local(format!("cannot back up {}: {e}", path.display())))?;
    }
    if private {
        restrict_to_owner(path)?;
    }
    write_into(path, text).map_err(|e| local(format!("cannot write {}: {e}", path.display())))
}

/// Whether a config file's text already holds an entry av wrote: every hook av writes runs
/// `av hook` (or a script in `av-hooks`, from `integrations/claude-code/install.sh`), and every
/// MCP server entry sends `X-Av-Agent`.
fn holds_avs(text: &str) -> bool {
    text.contains("av hook ") || text.contains("av-hooks") || text.contains("X-Av-Agent")
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://localhost:7420/mcp";

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn codex_keeps_other_settings_and_replaces_its_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "model = \"gpt-5\" # mine\n\n[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.av]\nurl = \"http://old/mcp\"\n",
        )
        .unwrap();
        install_codex(&path, URL, "codex", Some(ENV_TOKEN)).unwrap();
        install_codex(&path, URL, "codex", Some(ENV_TOKEN)).unwrap();
        let text = read(&path);
        assert!(text.contains("model = \"gpt-5\" # mine"), "{text}");
        let doc: toml_edit::DocumentMut = text.parse().unwrap();
        assert_eq!(doc["mcp_servers"]["other"]["command"].as_str(), Some("x"));
        assert_eq!(doc["mcp_servers"]["av"]["url"].as_str(), Some(URL));
        assert_eq!(
            doc["mcp_servers"]["av"]["bearer_token_env_var"].as_str(),
            Some("AV_TOKEN")
        );
        assert!(!text.contains("http://old"), "{text}");
        assert!(dir.path().join("config.toml.bak").exists());
    }

    /// What Codex CLI 0.166.0 parsed from this file (`codex mcp get av --json`, 2026-11-04):
    /// `streamable_http` with `http_headers {"X-Av-Agent": "codex"}`; it sent that header and
    /// `Authorization: Bearer $AV_TOKEN` on `initialize`, with clientInfo `codex-mcp-client`.
    #[test]
    fn codex_without_a_token_writes_the_url_and_names_itself() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("codex/config.toml");
        install_codex(&path, URL, "codex", None).unwrap();
        assert_eq!(
            read(&path),
            format!(
                "[mcp_servers.av]\nurl = \"{URL}\"\nhttp_headers = {{ X-Av-Agent = \"codex\" }}\n"
            )
        );
    }

    /// A login's token is in no environment, so the entry holds it, for Codex, Grok and Gemini.
    #[test]
    fn a_token_the_environment_lacks_is_written_into_a_file_only_its_owner_reads() {
        type Install = fn(&Path, &str, &str, Option<&str>) -> Result<()>;
        let each: [(&str, Install); 3] = [
            ("config.toml", install_codex),
            ("grok.toml", install_grok),
            ("settings.json", install_gemini),
        ];
        for (file, install) in each {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(file);
            install(&path, URL, "me", Some("t0k3n")).unwrap();
            let text = read(&path);
            assert!(text.contains("Bearer t0k3n"), "{text}");
            assert!(!text.contains("AV_TOKEN"), "{text}");
            assert!(!text.contains("bearer_token_env_var"), "{text}");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{file}");
            }
        }
    }

    /// A pipe holds the write up until someone reads it, so what is seen before that came first.
    #[cfg(unix)]
    #[test]
    fn a_file_is_its_owners_alone_before_a_token_is_written_into_it() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        for p in [&path, &backup_of(&path)] {
            if p != &path {
                std::fs::write(p, "").unwrap();
            }
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        let to = path.clone();
        let writer = std::thread::spawn(move || write_config(&to, "Bearer t0k3n", true));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while mode(&path) != 0o600 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let before = (mode(&path), mode(&backup_of(&path)));
        assert_eq!(read(&path), "Bearer t0k3n");
        writer.join().unwrap().unwrap();
        assert_eq!(before, (0o600, 0o600));
    }

    #[test]
    fn codex_names_itself_in_a_static_header_with_or_without_a_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for token in [None, Some(ENV_TOKEN)] {
            install_codex(&path, URL, "codex", token).unwrap();
            let doc: toml_edit::DocumentMut = read(&path).parse().unwrap();
            let av = &doc["mcp_servers"]["av"];
            assert_eq!(av["http_headers"]["X-Av-Agent"].as_str(), Some("codex"));
            // the environment's token travels through `bearer_token_env_var`, not as a header
            assert!(av["http_headers"].get("Authorization").is_none());
            assert_eq!(av.get("bearer_token_env_var").is_some(), token.is_some());
        }
    }

    #[test]
    fn grok_puts_the_token_in_a_header_from_the_environment() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        install_grok(&path, URL, "grok", Some(ENV_TOKEN)).unwrap();
        let doc: toml_edit::DocumentMut = read(&path).parse().unwrap();
        assert_eq!(doc["mcp_servers"]["av"]["url"].as_str(), Some(URL));
        assert_eq!(
            doc["mcp_servers"]["av"]["headers"]["Authorization"].as_str(),
            Some("Bearer ${AV_TOKEN}")
        );
    }

    #[test]
    fn gemini_merges_into_settings_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#,
        )
        .unwrap();
        install_gemini(&path, URL, "gemini", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(
            v["mcpServers"]["av"],
            json!({ "httpUrl": URL, "headers": { "X-Av-Agent": "gemini" } })
        );
        assert!(dir.path().join("settings.json.bak").exists());
    }

    #[test]
    fn grok_names_itself_in_a_static_header_with_or_without_a_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for token in [None, Some(ENV_TOKEN)] {
            install_grok(&path, URL, "grok", token).unwrap();
            let doc: toml_edit::DocumentMut = read(&path).parse().unwrap();
            let headers = &doc["mcp_servers"]["av"]["headers"];
            assert_eq!(headers["X-Av-Agent"].as_str(), Some("grok"));
            assert_eq!(headers.get("Authorization").is_some(), token.is_some());
        }
    }

    #[test]
    fn gemini_names_itself_in_a_header_with_or_without_a_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for token in [None, Some(ENV_TOKEN)] {
            install_gemini(&path, URL, "gemini", token).unwrap();
            let v: Value = serde_json::from_str(&read(&path)).unwrap();
            let headers = &v["mcpServers"]["av"]["headers"];
            assert_eq!(headers["X-Av-Agent"], "gemini");
            assert_eq!(headers.get("Authorization").is_some(), token.is_some());
        }
    }

    #[test]
    fn cursor_merges_into_mcp_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp.json");
        std::fs::write(
            &path,
            r#"{"mcpServers":{"other":{"command":"x"},"av":{"url":"http://old/mcp"}}}"#,
        )
        .unwrap();
        install_url_server(&path, URL, "cursor", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(
            v["mcpServers"]["av"],
            json!({ "url": URL, "headers": { "X-Av-Agent": "cursor" } })
        );
        assert!(dir.path().join("mcp.json.bak").exists());
    }

    /// Cursor opened from the desktop has no `AV_TOKEN` to read.
    #[test]
    fn cursor_gets_the_token_itself_in_a_file_only_its_owner_reads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp.json");
        install_url_server(&path, URL, "cursor", Some("t0k3n")).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        let headers = &v["mcpServers"]["av"]["headers"];
        assert_eq!(headers["Authorization"], "Bearer t0k3n");
        assert_eq!(headers["X-Av-Agent"], "cursor");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn antigravity_names_itself_in_a_header_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp_config.json");
        std::fs::write(
            &path,
            r#"{"mcpServers":{"other":{"command":"x"},"av":{"serverUrl":"http://old/mcp"}}}"#,
        )
        .unwrap();
        install_url_server(&path, URL, "antigravity", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(
            v["mcpServers"]["av"],
            json!({ "url": URL, "headers": { "X-Av-Agent": "antigravity" } })
        );
        assert!(dir.path().join("mcp_config.json.bak").exists());
    }

    /// Antigravity's docs give no environment-variable expansion for this file, so the token is
    /// the literal, as `claude mcp add --header` writes it for Claude Code.
    #[test]
    fn antigravity_writes_the_token_itself_only_when_there_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp_config.json");
        // a file from before av, so there is a `.bak`
        std::fs::write(&path, "{}").unwrap();
        install_url_server(&path, URL, "antigravity", Some("t0k3n")).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(
            v["mcpServers"]["av"]["headers"],
            json!({ "X-Av-Agent": "antigravity", "Authorization": "Bearer t0k3n" })
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // as if something else had rewritten it: the `.bak` copies this mode
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            install_url_server(&path, URL, "antigravity", Some("t0k3n")).unwrap();
            for p in [path.clone(), dir.path().join("mcp_config.json.bak")] {
                let mode = std::fs::metadata(&p).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{}", p.display());
            }
        }
        install_url_server(&path, URL, "antigravity", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert!(
            v["mcpServers"]["av"]["headers"]
                .get("Authorization")
                .is_none()
        );
    }

    #[test]
    fn opencode_merges_into_mcp_servers_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.json");
        std::fs::write(
            &path,
            r#"{"model":"x/y","mcp":{"av":{"type":"remote","url":"http://v1/mcp"},"servers":{"other":{"type":"local","command":["x"]},"av":{"type":"remote","url":"http://old/mcp"}}}}"#,
        )
        .unwrap();
        install_opencode(&path, URL, "opencode", None).unwrap();
        install_opencode(&path, URL, "opencode", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(v["model"], "x/y");
        assert_eq!(v["mcp"]["av"]["url"], "http://v1/mcp");
        assert_eq!(v["mcp"]["servers"]["other"]["command"][0], "x");
        assert_eq!(
            v["mcp"]["servers"]["av"],
            json!({ "type": "remote", "url": URL, "headers": { "X-Av-Agent": "opencode" } })
        );
        assert!(dir.path().join("opencode.json.bak").exists());
    }

    #[test]
    fn opencode_replaces_an_mcp_or_servers_that_is_not_an_object() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.json");
        for text in [r#"{"mcp":[]}"#, r#"{"mcp":{"servers":"x"}}"#] {
            std::fs::write(&path, text).unwrap();
            install_opencode(&path, URL, "opencode", None).unwrap();
            let v: Value = serde_json::from_str(&read(&path)).unwrap();
            assert_eq!(v["mcp"]["servers"]["av"]["url"], URL, "{text}");
        }
    }

    /// OpenCode expands `{env:…}` in its server process, by default its background service, which
    /// does not see the shell's `AV_TOKEN` (seen with OpenCode 2.3.2 on 2026-11-22).
    #[test]
    fn opencode_writes_the_token_itself_only_when_there_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.json");
        std::fs::write(&path, "{}").unwrap();
        install_opencode(&path, URL, "opencode", Some("t0k3n")).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(
            v["mcp"]["servers"]["av"]["headers"],
            json!({ "X-Av-Agent": "opencode", "Authorization": "Bearer t0k3n" })
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            install_opencode(&path, URL, "opencode", Some("t0k3n")).unwrap();
            for p in [path.clone(), dir.path().join("opencode.json.bak")] {
                let mode = std::fs::metadata(&p).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{}", p.display());
            }
        }
        install_opencode(&path, URL, "opencode", None).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert!(
            v["mcp"]["servers"]["av"]["headers"]
                .get("Authorization")
                .is_none()
        );
    }

    #[test]
    fn opencode_leaves_a_config_with_comments_alone_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.json");
        let text = "{\n  // mine\n  \"model\": \"x/y\",\n}\n";
        std::fs::write(&path, text).unwrap();
        let e = install_opencode(&path, URL, "opencode", None)
            .unwrap_err()
            .to_string();
        assert!(e.contains("nothing changed"), "{e}");
        assert!(e.contains("comments"), "{e}");
        assert_eq!(read(&path), text);
        assert!(!dir.path().join("opencode.json.bak").exists());
    }

    #[test]
    fn opencode_plugin_holds_avs_path_as_a_valid_string() {
        let placeholder = "const AV_BIN = \"av\";";
        assert_eq!(OPENCODE_PLUGIN.matches(placeholder).count(), 1);
        let plugin = opencode_plugin(Path::new(r"C:\Program Files\av\av.exe"));
        let line = r#"const AV_BIN = "C:\\Program Files\\av\\av.exe";"#;
        assert_eq!(plugin.lines().nth(1), Some(line));
        let changed: Vec<(&str, &str)> = OPENCODE_PLUGIN
            .lines()
            .zip(plugin.lines())
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(changed, [(placeholder, line)]);
        assert_eq!(OPENCODE_PLUGIN.lines().count(), plugin.lines().count());
    }

    #[test]
    fn opencode_plugin_is_written_into_the_plugins_folder_alone() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("plugins")).unwrap();
        std::fs::write(dir.path().join("plugins/mine.js"), "export default {}\n").unwrap();
        for _ in 0..2 {
            let path = install_opencode_plugin(dir.path(), Path::new("/opt/av/bin/av")).unwrap();
            assert_eq!(path, dir.path().join("plugins/av.js"));
        }
        let mut names: Vec<String> = std::fs::read_dir(dir.path().join("plugins"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["av.js", "mine.js"]);
        assert_eq!(
            read(&dir.path().join("plugins/av.js")),
            opencode_plugin(Path::new("/opt/av/bin/av"))
        );
        assert_eq!(
            read(&dir.path().join("plugins/mine.js")),
            "export default {}\n"
        );
    }

    #[test]
    fn mcp_json_merges_into_any_json_file_and_names_the_agent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clients/settings.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"theme":"dark","mcpServers":{"other":{"command":"x"},"av":{"url":"http://old/mcp"}}}"#,
        )
        .unwrap();
        install_mcp_json(&path, URL, "muse", false).unwrap();
        install_mcp_json(&path, URL, "cline", true).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(
            v["mcpServers"]["av"],
            json!({
                "type": "http",
                "url": URL,
                "headers": {
                    "X-Av-Agent": "cline",
                    "Authorization": "Bearer ${AV_TOKEN}",
                },
            })
        );
        assert!(!read(&path).contains("http://old"), "{}", read(&path));
        assert!(dir.path().join("clients/settings.json.bak").exists());
    }

    #[test]
    fn mcp_json_creates_a_missing_file_and_omits_the_token_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp.json");
        install_mcp_json(&path, URL, "agent", false).unwrap();
        let v: Value = serde_json::from_str(&read(&path)).unwrap();
        assert_eq!(
            v["mcpServers"]["av"],
            json!({ "type": "http", "url": URL, "headers": { "X-Av-Agent": "agent" } })
        );
        assert!(
            v["mcpServers"]["av"]["headers"]
                .get("Authorization")
                .is_none()
        );
    }

    /// Antigravity ships `~/.gemini/config/mcp_config.json` as a 0-byte file.
    #[test]
    fn an_empty_or_blank_config_file_is_read_as_an_empty_object() {
        for blank in ["", " \n\t\r\n"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("mcp_config.json");
            std::fs::write(&path, blank).unwrap();
            install_mcp_json(&path, URL, "agent", false).unwrap();
            let v: Value = serde_json::from_str(&read(&path)).unwrap();
            assert_eq!(v["mcpServers"]["av"]["url"], URL);
            assert_eq!(read(&dir.path().join("mcp_config.json.bak")), blank);
        }
    }

    #[test]
    fn broken_config_files_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let toml = dir.path().join("config.toml");
        std::fs::write(&toml, "[[[ nope").unwrap();
        assert!(install_codex(&toml, URL, "codex", None).is_err());
        assert_eq!(read(&toml), "[[[ nope");
        let json = dir.path().join("settings.json");
        std::fs::write(&json, "{ nope").unwrap();
        assert!(install_gemini(&json, URL, "gemini", None).is_err());
        assert!(install_url_server(&json, URL, "cursor", None).is_err());
        assert!(install_url_server(&json, URL, "antigravity", None).is_err());
        assert!(install_opencode(&json, URL, "opencode", None).is_err());
        assert!(install_mcp_json(&json, URL, "muse", false).is_err());
        assert_eq!(read(&json), "{ nope");
    }

    #[test]
    fn toml_without_server_takes_out_an_inline_or_dotted_av_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for (text, want) in [
            (
                "model = \"x\"\nmcp_servers = { av = { url = \"u\" }, other = { command = \"x\" } }\n",
                "model = \"x\"\nmcp_servers = { other = { command = \"x\" } }\n",
            ),
            (
                "model = \"x\" # mine\nmcp_servers.av.url = \"u\"\n",
                "model = \"x\" # mine\n",
            ),
        ] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(
                toml_without_server(&path).unwrap(),
                Undo::Rewrite(want.to_owned()),
                "{text}"
            );
        }
        std::fs::write(&path, "[mcp_servers.other]\ncommand = \"x\"\n").unwrap();
        assert_eq!(toml_without_server(&path).unwrap(), Undo::Unchanged);
        assert_eq!(
            toml_without_server(&dir.path().join("missing.toml")).unwrap(),
            Undo::Unchanged
        );
    }

    /// The `.bak` is the file as it was before av: made from a person's file on av's first
    /// write and kept after, and never made from a file that holds av's entry already.
    #[test]
    fn a_backup_is_made_only_from_a_file_that_existed_before_av() {
        let dir = tempfile::tempdir().unwrap();
        let mine = dir.path().join("mine/mcp.json");
        std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
        std::fs::write(&mine, r#"{"mcpServers":{"other":{"url":"x"}}}"#).unwrap();
        install_url_server(&mine, URL, "cursor", None).unwrap();
        install_url_server(&mine, URL, "cur sor", None).unwrap();
        assert_eq!(
            read(&dir.path().join("mine/mcp.json.bak")),
            r#"{"mcpServers":{"other":{"url":"x"}}}"#
        );
        // av made it from nothing: no .bak on the first write or any later one
        let fresh = dir.path().join("fresh/mcp.json");
        install_url_server(&fresh, URL, "cursor", None).unwrap();
        install_url_server(&fresh, URL, "cursor", Some("t0k3n")).unwrap();
        assert!(!dir.path().join("fresh/mcp.json.bak").exists());
        let toml = dir.path().join("fresh/config.toml");
        install_codex(&toml, URL, "codex", None).unwrap();
        install_codex(&toml, URL, "codex", Some(ENV_TOKEN)).unwrap();
        assert!(!dir.path().join("fresh/config.toml.bak").exists());
        // the person's entries added later beside av's do not make it a file from before av
        let mut v: Value = serde_json::from_str(&read(&fresh)).unwrap();
        v["mcpServers"]["mine"] = json!({"url": "y"});
        std::fs::write(&fresh, v.to_string()).unwrap();
        install_url_server(&fresh, URL, "cursor", None).unwrap();
        assert!(!dir.path().join("fresh/mcp.json.bak").exists());
    }

    /// A directory stands for any config that exists but cannot be read; as root too.
    #[test]
    fn a_config_that_cannot_be_read_is_an_error_and_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let json = dir.path().join("settings.json");
        let toml = dir.path().join("config.toml");
        std::fs::create_dir(&json).unwrap();
        std::fs::create_dir(&toml).unwrap();
        let e = read_json_object(&json).unwrap_err().to_string();
        assert!(e.contains("cannot read"), "{e}");
        assert!(json_without_server(&json, &["mcpServers"]).is_err());
        assert!(toml_without_server(&toml).is_err());
        assert!(install_gemini(&json, URL, "gemini", None).is_err());
        assert!(install_opencode(&json, URL, "opencode", None).is_err());
        assert!(install_codex(&toml, URL, "codex", None).is_err());
        assert!(json.is_dir() && toml.is_dir());
        assert!(!dir.path().join("settings.json.bak").exists());
    }

    #[test]
    fn opencode_plugin_undo_names_a_plugin_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("plugins/av.js")).unwrap();
        let (path, undo) = opencode_plugin_undo(dir.path());
        assert_eq!(path, dir.path().join("plugins/av.js"));
        assert!(undo.is_err());
        let other = tempfile::tempdir().unwrap();
        assert_eq!(
            opencode_plugin_undo(other.path()).1.unwrap(),
            Undo::Unchanged
        );
    }

    #[test]
    fn config_paths() {
        let home = Path::new("/h");
        assert_eq!(
            Agent::Codex.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.codex/config.toml"))
        );
        assert_eq!(
            Agent::Codex
                .config_path(home, Some("/c".into()), Some("/x".into()))
                .as_deref(),
            Some(Path::new("/c/config.toml"))
        );
        assert_eq!(
            Agent::Gemini.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.gemini/settings.json"))
        );
        assert_eq!(
            Agent::Grok.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.grok/config.toml"))
        );
        assert_eq!(
            Agent::Cursor.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.cursor/mcp.json"))
        );
        assert_eq!(
            Agent::Antigravity.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.gemini/config/mcp_config.json"))
        );
        assert_eq!(
            Agent::Opencode.config_path(home, None, None).as_deref(),
            Some(Path::new("/h/.config/opencode/opencode.json"))
        );
        assert_eq!(
            Agent::Opencode
                .config_path(home, Some("/c".into()), Some("/x".into()))
                .as_deref(),
            Some(Path::new("/x/opencode/opencode.json"))
        );
        assert_eq!(Agent::McpJson.config_path(home, None, None), None);
    }
}
