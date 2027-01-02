//! `av up`, `av down` and `av init`: a daemon on this machine (lite mode: it runs its own
//! Postgres unless `AV_DATABASE_URL` is set) and a repository wired to it in one command.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::agents::{self, Agent};
use crate::client::{CliError, Client, Result, VERSION, older};
use crate::ready::is_opencode_1;
use crate::send::Project;
use crate::start::{self, find};

/// First start may unpack Postgres and run initdb.
const UP_TIMEOUT: Duration = Duration::from_secs(180);
/// The daemon stops its Postgres before it exits.
const DOWN_TIMEOUT: Duration = Duration::from_secs(60);

/// A commit id a server sent, safe to use as a path segment: non-empty and hexadecimal only.
/// A runner joins this onto its work directory and deletes that directory whole, so anything
/// but hex (`..`, a separator, a drive letter) could escape it.
pub fn is_change_id(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A relative path a server sent, safe to join onto a local directory: non-empty, and every
/// component a plain name. Splits on both `/` and `\` so a Windows separator cannot slip through,
/// and refuses an empty component (so a leading separator, i.e. an absolute path), `.`, `..`, a
/// drive letter (`:`) and a NUL.
pub fn is_plain_relpath(s: &str) -> bool {
    !s.is_empty()
        && s.split(['/', '\\'])
            .all(|seg| !seg.is_empty() && seg != "." && seg != ".." && !seg.contains([':', '\0']))
}

/// A short machine word a server sent, safe as part of a local file name: non-empty, lowercase
/// ASCII letters and `_` only. Used for the reasons a task waits (`handoff`, `changes_requested`,
/// …), which a session-start hook turns into a file name without asking.
pub fn is_plain_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

pub fn av_home() -> PathBuf {
    margincode_agentrun::slots::av_home()
}

fn home() -> PathBuf {
    home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// The user's home: `$HOME`, else `%USERPROFILE%` (Windows sets no `HOME` outside Git Bash).
pub fn home_dir() -> Option<PathBuf> {
    margincode_agentrun::slots::home_dir()
}

pub(crate) fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Claude Code's folder in `home`: `$CLAUDE_CONFIG_DIR` when this person moved it, else
/// `~/.claude`.
pub(crate) fn claude_dir(home: &Path) -> PathBuf {
    moved_claude_dir(home).unwrap_or_else(|| home.join(".claude"))
}

/// The file with Claude Code's MCP servers: beside `~/.claude`, but in a folder that was moved.
pub(crate) fn claude_json(home: &Path) -> PathBuf {
    moved_claude_dir(home)
        .unwrap_or_else(|| home.to_path_buf())
        .join(".claude.json")
}

/// Whether that is another folder than `~/.claude`: the variable may name that very one.
fn claude_is_elsewhere(home: &Path) -> bool {
    let (now, usual) = (claude_dir(home), home.join(".claude"));
    now != usual && real(&now).is_none_or(|now| real(&usual) != Some(now))
}

/// The variable speaks of this person's home alone, not of another `home`.
fn moved_claude_dir(home: &Path) -> Option<PathBuf> {
    env_path("CLAUDE_CONFIG_DIR").filter(|_| home_dir().as_deref() == Some(home))
}

fn local(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

pub(crate) fn healthy(client: &Client) -> bool {
    client.get_text("/healthz").is_ok()
}

pub(crate) fn local_port(url: &str) -> Option<u16> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split('/').next().unwrap_or_default();
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (authority, 80),
    };
    matches!(host, "localhost" | "127.0.0.1" | "[::1]").then_some(port)
}

fn dashboard(url: &str) -> String {
    format!("{}/ui", url.trim_end_matches('/'))
}

fn daemon_bin() -> Result<PathBuf> {
    if let Some(bin) = env_path("AV_DAEMON_BIN") {
        return Ok(bin);
    }
    let name = format!("margincode-daemon{}", std::env::consts::EXE_SUFFIX);
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(&name)));
    let on_path = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join(&name))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    sibling
        .into_iter()
        .chain(on_path)
        .find(|p| p.is_file())
        .ok_or_else(|| {
            local(if cfg!(windows) {
                NO_SERVER_ON_WINDOWS.to_owned()
            } else {
                format!("cannot find {name} next to this program or on PATH (set AV_DAEMON_BIN)")
            })
        })
}

const NO_SERVER_ON_WINDOWS: &str = "\
Margincode's memory is kept by a small server, which has no Windows version. Pick one:

  WSL (Linux inside Windows), with your agent there too. In a WSL terminal, in your project's folder:
    curl -fsSL https://open.margincode.dev/install.sh | sh
    av init

  Docker Desktop, with your agent here on Windows. Start the server, then run `av init` again:
    docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/margincode-dev/open-margincode

More: https://github.com/margincode-dev/open-margincode/blob/main/docs/install.md#windows";

/// Whether the process in `daemon.pid` is the daemon `av up` started: the file stays when the
/// machine stops, and another program may have the number by then.
#[cfg(unix)]
fn started_here() -> bool {
    let Ok(pid) = std::fs::read_to_string(av_home().join("daemon.pid")) else {
        return false;
    };
    Command::new("ps")
        .args(["-o", "args=", "-p", pid.trim()])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .any(|arg| arg.ends_with("margincode-daemon"))
        })
}

#[cfg(not(unix))]
fn started_here() -> bool {
    false
}

/// Starts the daemon unless one answers. One of an older version that `av up` started is
/// replaced: after an update of `av` it would otherwise run on until someone stops it.
pub fn up(client: &Client, url: &str) -> Result<()> {
    if let Some(running) = client.running_version() {
        let old = older(&running, VERSION);
        if old && local_port(url).is_some() && started_here() {
            println!("the daemon at {url} is version {running}, this av {VERSION}: restarting it");
            down(client, url)?;
        } else {
            println!(
                "daemon already running at {url} (dashboard: {})",
                dashboard(url)
            );
            if old {
                eprintln!(
                    "av: warning: it is version {running} and this av is {VERSION}, and `av up` did not start it: stop it where it was started, then run `av up`"
                );
            } else if older(VERSION, &running) {
                eprintln!(
                    "av: warning: it is version {running} and this av is {VERSION}: update av"
                );
            }
            return Ok(());
        }
    }
    let port = local_port(url).ok_or_else(|| {
        local(format!(
            "av up starts a daemon on this machine, but AV_URL is {url}; unset it or use localhost"
        ))
    })?;
    let bin = daemon_bin()?;
    let home_dir = av_home();
    std::fs::create_dir_all(&home_dir)
        .map_err(|e| local(format!("cannot create {}: {e}", home_dir.display())))?;
    let log_path = home_dir.join("daemon.log");
    if let Err(e) = rotate_log(&log_path, LOG_MAX_BYTES) {
        eprintln!("av: could not rotate {}: {e}", log_path.display());
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| local(format!("cannot open {}: {e}", log_path.display())))?;
    let log_offset = log.metadata().map(|m| m.len()).unwrap_or(0);
    let mut cmd = Command::new(&bin);
    cmd.env("AV_HOME", &home_dir)
        .env("AV_LISTEN", format!("127.0.0.1:{port}"))
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| local(e.to_string()))?)
        .stderr(log);
    if env_path("AV_STORE_ROOT").is_none() {
        cmd.env("AV_STORE_ROOT", home_dir.join("store"));
    }
    if env_path("AV_WS_ROOT").is_none() {
        cmd.env("AV_WS_ROOT", home().join("ws"));
    }
    #[cfg(unix)]
    {
        // its own process group: Ctrl-C in this terminal must not stop it
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| local(format!("cannot start {}: {e}", bin.display())))?;
    let pid_path = home_dir.join("daemon.pid");
    std::fs::write(&pid_path, child.id().to_string())
        .map_err(|e| local(format!("cannot write {}: {e}", pid_path.display())))?;
    let since = Instant::now();
    loop {
        if healthy(client) {
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            let _ = std::fs::remove_file(&pid_path);
            return Err(local(format!(
                "the daemon exited ({status}) before it was ready; {}:\n{}",
                log_path.display(),
                log_tail(&log_path, log_offset)
            )));
        }
        if since.elapsed() > UP_TIMEOUT {
            return Err(local(format!(
                "the daemon (pid {}) is not answering at {url} after {}s; see {}",
                child.id(),
                UP_TIMEOUT.as_secs(),
                log_path.display()
            )));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    println!(
        "daemon running at {url} (pid {}; dashboard: {}; log: {})",
        child.id(),
        dashboard(url),
        log_path.display()
    );
    Ok(())
}

const LOG_MAX_BYTES: u64 = 50 * 1024 * 1024;

fn rotate_log(path: &Path, max: u64) -> std::io::Result<bool> {
    match std::fs::metadata(path) {
        Ok(m) if m.len() > max => {
            let mut old = path.as_os_str().to_owned();
            old.push(".1");
            let old = PathBuf::from(old);
            if old.exists() {
                std::fs::remove_file(&old)?;
            }
            std::fs::rename(path, &old)?;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn log_tail(path: &Path, offset: u64) -> String {
    let text = std::fs::read(path).unwrap_or_default();
    let new = String::from_utf8_lossy(text.get(offset as usize..).unwrap_or_default()).into_owned();
    let lines: Vec<&str> = new.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

pub fn down(client: &Client, url: &str) -> Result<()> {
    let pid_path = av_home().join("daemon.pid");
    let Ok(text) = std::fs::read_to_string(&pid_path) else {
        if healthy(client) {
            return Err(local(format!(
                "a daemon answers at {url}, but `av up` did not start it (no {}); stop it where it was started",
                pid_path.display()
            )));
        }
        println!("no daemon running");
        return Ok(());
    };
    let pid = text.trim().to_owned();
    if !alive(&pid) {
        let _ = std::fs::remove_file(&pid_path);
        println!("no daemon running (removed a stale {})", pid_path.display());
        return Ok(());
    }
    signal(&pid, "-TERM")?;
    let since = Instant::now();
    while alive(&pid) {
        if since.elapsed() > DOWN_TIMEOUT {
            return Err(local(format!(
                "daemon (pid {pid}) still running {}s after SIGTERM",
                DOWN_TIMEOUT.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_file(&pid_path);
    println!("daemon stopped (pid {pid})");
    Ok(())
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(unix)]
fn signal(pid: &str, sig: &str) -> Result<()> {
    let status = Command::new("kill")
        .args([sig, pid])
        .status()
        .map_err(|e| local(format!("kill {sig} {pid}: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(local(format!("kill {sig} {pid} failed")))
    }
}

#[cfg(not(unix))]
fn alive(_pid: &str) -> bool {
    false
}

#[cfg(not(unix))]
fn signal(pid: &str, _sig: &str) -> Result<()> {
    Err(local(format!(
        "av down is not supported on this platform; stop process {pid} yourself"
    )))
}

pub fn repo_name(dir: &Path) -> String {
    let raw = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_start_matches(['.', '-']).to_owned();
    if trimmed.is_empty() {
        "repo".to_owned()
    } else {
        trimmed
    }
}

/// The root of the git checkout `dir` is in.
pub(crate) fn checkout_root(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|d| d.join(".git").exists())
}

/// The name the project of the git root `root` should have at the address `url`: the one given to
/// `av login --name`, else its folder's, or for a linked worktree that of the main checkout.
pub(crate) fn project_name(url: &str, root: &Path) -> String {
    crate::login::chosen_name(root, url).unwrap_or_else(|| folder_name(root))
}

/// The name of the folder of the git root `root`, or for a linked worktree that of its main
/// checkout.
pub(crate) fn folder_name(root: &Path) -> String {
    repo_name(main_checkout(root).as_deref().unwrap_or(root))
}

/// Whether the daemon `av up` runs on this machine holds the project of the git root `root`, read
/// from its store on disk (`$AV_HOME/store/<name>`), so also while it is down.
pub(crate) fn in_lite_store(url: &str, root: &Path) -> bool {
    let store = env_path("AV_STORE_ROOT").unwrap_or_else(|| av_home().join("store"));
    local_port(url).is_some() && store.join(project_name(url, root)).is_dir()
}

/// The git root holding `dir` and the daemon's name for that repository: the one given to
/// `av login --name` and no other, else `repo_in`. `None`
/// outside a git repository or when the daemon lacks it; an error when the daemon does not answer.
pub(crate) fn known_repo(client: &Client, dir: &Path) -> Result<Option<(PathBuf, String)>> {
    let Some(root) = checkout_root(dir) else {
        return Ok(None);
    };
    let repos = client.get("/v1/repos", &[])?;
    let name = match crate::login::chosen_name(root, client.base()) {
        Some(name) => repos
            .as_array()
            .is_some_and(|all| all.iter().any(|r| r["name"] == name.as_str()))
            .then_some(name),
        None => repo_in(&repos, root),
    };
    Ok(name.map(|name| (root.to_path_buf(), name)))
}

/// `p` canonical, without the `\\?\` Windows puts before a drive letter there.
pub(crate) fn real(p: &Path) -> Option<PathBuf> {
    let p = std::fs::canonicalize(p).ok()?;
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => Some(PathBuf::from(rest)),
        _ => Some(p),
    }
}

/// The main checkout of the linked git worktree whose root is `root`; `None` for any other
/// directory, or when the repository does not link back to `root` (a `.git` file that came with
/// downloaded files must not reach another repository's login and memory).
pub(crate) fn main_checkout(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    let link = std::fs::read_to_string(&dot_git).ok()?;
    let git_dir = root.join(link.strip_prefix("gitdir:")?.trim());
    let linked = |file: &str| {
        let to = std::fs::read_to_string(git_dir.join(file)).ok()?;
        real(&git_dir.join(to.trim()))
    };
    if linked("gitdir")? != real(&dot_git)? {
        return None;
    }
    let common = linked("commondir")?;
    (common.file_name()? == ".git").then(|| common.parent().map(Path::to_path_buf))?
}

/// The lines `git ARGS` prints in `dir`; `None` when it fails.
fn git_lines(dir: &Path, args: &[&str]) -> Option<Vec<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        // a partial clone would ask its remote for each commit it lacks
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    Some(text.lines().map(str::to_owned).collect())
}

/// Whether none of `commits` is in the git repository at `root`. False when git cannot say.
fn has_none_of(root: &Path, commits: &[&str]) -> bool {
    let args = [&["rev-list", "--no-walk", "--ignore-missing"], commits].concat();
    !commits.is_empty() && git_lines(root, &args).is_some_and(|found| found.is_empty())
}

/// Whether the repo `repo` of the daemon, named like the git root `root`, was imported from a
/// checkout on this machine that shares no history with it: not its newest commit, nor its first
/// one. A checkout that is gone may be this one before it moved.
fn is_another_project(repo: &Value, root: &Path) -> bool {
    let Some(source) = repo["git_source"].as_str().map(Path::new) else {
        return false;
    };
    if !source.join(".git").exists() {
        return false;
    }
    let commits: Vec<String> = [
        &["rev-parse", "HEAD"][..],
        &["rev-list", "--max-parents=0", "HEAD"],
    ]
    .iter()
    .filter_map(|args| git_lines(source, args))
    .flatten()
    .collect();
    let commits: Vec<&str> = commits.iter().map(String::as_str).collect();
    has_none_of(root, &commits)
}

/// The repo of `repos` (`GET /v1/repos`) called `name`.
fn repo_called<'a>(repos: &'a Value, name: &str) -> Option<&'a Value> {
    repos.as_array()?.iter().find(|r| r["name"] == name)
}

/// The repo of `repos` imported from the git root `root`.
fn imported_from<'a>(repos: &'a Value, root: &Path) -> Option<&'a Value> {
    let source = root.to_string_lossy();
    repos
        .as_array()?
        .iter()
        .find(|r| r["git_source"] == source.as_ref())
}

/// The name of the repository of `repos` (`GET /v1/repos`) that is the git root `root` or, for a
/// linked worktree, its main checkout: the one imported from it (`git_source`), else the one
/// named as `repo_name` names it, unless that is another project ([`is_another_project`]).
pub(crate) fn repo_in(repos: &Value, root: &Path) -> Option<String> {
    let main = main_checkout(root);
    let named =
        |root: &Path| repo_called(repos, &repo_name(root)).filter(|r| !is_another_project(r, root));
    let found = imported_from(repos, root)
        .or_else(|| imported_from(repos, &real(root)?))
        .or_else(|| imported_from(repos, main.as_deref()?))
        .or_else(|| main.as_deref().and_then(named))
        .or_else(|| named(root))?;
    found["name"].as_str().map(str::to_owned)
}

/// The repo `av init` adds: its name and the path the daemon imports (defaults: from the git root).
pub struct Repo<'a> {
    pub name: Option<&'a str>,
    pub source: Option<&'a str>,
}

/// The name to add the git root `root` under: that of the repo imported from it, else its
/// folder's; when another project has that one, with the parent folder's in front, then a number.
fn name_for(repos: &Value, root: &Path) -> String {
    if let Some(name) = imported_from(repos, root).and_then(|r| r["name"].as_str()) {
        return name.to_owned();
    }
    let name = repo_name(root);
    let free = |name: &String| {
        repo_called(repos, name).is_none_or(|taken| !is_another_project(taken, root))
    };
    if free(&name) {
        return name;
    }
    let with_parent = format!("{}-{name}", repo_name(root.parent().unwrap_or(root)));
    std::iter::once(with_parent)
        .chain((2..).map(|n| format!("{name}-{n}")))
        .find(free)
        .expect("one of the numbers is free")
}

/// Refuses the project at `url` that has the name of the git root `root` when none of its last
/// commits is in `root`: two projects whose folders share a name would share one memory. (A
/// daemon on this machine is asked which checkout it imported instead: [`repo_in`].)
pub(crate) fn refuse_another_project(client: &Client, url: &str, root: &Path) -> Result<()> {
    let repo = folder_name(root);
    let log = match local_port(url) {
        None => client.get(&format!("/v1/repos/{repo}/log"), &[("limit", "200")]),
        Some(_) => return Ok(()),
    };
    let log = log.unwrap_or_default();
    let commits: Vec<&str> = log["commits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["change"].as_str())
        .collect();
    if has_none_of(root, &commits) {
        return Err(local(format!(
            "this folder is not connected: the project `{repo}` at {url} shares no commit with \
             it, so it looks like another project of the same name. If it is this one, run this \
             again with --name {repo}. If not, add this one there under another name, then run \
             this again with --name and that name"
        )));
    }
    Ok(())
}

/// The repo of `av init` against a daemon on another machine. That daemon reads `git_source` on
/// its own side, so this directory is never sent as one: the repo is `name`, else the one named
/// after this git root, when the daemon has it, and none otherwise.
fn remote_repo(client: &Client, url: &str, name: Option<&str>) -> Result<Option<String>> {
    let root = git_root().ok();
    if let (None, Some(root)) = (name, &root) {
        refuse_another_project(client, url, root)?;
    }
    let wanted = name
        .map(str::to_owned)
        .or_else(|| root.map(|root| folder_name(&root)));
    if let Some(repo) = &wanted
        && client
            .get(&format!("/v1/repos/{repo}/log"), &[("limit", "1")])
            .is_ok()
    {
        println!("repo {repo} already added");
        return Ok(wanted);
    }
    let has: Vec<String> = client
        .get("/v1/repos", &[])
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r["name"].as_str().map(str::to_owned))
        .collect();
    let some = !has.is_empty();
    let has = if some {
        has.join(", ")
    } else {
        "none it lists".to_owned()
    };
    if let Some(repo) = name {
        return Err(local(format!(
            "the daemon at {url} has no repo `{repo}` (it has: {has}). It reads paths on its own \
             machine, so `av init` adds no repo from this one: pass --name with a repo it has, \
             send this one with `av send`, or pass --source PATH with the path as the daemon sees \
             it"
        )));
    }
    if let Some(repo) = &wanted
        && some
    {
        println!(
            "no repo added: {url} has no repo named `{repo}` (it has: {has}). Send this project \
             there with `av send`, or run this again with --name and the one this folder holds"
        );
        return Ok(None);
    }
    println!(
        "no repo added: {url} does not have this project yet (it has: {has}), so nothing is \
         remembered for it. Send it there with `av send`, then start your agent again. (If that \
         machine can read the project at a path of its own: --source PATH)"
    );
    Ok(None)
}

/// `mcp_json` is the file for [`Agent::McpJson`]; `agent_name` is written as `X-Av-Agent`, and
/// each agent CLI's own name is when none was given. `claude_plugin`: Claude Code runs av's
/// hooks from the margincode plugin, as it does when its user settings turn that plugin on.
/// `cursor_project`: Cursor's hooks also go into this repository's `.cursor/hooks.json`. The
/// repo's name, if there is one.
#[allow(clippy::too_many_arguments)]
pub fn init(
    client: &Client,
    url: &str,
    token: Option<&str>,
    Repo { name, source }: Repo,
    agents: &[Agent],
    mcp_json: Option<&Path>,
    agent_name: &str,
    claude_plugin: bool,
    cursor_project: bool,
) -> Result<Option<String>> {
    let repo = if local_port(url).is_none() && source.is_none() {
        if !healthy(client) {
            return Err(CliError::Unreachable {
                url: url.to_owned(),
                detail: "no answer on /healthz".into(),
            });
        }
        remote_repo(client, url, name)?
    } else {
        Some(add_repo(client, url, name, source)?)
    };
    wire(
        url,
        token,
        agents,
        mcp_json,
        agent_name,
        claude_plugin,
        cursor_project,
    )?;
    if agents.contains(&Agent::Claude) {
        println!(
            "A one-shot run (claude -p) waits at its end for more work: run it with AV_HOOK_WAIT_SECS=0"
        );
    }
    let others = crate::start::installed_but(agents);
    if others.is_empty() {
        println!("Another agent later: `av init --for NAME` (the names: `av init --help`)");
    } else {
        let flags: String = others
            .iter()
            .map(|a| format!(" --for {}", crate::doctor::value_name(*a)))
            .collect();
        println!(
            "Also on this computer: {}. To share this memory with {}: av init{flags}",
            crate::start::names(&others),
            if others.len() == 1 { "it" } else { "them" },
        );
    }
    Ok(repo)
}

fn mcp_url(url: &str) -> String {
    format!("{}/mcp", url.trim_end_matches('/'))
}

/// Writes av's hooks and MCP server into the config of each of `agents`; the arguments are
/// `init`'s.
pub(crate) fn wire(
    url: &str,
    token: Option<&str>,
    agents: &[Agent],
    mcp_json: Option<&Path>,
    agent_name: &str,
    claude_plugin: bool,
    cursor_project: bool,
) -> Result<()> {
    const READS_ENV: &str = " (reads the token from AV_TOKEN when it starts)";
    let named = (agent_name != DEFAULT_AGENT).then_some(agent_name);
    let mcp_url = mcp_url(url);
    let codex_home = env_path("CODEX_HOME");
    let xdg_config_home = env_path("XDG_CONFIG_HOME");
    let claude_plugin =
        claude_plugin || claude_plugin_enabled(&claude_dir(&home()).join("settings.json"));
    for &agent in agents {
        let path = match agent {
            Agent::McpJson => mcp_json
                .ok_or_else(|| local("--for mcp-json needs --path FILE"))?
                .to_path_buf(),
            other => other
                .config_path(&home(), codex_home.clone(), xdg_config_home.clone())
                .expect("every agent but mcp-json has a home config"),
        };
        let token_set = token.is_some();
        // a login's token is in no agent's environment, so the entry holds it; one given with
        // --token or AV_TOKEN is only named
        let entry_token = token.map(|t| match crate::login::stored(url) {
            Some(login) if login.token == t => t,
            _ => agents::ENV_TOKEN,
        });
        match agent {
            Agent::Claude => {
                if !claude_plugin {
                    install_claude_hooks(&path)?;
                    println!("Claude Code hooks: {}", path.display());
                } else if strip_claude_hooks(&path)? {
                    println!(
                        "Claude Code hooks: the margincode plugin runs them; removed av's from {} \
                         so none fires twice",
                        path.display()
                    );
                } else {
                    println!("Claude Code hooks: the margincode plugin runs them");
                }
                // the default name is no one's: MCP then names the session after the client
                claude_mcp(&mcp_url, token, named);
            }
            Agent::Codex => {
                let hooks_path =
                    install_codex_hooks(path.parent().expect("the config file is in a directory"))?;
                println!(
                    "Codex hooks: {} (Codex runs them once you trust them: type /hooks in codex)",
                    hooks_path.display()
                );
                agents::install_codex(&path, &mcp_url, named.unwrap_or("codex"), entry_token)?
            }
            Agent::Grok => {
                agents::install_grok(&path, &mcp_url, named.unwrap_or("grok"), entry_token)?;
                let home_dir = home();
                let hooks_path = home_dir.join(".grok/hooks/av.json");
                // Grok reads ~/.claude, wherever Claude Code's own folder is
                let claude_hooks = (agents.contains(&Agent::Claude)
                    && !claude_is_elsewhere(&home_dir))
                .then_some(!claude_plugin);
                let more = if install_grok_hooks(&home_dir, claude_hooks)? {
                    String::new()
                } else {
                    let settings = home_dir.join(".claude/settings.json");
                    format!(" (it reads the others from {})", settings.display())
                };
                println!("Grok Build hooks: {}{more}", hooks_path.display());
                let cursor = home_dir.join(".cursor/hooks.json");
                if !more.is_empty() || agents.contains(&Agent::Cursor) || cursor.exists() {
                    println!(
                        "  Grok may say \"Hooks loaded with … errors\" when it starts: it also reads \
                         the hooks of Claude Code and Cursor and does not run all of them. That is \
                         harmless"
                    );
                }
            }
            Agent::Gemini => {
                let name = named.unwrap_or("gemini");
                install_gemini_hooks(&path, name)?;
                println!("Gemini CLI hooks: {}", path.display());
                agents::install_gemini(&path, &mcp_url, name, entry_token)?
            }
            Agent::Cursor => {
                let name = named.unwrap_or("cursor");
                let dir = path.parent().expect("the config file is in a directory");
                let hooks_path = install_cursor_hooks(dir, name, false)?;
                println!("Cursor hooks: {}", hooks_path.display());
                if cursor_project {
                    let project = install_cursor_hooks(&git_root()?.join(".cursor"), name, true)?;
                    println!(
                        "Cursor project hooks: {} (once committed, they reach everyone who \
                         clones the repository)",
                        project.display()
                    );
                } else {
                    println!(
                        "  cursor-agent (the CLI) may not load that user file (a user report, \
                         forum topic 177989): `av init --for cursor --cursor-project` also writes \
                         them into this repository's .cursor/hooks.json"
                    );
                }
                agents::install_url_server(&path, &mcp_url, name, token)?
            }
            Agent::Antigravity => {
                let hooks_path = install_antigravity_hooks(&home())?;
                println!("Antigravity hooks: {}", hooks_path.display());
                agents::install_url_server(&path, &mcp_url, named.unwrap_or("antigravity"), token)?
            }
            Agent::Opencode => {
                // first, so a config av cannot edit (the entry then added by hand) has the hooks
                let av_bin = std::env::current_exe()
                    .map_err(|e| local(format!("cannot find av's own path: {e}")))?;
                let config_dir = path.parent().expect("the config file is in a directory");
                let plugin = agents::install_opencode_plugin(config_dir, &av_bin)?;
                println!("OpenCode plugin: {}", plugin.display());
                agents::install_opencode(&path, &mcp_url, named.unwrap_or("opencode"), token)?;
                if find("opencode").is_some_and(|p| is_opencode_1(&p)) {
                    println!(
                        "The `opencode` here is OpenCode 1, and av works with OpenCode 2: \
                         install it as https://opencode.ai/docs says"
                    );
                }
            }
            Agent::McpJson => agents::install_mcp_json(&path, &mcp_url, agent_name, token_set)?,
        }
        if agent != Agent::Claude {
            let note = match (agent, token_set) {
                (_, false) => "",
                (Agent::Codex | Agent::Grok | Agent::Gemini, true)
                    if entry_token == Some(agents::ENV_TOKEN) =>
                {
                    READS_ENV
                }
                (Agent::McpJson, true) => READS_ENV,
                (_, true) => {
                    " (the token is written into the file: run `av init` again when it changes)"
                }
            };
            println!(
                "{} MCP server `{}`: {}{note}",
                agent.name(),
                agents::SERVER,
                path.display(),
            );
        }
        // OpenCode loads opencode.jsonc after opencode.json, and the later file's server wins
        let jsonc = path.with_extension("jsonc");
        if agent == Agent::Opencode && jsonc.exists() {
            println!(
                "OpenCode also reads {}: an mcp.servers.av entry there overrides this one",
                jsonc.display()
            );
        }
    }
    Ok(())
}

/// The end of `av init` and `av login`: what to do next, after everything they set up. `repo` is
/// what [`init`] returned.
pub fn print_next(client: &Client, url: &str, repo: Option<&str>) {
    // a task's workspace is on the daemon's machine: from another one, work in a checkout
    let (checkout, dir) = if local_port(url).is_none() {
        (" --checkout DIR", "DIR")
    } else {
        ("", "<the workspace it prints>")
    };
    // the lookup the hooks do: only then do agent sessions in this checkout get its memory
    let memory_here = repo.is_some()
        && std::env::current_dir()
            .ok()
            .and_then(|dir| known_repo(client, &dir).ok().flatten())
            .is_some_and(|(_, known)| Some(known.as_str()) == repo);
    let dashboard = dashboard(url);
    if memory_here {
        println!(
            "\nNext: restart your agent in this folder and ask it: what do you remember about this project?\n\
             See it yourself: `av why PATH` (the notes about a file), `av search WORDS`, or {dashboard}\n\
             Several agents at once, each in its own copy of the project: `av task start --help`"
        );
        if let Some(line) = crate::checks::init_line(url) {
            println!("{line}");
        }
        return;
    }
    println!(
        "\nNext: start a task and work in its workspace (or let the agent call the `start_task` tool):\n  \
         av task start --repo {} --title \"Add retry\" --goal \"retry failed calls with backoff\"{checkout}\n  \
         cd {dir} && claude   (or codex, grok, gemini, cursor-agent, agy, opencode)\n\
         Dashboard: {dashboard}",
        repo.unwrap_or("NAME"),
    );
}

/// Starts the daemon if this machine's is down, then adds the git repository of this directory
/// (or `source`) unless the daemon has it, or one of the name given.
fn add_repo(
    client: &Client,
    url: &str,
    name: Option<&str>,
    source: Option<&str>,
) -> Result<String> {
    let root = git_root()?;
    let from_here = source.is_none();
    if !healthy(client) {
        if local_port(url).is_none() {
            return Err(CliError::Unreachable {
                url: url.to_owned(),
                detail: "no answer on /healthz".into(),
            });
        }
        up(client, url)?;
    }
    // a linked worktree is its main checkout's project, unless it was added as one of its own
    let main = main_checkout(&root).filter(|_| from_here && name.is_none());
    let root = match main {
        Some(main) if imported_from(&client.get("/v1/repos", &[])?, &root).is_none() => main,
        _ => root,
    };
    let source = source.map_or_else(|| root.to_string_lossy().into_owned(), str::to_owned);
    let name = match name {
        Some(name) => name.to_owned(),
        None if from_here => {
            let name = name_for(&client.get("/v1/repos", &[])?, &root);
            let folder = repo_name(&root);
            if name != folder {
                println!("`{folder}` is another project here: this one is `{name}`");
            }
            name
        }
        None => repo_name(&root),
    };
    let exists = client
        .get(&format!("/v1/repos/{name}/log"), &[("limit", "1")])
        .is_ok();
    if exists {
        println!("repo {name} already added");
    } else {
        if from_here && !has_commit(&root) {
            return Err(local(
                "this git repository has no commit yet, and av reads the committed files. Commit \
                 your project (`git add .`, then `git commit -m \"First commit\"`) and run this \
                 again",
            ));
        }
        let added = client.post(
            "/v1/repos",
            &json!({"name": name, "git_source": source, "wait": false}),
        );
        match added {
            Err(CliError::Api {
                status: 400,
                message,
                ..
            }) if from_here && message.contains("on the daemon's side") => {
                send_instead(client, url, &root, &name)?;
                return Ok(name);
            }
            added => added.map_err(|e| crate::with_msys_hint(e, &source))?,
        };
        let r = crate::wait_import(client, &name)?;
        println!(
            "repo {name} added from {source} (main {}, {} files indexed)",
            r["main_change"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(12)
                .collect::<String>(),
            r["indexed_files"]
        );
    }
    Ok(name)
}

/// The daemon at this computer's address cannot read `root`: it runs in Docker, or as another
/// user. So the project is sent to it, once a person says yes: behind that address may also be a
/// tunnel to another machine.
fn send_instead(client: &Client, url: &str, root: &Path, name: &str) -> Result<()> {
    let project = Project::here(Some(name), false)?;
    let question = format!(
        "The server at {url} cannot read this folder: it runs in Docker, or as another user.\n\
         Send it {}, with the whole history and its authors' names and email addresses?",
        project.contents()
    );
    if !start::can_ask() || !start::yes(&question)? {
        let named = if name == folder_name(root) {
            String::new()
        } else {
            format!(" --name {name}")
        };
        return Err(local(format!(
            "nothing was sent, and the server at {url} cannot read this folder. To send it the \
             project, run `av send{named}`, then `av init{named}`"
        )));
    }
    println!("{}", crate::send::send(client, &project, false)?);
    Ok(())
}

pub fn git_root() -> Result<PathBuf> {
    find_git_root()?.ok_or_else(|| {
        local(
            "this folder is not inside a git repository. Go to your project's folder (cd) and run \
             this again. If the project is not in git yet, run `git init` there and commit its files \
             first",
        )
    })
}

/// The git root this folder is in, if any. The error is git's own for one it refuses, such as a
/// folder of another user.
pub fn find_git_root() -> Result<Option<PathBuf>> {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| local(format!("cannot run git: {e}")))?;
    if out.status.success() {
        let root = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        return Ok(Some(root.into()));
    }
    let why = String::from_utf8_lossy(&out.stderr);
    if why.contains("not a git repository (or any") {
        return Ok(None);
    }
    Err(local(format!("git refuses this folder: {}", why.trim())))
}

fn has_commit(root: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Our hook command (`av hook …`), or one `integrations/claude-code/install.sh` installed.
fn our_command(hook: &Value) -> bool {
    hook["command"]
        .as_str()
        .is_some_and(|c| c.contains("av hook ") || c.replace('\\', "/").contains("/av-hooks/"))
}

fn ours(entry: &Value) -> bool {
    entry["hooks"]
        .as_array()
        .is_some_and(|hooks| hooks.iter().any(our_command))
}

/// `entry` without av's commands, for a person may have added theirs to it; `None` when av's were
/// all it had.
fn without_ours(mut entry: Value) -> Option<Value> {
    if ours(&entry) {
        let commands = entry["hooks"].as_array_mut()?;
        commands.retain(|h| !our_command(h));
        if commands.is_empty() {
            return None;
        }
    }
    Some(entry)
}

/// The directory to find this `av` in later: the one on `PATH` that leads to it (a package
/// manager's link outlives the versioned directory it points to), else the program's own.
fn av_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let this = real(&exe)?;
    let on_path = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path).find(|dir| {
            dir.is_absolute()
                && real(&dir.join(exe.file_name().unwrap_or_default())) == Some(this.clone())
        })
    });
    on_path.or_else(|| exe.parent().map(Path::to_path_buf))
}

/// The hook command `command`, run with the directory of this `av` at the end of `PATH`: an agent
/// opened from the desktop, or a shell without the installer's line, does not have it there.
/// `export`, since Codex runs it in the user's shell and fish refuses a bare `PATH=…`. As it is on
/// Windows, whose installer sets the user's `PATH`, and for a directory `PATH` cannot hold.
fn finding_av(command: String) -> String {
    let dir = av_dir().map(|d| d.to_string_lossy().into_owned());
    match dir {
        Some(dir) if !cfg!(windows) && !dir.contains(':') => format!(
            "export PATH=\"$PATH\":{}; {command}",
            crate::hook::sh_quote(&dir)
        ),
        _ => command,
    }
}

/// Hook commands never fail the agent and do nothing where `av` is not installed. Each has a
/// timeout (`hook::timeout_secs`): the Stop hook's exceeds its wait for work, since Claude Code
/// discards the output of a hook it cancels.
/// `sub` may carry arguments after the subcommand (`session-start --outside-hook`).
fn hook(sub: &str) -> Value {
    let name = sub.split(' ').next().unwrap_or(sub);
    json!({
        "type": "command",
        "command": finding_av(format!("command -v av >/dev/null 2>&1 && av hook {sub}; exit 0")),
        "timeout": crate::hook::timeout_secs(name),
    })
}

/// `"shell": "bash"` is for Windows, where Claude Code would hand this sh command to PowerShell
/// without it when there is no Git Bash. Elsewhere it changes nothing, and Grok Build, which reads
/// this file too, counts it as an error in each hook.
fn claude_hook(sub: &str) -> Value {
    let mut h = hook(sub);
    if cfg!(windows) {
        h["shell"] = json!("bash");
    }
    h
}

/// In a task `av hook stop` can wait for work for minutes (`hook::DEFAULT_WAIT_SECS`), under a
/// bare "running Stop hooks".
fn claude_stop_hook() -> Value {
    let mut h = claude_hook("stop");
    h["statusMessage"] = json!("av waits for an answer or the next task, Esc ends the wait");
    h
}

/// `av hook idle`, which Claude Code runs in the background and which wakes the window when it
/// exits 2 (code.claude.com/docs/en/hooks, `asyncRewake`).
fn idle_hook() -> Value {
    let mut h = claude_hook("idle");
    h["command"] = json!(finding_av(format!(
        "command -v av >/dev/null 2>&1 && av hook idle; [ $? -eq {} ] && exit 2; exit 0",
        crate::hook::WAKE
    )));
    h["async"] = json!(true);
    h["asyncRewake"] = json!(true);
    h
}

/// The tools after which `av hook outside` reports outside content: web fetch and search, the
/// shells (it reports only a command that downloads) and every MCP tool (it skips av's own).
pub const OUTSIDE_MATCHER: &str = "^(WebFetch|WebSearch|Bash|PowerShell|mcp__.*)$";

/// Replaces earlier Margincode hooks; the previous file is kept as `settings.json.bak`. The
/// session-start hook says `--outside-hook`: only an install that also has the outside hook
/// tells the daemon so, and only its sessions' quiet records may say nothing outside was read.
pub fn install_claude_hooks(path: &Path) -> Result<()> {
    let mut settings = agents::read_json_object(path)?;
    let outside = || json!({ "matcher": OUTSIDE_MATCHER, "hooks": [claude_hook("outside")] });
    let add = [
        (
            "SessionStart",
            vec![json!({ "hooks": [claude_hook("session-start --outside-hook"), idle_hook()] })],
        ),
        (
            "UserPromptSubmit",
            vec![json!({ "hooks": [claude_hook("prompt")] })],
        ),
        (
            "PostToolUse",
            vec![
                json!({ "matcher": "Edit|Write|MultiEdit|NotebookEdit", "hooks": [claude_hook("post-edit")] }),
                outside(),
            ],
        ),
        // a tool call that fails fires this instead of PostToolUse (code.claude.com/docs/en/hooks)
        ("PostToolUseFailure", vec![outside()]),
        (
            "PreToolUse",
            vec![
                json!({ "matcher": "Read|Edit|MultiEdit|NotebookEdit", "hooks": [claude_hook("pre-read")] }),
            ],
        ),
        (
            "Stop",
            vec![json!({ "hooks": [claude_stop_hook(), idle_hook()] })],
        ),
        (
            "SessionEnd",
            vec![json!({ "hooks": [claude_hook("session-end")] })],
        ),
    ];
    let hooks = settings
        .as_object_mut()
        .expect("checked above")
        .entry("hooks")
        .or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for (event, entries) in add {
        let list = hooks
            .as_object_mut()
            .expect("an object")
            .entry(event)
            .or_insert_with(|| json!([]));
        let mut kept: Vec<Value> = list
            .as_array()
            .map(|a| a.iter().cloned().filter_map(without_ours).collect())
            .unwrap_or_default();
        kept.extend(entries);
        *list = Value::Array(kept);
    }
    let text = serde_json::to_string_pretty(&settings).expect("serializable") + "\n";
    agents::write_with_backup(path, &text)?;
    // Grok reads this file too: what `av init --for grok` wrote keeps only what is not in it.
    // Not on Windows, where Grok cannot run these.
    if !cfg!(windows)
        && let Some(home_dir) = claude_config_home(path)
    {
        let grok = home_dir.join(".grok/hooks/av.json");
        let had = has_hooks(&grok);
        strip_our_hooks_file(&grok)?;
        if had {
            install_grok_hooks(&home_dir, Some(true))?;
        }
    }
    Ok(())
}

/// Claude Code's settings at `path` turn on a plugin named `margincode`, from any marketplace
/// (`enabledPlugins`, keyed `plugin@marketplace`); that plugin carries av's hooks.
pub fn claude_plugin_enabled(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(settings) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    settings
        .get("enabledPlugins")
        .and_then(Value::as_object)
        .is_some_and(|plugins| {
            plugins
                .iter()
                .any(|(key, on)| key.split('@').next() == Some("margincode") && on == &json!(true))
        })
}

/// Takes av's hooks out of Claude Code's settings, keeping `settings.json.bak`; true when there
/// were any.
fn strip_claude_hooks(path: &Path) -> Result<bool> {
    let text = match hooks_without_ours(path)? {
        agents::Undo::Unchanged => return Ok(false),
        agents::Undo::Rewrite(text) => text,
        agents::Undo::Delete => "{}\n".to_owned(),
    };
    agents::write_with_backup(path, &text)?;
    Ok(true)
}

fn claude_config_home(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    if dir.file_name().and_then(|s| s.to_str()) != Some(".claude") {
        return None;
    }
    dir.parent().map(PathBuf::from)
}

/// Grok reads that file, so a second copy in `~/.grok/hooks` would fire twice.
pub(crate) fn claude_settings_have_ours(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(settings) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    settings
        .get("hooks")
        .and_then(Value::as_object)
        .is_some_and(|events| {
            events.values().any(|list| {
                list.as_array()
                    .is_some_and(|entries| entries.iter().any(ours))
            })
        })
}

/// Command line for an Antigravity hook: `sh -c` on Unix, `cmd /c` on Windows. Prints `{}` when
/// `av` is not installed so Antigravity still reads a JSON object on stdout.
fn antigravity_hook_cmd(sub: &str, windows: bool) -> String {
    if windows {
        format!("where av >nul 2>&1 && av hook {sub} || echo {{}}")
    } else {
        finding_av(format!(
            "command -v av >/dev/null 2>&1 && av hook {sub} || echo '{{}}'"
        ))
    }
}

/// Writes `SessionStart`, `PostToolUse` and `Stop` under top-level `"av"` in
/// `~/.gemini/config/hooks.json`, keeping other named hooks and a `.bak`. `PreToolUse` is left
/// out because Antigravity's contract requires a permission decision and has no context-only field.
pub fn install_antigravity_hooks(home_dir: &Path) -> Result<PathBuf> {
    let path = home_dir.join(".gemini/config/hooks.json");
    let win = cfg!(windows);
    let entry = json!({
        "SessionStart": [{
            "type": "command",
            "command": antigravity_hook_cmd("session-start", win),
            "timeout": crate::hook::timeout_secs("session-start"),
        }],
        "PostToolUse": [{
            "matcher": "edit_file|write_file|replace_file_content|multi_replace_file_content|write_to_file",
            "hooks": [{
                "type": "command",
                "command": antigravity_hook_cmd("post-edit", win),
            }],
        }],
        "Stop": [{
            "type": "command",
            "command": antigravity_hook_cmd("stop", win),
            "timeout": crate::hook::stop_timeout_secs(),
        }],
    });
    agents::edit_json(&path, false, |hooks| {
        hooks[agents::SERVER] = entry;
        Ok(())
    })?;
    Ok(path)
}

fn antigravity_hooks_without_ours(path: &Path) -> Result<agents::Undo> {
    let mut v = agents::read_json_object(path)?;
    let Some(obj) = v.as_object_mut() else {
        return Ok(agents::Undo::Unchanged);
    };
    if !obj.contains_key(agents::SERVER) {
        return Ok(agents::Undo::Unchanged);
    }
    obj.retain(|k, _| k != agents::SERVER);
    Ok(agents::json_undo(&v))
}

/// av's hooks in Gemini CLI's `settings.json`, beside other hooks and keys, with a `.bak`:
/// `SessionStart` (the pack) and `AfterAgent`, its end of a turn, which takes Claude Code's `Stop`
/// answer (its docs/hooks/reference.md). Its timeouts are in milliseconds, and it shows the `name`
/// while a hook runs. `AV_AGENT` gives the hook the name the MCP entry gives the session.
pub fn install_gemini_hooks(path: &Path, agent: &str) -> Result<()> {
    let entry = |sub: &str| {
        json!({ "hooks": [{
            "type": "command",
            "name": format!("av {sub}"),
            "command": gemini_hook_cmd(sub, agent, cfg!(windows)),
            "timeout": crate::hook::timeout_secs(sub).saturating_mul(1000),
        }] })
    };
    merge_hook_entries(
        path,
        &[
            ("SessionStart", entry("session-start")),
            ("AfterAgent", entry("stop")),
        ],
    )
}

/// Gemini CLI runs a hook with `bash -c`, and on Windows with PowerShell. It puts in the variables
/// a command names (`$PATH`) itself, so the other has no `$env:…`.
fn gemini_hook_cmd(sub: &str, agent: &str, win: bool) -> String {
    if win {
        return format!(
            "if (Get-Command av -ErrorAction SilentlyContinue) {{ Set-Item env:AV_AGENT '{}'; av hook \
             {sub} }}; exit 0",
            agent.replace('\'', "''")
        );
    }
    finding_av(format!(
        "command -v av >/dev/null 2>&1 && AV_AGENT={} av hook {sub}; exit 0",
        crate::hook::sh_quote(agent)
    ))
}

/// av's hooks in `hooks.json` of Codex's config dir (`$CODEX_HOME`, default `~/.codex`),
/// beside other tools' hooks, with a `.bak`. Codex runs `command` with `$SHELL -lc` and
/// `commandWindows` with `cmd /C`. It reads files through its shell tool, so the pre-read hook
/// sees only the files of an `apply_patch` (an edit), not a read. Codex runs none of them until
/// the person trusts them in `/hooks`; it trusts each by its place in the file and a hash, so a
/// second install writes the same bytes.
pub fn install_codex_hooks(codex_dir: &Path) -> Result<PathBuf> {
    let path = codex_dir.join("hooks.json");
    let codex_hook = |sub: &str| {
        let mut h = hook(sub);
        h["commandWindows"] = json!(format!("where av >nul 2>&1 && av hook {sub} || exit /b 0"));
        h
    };
    let add = [
        (
            "SessionStart",
            json!({ "hooks": [codex_hook("session-start")] }),
        ),
        (
            "UserPromptSubmit",
            json!({ "hooks": [codex_hook("prompt")] }),
        ),
        (
            "PreToolUse",
            json!({ "matcher": "apply_patch", "hooks": [codex_hook("pre-read")] }),
        ),
        (
            "PostToolUse",
            json!({ "matcher": "apply_patch", "hooks": [codex_hook("post-edit")] }),
        ),
        ("Stop", json!({ "hooks": [codex_hook("stop")] })),
        (
            "SessionEnd",
            json!({ "hooks": [codex_hook("session-end")] }),
        ),
    ];
    merge_hook_entries(&path, &add)?;
    Ok(path)
}

/// av's hooks in Cursor's hooks file `hooks.json` in `cursor_dir` (`~/.cursor`, or a
/// repository's `.cursor` for `av init --cursor-project`; Cursor runs both), beside
/// other hooks and keys, with a `.bak` (cursor.com/docs/hooks, read 2026-12-12): `sessionStart`
/// (the pack, as `additional_context`), `postToolUse` on `Write|Delete` (a checkpoint, notices as
/// `additional_context`), `stop` (`followup_message`) and `sessionEnd`. Cursor's entries are flat, its file
/// has `version: 1`, and it runs a user hook in `~/.cursor`, so the hook finds its task from the
/// payload's `cwd` or `workspace_roots`. `AV_AGENT` gives the hook the name the MCP entry gives
/// the session. There is no pre-read: no Cursor event both names the file read and passes text
/// to the agent. `shared`: the repository's file, which gets no path of this machine.
pub fn install_cursor_hooks(cursor_dir: &Path, agent: &str, shared: bool) -> Result<PathBuf> {
    write_cursor_hooks(cursor_dir, agent, shared, cfg!(windows))
}

/// Cursor's hook command for sh or, on Windows, for PowerShell, which it runs hooks with there
/// (cursor.com/docs/hooks, read 2026-12-30). Windows PowerShell 5.1 has no `&&`, and hands a
/// program `?` for every letter outside ASCII unless `$OutputEncoding` says UTF-8. Cursor pipes the
/// hook's input into the command, where it is `$input`. Without `av` both exit 0.
fn cursor_hook_cmd(sub: &str, agent: &str, windows: bool) -> String {
    if windows {
        format!(
            "$env:AV_AGENT = '{}'; $OutputEncoding = [System.Text.UTF8Encoding]::new($false); \
             $input | av hook {sub}; exit 0",
            agent.replace('\'', "''")
        )
    } else {
        finding_av(format!(
            "command -v av >/dev/null 2>&1 && AV_AGENT={} av hook {sub}; exit 0",
            crate::hook::sh_quote(agent)
        ))
    }
}

/// The one of a repository's file, which people on Windows, macOS and Linux share: sh and
/// PowerShell both read it, and Cursor pipes the input into a PowerShell command that starts with
/// a program.
fn shared_cursor_hook_cmd(sub: &str, agent: &str) -> String {
    let agent = crate::hook::sh_quote(agent);
    format!("av hook {sub} --agent {agent}; exit 0")
}

fn write_cursor_hooks(
    cursor_dir: &Path,
    agent: &str,
    shared: bool,
    windows: bool,
) -> Result<PathBuf> {
    let path = cursor_dir.join("hooks.json");
    let entry = |sub: &str| {
        let command = if shared {
            shared_cursor_hook_cmd(sub, agent)
        } else {
            cursor_hook_cmd(sub, agent, windows)
        };
        json!({ "command": command, "timeout": crate::hook::timeout_secs(sub) })
    };
    let mut post = entry("post-edit");
    post["matcher"] = json!("Write|Delete");
    let add = [
        ("sessionStart", entry("session-start")),
        ("postToolUse", post),
        ("stop", entry("stop")),
        ("sessionEnd", entry("session-end")),
    ];
    let mut doc = agents::read_json_object(&path)?;
    let obj = doc.as_object_mut().expect("checked above");
    if !obj.get("version").is_some_and(Value::is_u64) {
        obj.insert("version".into(), json!(1));
    }
    let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for (event, h) in add {
        let list = hooks
            .as_object_mut()
            .expect("an object")
            .entry(event)
            .or_insert_with(|| json!([]));
        let mut kept: Vec<Value> = list
            .as_array()
            .map(|a| a.iter().filter(|e| !our_command(e)).cloned().collect())
            .unwrap_or_default();
        kept.push(h);
        *list = Value::Array(kept);
    }
    let text = serde_json::to_string_pretty(&doc).expect("serializable") + "\n";
    if tracked_by_git(&path) {
        agents::write_into(&path, &text)
            .map_err(|e| local(format!("cannot write {}: {e}", path.display())))?;
    } else {
        agents::write_with_backup(&path, &text)?;
    }
    Ok(path)
}

/// Whether git tracks `path`: git then holds the file as it was before av, so no `.bak` is
/// needed beside it (a repository's `.cursor/hooks.json` is usually committed).
fn tracked_by_git(path: &Path) -> bool {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    dir.is_dir()
        && Command::new("git")
            .current_dir(dir)
            .args(["ls-files", "--error-unmatch", "--"])
            .arg(name)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// Cursor's hooks file without av's entries; with nothing but `version` left, the file goes.
fn cursor_hooks_without_ours(path: &Path) -> Result<agents::Undo> {
    let mut doc = agents::read_json_object(path)?;
    let Some(hooks) = doc.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(agents::Undo::Unchanged);
    };
    let mut changed = false;
    hooks.retain(|_, list| {
        let Some(entries) = list.as_array_mut() else {
            return true;
        };
        let before = entries.len();
        entries.retain(|e| !our_command(e));
        changed |= entries.len() != before;
        before == entries.len() || !entries.is_empty()
    });
    if !changed {
        return Ok(agents::Undo::Unchanged);
    }
    let obj = doc.as_object_mut().expect("an object");
    if obj["hooks"].as_object().is_some_and(|h| h.is_empty()) {
        obj.retain(|k, _| k != "hooks");
    }
    if obj.keys().all(|k| k == "version") {
        return Ok(agents::Undo::Delete);
    }
    Ok(agents::json_undo(&doc))
}

/// Writes into `~/.grok/hooks/av.json` the brief at a session's first tool call (`starts_here` in
/// `hook.rs`) and Stop. Returns false, and leaves Stop out, when Claude's settings will load av's
/// hooks, which Grok runs too: `claude_hooks` when this `av init` decides it (it wires Claude
/// Code), else as they are now.
pub fn install_grok_hooks(home_dir: &Path, claude_hooks: Option<bool>) -> Result<bool> {
    write_grok_hooks(home_dir, claude_hooks, cfg!(windows))
}

/// On Windows Grok runs hooks through PowerShell, and leaves out the `"shell": "bash"` of Claude's
/// (its guide, 10-hooks.md, 2.0.31): those fail there, so it gets its own beside them.
fn write_grok_hooks(home_dir: &Path, claude_hooks: Option<bool>, windows: bool) -> Result<bool> {
    let path = home_dir.join(".grok/hooks/av.json");
    let settings = home_dir.join(".claude/settings.json");
    let hook = |sub: &str| {
        let mut h = hook(sub);
        if windows {
            // `av` reads the input itself: PowerShell takes it only for a command with `$input`
            h["command"] = json!(format!("av hook {sub}; exit 0"));
        }
        h
    };
    let own_stop = windows || !claude_hooks.unwrap_or_else(|| claude_settings_have_ours(&settings));
    let mut add = vec![("PreToolUse", json!({ "hooks": [hook("session-start")] }))];
    if own_stop {
        add.push(("Stop", json!({ "hooks": [hook("stop")] })));
    }
    // an earlier av wrote other events
    strip_our_hooks_file(&path)?;
    merge_hook_entries(&path, &add)?;
    Ok(own_stop)
}

/// Whether Grok Build has the hook that gives its sessions the brief.
pub(crate) fn grok_gets_brief(home_dir: &Path) -> bool {
    let hooks = agents::read_json_object(&home_dir.join(".grok/hooks/av.json"));
    hooks.is_ok_and(|v| {
        v["hooks"]["PreToolUse"]
            .as_array()
            .is_some_and(|entries| entries.iter().any(ours))
    })
}

fn merge_hook_entries(path: &Path, add: &[(&str, Value)]) -> Result<()> {
    let mut settings = agents::read_json_object(path)?;
    let hooks = settings
        .as_object_mut()
        .expect("checked above")
        .entry("hooks")
        .or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for (event, entry) in add {
        let list = hooks
            .as_object_mut()
            .expect("an object")
            .entry(*event)
            .or_insert_with(|| json!([]));
        let mut kept: Vec<Value> = list
            .as_array()
            .map(|a| a.iter().cloned().filter_map(without_ours).collect())
            .unwrap_or_default();
        kept.push(entry.clone());
        *list = Value::Array(kept);
    }
    let text = serde_json::to_string_pretty(&settings).expect("serializable") + "\n";
    agents::write_with_backup(path, &text)
}

/// A missing file, or one that is not a JSON object, is left as it is; one that cannot be read
/// is an error.
fn strip_our_hooks_file(path: &Path) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(local(format!("cannot read {}: {e}", path.display()))),
    };
    if !serde_json::from_str::<Value>(&text).is_ok_and(|v| v.is_object()) {
        return Ok(());
    }
    agents::apply_undo(path, &hooks_without_ours(path)?)
}

/// Without our hook commands ([`take_our_hooks`]), and no file when nothing else is left.
fn hooks_without_ours(path: &Path) -> Result<agents::Undo> {
    let mut settings = agents::read_json_object(path)?;
    if !take_our_hooks(&mut settings) {
        return Ok(agents::Undo::Unchanged);
    }
    Ok(agents::json_undo(&settings))
}

/// Gemini CLI has its hooks and its MCP servers in one file.
fn gemini_without_ours(path: &Path) -> Result<agents::Undo> {
    let mut settings = agents::read_json_object(path)?;
    let hooks = take_our_hooks(&mut settings);
    if !agents::remove_server(&mut settings, &["mcpServers"]) && !hooks {
        return Ok(agents::Undo::Unchanged);
    }
    Ok(agents::json_undo(&settings))
}

/// Whether the settings file at `path` runs a hook of av's.
pub(crate) fn has_hooks(path: &Path) -> bool {
    agents::read_json_object(path).is_ok_and(|mut settings| take_our_hooks(&mut settings))
}

/// Takes our hook commands out of `settings`: an entry, event list or `hooks` object left empty
/// by that goes too. Another command in an entry of ours stays. Returns whether there was one.
fn take_our_hooks(settings: &mut Value) -> bool {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return false;
    };
    let mut changed = false;
    hooks.retain(|_, list| {
        let Some(entries) = list.as_array_mut() else {
            return true;
        };
        let before = entries.len();
        entries.retain_mut(|entry| {
            let Some(commands) = entry.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let n = commands.len();
            commands.retain(|h| !our_command(h));
            if commands.len() == n {
                return true;
            }
            changed = true;
            !commands.is_empty()
        });
        before == entries.len() || !entries.is_empty()
    });
    if changed && hooks.is_empty() {
        settings
            .as_object_mut()
            .expect("an object")
            .retain(|k, _| k != "hooks");
    }
    changed
}

/// The scripts `integrations/claude-code/install.sh` copies into `~/.claude/av-hooks/`.
const INSTALL_SH_HOOKS: [&str; 8] = [
    "session-start.sh",
    "prompt.sh",
    "pre-read.sh",
    "post-edit.sh",
    "outside.sh",
    "stop.sh",
    "session-end.sh",
    "idle.sh",
];

/// [`Step::what`] of an agent's MCP entry; every other step is a hook of some kind.
pub const MCP_SERVER: &str = "MCP server `av`";

/// One file `av uninstall` checks, and what it would do to it.
pub struct Step {
    pub path: PathBuf,
    pub what: &'static str,
    pub undo: Result<agents::Undo>,
}

/// What `av uninstall` would change for `agents`, under `home`; nothing is written. The order is
/// the order to apply it in (a directory after the files in it).
pub fn plan_uninstall(
    home: &Path,
    codex_home: Option<PathBuf>,
    xdg_config_home: Option<PathBuf>,
    agents: &[Agent],
    mcp_json: Option<&Path>,
) -> Vec<Step> {
    let mut steps = Vec::new();
    let server = MCP_SERVER;
    for &agent in agents {
        let path = match agent {
            Agent::McpJson => match mcp_json {
                Some(p) => p.to_path_buf(),
                None => continue,
            },
            other => other
                .config_path(home, codex_home.clone(), xdg_config_home.clone())
                .expect("every agent but mcp-json has a home config"),
        };
        match agent {
            Agent::Claude => {
                let undo = hooks_without_ours(&path);
                steps.push(Step {
                    path,
                    what: "av's hooks",
                    undo,
                });
                steps.extend(install_sh_steps(&claude_dir(home).join("av-hooks")));
            }
            Agent::Codex | Agent::Grok => {
                let hooks_path = path
                    .parent()
                    .expect("the config file is in a directory")
                    .join("hooks.json");
                let undo = agents::toml_without_server(&path);
                steps.push(Step {
                    path,
                    what: server,
                    undo,
                });
                if agent == Agent::Codex {
                    let undo = hooks_without_ours(&hooks_path);
                    steps.push(Step {
                        path: hooks_path,
                        what: "av's hooks",
                        undo,
                    });
                }
                if agent == Agent::Grok {
                    let path = home.join(".grok/hooks/av.json");
                    let undo = hooks_without_ours(&path);
                    steps.push(Step {
                        path,
                        what: "av's hooks",
                        undo,
                    });
                }
            }
            Agent::Gemini => {
                let undo = gemini_without_ours(&path);
                steps.push(Step {
                    path,
                    what: "av's hooks and MCP server `av`",
                    undo,
                });
            }
            Agent::Cursor | Agent::McpJson => {
                if agent == Agent::Cursor {
                    let hooks_path = path
                        .parent()
                        .expect("the config file is in a directory")
                        .join("hooks.json");
                    let undo = cursor_hooks_without_ours(&hooks_path);
                    steps.push(Step {
                        path: hooks_path,
                        what: "av's hooks",
                        undo,
                    });
                }
                let undo = agents::json_without_server(&path, &["mcpServers"]);
                steps.push(Step {
                    path,
                    what: server,
                    undo,
                });
            }
            Agent::Antigravity => {
                let hooks_path = home.join(".gemini/config/hooks.json");
                let undo = antigravity_hooks_without_ours(&hooks_path);
                steps.push(Step {
                    path: hooks_path,
                    what: "av's hooks",
                    undo,
                });
                let undo = agents::json_without_server(&path, &["mcpServers"]);
                steps.push(Step {
                    path,
                    what: server,
                    undo,
                });
            }
            Agent::Opencode => {
                let dir = path.parent().expect("the config file is in a directory");
                let (plugin, undo) = agents::opencode_plugin_undo(dir);
                steps.push(Step {
                    path: plugin,
                    what: "av's OpenCode plugin",
                    undo,
                });
                let undo = agents::json_without_server(&path, &["mcp", "servers"]);
                steps.push(Step {
                    path,
                    what: server,
                    undo,
                });
            }
        }
    }
    // an agent named twice, or a --path that is also a home config: plan each file once
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut seen = std::collections::HashSet::new();
    steps.retain(|s| seen.insert(real(&s.path)));
    // Antigravity ships this file empty, so it was there before av init, whichever agent names it
    let antigravity = Agent::Antigravity
        .config_path(home, None, None)
        .map(|p| real(&p));
    for step in &mut steps {
        if Some(real(&step.path)) == antigravity && matches!(step.undo, Ok(agents::Undo::Delete)) {
            step.undo = Ok(agents::Undo::Rewrite(String::new()));
        }
    }
    steps
}

/// The scripts `install.sh` copied into `dir` (regular files only: a symlink is not one of them),
/// then `dir` when they are all it holds and it is not itself a symlink.
fn install_sh_steps(dir: &Path) -> Vec<Step> {
    let mut steps = Vec::new();
    for name in INSTALL_SH_HOOKS {
        let script = dir.join(name);
        if std::fs::symlink_metadata(&script).is_ok_and(|m| m.file_type().is_file()) {
            steps.push(Step {
                path: script,
                what: "install.sh's hook",
                undo: Ok(agents::Undo::Delete),
            });
        }
    }
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return steps;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return steps,
        Err(e) => {
            steps.push(Step {
                path: dir.to_path_buf(),
                what: "install.sh's hook directory",
                undo: Err(local(format!("cannot read {}: {e}", dir.display()))),
            });
            return steps;
        }
    };
    let mut only_ours = true;
    for entry in entries {
        match entry {
            Ok(e) => {
                only_ours &= e.file_type().is_ok_and(|t| t.is_file())
                    && INSTALL_SH_HOOKS.iter().any(|n| e.file_name() == *n);
            }
            Err(e) => {
                steps.push(Step {
                    path: dir.to_path_buf(),
                    what: "install.sh's hook directory",
                    undo: Err(local(format!("cannot read {}: {e}", dir.display()))),
                });
                return steps;
            }
        }
    }
    if only_ours {
        steps.push(Step {
            path: dir.to_path_buf(),
            what: "install.sh's hook directory",
            undo: Ok(agents::Undo::Delete),
        });
    }
    steps
}

/// The copy of Cursor's hooks `av init --cursor-project` wrote into the repository at `root`.
pub(crate) fn cursor_project_step(root: &Path) -> Step {
    let path = root.join(".cursor/hooks.json");
    let undo = cursor_hooks_without_ours(&path);
    Step {
        path,
        what: "av's hooks",
        undo,
    }
}

/// `av uninstall`: takes out what `av init` added for `agents`, entry by entry, and says what it
/// left in place. A file it cannot read is named and makes the command fail after the others.
/// `cursor_project`: also this git repository's `.cursor/hooks.json`, which is otherwise left
/// as it is (it is usually committed) and named when it holds av's hooks.
pub fn uninstall(
    agents: &[Agent],
    mcp_json: Option<&Path>,
    cursor_project: bool,
    dry_run: bool,
) -> Result<()> {
    let home = home();
    let mut steps = plan_uninstall(
        &home,
        env_path("CODEX_HOME"),
        env_path("XDG_CONFIG_HOME"),
        agents,
        mcp_json,
    );
    if agents.contains(&Agent::Claude) && claude_is_elsewhere(&home) {
        // releases up to 0.0.17 wrote there wherever Claude Code's folder was
        let path = home.join(".claude/settings.json");
        steps.push(Step {
            undo: hooks_without_ours(&path),
            path,
            what: "av's hooks",
        });
    }
    let mut project_left = None;
    if cursor_project {
        let root =
            git_root().map_err(|_| local("--cursor-project runs inside a git repository"))?;
        steps.push(cursor_project_step(&root));
    } else if agents.contains(&Agent::Cursor)
        && let Ok(root) = git_root()
    {
        let step = cursor_project_step(&root);
        if matches!(
            step.undo,
            Ok(agents::Undo::Rewrite(_) | agents::Undo::Delete)
        ) {
            project_left = Some(step.path);
        }
    }
    let (mut changed, mut failed) = apply_steps(&steps, dry_run);
    let backups: Vec<PathBuf> = steps
        .iter()
        .map(|s| {
            let mut bak = s.path.as_os_str().to_owned();
            bak.push(".bak");
            PathBuf::from(bak)
        })
        .filter(|b| b.is_file())
        .collect();
    if agents.contains(&Agent::Claude) {
        match claude_mcp_remove(dry_run) {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(e) => {
                failed += 1;
                eprintln!("av: {e}");
            }
        }
    }
    if changed == 0 && failed == 0 {
        println!("nothing to remove: no av entries in the agent configs checked");
    } else if dry_run {
        println!("dry run: nothing changed");
    }
    let ws = env_path("AV_WS_ROOT").unwrap_or_else(|| home.join("ws"));
    println!(
        "Left in place: av's data (records, repositories) in {}, task workspaces in {}{}.",
        av_home().display(),
        ws.display(),
        if backups.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = backups.iter().map(|b| b.display().to_string()).collect();
            format!(
                ", and the backups av init kept ({}; Antigravity's and OpenCode's can hold the token)",
                names.join(", ")
            )
        }
    );
    if let Some(path) = project_left {
        println!(
            "Left in place: av's hooks in {} (this repository's, usually committed): \
             `av uninstall --for cursor --cursor-project` takes them out (with --dry-run, it shows \
             what it would do first)",
            path.display()
        );
    }
    if av_home().join("daemon.pid").exists() {
        println!("A daemon `av up` started may still be running: `av down` stops it.");
    }
    println!("To remove those and the binaries: {UNINSTALL_DOCS}");
    if failed > 0 {
        return Err(local(format!(
            "{failed} config(s) could not be checked or changed; see above"
        )));
    }
    Ok(())
}

/// Prints and (unless `dry_run`) applies each step. A step that cannot be read or applied is
/// named on stderr and the others still run. Returns (changed, failed).
fn apply_steps(steps: &[Step], dry_run: bool) -> (usize, usize) {
    let (mut changed, mut failed) = (0, 0);
    for step in steps {
        let (verb, path) = (step.what, step.path.display());
        let undo = match &step.undo {
            Ok(agents::Undo::Unchanged) => continue,
            Ok(undo) => undo,
            Err(e) => {
                failed += 1;
                eprintln!("av: cannot check {path}: {e}; remove its `av` entry by hand");
                continue;
            }
        };
        let delete = *undo == agents::Undo::Delete;
        if dry_run {
            changed += 1;
            if delete {
                println!("would delete {path} ({verb})");
            } else {
                println!("would remove {verb} from {path}");
            }
            continue;
        }
        if let Err(e) = agents::apply_undo(&step.path, undo) {
            failed += 1;
            eprintln!("av: {e}; remove its `av` entry by hand");
            continue;
        }
        changed += 1;
        if delete {
            println!("deleted {path} ({verb})");
        } else {
            println!("removed {verb} from {path}");
        }
    }
    (changed, failed)
}

const UNINSTALL_DOCS: &str =
    "https://github.com/margincode-dev/open-margincode/blob/main/docs/install.md#uninstall";

/// Removes Claude Code's user-scope `av` MCP server through its CLI; true when there was one.
pub fn claude_mcp_remove(dry_run: bool) -> Result<bool> {
    let remove = ["mcp", "remove", "--scope", "user", "av"];
    match claude_quiet(&["mcp", "get", "av"]) {
        Err(_) => {
            println!(
                "Claude Code CLI not found; if it has an `av` MCP server: claude {}",
                remove.join(" ")
            );
            Ok(false)
        }
        Ok(s) if !s.success() => Ok(false),
        Ok(_) if dry_run => {
            println!("would run: claude {}", remove.join(" "));
            Ok(true)
        }
        Ok(_) => match claude_quiet(&remove) {
            Ok(s) if s.success() => {
                println!(
                    "removed Claude Code MCP server `av` (claude {})",
                    remove.join(" ")
                );
                Ok(true)
            }
            _ => Err(local(format!(
                "`claude {}` failed; Claude Code may hold `av` in another scope: claude mcp get av",
                remove.join(" ")
            ))),
        },
    }
}

/// Whether Claude Code has an `av` MCP server in any scope, by its own CLI.
pub(crate) fn claude_has_server() -> bool {
    claude_quiet(&["mcp", "get", agents::SERVER]).is_ok_and(|s| s.success())
}

fn claude_quiet(args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    // npm installs it on Windows as `claude.cmd`, which its bare name does not start
    Command::new(crate::start::find("claude").unwrap_or_else(|| "claude".into()))
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

pub const DEFAULT_AGENT: &str = "agent";

/// `agent` is sent as `X-Av-Agent`, so MCP calls are made under the name `av next` and the hooks
/// use, not under Claude Code's client name.
fn claude_mcp(mcp_url: &str, token: Option<&str>, agent: Option<&str>) {
    let args = claude_mcp_add_args(mcp_url, token, agent);
    // what is printed for a person to run: the token is never shown, the shell expands this
    let shown = claude_mcp_add_args(mcp_url, token.map(|_| "$AV_TOKEN"), agent)
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    match claude_quiet(&["mcp", "get", "av"]) {
        Err(_) => {
            println!("Claude Code CLI not found; to add the MCP server later: claude {shown}")
        }
        Ok(s) if s.success() => match agent {
            None => println!("Claude Code MCP server `av`: already configured"),
            Some(a) => println!(
                "Claude Code MCP server `av`: already configured, left as it is; for it to send \
                 X-Av-Agent: {a}, run `claude mcp remove --scope user av` and this again"
            ),
        },
        Ok(_) => {
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            match claude_quiet(&refs) {
                Ok(s) if s.success() => {
                    println!("Claude Code MCP server `av`: added (user scope, {mcp_url})")
                }
                _ => println!(
                    "Claude Code MCP server: `claude mcp add` failed; run it yourself: claude {shown}"
                ),
            }
        }
    }
}

fn claude_mcp_add_args(mcp_url: &str, token: Option<&str>, agent: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "mcp".to_owned(),
        "add".into(),
        "--transport".into(),
        "http".into(),
        "--scope".into(),
        "user".into(),
        "av".into(),
        mcp_url.to_owned(),
    ];
    if let Some(t) = token {
        args.push("--header".into());
        args.push(format!("Authorization: Bearer {t}"));
    }
    if let Some(a) = agent {
        args.push("--header".into());
        args.push(format!("X-Av-Agent: {a}"));
    }
    args
}

/// `POST /v1/repos/{repo}/seed`: the rule files' sections (`rules`) and at most `mine` records
/// of git history into the repo's memory, as one `Memory: ...` line and a line per refusal.
/// Nothing to do is `None`.
pub fn seed_memory(
    client: &Client,
    repo: &str,
    rules: bool,
    mine: usize,
) -> Result<Option<String>> {
    if !rules && mine == 0 {
        return Ok(None);
    }
    let mut body = json!({ "rules": rules });
    if mine > 0 {
        body["mine"] = json!(mine);
    }
    let r = client.post(&format!("/v1/repos/{}/seed", crate::urlencode(repo)), &body)?;
    Ok(Some(seed_report(&r, rules)))
}

fn seed_report(r: &Value, rules: bool) -> String {
    let count = |v: &Value| v.as_u64().unwrap_or(0);
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let noted = |what: &str, n: &Value| {
        let n = count(n);
        format!("{n} {what}{}", if n == 1 { "" } else { "s" })
    };
    let mut parts = Vec::new();
    if rules {
        let files: Vec<String> = list(&r["files"])
            .iter()
            .filter_map(|f| f.as_str().map(str::to_owned))
            .collect();
        let mut part = if files.is_empty() {
            "no rule file (such as CLAUDE.md) to read".to_owned()
        } else {
            format!(
                "{} from {}",
                noted("draft note", &r["notes"]),
                files.join(", ")
            )
        };
        for (n, what) in [
            (count(&r["already"]), "already there"),
            (list(&r["refused"]).len() as u64, "refused"),
            (list(&r["skipped"]).len() as u64, "files skipped"),
        ] {
            if n > 0 {
                part.push_str(&format!(", {n} {what}"));
            }
        }
        parts.push(part);
    }
    if !r["mined"].is_null() {
        parts.push(format!(
            "{} from git commit messages",
            noted("note", &r["mined"]["records"])
        ));
    }
    let mut out = format!("Memory: {}", parts.join("; "));
    for f in list(&r["refused"]) {
        out.push_str(&format!(
            "\n  refused {}: {}",
            f["section"].as_str().unwrap_or_default(),
            f["reason"].as_str().unwrap_or_default()
        ));
    }
    for f in list(&r["skipped"]) {
        out.push_str(&format!(
            "\n  skipped {}: {}",
            f["path"].as_str().unwrap_or_default(),
            f["reason"].as_str().unwrap_or_default()
        ));
    }
    out
}

/// `seed_memory` for `av init` and `av login`: a failure is a warning, never theirs.
pub fn seed_memory_or_warn(client: &Client, repo: &str, rules: bool, mine: usize) {
    match seed_memory(client, repo, rules, mine) {
        Ok(Some(line)) => println!("{line}"),
        Ok(None) => {}
        Err(e) => eprintln!("av: warning: could not load the repository's memory: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_id_is_hex_only() {
        assert!(is_change_id("0a1b2c3d4e5f"));
        assert!(is_change_id("DEADBEEF"));
        // a hostile daemon tries to escape the work directory it is about to delete
        assert!(!is_change_id(""));
        assert!(!is_change_id(".."));
        assert!(!is_change_id("../../etc"));
        assert!(!is_change_id("..\\..\\etc")); // Windows separator
        assert!(!is_change_id("C:\\x")); // Windows drive
        assert!(!is_change_id("a/b"));
        assert!(!is_change_id("xyz")); // not hex
    }

    #[test]
    fn a_server_file_path_is_a_plain_relative_path() {
        assert!(is_plain_relpath("src/main.rs"));
        assert!(is_plain_relpath("a/b/c.txt"));
        // traversal, in both separators
        assert!(!is_plain_relpath("../secret"));
        assert!(!is_plain_relpath("a/../../secret"));
        assert!(!is_plain_relpath("..\\secret")); // Windows separator, no '/' to split on
        assert!(!is_plain_relpath("a\\..\\b"));
        // absolute, in both forms
        assert!(!is_plain_relpath("/etc/passwd"));
        assert!(!is_plain_relpath("\\windows\\system32"));
        // a Windows drive letter
        assert!(!is_plain_relpath("C:\\x"));
        assert!(!is_plain_relpath("C:/x"));
        assert!(!is_plain_relpath(""));
        assert!(!is_plain_relpath("."));
    }

    #[test]
    fn a_wait_reason_is_a_plain_lowercase_word() {
        assert!(is_plain_word("handoff"));
        assert!(is_plain_word("changes_requested"));
        assert!(!is_plain_word(""));
        assert!(!is_plain_word("../../evil"));
        assert!(!is_plain_word("..\\evil")); // Windows separator
        assert!(!is_plain_word("a/b"));
        assert!(!is_plain_word("Handoff")); // uppercase
        assert!(!is_plain_word("a.b"));
    }

    #[test]
    fn repo_in_takes_the_repo_imported_from_this_root_over_one_of_the_same_name() {
        let repos = serde_json::json!([
            {"name": "app", "git_source": "/work/client-a/app"},
            {"name": "client-b-app", "git_source": "/work/client-b/app"},
        ]);
        assert_eq!(
            repo_in(&repos, Path::new("/work/client-b/app")).as_deref(),
            Some("client-b-app")
        );
        assert_eq!(
            repo_in(&repos, Path::new("/elsewhere/app")).as_deref(),
            Some("app")
        );
    }

    /// `main/.git/worktrees/wt` and `wt/.git`, linked with `to` and `back` as git writes them.
    fn link(dir: &Path, to: &str, back: &str) -> (PathBuf, PathBuf) {
        let (main, wt) = (dir.join("main"), dir.join("wt"));
        let meta = main.join(".git/worktrees/wt");
        std::fs::create_dir_all(&meta).unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {to}\n")).unwrap();
        std::fs::write(meta.join("commondir"), "../..\n").unwrap();
        std::fs::write(meta.join("gitdir"), format!("{back}\n")).unwrap();
        (main, wt)
    }

    #[test]
    fn main_checkout_follows_the_absolute_and_relative_links_git_writes() {
        let dir = tempfile::TempDir::new().unwrap();
        // git writes forward slashes on Windows too
        let base = dir.path().to_string_lossy().replace('\\', "/");
        for (to, back) in [
            (
                format!("{base}/main/.git/worktrees/wt"),
                format!("{base}/wt/.git"),
            ),
            (
                "../main/.git/worktrees/wt".to_owned(),
                "../../../../wt/.git".to_owned(),
            ),
        ] {
            let (main, wt) = link(dir.path(), &to, &back);
            assert_eq!(main_checkout(&wt), real(&main), "{to}");
            assert_eq!(main_checkout(&main), None);
        }
    }

    #[test]
    fn main_checkout_refuses_a_git_file_the_repository_does_not_link_back_to() {
        let dir = tempfile::TempDir::new().unwrap();
        let (_, wt) = link(
            dir.path(),
            "../main/.git/worktrees/wt",
            "../../../../other/.git",
        );
        assert_eq!(main_checkout(&wt), None);
    }

    #[test]
    fn repo_in_takes_a_worktrees_main_checkout_over_a_repo_named_like_the_worktree() {
        let dir = tempfile::TempDir::new().unwrap();
        let (_, wt) = link(
            dir.path(),
            "../main/.git/worktrees/wt",
            "../../../../wt/.git",
        );
        let repos = serde_json::json!([{"name": "wt"}, {"name": "main"}]);
        assert_eq!(repo_in(&repos, &wt).as_deref(), Some("main"));
        let repos = serde_json::json!([{"name": "main"}, {"name": "own", "git_source": wt}]);
        assert_eq!(repo_in(&repos, &wt).as_deref(), Some("own"));
    }

    #[test]
    fn a_daemon_log_over_the_limit_moves_to_dot_one() {
        let dir = tempfile::TempDir::new().unwrap();
        let log = dir.path().join("daemon.log");
        let old = dir.path().join("daemon.log.1");
        assert!(!rotate_log(&log, 10).unwrap());

        std::fs::write(&log, "small").unwrap();
        assert!(!rotate_log(&log, 10).unwrap());
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "small");

        std::fs::write(&old, "older").unwrap();
        std::fs::write(&log, "more than ten bytes").unwrap();
        assert!(rotate_log(&log, 10).unwrap());
        assert!(!log.exists());
        assert_eq!(
            std::fs::read_to_string(&old).unwrap(),
            "more than ten bytes"
        );
    }

    #[test]
    fn local_port_only_for_this_machine() {
        assert_eq!(local_port("http://localhost:7420"), Some(7420));
        assert_eq!(local_port("http://127.0.0.1:9000/"), Some(9000));
        assert_eq!(local_port("http://localhost"), Some(80));
        assert_eq!(local_port("http://av.example.com:7420"), None);
    }

    #[test]
    fn dashboard_is_under_the_configured_daemon_address() {
        assert_eq!(
            dashboard("http://localhost:7420"),
            "http://localhost:7420/ui"
        );
        assert_eq!(
            dashboard("http://127.0.0.1:9000/"),
            "http://127.0.0.1:9000/ui"
        );
        assert_eq!(
            dashboard("https://av.example.com/o/harbor/"),
            "https://av.example.com/o/harbor/ui"
        );
    }

    #[test]
    fn repo_name_is_one_safe_path_component() {
        assert_eq!(repo_name(Path::new("/home/me/my-app")), "my-app");
        assert_eq!(repo_name(Path::new("/x/My App (2)")), "My-App--2-");
        assert_eq!(repo_name(Path::new("/x/.hidden")), "hidden");
        assert_eq!(repo_name(Path::new("/")), "repo");
    }

    #[test]
    fn hooks_merge_keeps_other_hooks_and_replaces_ours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"model":"x","hooks":{"Stop":[
                {"hooks":[{"type":"command","command":"say done"}]},
                {"hooks":[{"type":"command","command":"/home/me/.claude/av-hooks/stop.sh"}]}
            ]}}"#,
        )
        .unwrap();
        install_claude_hooks(&path).unwrap();
        install_claude_hooks(&path).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["model"], "x");
        let stop = v["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 2, "{stop:?}");
        assert_eq!(stop[0]["hooks"][0]["command"], "say done");
        assert!(
            stop[1]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("av hook stop")
        );
        let timeout = stop[1]["hooks"][0]["timeout"].as_u64().unwrap();
        assert_eq!(timeout, crate::hook::stop_timeout_secs());
        assert_eq!(crate::hook::stop_timeout_for(600), 660);
        assert!(timeout > 60);
        let pre = &v["hooks"]["PreToolUse"][0];
        assert_eq!(pre["matcher"], "Read|Edit|MultiEdit|NotebookEdit");
        assert_eq!(v["hooks"]["SessionStart"].as_array().unwrap().len(), 1);
        assert_eq!(
            v["hooks"]["PostToolUse"][0]["matcher"],
            "Edit|Write|MultiEdit|NotebookEdit"
        );
        // it held av's hooks (install.sh's) already, so it is not the file as it was before av
        assert!(!path.with_extension("json.bak").exists());
    }

    /// An install from before the outside hook gets it on `av init` again, beside the user's own
    /// PostToolUse hooks, and a third run changes nothing.
    #[test]
    fn reinstalling_adds_the_outside_hook_once_to_an_older_install() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"hooks":{"PostToolUse":[
                {"matcher":"Bash","hooks":[{"type":"command","command":"echo mine"}]},
                {"matcher":"Edit|Write|MultiEdit","hooks":[{"type":"command",
                  "command":"command -v av >/dev/null 2>&1 && av hook post-edit; exit 0"}]}
            ]}}"#,
        )
        .unwrap();
        install_claude_hooks(&path).unwrap();
        let once = std::fs::read_to_string(&path).unwrap();
        install_claude_hooks(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), once);
        let v: Value = serde_json::from_str(&once).unwrap();
        let post = v["hooks"]["PostToolUse"].as_array().unwrap();
        let shape: Vec<(&str, &str)> = post
            .iter()
            .map(|e| {
                (
                    e["matcher"].as_str().unwrap(),
                    e["hooks"][0]["command"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(shape.len(), 3, "{shape:?}");
        assert_eq!(shape[0], ("Bash", "echo mine"));
        assert_eq!(shape[1].0, "Edit|Write|MultiEdit|NotebookEdit");
        assert!(shape[1].1.contains("av hook post-edit"), "{shape:?}");
        assert_eq!(shape[2].0, OUTSIDE_MATCHER);
        assert!(shape[2].1.contains("av hook outside"), "{shape:?}");
        // a tool call that fails (a download that exits non-zero) fires PostToolUseFailure, not
        // PostToolUse (code.claude.com/docs/en/hooks)
        let failed = v["hooks"]["PostToolUseFailure"].as_array().unwrap();
        assert_eq!(failed.len(), 1, "{failed:?}");
        assert_eq!(failed[0]["matcher"], OUTSIDE_MATCHER);
        assert!(
            failed[0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("av hook outside")
        );
        // the start hook of an install that has the outside hook says so
        let start = v["hooks"]["SessionStart"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(
            start.contains("av hook session-start --outside-hook"),
            "{start}"
        );
    }

    /// Claude Code reads a matcher with other characters than letters, digits, `_`, `-`, `,`,
    /// spaces and `|` as a regular expression (code.claude.com/docs/en/hooks, "Matcher patterns").
    #[test]
    fn the_outside_matcher_takes_web_shell_and_mcp_tools_and_nothing_else() {
        let re = regex::Regex::new(OUTSIDE_MATCHER).unwrap();
        for yes in [
            "WebFetch",
            "WebSearch",
            "Bash",
            "PowerShell",
            "mcp__github__search",
            "mcp__av__record",
        ] {
            assert!(re.is_match(yes), "{yes}");
        }
        for no in ["Edit", "Read", "Write", "BashOutput", "Grep", "Task"] {
            assert!(!re.is_match(no), "{no}");
        }
    }

    /// Each hook as (event, matcher, `av hook` subcommand, timeout, shell), sorted.
    fn hook_shape(hooks: &Value) -> Vec<(String, String, String, Value, Value)> {
        let mut shape = Vec::new();
        for (event, entries) in hooks.as_object().unwrap() {
            for entry in entries.as_array().unwrap() {
                for h in entry["hooks"].as_array().unwrap() {
                    let command = h["command"].as_str().unwrap();
                    let sub = command
                        .split("av hook ")
                        .nth(1)
                        .and_then(|rest| rest.split([' ', ';']).next())
                        .unwrap_or_else(|| panic!("no `av hook` in {command}"));
                    let matcher = entry["matcher"].as_str().unwrap_or_default();
                    shape.push((
                        event.clone(),
                        matcher.to_owned(),
                        sub.to_owned(),
                        h["timeout"].clone(),
                        h["shell"].clone(),
                    ));
                }
            }
        }
        shape.sort_by(|a, b| (&a.0, &a.2).cmp(&(&b.0, &b.2)));
        shape
    }

    /// The plugin's file is static, so its timeouts are the ones for the default budgets and wait.
    #[test]
    fn the_claude_code_plugin_runs_the_hooks_av_init_writes() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../integrations/claude-code/plugin/hooks/hooks.json");
        let plugin: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        install_claude_hooks(&path).unwrap();
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

        let mut expected = hook_shape(&written["hooks"]);
        let default_wait = crate::hook::stop_timeout_for(crate::hook::DEFAULT_WAIT_SECS);
        for hook in &mut expected {
            hook.3 = match hook.2.as_str() {
                "session-start" => json!(65),
                "pre-read" | "prompt" => json!(10),
                "post-edit" => json!(30),
                "outside" => json!(10),
                "session-end" => json!(3),
                "idle" => json!(3060),
                _ => json!(default_wait),
            };
            // the plugin's one file is for Windows too; Grok, which counts the field as an error,
            // does not read it
            assert_eq!(hook.4 == "bash", cfg!(windows), "{hook:?}");
            hook.4 = json!("bash");
        }
        assert_eq!(
            hook_shape(&plugin["hooks"]),
            expected,
            "the plugin's hooks.json and install_claude_hooks differ"
        );
        for hooks in [&plugin["hooks"], &written["hooks"]] {
            for event in ["SessionStart", "Stop"] {
                let idle = &hooks[event][0]["hooks"][1];
                assert_eq!(idle["async"], true, "{idle}");
                assert_eq!(idle["asyncRewake"], true, "{idle}");
                let command = idle["command"].as_str().unwrap();
                assert!(
                    command.ends_with("av hook idle; [ $? -eq 10 ] && exit 2; exit 0"),
                    "{command}"
                );
            }
        }
        let start = plugin["hooks"]["SessionStart"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(
            start
                .matches("av hook session-start --outside-hook")
                .count(),
            2,
            "the plugin carries the outside hook, so its start hook says so: {start}"
        );
        for entries in plugin["hooks"].as_object().unwrap().values() {
            for h in entries[0]["hooks"].as_array().unwrap() {
                let command = h["command"].as_str().unwrap();
                assert!(command.contains("command -v av"), "{command}");
                assert!(
                    command.ends_with("; exit 0"),
                    "never fails a session: {command}"
                );
            }
        }
    }

    /// Claude Code connects once to servers that share an endpoint, and a user-scope one wins
    /// over a plugin's: with its default, the plugin's server is the one `av init` adds, so the
    /// tools stay `mcp__av__*` and appear once.
    #[test]
    fn the_claude_code_plugin_server_is_the_one_av_init_adds() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../integrations/claude-code/plugin");
        let read = |p: &str| -> Value {
            serde_json::from_str(&std::fs::read_to_string(root.join(p)).unwrap()).unwrap()
        };
        let (mcp, manifest) = (read(".mcp.json"), read(".claude-plugin/plugin.json"));
        let servers = mcp["mcpServers"].as_object().unwrap();
        assert_eq!(servers.keys().collect::<Vec<_>>(), [agents::SERVER]);
        let server = &servers[agents::SERVER];
        assert_eq!(server["type"], "http");
        let config = &manifest["userConfig"];
        assert_eq!(
            config["token"]["sensitive"], true,
            "the token goes to the keychain"
        );
        let url = server["url"].as_str().unwrap().replace(
            "${user_config.server_url}",
            config["server_url"]["default"].as_str().unwrap(),
        );
        let added = claude_mcp_add_args(&format!("{}/mcp", crate::login::DEFAULT_URL), None, None);
        assert_eq!(added[6], agents::SERVER);
        assert_eq!(url, added[7]);
        let headers = &server["headers"];
        assert_eq!(headers["Authorization"], "Bearer ${user_config.token}");
        assert_eq!(headers["X-Av-Agent"], "${AV_AGENT:-}");
    }

    #[test]
    fn a_margincode_plugin_on_in_user_settings_carries_the_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert!(!claude_plugin_enabled(&path), "no file");
        for (text, on) in [
            (r#"{"enabledPlugins":{"margincode@margincode":true}}"#, true),
            (r#"{"enabledPlugins":{"margincode@team-tools":true}}"#, true),
            (
                r#"{"enabledPlugins":{"margincode@margincode":false}}"#,
                false,
            ),
            (r#"{"enabledPlugins":{"other@margincode":true}}"#, false),
            (r#"{"enabledPlugins":{"margincode-x@m":true}}"#, false),
            (r#"{"model":"x"}"#, false),
            ("{ not json", false),
        ] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(claude_plugin_enabled(&path), on, "{text}");
        }
    }

    #[test]
    fn invalid_settings_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(install_claude_hooks(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn empty_hook_files_are_read_as_empty_objects() {
        let claude = tempfile::tempdir().unwrap();
        let settings = claude.path().join(".claude/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, "").unwrap();
        install_claude_hooks(&settings).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert!(v["hooks"]["SessionStart"].is_array(), "{v}");

        let grok = tempfile::tempdir().unwrap();
        let hooks = grok.path().join(".grok/hooks/av.json");
        std::fs::create_dir_all(hooks.parent().unwrap()).unwrap();
        std::fs::write(&hooks, " \n").unwrap();
        assert!(install_grok_hooks(grok.path(), None).unwrap());
        assert!(grok_hooks(grok.path())["hooks"]["Stop"].is_array());
    }

    fn grok_hooks(home: &Path) -> Value {
        let path = home.join(".grok/hooks/av.json");
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
    }

    #[test]
    fn grok_hooks_file_is_the_brief_and_stop_and_a_second_write_does_not_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        // as av 0.0.17 wrote it
        write(
            &dir.path().join(".grok/hooks/av.json"),
            r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"av hook session-start"}]}]}}"#,
        );
        assert!(!grok_gets_brief(dir.path()));
        assert!(install_grok_hooks(dir.path(), None).unwrap());
        assert!(install_grok_hooks(dir.path(), None).unwrap());
        assert!(grok_gets_brief(dir.path()));
        let v = grok_hooks(dir.path());
        let brief = v["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(brief.len(), 1, "{v}");
        assert!(brief[0].get("matcher").is_none(), "any first call: {v}");
        let start = brief[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(start.contains("av hook session-start"), "{start}");
        let stop = &v["hooks"]["Stop"][0]["hooks"][0];
        assert!(
            stop["command"].as_str().unwrap().contains("av hook stop"),
            "{stop}"
        );
        assert_eq!(stop["timeout"], json!(crate::hook::stop_timeout_secs()));
        assert_eq!(crate::hook::stop_timeout_for(600), 660);
        assert!(v["hooks"].get("SessionStart").is_none(), "{v}");
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 1);
        let path = dir.path().join(".grok/hooks/av.json");
        let mut edited = v.clone();
        edited["hooks"]["Notification"] =
            json!([{ "hooks": [{ "type": "command", "command": "say hi" }] }]);
        std::fs::write(&path, serde_json::to_string(&edited).unwrap()).unwrap();
        assert!(install_grok_hooks(dir.path(), None).unwrap());
        let v = grok_hooks(dir.path());
        assert_eq!(
            v["hooks"]["Notification"][0]["hooks"][0]["command"],
            "say hi"
        );
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn groks_stop_is_left_out_when_claude_settings_already_load_it() {
        let dir = tempfile::tempdir().unwrap();
        assert!(install_grok_hooks(dir.path(), None).unwrap());
        let settings = dir.path().join(".claude/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(
            &settings,
            r#"{"model":"x","hooks":{"Stop":[{"hooks":[{"type":"command","command":"av hook stop"}]}]}}"#,
        )
        .unwrap();
        assert!(!install_grok_hooks(dir.path(), None).unwrap());
        assert!(
            grok_hooks(dir.path())["hooks"].get("Stop").is_none(),
            "a second copy would fire twice"
        );
        assert!(grok_gets_brief(dir.path()));
        assert!(
            std::fs::read_to_string(&settings)
                .unwrap()
                .contains("\"model\"")
        );
        let bare = tempfile::tempdir().unwrap();
        assert!(!install_grok_hooks(bare.path(), Some(true)).unwrap());
        assert!(grok_hooks(bare.path())["hooks"].get("Stop").is_none());
        // Claude Code takes them from its plugin, which Grok does not load
        assert!(install_grok_hooks(dir.path(), Some(false)).unwrap());
        assert!(grok_hooks(dir.path())["hooks"]["Stop"].is_array());
    }

    #[test]
    fn grok_on_windows_has_hooks_for_powershell_beside_claudes() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write_grok_hooks(dir.path(), None, false).unwrap());
        for claude_hooks in [None, Some(true)] {
            assert!(write_grok_hooks(dir.path(), claude_hooks, true).unwrap());
        }
        let v = grok_hooks(dir.path());
        for (event, sub) in [("PreToolUse", "session-start"), ("Stop", "stop")] {
            let list = v["hooks"][event].as_array().unwrap();
            assert_eq!(list.len(), 1, "{v}");
            let command = &list[0]["hooks"][0]["command"];
            assert_eq!(command, &format!("av hook {sub}; exit 0"));
        }
        let path = dir.path().join(".grok/hooks/av.json");
        assert_eq!(hooks_without_ours(&path).unwrap(), agents::Undo::Delete);
    }

    const URL: &str = "http://127.0.0.1:7420/mcp";

    const ALL: [Agent; 8] = [
        Agent::Claude,
        Agent::Codex,
        Agent::Grok,
        Agent::Gemini,
        Agent::Cursor,
        Agent::Antigravity,
        Agent::Opencode,
        Agent::McpJson,
    ];

    fn mcp_json(home: &Path) -> PathBuf {
        home.join("clients/mcp.json")
    }

    fn config(home: &Path, agent: Agent) -> PathBuf {
        agent
            .config_path(home, None, None)
            .unwrap_or_else(|| mcp_json(home))
    }

    /// What `av init --for agent` writes, with a token.
    fn init_files(home: &Path, agent: Agent) {
        let path = config(home, agent);
        match agent {
            Agent::Claude => install_claude_hooks(&path).unwrap(),
            Agent::Codex => {
                agents::install_codex(&path, URL, "codex", Some("t0k3n")).unwrap();
                install_codex_hooks(path.parent().unwrap()).unwrap();
            }
            Agent::Grok => {
                agents::install_grok(&path, URL, "grok", Some("t0k3n")).unwrap();
                // false, and no hooks file, when Claude's settings already load av's hooks
                install_grok_hooks(home, None).unwrap();
            }
            Agent::Gemini => {
                install_gemini_hooks(&path, "gemini").unwrap();
                agents::install_gemini(&path, URL, "gemini", Some("t0k3n")).unwrap();
            }
            Agent::Cursor => {
                agents::install_url_server(&path, URL, "cursor", Some("t0k3n")).unwrap();
                install_cursor_hooks(path.parent().unwrap(), "cursor", false).unwrap();
            }
            Agent::Antigravity => {
                install_antigravity_hooks(home).unwrap();
                agents::install_url_server(&path, URL, "antigravity", Some("t0k3n")).unwrap();
            }
            Agent::Opencode => {
                agents::install_opencode_plugin(path.parent().unwrap(), Path::new("/opt/av"))
                    .unwrap();
                agents::install_opencode(&path, URL, "opencode", Some("t0k3n")).unwrap();
            }
            Agent::McpJson => agents::install_mcp_json(&path, URL, "muse", true).unwrap(),
        }
    }

    /// The files of `av uninstall` changed (would change, with `dry_run`).
    fn uninstall_in(home: &Path, agents: &[Agent], dry_run: bool) -> usize {
        let steps = plan_uninstall(home, None, None, agents, Some(&mcp_json(home)));
        let mut changed = 0;
        for step in steps {
            let undo = step.undo.unwrap();
            if undo != agents::Undo::Unchanged {
                changed += 1;
                if !dry_run {
                    agents::apply_undo(&step.path, &undo).unwrap();
                }
            }
        }
        changed
    }

    fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        let mut files = std::collections::BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    todo.push(p);
                } else {
                    files.insert(p.clone(), std::fs::read(&p).unwrap());
                }
            }
        }
        files
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The person's own files for `agent`, before `av init`.
    fn seed(home: &Path, agent: Agent) -> Vec<PathBuf> {
        let path = config(home, agent);
        match agent {
            Agent::Claude => write(
                &path,
                r#"{"model":"x","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}],"PostToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo mine"}]}]}}"#,
            ),
            Agent::Codex | Agent::Grok => write(
                &path,
                "model = \"gpt-5\" # mine\n\n[mcp_servers.other]\ncommand = \"x\"\n",
            ),
            Agent::Opencode => write(
                &path,
                r#"{"model":"x/y","mcp":{"servers":{"other":{"type":"local","command":["x"]}}}}"#,
            ),
            _ => write(
                &path,
                r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#,
            ),
        }
        let mut seeded = vec![path];
        if agent == Agent::Grok {
            let hooks = home.join(".grok/hooks/av.json");
            write(
                &hooks,
                r#"{"hooks":{"Notification":[{"hooks":[{"type":"command","command":"say hi"}]}]}}"#,
            );
            seeded.push(hooks);
        }
        if agent == Agent::Codex {
            let hooks = home.join(".codex/hooks.json");
            write(&hooks, OTHER_CODEX_HOOKS);
            seeded.push(hooks);
        }
        if agent == Agent::Opencode {
            let mine = home.join(".config/opencode/plugins/mine.js");
            write(&mine, "export default {}\n");
            seeded.push(mine);
        }
        seeded
    }

    /// A new top-level setting, as the person adds it after `av init`; a plugin is left alone.
    fn with_later_edit(path: &Path, text: &str) -> String {
        match path.extension().and_then(|e| e.to_str()) {
            Some("toml") => format!("later = true\n{text}"),
            Some("json") => {
                let mut v: Value = serde_json::from_str(text).unwrap();
                v["later"] = json!(true);
                v.to_string()
            }
            _ => text.to_owned(),
        }
    }

    fn same_config(path: &Path, expected: &str) {
        let now = std::fs::read_to_string(path).unwrap();
        if path.extension().is_some_and(|e| e == "json") {
            let a: Value = serde_json::from_str(&now).unwrap();
            let b: Value = serde_json::from_str(expected).unwrap();
            assert_eq!(a, b, "{}", path.display());
        } else {
            assert_eq!(now, expected, "{}", path.display());
        }
    }

    #[test]
    fn uninstall_takes_out_what_init_added_and_keeps_the_persons_entries_and_later_edits() {
        for agent in ALL {
            let home = tempfile::tempdir().unwrap();
            let seeded = seed(home.path(), agent);
            let originals: Vec<String> = seeded
                .iter()
                .map(|p| std::fs::read_to_string(p).unwrap())
                .collect();
            init_files(home.path(), agent);
            for p in &seeded {
                let now = std::fs::read_to_string(p).unwrap();
                std::fs::write(p, with_later_edit(p, &now)).unwrap();
            }
            assert!(uninstall_in(home.path(), &ALL, false) > 0, "{agent:?}");
            for (p, original) in seeded.iter().zip(&originals) {
                same_config(p, &with_later_edit(p, original));
                let text = std::fs::read_to_string(p).unwrap();
                assert!(!text.contains("X-Av-Agent"), "{agent:?} {text}");
                assert!(!text.contains("av hook"), "{agent:?} {text}");
            }
            let left: std::collections::BTreeSet<PathBuf> = snapshot(home.path())
                .into_keys()
                .filter(|p| !p.to_string_lossy().ends_with(".bak"))
                .collect();
            let seeded_set: std::collections::BTreeSet<PathBuf> = seeded.iter().cloned().collect();
            assert_eq!(left, seeded_set, "{agent:?}");
            let after = snapshot(home.path());
            assert_eq!(
                uninstall_in(home.path(), &ALL, false),
                0,
                "{agent:?}: a second run"
            );
            assert_eq!(snapshot(home.path()), after, "{agent:?}: a second run");
        }
    }

    /// A config av made from nothing has no `.bak` (there was no file before av), however often
    /// `av init` runs, and uninstall deletes it (Antigravity's is left empty, as it ships).
    #[test]
    fn uninstall_deletes_a_config_init_made_from_nothing_which_has_no_backup() {
        for agent in ALL {
            let home = tempfile::tempdir().unwrap();
            init_files(home.path(), agent);
            init_files(home.path(), agent);
            let baks: Vec<(PathBuf, Vec<u8>)> = snapshot(home.path())
                .into_iter()
                .filter(|(p, _)| p.to_string_lossy().ends_with(".bak"))
                .collect();
            assert!(uninstall_in(home.path(), &[agent], false) > 0, "{agent:?}");
            let mut want = baks.clone();
            if agent == Agent::Antigravity {
                want.push((config(home.path(), agent), Vec::new()));
                want.sort();
            } else {
                assert!(baks.is_empty(), "{agent:?}: {baks:?}");
            }
            let left: Vec<(PathBuf, Vec<u8>)> = snapshot(home.path()).into_iter().collect();
            assert_eq!(
                left, want,
                "{agent:?}: nothing but what was there before av"
            );
            assert_eq!(uninstall_in(home.path(), &ALL, false), 0, "{agent:?}");
        }
    }

    /// Antigravity ships `mcp_config.json` as a 0-byte file: uninstall puts that back.
    #[test]
    fn uninstall_leaves_antigravitys_shipped_empty_config_empty() {
        let home = tempfile::tempdir().unwrap();
        let path = config(home.path(), Agent::Antigravity);
        write(&path, "");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        for _ in 0..2 {
            agents::install_url_server(&path, URL, "antigravity", None).unwrap();
            assert!(
                std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("X-Av-Agent")
            );
            assert_eq!(uninstall_in(home.path(), &ALL, false), 1);
            assert_eq!(std::fs::read(&path).unwrap(), b"");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o640);
            }
            assert_eq!(uninstall_in(home.path(), &ALL, false), 0);
        }
    }

    /// A directory cannot be written as a file, as root too.
    #[test]
    fn a_step_that_cannot_be_applied_is_counted_and_the_rest_still_run() {
        let dir = tempfile::tempdir().unwrap();
        let stuck = dir.path().join("settings.json");
        std::fs::create_dir(&stuck).unwrap();
        let other = dir.path().join("mcp.json");
        write(&other, "{}");
        let steps = [
            Step {
                path: stuck.clone(),
                what: "MCP server `av`",
                undo: Ok(agents::Undo::Rewrite("{}\n".into())),
            },
            Step {
                path: other.clone(),
                what: "MCP server `av`",
                undo: Ok(agents::Undo::Delete),
            },
        ];
        assert_eq!(apply_steps(&steps, true), (2, 0));
        assert!(other.exists(), "a dry run applies nothing");
        assert_eq!(apply_steps(&steps, false), (1, 1));
        assert!(!other.exists());
        assert!(stuck.is_dir());
    }

    #[test]
    fn a_windows_path_to_install_sh_hooks_is_ours() {
        let cmd = |c: &str| json!({ "type": "command", "command": c });
        assert!(our_command(&cmd(r"C:\Users\me\.claude\av-hooks\stop.sh")));
        assert!(our_command(&cmd("/home/me/.claude/av-hooks/stop.sh")));
        assert!(!our_command(&cmd(r"C:\Users\me\bin\stop.sh")));
        let home = tempfile::tempdir().unwrap();
        let settings = config(home.path(), Agent::Claude);
        write(
            &settings,
            &json!({ "hooks": { "Stop": [{ "hooks": [cmd(r"C:\Users\me\.claude\av-hooks\stop.sh")] }] } })
                .to_string(),
        );
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 1);
        assert!(!settings.exists());
    }

    /// The file holds the token itself, so it stays owner-only after av's entry goes.
    #[cfg(unix)]
    #[test]
    fn a_token_bearing_config_stays_owner_only_after_the_rewrite() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        for agent in [Agent::Opencode, Agent::Antigravity] {
            seed(home.path(), agent);
            init_files(home.path(), agent);
            let path = config(home.path(), agent);
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600, "{agent:?}");
            assert!(uninstall_in(home.path(), &[agent], false) > 0, "{agent:?}");
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("other") && !text.contains("t0k3n"), "{text}");
            assert_eq!(mode(&path), 0o600, "{agent:?}");
        }
    }

    #[test]
    fn dropping_groks_stop_keeps_a_command_the_person_added_to_it() {
        let home = tempfile::tempdir().unwrap();
        assert!(install_grok_hooks(home.path(), None).unwrap());
        let grok = home.path().join(".grok/hooks/av.json");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&grok).unwrap()).unwrap();
        v["hooks"]["Stop"][0]["hooks"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "command", "command": "say bye" }));
        std::fs::write(&grok, v.to_string()).unwrap();
        install_claude_hooks(&home.path().join(".claude/settings.json")).unwrap();
        let bye = json!([{ "hooks": [{ "type": "command", "command": "say bye" }] }]);
        assert_eq!(grok_hooks(home.path())["hooks"]["Stop"], bye);
        assert!(grok_gets_brief(home.path()));

        // Grok without av's hooks gets none from Claude Code's `av init`
        write(&grok, &json!({ "hooks": { "Stop": bye } }).to_string());
        install_claude_hooks(&home.path().join(".claude/settings.json")).unwrap();
        assert_eq!(read_json(&grok), json!({ "hooks": { "Stop": bye } }));
    }

    #[test]
    fn a_grok_hooks_file_that_cannot_be_read_fails_the_claude_install() {
        let home = tempfile::tempdir().unwrap();
        let grok = home.path().join(".grok/hooks/av.json");
        std::fs::create_dir_all(&grok).unwrap();
        let settings = home.path().join(".claude/settings.json");
        let e = install_claude_hooks(&settings).unwrap_err().to_string();
        assert!(e.contains("cannot read"), "{e}");
        std::fs::remove_dir(&grok).unwrap();
        write(&grok, "not json");
        install_claude_hooks(&settings).unwrap();
        assert_eq!(std::fs::read_to_string(&grok).unwrap(), "not json");
    }

    #[test]
    fn a_directory_named_like_a_hook_script_keeps_the_hook_directory() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".claude/av-hooks");
        write(&dir.join("pre-read.sh"), "#!/bin/sh\n");
        std::fs::create_dir_all(dir.join("stop.sh")).unwrap();
        let steps = plan_uninstall(home.path(), None, None, &[Agent::Claude], None);
        assert!(steps.iter().all(|s| s.undo.is_ok()));
        assert!(
            steps.iter().all(|s| s.path != dir),
            "the directory is not empty of av's files"
        );
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 1);
        assert!(dir.join("stop.sh").is_dir());
    }

    #[test]
    fn the_same_file_named_twice_is_planned_once_and_antigravitys_rule_wins() {
        let home = tempfile::tempdir().unwrap();
        let path = config(home.path(), Agent::Antigravity);
        write(&path, "");
        agents::install_url_server(&path, URL, "antigravity", None).unwrap();
        let spelled = home
            .path()
            .join(".gemini/config/../config/./mcp_config.json");
        for agents in [
            [Agent::McpJson, Agent::Antigravity],
            [Agent::Antigravity, Agent::McpJson],
        ] {
            let steps = plan_uninstall(home.path(), None, None, &agents, Some(&spelled));
            let mcp: Vec<_> = steps
                .iter()
                .filter(|s| s.path.file_name() == Some(std::ffi::OsStr::new("mcp_config.json")))
                .collect();
            assert_eq!(mcp.len(), 1, "{agents:?}");
            assert_eq!(
                mcp[0].undo.as_ref().unwrap(),
                &agents::Undo::Rewrite(String::new()),
                "{agents:?}"
            );
        }
        let steps = plan_uninstall(
            home.path(),
            None,
            None,
            &[Agent::McpJson, Agent::Antigravity],
            Some(&spelled),
        );
        for step in &steps {
            agents::apply_undo(&step.path, step.undo.as_ref().unwrap()).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"");
    }

    #[test]
    fn uninstall_dry_run_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        for agent in ALL {
            seed(home.path(), agent);
            init_files(home.path(), agent);
        }
        let before = snapshot(home.path());
        assert!(uninstall_in(home.path(), &ALL, true) >= ALL.len());
        assert_eq!(snapshot(home.path()), before);
    }

    #[test]
    fn uninstall_for_one_agent_leaves_the_others() {
        let home = tempfile::tempdir().unwrap();
        init_files(home.path(), Agent::Codex);
        init_files(home.path(), Agent::Gemini);
        let twice = [Agent::Codex, Agent::Gemini, Agent::Codex];
        let steps = plan_uninstall(home.path(), None, None, &twice, None);
        assert_eq!(steps.len(), 3, "each file once");
        assert_eq!(uninstall_in(home.path(), &[Agent::Codex], false), 2);
        assert!(!config(home.path(), Agent::Codex).exists());
        let gemini = std::fs::read_to_string(config(home.path(), Agent::Gemini)).unwrap();
        assert!(gemini.contains("X-Av-Agent"), "{gemini}");
    }

    #[test]
    fn uninstall_keeps_a_command_the_person_added_to_an_av_hook_entry() {
        let home = tempfile::tempdir().unwrap();
        let path = config(home.path(), Agent::Claude);
        install_claude_hooks(&path).unwrap();
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        v["hooks"]["Stop"][0]["hooks"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "command", "command": "say bye" }));
        std::fs::write(&path, v.to_string()).unwrap();
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 1);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            v,
            json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "say bye" }] }] } })
        );
    }

    /// Every script install.sh copies is one `av uninstall` takes out, `outside.sh` included.
    #[test]
    fn installing_again_keeps_a_command_the_person_added_to_an_av_hook_entry() {
        type Install = fn(&Path);
        let each: [(&str, Install); 3] = [
            (".claude/settings.json", |home| {
                install_claude_hooks(&home.join(".claude/settings.json")).unwrap()
            }),
            (".codex/hooks.json", |home| {
                install_codex_hooks(&home.join(".codex")).unwrap();
            }),
            (".grok/hooks/av.json", |home| {
                install_grok_hooks(home, None).unwrap();
            }),
        ];
        for (file, install) in each {
            let home = tempfile::tempdir().unwrap();
            let path = home.path().join(file);
            install(home.path());
            let mut v: Value = agents::read_json_object(&path).unwrap();
            let mine = json!({"type": "command", "command": "say done"});
            let stop = v["hooks"]["Stop"][0]["hooks"].as_array_mut().unwrap();
            stop.push(mine.clone());
            std::fs::write(&path, v.to_string()).unwrap();
            for _ in 0..2 {
                install(home.path());
                let v: Value = agents::read_json_object(&path).unwrap();
                let stop = v["hooks"]["Stop"].as_array().unwrap();
                assert_eq!(stop.len(), 2, "{file}: {v}");
                assert_eq!(stop[0]["hooks"], json!([mine]), "{file}");
                assert!(ours(&stop[1]), "{file}");
            }
        }
    }

    #[test]
    fn uninstall_knows_every_script_install_sh_copies() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../integrations/claude-code/hooks");
        let mut shipped: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        shipped.sort();
        let mut known: Vec<String> = INSTALL_SH_HOOKS.iter().map(|n| (*n).to_owned()).collect();
        known.sort();
        assert_eq!(known, shipped);
    }

    #[test]
    fn uninstall_takes_out_install_sh_hooks_and_their_scripts() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".claude/av-hooks");
        for name in INSTALL_SH_HOOKS {
            write(&dir.join(name), "#!/bin/sh\n");
        }
        let settings = config(home.path(), Agent::Claude);
        let command = dir.join("stop.sh").display().to_string();
        write(
            &settings,
            &json!({ "model": "x", "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": command }] }] } })
                .to_string(),
        );
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 10);
        assert!(!dir.exists());
        same_config(&settings, r#"{"model":"x"}"#);

        write(&dir.join("stop.sh"), "#!/bin/sh\n");
        write(&dir.join("mine.sh"), "#!/bin/sh\n");
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 1);
        assert!(dir.join("mine.sh").is_file());
        assert!(!dir.join("stop.sh").exists());
    }

    #[cfg(unix)]
    #[test]
    fn uninstall_leaves_a_symlink_named_like_an_install_sh_hook() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".claude/av-hooks");
        let target = home.path().join("elsewhere/stop.sh");
        write(&dir.join("pre-read.sh"), "#!/bin/sh\n");
        write(&target, "#!/bin/sh\n");
        std::os::unix::fs::symlink(&target, dir.join("stop.sh")).unwrap();
        assert_eq!(uninstall_in(home.path(), &[Agent::Claude], false), 1);
        assert!(!dir.join("pre-read.sh").exists());
        assert!(dir.join("stop.sh").is_symlink());
        assert!(target.is_file());
    }

    #[cfg(unix)]
    #[test]
    fn uninstall_keeps_an_install_sh_hook_directory_that_is_a_symlink() {
        let home = tempfile::tempdir().unwrap();
        let target = home.path().join("hooks-target");
        for name in INSTALL_SH_HOOKS {
            write(&target.join(name), "#!/bin/sh\n");
        }
        let dir = home.path().join(".claude/av-hooks");
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &dir).unwrap();
        assert_eq!(
            uninstall_in(home.path(), &[Agent::Claude], false),
            INSTALL_SH_HOOKS.len()
        );
        assert!(dir.is_symlink());
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
    }

    #[test]
    fn uninstall_leaves_an_opencode_plugin_that_is_not_avs() {
        let home = tempfile::tempdir().unwrap();
        let plugin = home.path().join(".config/opencode/plugins/av.js");
        write(&plugin, "export default {}\n");
        assert_eq!(uninstall_in(home.path(), &ALL, false), 0);
        assert!(plugin.is_file());
    }

    #[test]
    fn uninstall_names_a_config_it_cannot_read_and_still_plans_the_others() {
        let home = tempfile::tempdir().unwrap();
        init_files(home.path(), Agent::Gemini);
        let codex = config(home.path(), Agent::Codex);
        write(&codex, "[[[ nope");
        let steps = plan_uninstall(
            home.path(),
            None,
            None,
            &[Agent::Codex, Agent::Gemini],
            None,
        );
        assert!(steps[0].undo.is_err());
        assert_eq!(steps[0].path, codex);
        assert_eq!(steps[1].undo.as_ref().unwrap(), &agents::Undo::Unchanged);
        assert_eq!(steps[2].undo.as_ref().unwrap(), &agents::Undo::Delete);
        assert_eq!(std::fs::read_to_string(&codex).unwrap(), "[[[ nope");
    }

    #[test]
    fn installing_claude_hooks_removes_groks_own_stop() {
        let dir = tempfile::tempdir().unwrap();
        assert!(install_grok_hooks(dir.path(), None).unwrap());
        let settings = dir.path().join(".claude/settings.json");
        install_claude_hooks(&settings).unwrap();
        assert!(grok_hooks(dir.path())["hooks"].get("Stop").is_none());
        assert!(grok_gets_brief(dir.path()));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert!(
            v["hooks"]["Stop"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("av hook stop")
        );
        assert!(
            v["hooks"]["SessionStart"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("av hook session-start")
        );
    }

    #[test]
    fn install_antigravity_hooks_merges_keeps_other_hooks_and_uninstalls() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".gemini/config/hooks.json");
        write(
            &path,
            r#"{"other": {"Stop": [{"type": "command", "command": "echo ok"}]}}"#,
        );
        let written = install_antigravity_hooks(home.path()).unwrap();
        assert_eq!(written, path);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(v["other"]["Stop"].is_array(), "{v}");
        assert!(v["av"]["SessionStart"][0]["command"].is_string(), "{v}");
        assert_eq!(v["av"]["SessionStart"][0]["timeout"], 65, "{v}");
        assert!(v["av"]["PostToolUse"][0]["matcher"].is_string(), "{v}");
        assert!(v["av"]["Stop"][0]["timeout"].is_u64(), "{v}");
        assert!(v["av"].get("PreToolUse").is_none(), "{v}");

        assert!(
            antigravity_hook_cmd("stop", false)
                .contains("command -v av >/dev/null 2>&1 && av hook stop")
        );
        assert!(antigravity_hook_cmd("stop", true).starts_with("where av >nul"));

        assert_eq!(uninstall_in(home.path(), &[Agent::Antigravity], false), 1);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(after.get("av").is_none(), "{after}");
        assert!(after["other"]["Stop"].is_array(), "{after}");
        assert_eq!(uninstall_in(home.path(), &[Agent::Antigravity], false), 0);
    }

    #[test]
    fn gemini_hooks_are_in_its_settings_with_timeouts_in_milliseconds() {
        let home = tempfile::tempdir().unwrap();
        let path = config(home.path(), Agent::Gemini);
        let before = json!({"theme": "dark", "hooks": {"SessionStart": [{"hooks": [
            {"type": "command", "command": "echo hi", "timeout": 5000}]}]}});
        write(&path, &before.to_string());
        assert!(!has_hooks(&path));
        for _ in 0..2 {
            init_files(home.path(), Agent::Gemini);
            let v = read_json(&path);
            assert_eq!(v["theme"], "dark");
            assert!(v["mcpServers"]["av"].is_object(), "{v}");
            let start = v["hooks"]["SessionStart"].as_array().unwrap();
            assert_eq!(start.len(), 2, "the other hook, and av's once: {v}");
            let ours = &start[1]["hooks"][0];
            let command = ours["command"].as_str().unwrap();
            assert!(command.contains("av hook session-start"), "{command}");
            assert_eq!(ours["timeout"], 65_000);
            let stop = &v["hooks"]["AfterAgent"][0]["hooks"][0];
            assert!(stop["command"].as_str().unwrap().contains("av hook stop"));
            assert_eq!(stop["timeout"], crate::hook::stop_timeout_secs() * 1000);
        }
        assert!(
            gemini_hook_cmd("stop", "gemini", false).contains("AV_AGENT='gemini' av hook stop")
        );
        assert_eq!(
            gemini_hook_cmd("stop", "ann's", true),
            "if (Get-Command av -ErrorAction SilentlyContinue) { Set-Item env:AV_AGENT 'ann''s'; \
             av hook stop }; exit 0"
        );
        assert!(has_hooks(&path));
        assert_eq!(uninstall_in(home.path(), &[Agent::Gemini], false), 1);
        assert_eq!(read_json(&path), before);
    }

    /// Another tool's hooks in Codex's hooks file, as a memory plugin installs them.
    const OTHER_CODEX_HOOKS: &str = r#"{"hooks":{"SessionStart":[{"matcher":"startup","hooks":[{"type":"command","command":"node mem.js context","timeout":20}]}],"PostToolUse":[{"matcher":".*","hooks":[{"type":"command","command":"node mem.js observe","timeout":5}]}]}}"#;

    fn read_json(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn codex_hooks_are_the_five_moments_kept_beside_others_and_a_second_write_changes_nothing() {
        let codex_home = tempfile::tempdir().unwrap();
        let path = codex_home.path().join("hooks.json");
        write(&path, OTHER_CODEX_HOOKS);
        assert_eq!(install_codex_hooks(codex_home.path()).unwrap(), path);
        let first = std::fs::read_to_string(&path).unwrap();
        install_codex_hooks(codex_home.path()).unwrap();
        // Codex trusts a hook by its place and its hash: the same bytes keep the trust
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(codex_home.path().join("hooks.json.bak")).unwrap(),
            OTHER_CODEX_HOOKS,
            "the file as it was before av"
        );
        let v = read_json(&path);
        assert_eq!(
            v["hooks"]["SessionStart"][0]["hooks"][0]["command"],
            "node mem.js context"
        );
        assert_eq!(v["hooks"]["PostToolUse"][0]["matcher"], ".*");
        for (event, sub) in [
            ("SessionStart", "session-start"),
            ("UserPromptSubmit", "prompt"),
            ("PreToolUse", "pre-read"),
            ("PostToolUse", "post-edit"),
            ("Stop", "stop"),
            ("SessionEnd", "session-end"),
        ] {
            let mine: Vec<&Value> = v["hooks"][event]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| ours(e))
                .collect();
            assert_eq!(mine.len(), 1, "{event}: {v}");
            let h = &mine[0]["hooks"][0];
            assert_eq!(h["type"], "command");
            let unix = h["command"].as_str().unwrap();
            assert!(
                unix.contains("command -v av >/dev/null 2>&1 && av hook "),
                "{unix}"
            );
            assert!(unix.contains(&format!("av hook {sub};")), "{unix}");
            let windows = h["commandWindows"].as_str().unwrap();
            assert_eq!(
                windows,
                format!("where av >nul 2>&1 && av hook {sub} || exit /b 0")
            );
        }
        for event in ["PreToolUse", "PostToolUse"] {
            assert_eq!(
                v["hooks"][event].as_array().unwrap().last().unwrap()["matcher"],
                "apply_patch"
            );
        }
        assert_eq!(
            v["hooks"]["Stop"][0]["hooks"][0]["timeout"],
            json!(crate::hook::stop_timeout_secs())
        );
        for (event, sub) in [
            ("SessionStart", "session-start"),
            ("UserPromptSubmit", "prompt"),
            ("PreToolUse", "pre-read"),
            ("PostToolUse", "post-edit"),
            ("SessionEnd", "session-end"),
        ] {
            let last = v["hooks"][event].as_array().unwrap().last().unwrap();
            assert_eq!(
                last["hooks"][0]["timeout"],
                json!(crate::hook::timeout_secs(sub)),
                "{event}"
            );
        }
    }

    #[test]
    fn a_backup_is_written_once_and_keeps_the_file_as_it_was_before_av() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join(".claude/settings.json");
        write(&settings, r#"{"model":"mine"}"#);
        install_claude_hooks(&settings).unwrap();
        install_claude_hooks(&settings).unwrap();
        let bak = dir.path().join(".claude/settings.json.bak");
        assert_eq!(
            std::fs::read_to_string(&bak).unwrap(),
            r#"{"model":"mine"}"#
        );
        let codex = dir.path().join(".codex");
        write(&codex.join("hooks.json"), OTHER_CODEX_HOOKS);
        install_codex_hooks(&codex).unwrap();
        install_codex_hooks(&codex).unwrap();
        assert_eq!(
            std::fs::read_to_string(codex.join("hooks.json.bak")).unwrap(),
            OTHER_CODEX_HOOKS
        );
        let grok = dir.path().join(".grok/hooks/av.json");
        write(&grok, r#"{"hooks":{}}"#);
        install_grok_hooks(dir.path(), Some(false)).unwrap();
        install_grok_hooks(dir.path(), Some(false)).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".grok/hooks/av.json.bak")).unwrap(),
            r#"{"hooks":{}}"#
        );
        // no file before av: there is nothing to keep, then or on any later write
        let cursor = dir.path().join(".cursor");
        install_cursor_hooks(&cursor, "cursor", false).unwrap();
        install_cursor_hooks(&cursor, "cursor", false).unwrap();
        install_cursor_hooks(&cursor, "cur sor", false).unwrap();
        assert!(!cursor.join("hooks.json.bak").exists());
        let settings = dir.path().join("fresh/.claude/settings.json");
        install_claude_hooks(&settings).unwrap();
        install_claude_hooks(&settings).unwrap();
        assert!(!dir.path().join("fresh/.claude/settings.json.bak").exists());
        // a file that already holds av's entries (its .bak deleted) is not the file before av
        let bak = dir.path().join(".claude/settings.json.bak");
        std::fs::remove_file(&bak).unwrap();
        install_claude_hooks(&dir.path().join(".claude/settings.json")).unwrap();
        assert!(!bak.exists());
    }

    #[test]
    fn cursor_hooks_on_windows_are_for_powershell_and_replace_the_sh_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.json");
        write(&path, OTHER_CURSOR_HOOKS);
        write_cursor_hooks(dir.path(), "cursor", false, false).unwrap();
        write_cursor_hooks(dir.path(), "cur's", false, true).unwrap();
        let v = read_json(&path);
        for (event, sub) in [
            ("sessionStart", "session-start"),
            ("postToolUse", "post-edit"),
            ("stop", "stop"),
            ("sessionEnd", "session-end"),
        ] {
            let list = v["hooks"][event].as_array().unwrap();
            let mine: Vec<&Value> = list.iter().filter(|h| our_command(h)).collect();
            assert_eq!(mine.len(), 1, "{event}: {v}");
            assert_eq!(
                mine[0]["command"],
                format!(
                    "$env:AV_AGENT = 'cur''s'; $OutputEncoding = \
                     [System.Text.UTF8Encoding]::new($false); $input | av hook {sub}; exit 0"
                )
            );
        }
        let undo = cursor_hooks_without_ours(&path).unwrap();
        agents::apply_undo(&path, &undo).unwrap();
        assert_eq!(
            read_json(&path),
            serde_json::from_str::<Value>(OTHER_CURSOR_HOOKS).unwrap()
        );
    }

    /// `--cursor-project` writes the same hooks into a repository's `.cursor/hooks.json` with the
    /// rules of the user file, and `av uninstall --for cursor --cursor-project` takes them out of both.
    #[test]
    fn cursor_project_hooks_are_the_user_hooks_and_uninstall_takes_out_both() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let project = repo.path().join(".cursor/hooks.json");
        write(&project, OTHER_CURSOR_HOOKS);
        let user = install_cursor_hooks(&home.path().join(".cursor"), "cursor", false).unwrap();
        assert_eq!(
            install_cursor_hooks(&repo.path().join(".cursor"), "cursor", true).unwrap(),
            project
        );
        let first = std::fs::read_to_string(&project).unwrap();
        install_cursor_hooks(&repo.path().join(".cursor"), "cursor", true).unwrap();
        assert_eq!(std::fs::read_to_string(&project).unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(repo.path().join(".cursor/hooks.json.bak")).unwrap(),
            OTHER_CURSOR_HOOKS
        );
        let (u, p) = (read_json(&user), read_json(&project));
        for (event, sub) in [
            ("sessionStart", "session-start"),
            ("postToolUse", "post-edit"),
            ("stop", "stop"),
            ("sessionEnd", "session-end"),
        ] {
            let ours = |v: &Value| {
                v["hooks"][event]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|h| our_command(h))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let mut shared = ours(&p);
            assert_eq!(shared.len(), 1, "{event}");
            assert_eq!(
                shared[0]["command"],
                format!("av hook {sub} --agent 'cursor'; exit 0")
            );
            shared[0]["command"] = json!(cursor_hook_cmd(sub, "cursor", false));
            assert_eq!(ours(&u), shared, "{event}");
        }
        let mut steps = plan_uninstall(home.path(), None, None, &[Agent::Cursor], None);
        steps.push(cursor_project_step(repo.path()));
        let (changed, failed) = apply_steps(&steps, false);
        assert_eq!((changed, failed), (2, 0));
        assert!(!user.exists(), "made from nothing");
        assert_eq!(
            read_json(&project),
            serde_json::from_str::<Value>(OTHER_CURSOR_HOOKS).unwrap()
        );
        assert!(matches!(
            cursor_project_step(repo.path()).undo,
            Ok(agents::Undo::Unchanged)
        ));
    }

    /// A hooks file git tracks gets no `.bak` beside it: git holds the file as it was before av.
    #[test]
    fn cursor_hooks_tracked_by_git_get_no_backup() {
        let repo = tempfile::tempdir().unwrap();
        let project = repo.path().join(".cursor/hooks.json");
        write(&project, OTHER_CURSOR_HOOKS);
        let git = |args: &[&str]| {
            let s = Command::new("git")
                .current_dir(repo.path())
                .args(args)
                .output()
                .unwrap();
            assert!(s.status.success(), "{s:?}");
        };
        git(&["init", "-q"]);
        git(&["add", ".cursor/hooks.json"]);
        install_cursor_hooks(&repo.path().join(".cursor"), "cursor", true).unwrap();
        assert!(read_json(&project)["hooks"]["stop"].is_array());
        assert!(!repo.path().join(".cursor/hooks.json.bak").exists());
    }

    /// Another tool's hooks in Cursor's user hooks file, with a key av does not know.
    const OTHER_CURSOR_HOOKS: &str = r#"{"version":1,"team":"x","hooks":{"afterFileEdit":[{"command":"./hooks/format.sh"}],"stop":[{"command":"./audit.sh","loop_limit":10}]}}"#;

    #[test]
    fn cursor_hooks_are_four_events_beside_others_and_a_second_write_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.json");
        write(&path, OTHER_CURSOR_HOOKS);
        assert_eq!(
            install_cursor_hooks(dir.path(), "cursor", false).unwrap(),
            path
        );
        let first = std::fs::read_to_string(&path).unwrap();
        install_cursor_hooks(dir.path(), "cursor", false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("hooks.json.bak")).unwrap(),
            OTHER_CURSOR_HOOKS
        );
        let v = read_json(&path);
        assert_eq!(v["version"], 1);
        assert_eq!(v["team"], "x");
        assert_eq!(
            v["hooks"]["afterFileEdit"][0]["command"],
            "./hooks/format.sh"
        );
        assert_eq!(v["hooks"]["stop"][0]["loop_limit"], 10);
        let mut events: Vec<(&str, &str)> = Vec::new();
        for (event, list) in v["hooks"].as_object().unwrap() {
            for h in list.as_array().unwrap().iter().filter(|h| our_command(h)) {
                let command = h["command"].as_str().unwrap();
                let sub = command
                    .split("av hook ")
                    .nth(1)
                    .unwrap()
                    .split(';')
                    .next()
                    .unwrap();
                assert_eq!(
                    command,
                    finding_av(format!(
                        "command -v av >/dev/null 2>&1 && AV_AGENT='cursor' av hook {sub}; exit 0"
                    ))
                );
                assert_eq!(
                    h["timeout"],
                    json!(crate::hook::timeout_secs(sub)),
                    "{event}"
                );
                assert!(
                    h.get("type").is_none() && h.get("hooks").is_none(),
                    "flat: {h}"
                );
                events.push((event.as_str(), sub));
            }
        }
        events.sort();
        assert_eq!(
            events,
            [
                ("postToolUse", "post-edit"),
                ("sessionEnd", "session-end"),
                ("sessionStart", "session-start"),
                ("stop", "stop")
            ]
        );
        assert_eq!(v["hooks"]["postToolUse"][0]["matcher"], "Write|Delete");
        // the other tool's stop hook stays first
        assert_eq!(v["hooks"]["stop"][0]["command"], "./audit.sh");

        // a name given at init names the hooks too; an old entry of av's is replaced
        install_cursor_hooks(dir.path(), "cur sor", false).unwrap();
        let v = read_json(&path);
        let stops = v["hooks"]["stop"].as_array().unwrap();
        assert_eq!(stops.len(), 2, "{v}");
        assert!(
            stops[1]["command"]
                .as_str()
                .unwrap()
                .contains("AV_AGENT='cur sor' av hook stop"),
            "{v}"
        );

        // uninstall leaves the other tool's hooks and keys as they were
        let undo = cursor_hooks_without_ours(&path).unwrap();
        agents::apply_undo(&path, &undo).unwrap();
        assert_eq!(
            read_json(&path),
            serde_json::from_str::<Value>(OTHER_CURSOR_HOOKS).unwrap()
        );
        assert_eq!(
            cursor_hooks_without_ours(&path).unwrap(),
            agents::Undo::Unchanged
        );

        // a file av made from nothing is removed whole
        let alone = tempfile::tempdir().unwrap();
        let made = install_cursor_hooks(alone.path(), "cursor", false).unwrap();
        assert_eq!(
            cursor_hooks_without_ours(&made).unwrap(),
            agents::Undo::Delete
        );
    }

    #[test]
    fn codex_hooks_follow_codex_home_and_uninstall_leaves_the_other_tools_hooks() {
        let home = tempfile::tempdir().unwrap();
        let codex_home = tempfile::tempdir().unwrap();
        let config = Agent::Codex
            .config_path(home.path(), Some(codex_home.path().to_path_buf()), None)
            .unwrap();
        let path = codex_home.path().join("hooks.json");
        write(&path, OTHER_CODEX_HOOKS);
        assert_eq!(install_codex_hooks(config.parent().unwrap()).unwrap(), path);
        let steps = plan_uninstall(
            home.path(),
            Some(codex_home.path().to_path_buf()),
            None,
            &[Agent::Codex],
            None,
        );
        let step = steps
            .iter()
            .find(|s| s.path == path)
            .expect("hooks.json is planned");
        agents::apply_undo(&step.path, step.undo.as_ref().unwrap()).unwrap();
        assert_eq!(
            read_json(&path),
            serde_json::from_str::<Value>(OTHER_CODEX_HOOKS).unwrap()
        );
        assert!(!home.path().join(".codex").exists());
    }
}
