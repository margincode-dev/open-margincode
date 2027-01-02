use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use url::{Host, Url};

use crate::agents::Agent;
use crate::client::{CliError, Client, Result};
use crate::local::{self, real};
use crate::taskfile;

pub const DEFAULT_URL: &str = "http://127.0.0.1:7420";

/// `$AV_HOME/credentials.json`: the logins by the address `av` uses for each, the git roots
/// bound to one of them, and the project `av login --name` named for a root.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Credentials {
    #[serde(default)]
    pub logins: BTreeMap<String, Login>,
    #[serde(default)]
    pub repos: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    /// Git roots unbound by `av logout`, with the address given to `av login`, until the next
    /// command there says it goes to the default address instead.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signed_out: BTreeMap<String, String>,
    /// Main checkouts whose project `av send` sent: a session there sends its new commits.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sent: BTreeMap<String, Sent>,
}

/// Where a project was sent, and its name there.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub url: String,
    pub name: String,
    /// Why its new commits do not go there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuck: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Login {
    /// The address given to `av login`.
    pub issuer: String,
    pub token: String,
    #[serde(default)]
    pub expires_at: String,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub org: String,
    /// The agent names of the tools this login was given to (`--for`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tools: BTreeSet<String>,
}

impl Login {
    fn give_to(&mut self, agents: &[Agent], agent_name: &str) {
        if agent_name != local::DEFAULT_AGENT {
            self.tools.insert(agent_name.to_owned());
            return;
        }
        let names = agents.iter().filter_map(|a| a.session_name());
        self.tools.extend(names.map(str::to_owned));
    }

    fn is_for(&self, workspace: &str) -> bool {
        self.org.eq_ignore_ascii_case(workspace.trim())
    }
}

/// The address and token one `av` run uses, and the stored login the token came from.
pub struct Target {
    pub url: String,
    pub token: Option<String>,
    pub stored: Option<Login>,
    /// In a git repository no login is bound to and with no address given: the addresses to give
    /// `av login` for the logins there are.
    pub not_connected: Vec<String>,
}

impl Target {
    /// A 401 to a stored token says how to get a new one; no answer in a folder that is not
    /// connected says how to connect it.
    pub fn explain(&self, e: CliError) -> CliError {
        match (&e, &self.stored) {
            (CliError::Api { status: 401, .. }, Some(login)) => CliError::Local(format!(
                "{e}\nthe stored login for {} was refused (expired or revoked): sign in again with \
                 `av login {}`",
                self.url, login.issuer
            )),
            (CliError::Unreachable { .. }, _) if !self.not_connected.is_empty() => {
                let logins: Vec<String> = self
                    .not_connected
                    .iter()
                    .map(|issuer| format!("`av login {issuer}`"))
                    .collect();
                CliError::Local(format!(
                    "{e}\nThis folder is not connected to the workspace you are signed in to. If \
                     its project is there, run {} here.",
                    logins.join(" or ")
                ))
            }
            _ => e,
        }
    }
}

/// The tool the login at `url` was given to, when it is one.
pub fn only_tool(url: &str) -> Option<String> {
    let tools = stored(url)?.tools;
    (tools.len() == 1).then(|| tools.into_iter().next())?
}

fn path() -> PathBuf {
    margincode_agentrun::slots::av_home().join("credentials.json")
}

fn local(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

fn same_address(url: &str) -> &str {
    url.trim().trim_end_matches('/')
}

/// A token is sent over https, or over plain http to this machine only.
fn token_may_go_to(url: &str) -> bool {
    let url = url.trim().to_ascii_lowercase();
    if url.starts_with("https://") {
        return true;
    }
    url.starts_with("http://") && on_this_machine(&url)
}

/// Whether the daemon at `url` is this machine's own, with the host read as the request reads it.
pub fn on_this_machine(url: &str) -> bool {
    Url::parse(url.trim()).is_ok_and(|url| match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    })
}

/// What the browser may be handed: a server-supplied `file:` address, another scheme or an
/// option (`-…`) would reach the opener as such.
fn web_page(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn load(path: &Path) -> Result<Option<Credentials>> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(local(format!("cannot read {}: {e}", path.display()))),
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|e| {
        local(format!(
            "{} is not valid ({e}): fix it, or remove it and run `av login` again",
            path.display()
        ))
    })
}

/// Written whole beside the file, then renamed over it; on Unix readable by the owner alone.
/// With nothing left in it the file is removed.
fn save(path: &Path, creds: &Credentials) -> Result<()> {
    let failed = |e: std::io::Error| local(format!("cannot write {}: {e}", path.display()));
    if creds.logins.is_empty()
        && creds.repos.is_empty()
        && creds.signed_out.is_empty()
        && creds.sent.is_empty()
    {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(e)),
            _ => Ok(()),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let tmp = path.with_extension("json.tmp");
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(failed(e)),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = serde_json::to_string_pretty(creds).expect("credentials serialize");
    options
        .open(&tmp)
        .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(failed)
}

/// How long one `av` waits for another that changes the stored file.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Changes the stored file, unless `change` fails. A session's `av send --newer` does so at the same
/// time as what a person runs, so one waits for the other: nothing slow belongs in `change`.
fn change<T>(path: &Path, change: impl FnOnce(&mut Credentials) -> Result<T>) -> Result<T> {
    // without a lock (a folder that is not there yet, a file system that has none, an `av` that
    // hangs with it) it still works
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))
        .ok();
    let until = Instant::now() + LOCK_WAIT;
    while let Some(Err(std::fs::TryLockError::WouldBlock)) = lock.as_ref().map(|l| l.try_lock())
        && Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut creds = load(path)?.unwrap_or_default();
    let before = creds.clone();
    let done = change(&mut creds)?;
    if creds != before {
        save(path, &creds)?;
    }
    Ok(done)
}

/// The entry of `roots` for `dir` or its nearest ancestor that has one, else the one for the main
/// checkout of the linked worktree `dir` is in.
fn nearest<'a, V>(roots: &'a BTreeMap<String, V>, dir: &Path) -> Option<(&'a String, &'a V)> {
    if roots.is_empty() {
        return None;
    }
    let dir = real(dir)?;
    let entry = |p: &Path| roots.get_key_value(p.to_string_lossy().as_ref());
    dir.ancestors().find_map(entry).or_else(|| {
        let root = dir.ancestors().find(|d| d.join(".git").exists())?;
        local::main_checkout(root)?.ancestors().find_map(entry)
    })
}

/// The signed-in address the task checkout `dir` is in was made from (`av task start --checkout`).
fn checkout_login<'a>(creds: &'a Credentials, dir: &Path) -> Option<&'a String> {
    let url = taskfile::find(dir)?.1.remote?.url?;
    creds
        .logins
        .get_key_value(same_address(&url))
        .map(|(url, _)| url)
}

/// The address the task checkout `dir` is in came from, else the one bound to `dir` or its nearest
/// ancestor that has one.
fn bound<'a>(creds: &'a Credentials, dir: &Path) -> Option<&'a String> {
    checkout_login(creds, dir).or_else(|| nearest(&creds.repos, dir).map(|(_, url)| url))
}

/// The project named for the git root `root` at the address `url`: by the root's own login, else by
/// that of the main checkout it is a linked worktree of.
fn chosen<'a>(creds: &'a Credentials, root: &Path, url: &str) -> Option<&'a String> {
    creds.names.get(&bound_root(creds, root, url)?)
}

/// The key in `repos` of the git root `root`, or of the main checkout it is a linked worktree of,
/// when it is bound to the address `url`.
fn bound_root(creds: &Credentials, root: &Path, url: &str) -> Option<String> {
    let key = [real(root), local::main_checkout(root)]
        .into_iter()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
        .find(|key| creds.repos.contains_key(key))?;
    (same_address(&creds.repos[&key]) == same_address(url)).then_some(key)
}

/// The project `av login --name` or `av send --name` named for the git root `root` at the address
/// `url`.
pub fn chosen_name(root: &Path, url: &str) -> Option<String> {
    chosen(&load(&path()).ok()??, root, url).cloned()
}

/// Keeps `name` as that project's, where a login is bound to `root`.
pub fn choose_name(root: &Path, url: &str, name: &str) -> Result<()> {
    change(&path(), |creds| {
        if let Some(key) = bound_root(creds, root, url) {
            creds.names.insert(key, name.to_owned());
        }
        Ok(())
    })
}

/// A folder on this computer whose project is `project` in the workspace `org` of `issuer`.
pub fn copy_of(issuer: &str, org: &str, project: &str) -> Option<PathBuf> {
    let creds = load(&path()).ok()??;
    let is_there = |url: &String| {
        let login = creds.logins.get(same_address(url));
        login.is_some_and(|l| same_address(&l.issuer) == same_address(issuer) && l.is_for(org))
    };
    creds
        .repos
        .iter()
        .filter(|(_, url)| is_there(url))
        .map(|(root, _)| (creds.names.get(root), PathBuf::from(root)))
        .find(|(named, root)| {
            let name = named.cloned().unwrap_or_else(|| local::repo_name(root));
            name == project && root.join(".git").is_dir()
        })
        .map(|(_, root)| root)
}

/// Whether a login is bound to `dir`. `false` for a file that cannot be read: `resolve` says so.
pub fn is_bound(dir: &Path) -> bool {
    matches!(load(&path()), Ok(Some(creds)) if bound(&creds, dir).is_some())
}

/// The project `dir` is in, when it was sent to `url`, and its main checkout.
pub fn sent_from(url: &str, dir: &Path) -> Option<(PathBuf, Sent)> {
    let creds = load(&path()).ok().flatten()?;
    let (root, sent) = nearest(&creds.sent, dir)?;
    (sent.url == same_address(url)).then(|| (root.into(), sent.clone()))
}

/// Remembers where the project at `root` was sent; with `None`, forgets it.
pub fn set_sent(root: &Path, sent: Option<Sent>) -> Result<()> {
    let sent = sent.map(|sent| Sent {
        url: same_address(&sent.url).to_owned(),
        ..sent
    });
    let root = local::main_checkout(root).unwrap_or_else(|| root.into());
    let root = real(&root).unwrap_or(root).to_string_lossy().into_owned();
    change(&path(), |creds| {
        match sent {
            Some(sent) => creds.sent.insert(root, sent),
            None => creds.sent.remove(&root),
        };
        Ok(())
    })
}

/// Remembers why the last new commits of the project `dir` is in did not go to `url`, or that they
/// did. A project that is not sent there, or not any more (`av send --stop`), stays so.
pub fn set_stuck(url: &str, dir: &Path, stuck: Option<String>) -> Result<()> {
    change(&path(), |creds| {
        still_sent(&mut creds.sent, url, dir, stuck);
        Ok(())
    })
}

fn still_sent(all: &mut BTreeMap<String, Sent>, url: &str, dir: &Path, stuck: Option<String>) {
    let Some(root) = nearest(all, dir).map(|(root, _)| root.clone()) else {
        return;
    };
    if let Some(sent) = all.get_mut(&root).filter(|s| s.url == same_address(url)) {
        sent.stuck = stuck;
    }
}

/// Whether the login bound to `dir` is the one for the address `url`.
pub fn is_bound_to(dir: &Path, url: &str) -> bool {
    matches!(load(&path()), Ok(Some(creds))
        if bound(&creds, dir).is_some_and(|b| same_address(b) == same_address(url)))
}

/// The login stored for `url`.
pub fn stored(url: &str) -> Option<Login> {
    load(&path()).ok()??.logins.remove(same_address(url))
}

/// The address to give `av login` for the stored login whose workspace has a project of the name
/// of the git root `root`. Every login is asked at once, for its list of projects only, and one
/// that does not answer within `limit` is left out.
pub fn workspace_with(root: &Path, limit: Duration) -> Option<String> {
    let creds = load(&path()).ok()??;
    let (tx, rx) = std::sync::mpsc::channel();
    for (url, login) in creds.logins {
        let tx = tx.clone();
        // a thread, not only a request timeout: looking up a host name has none
        std::thread::spawn(move || {
            let repos = crate::client::stored_token(&login.token, "the stored token")
                .and_then(|token| {
                    Client::new(&url, Some(token), None)
                        .with_budget(limit)
                        .get("/v1/repos", &[])
                })
                .ok();
            let _ = tx.send((login.issuer, repos));
        });
    }
    drop(tx);
    let deadline = Instant::now() + limit;
    while let Ok((issuer, repos)) =
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
    {
        if repos.is_some_and(|r| local::repo_in(&r, root).is_some()) {
            return Some(issuer);
        }
    }
    None
}

/// Where this run goes: `url` (flag or `AV_URL`) or the address bound to `cwd`, else
/// [`DEFAULT_URL`]; `token` (flag or `AV_TOKEN`) or the one stored for exactly that address.
/// The file is read only when one of the two is missing. The first run in a repository unbound
/// by `av logout` says on stderr that it goes to the default address.
pub fn resolve(url: Option<&str>, token: Option<String>, cwd: Option<&Path>) -> Result<Target> {
    let url = url.map(str::trim).filter(|u| !u.is_empty());
    if let (Some(url), Some(_)) = (url, &token) {
        return Ok(Target {
            url: url.to_owned(),
            token,
            stored: None,
            not_connected: Vec::new(),
        });
    }
    let file = path();
    let creds = load(&file)?.unwrap_or_default();
    if url.is_none()
        && let Some(dir) = cwd
        && bound(&creds, dir).is_none()
        && let Some((root, issuer)) = nearest(&creds.signed_out, dir)
    {
        eprintln!("av: signed out of {issuer}; using the local daemon at {DEFAULT_URL}");
        let said = change(&file, |creds| {
            creds.signed_out.remove(root);
            Ok(())
        });
        if let Err(e) = said {
            eprintln!("av: {e}");
        }
    }
    let mut target = pick(&creds, url, token, cwd);
    if target.stored.is_some()
        && let Some(raw) = target.token.as_deref()
    {
        target.token = Some(crate::client::stored_token(
            raw,
            "the stored token in credentials.json",
        )?);
    }
    Ok(target)
}

fn pick(
    creds: &Credentials,
    url: Option<&str>,
    token: Option<String>,
    cwd: Option<&Path>,
) -> Target {
    let named = url
        .map(str::to_owned)
        .or_else(|| cwd.and_then(|d| bound(creds, d)).cloned());
    let mut not_connected = Vec::new();
    if named.is_none() && cwd.is_some_and(|d| local::checkout_root(d).is_some()) {
        not_connected.extend(creds.logins.values().map(|l| l.issuer.clone()));
        not_connected.sort();
        not_connected.dedup();
    }
    let url = named.unwrap_or_else(|| DEFAULT_URL.to_owned());
    let stored = match token {
        Some(_) => None,
        None => creds.logins.get(same_address(&url)).cloned(),
    };
    Target {
        url,
        token: token.or_else(|| stored.as_ref().map(|l| l.token.clone())),
        stored,
        not_connected,
    }
}

#[derive(Deserialize)]
struct Start {
    device_code: String,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: Option<String>,
    expires_in: u64,
    #[serde(default = "five")]
    interval: u64,
}

fn five() -> u64 {
    5
}

#[derive(Deserialize)]
struct Granted {
    token: String,
    url: String,
    #[serde(default)]
    expires_at: String,
    #[serde(default)]
    account: String,
    #[serde(default)]
    org: String,
}

/// The name the approval page shows. Bash does not export `HOSTNAME` and zsh calls it `HOST`,
/// so the `hostname` command comes after them.
fn machine_name() -> String {
    pick_machine_name(
        |k| std::env::var(k).ok(),
        || {
            Command::new("hostname")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        },
    )
}

fn pick_machine_name(
    var: impl Fn(&str) -> Option<String>,
    hostname: impl FnOnce() -> Option<String>,
) -> String {
    let named = |v: Option<String>| v.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    for key in ["COMPUTERNAME", "HOSTNAME", "HOST"] {
        if let Some(v) = named(var(key)) {
            return v;
        }
    }
    named(hostname()).unwrap_or_else(|| "this machine".to_owned())
}

/// The programs that open a page here, best first. In WSL that is Windows' own: a browser inside
/// WSL is rare.
fn openers(wsl: bool) -> &'static [&'static [&'static str]] {
    const PROTOCOL: &str = "url.dll,FileProtocolHandler";
    if cfg!(windows) {
        &[&["rundll32", PROTOCOL]]
    } else if cfg!(target_os = "macos") {
        &[&["open"]]
    } else if wsl {
        &[&["rundll32.exe", PROTOCOL], &["xdg-open"]]
    } else {
        &[&["xdg-open"]]
    }
}

/// Opens `url` in the browser; one that does not open is not an error.
fn open_browser(url: &str, wsl: bool) {
    for opener in openers(wsl) {
        let started = Command::new(opener[0])
            .args(&opener[1..])
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if started.is_ok() {
            return;
        }
    }
}

/// Whether this Linux runs under Windows (WSL), by its kernel's name.
pub(crate) fn in_wsl() -> bool {
    cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/sys/kernel/osrelease").is_ok_and(|r| wsl_kernel(&r))
}

fn wsl_kernel(release: &str) -> bool {
    release.to_ascii_lowercase().contains("microsoft")
}

fn start(issuer: &Client, base: &str) -> Result<Start> {
    match issuer.post("/auth/cli/start", &json!({ "name": machine_name() })) {
        Ok(v) => {
            let start: Start = serde_json::from_value(v)
                .map_err(|e| local(format!("{base} answered the sign-in start badly: {e}")))?;
            let pages = [
                Some(&start.verification_uri),
                start.verification_uri_complete.as_ref(),
            ];
            if pages.into_iter().flatten().all(|p| web_page(p)) {
                Ok(start)
            } else {
                Err(local(format!(
                    "refused: {base} answered with a sign-in page that is not an http or https address"
                )))
            }
        }
        // a daemon without sign-in: no such route, or its token check runs first
        Err(CliError::Api {
            status: 401 | 404 | 405,
            ..
        }) => Err(local(format!(
            "{base} offers no sign-in for `av login`: it has none, or it is switched off there. \
             For a daemon started with a token, give that token in AV_TOKEN (or --token) instead"
        ))),
        Err(e) => Err(e),
    }
}

fn wait_for_token(issuer: &Client, start: &Start) -> Result<Granted> {
    let expired = || local("the sign-in code expired before it was approved: run `av login` again");
    let deadline = Instant::now() + Duration::from_secs(start.expires_in);
    let mut interval = Duration::from_secs(start.interval);
    loop {
        std::thread::sleep(interval);
        if Instant::now() >= deadline {
            return Err(expired());
        }
        let e = match issuer.post(
            "/auth/cli/token",
            &json!({ "device_code": start.device_code }),
        ) {
            Ok(v) => {
                return serde_json::from_value(v)
                    .map_err(|e| local(format!("the sign-in answered badly: {e}")));
            }
            Err(e) => e,
        };
        let code = match &e {
            CliError::Api {
                status: 400, body, ..
            } => body["error"].as_str().unwrap_or_default(),
            // the server restarts, or the network is gone for a moment: the code is still good
            CliError::Unreachable { .. }
            | CliError::Api {
                status: 429 | 500..,
                ..
            } => "authorization_pending",
            _ => "",
        };
        match code {
            "authorization_pending" => {}
            "slow_down" => interval += Duration::from_secs(5),
            "access_denied" => return Err(local("the sign-in was denied in the browser")),
            "expired_token" => return Err(expired()),
            _ => return Err(e),
        }
    }
}

/// The stored login of `issuer` to use for the git root `root`, if its token still works (an
/// authorised read on its address): the one for `workspace` when that is given, else the one
/// `root` is bound to, else the only one, or of several the one whose workspace has the project.
fn working_login(
    creds: &Credentials,
    issuer: &str,
    workspace: Option<&str>,
    root: Option<&Path>,
) -> Option<(String, Login)> {
    let mut logins: Vec<(&String, &Login)> = creds
        .logins
        .iter()
        .filter(|(_, l)| l.issuer == issuer && workspace.is_none_or(|w| l.is_for(w)))
        .collect();
    let bound = root.and_then(|root| bound(creds, root));
    if let Some(one) = logins.iter().find(|(url, _)| Some(*url) == bound) {
        logins = vec![*one];
    }
    let only = logins.len() == 1;
    let (url, login) = logins.into_iter().find(|(url, login)| {
        projects(url, login)
            .is_some_and(|r| only || root.is_some_and(|root| local::repo_in(&r, root).is_some()))
    })?;
    Some((url.clone(), login.clone()))
}

/// The projects at `url`, when the token of `login` still works there.
fn projects(url: &str, login: &Login) -> Option<serde_json::Value> {
    let token = crate::client::stored_token(&login.token, "the stored token").ok()?;
    let client = Client::new(url, Some(token), None);
    client.get("/v1/repos", &[]).ok()
}

/// Checks what a sign-in at `base` answered and adds it to `creds`: the address `av` uses and
/// its login.
fn keep(creds: &mut Credentials, base: &str, granted: Granted) -> Result<(String, Login)> {
    let url = same_address(&granted.url).to_owned();
    if !token_may_go_to(&url) {
        return Err(local(format!(
            "refused: the server answered with an address that is not https ({url}); nothing was \
             stored"
        )));
    }
    let login = Login {
        issuer: base.to_owned(),
        token: crate::client::stored_token(&granted.token, "the token returned by the sign-in")?,
        expires_at: granted.expires_at,
        account: granted.account,
        org: granted.org,
        tools: creds
            .logins
            .get(&url)
            .map_or_else(BTreeSet::new, |l| l.tools.clone()),
    };
    creds.logins.insert(url.clone(), login.clone());
    Ok((url, login))
}

fn give_to(creds: &mut Credentials, url: &str, agents: &[Agent], agent_name: &str) {
    if let Some(login) = creds.logins.get_mut(url) {
        login.give_to(agents, agent_name);
    }
}

fn bind(creds: &mut Credentials, root: &Path, url: &str) {
    let named_here = chosen(creds, root, url).is_some();
    let root = root.to_string_lossy().into_owned();
    if !named_here {
        creds.names.remove(&root); // it named a project at another address
    }
    creds.signed_out.remove(&root);
    creds.repos.insert(root, url.to_owned());
}

/// What a setup code, made on the signed-in board, is good for.
#[derive(Deserialize)]
pub struct Setup {
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub org: String,
    /// The first job for the agent.
    #[serde(default)]
    pub job: String,
    /// The project the line is for, when the workspace has it already.
    #[serde(default)]
    pub project: String,
    /// That project's web address.
    #[serde(default)]
    pub from: String,
}

/// The address of `av start`, checked before anything is sent to it.
pub fn start_address(address: &str) -> Result<String> {
    let base = same_address(address).to_owned();
    if token_may_go_to(&base) {
        Ok(base)
    } else {
        Err(local(format!(
            "refused: {base} is not an https address: copy the whole line from the board again"
        )))
    }
}

/// Asks `base` what `code` is for. The code stays good.
pub fn setup(base: &str, code: &str) -> Result<Setup> {
    let answer = Client::new(base, None, None).post("/auth/cli/setup", &json!({ "code": code }));
    match answer {
        Ok(v) => serde_json::from_value(v)
            .map_err(|e| local(format!("{base} answered the code badly: {e}"))),
        Err(CliError::Api { status: 400, .. }) => Err(used_up()),
        Err(CliError::Api {
            status: 401 | 404 | 405,
            ..
        }) => Err(local(format!(
            "{base} has no one-line start: sign in with `av login {base}` instead"
        ))),
        Err(e) => Err(e),
    }
}

/// Tells the board that gave the line where `av start` stopped, in one word. An older board has no
/// such route, and the terminal has said it already: what comes back does not matter.
pub fn stopped(base: &str, code: &str, at: &str) {
    let board = Client::new(base, None, None).with_budget(Duration::from_secs(3));
    let _ = board.post(
        "/auth/cli/setup/stopped",
        &json!({ "code": code, "at": at }),
    );
}

fn used_up() -> CliError {
    local(
        "this line was used or has expired (it works once, for 30 minutes): copy a new one from \
         the board",
    )
}

/// The login this computer has already for what `granted` is for, if its token still works: the
/// agents of other projects here hold it.
fn login_kept(creds: &Credentials, base: &str, granted: &Granted) -> Option<(String, Login)> {
    let url = same_address(&granted.url);
    let login = creds.logins.get(url)?;
    let same = login.issuer == base && login.account == granted.account;
    (same && projects(url, login).is_some()).then(|| (url.to_owned(), login.clone()))
}

/// Signs in with `code`, which ends it, and binds the git root `root` to the login: the address
/// `av` uses and the login.
pub fn redeem(
    base: &str,
    code: &str,
    root: &Path,
    agent: Agent,
    agent_name: &str,
) -> Result<(String, Login)> {
    let file = path();
    let creds = load(&file)?.unwrap_or_default();
    let body = json!({ "device_code": code, "name": machine_name() });
    let granted: Granted = match Client::new(base, None, None).post("/auth/cli/token", &body) {
        Ok(v) => serde_json::from_value(v)
            .map_err(|e| local(format!("the sign-in answered badly: {e}")))?,
        Err(CliError::Api {
            status: 400, body, ..
        }) => {
            return Err(match body["error_description"].as_str() {
                Some(why) if body["error"] == "access_denied" => {
                    local(format!("the sign-in was refused: {why}"))
                }
                _ => used_up(),
            });
        }
        Err(e) => return Err(e),
    };
    let kept = login_kept(&creds, base, &granted);
    // a person may have a few keys only: the new one goes back
    if kept.is_some()
        && let Ok(token) = crate::client::stored_token(&granted.token, "the new token")
    {
        let _ = Client::new(base, Some(token), None).delete("/auth/cli/token");
    }
    change(&file, |creds| {
        let (url, login) = match kept {
            Some(kept) => kept,
            None => keep(creds, base, granted)?,
        };
        give_to(creds, &url, &[agent], agent_name);
        bind(creds, &real(root).unwrap_or_else(|| root.into()), &url);
        Ok((url, login))
    })
}

pub struct LoginArgs<'a> {
    pub address: &'a str,
    pub repo_name: Option<&'a str>,
    /// The workspace to sign in to; none for the one the folder uses or the one approved.
    pub workspace: Option<&'a str>,
    pub agents: &'a [Agent],
    pub no_browser: bool,
    pub agent_name: &'a str,
    /// Load the rule files into the memory, as `av init` does.
    pub seed: bool,
    pub mine_history: usize,
}

pub fn login(args: LoginArgs) -> Result<()> {
    let base = same_address(args.address).to_owned();
    if !token_may_go_to(&base) {
        return Err(local(format!(
            "refused: {base} is not an https address, and av login sends a token over plain http \
             only to this machine (localhost, 127.x.x.x, ::1)"
        )));
    }
    let file = path();
    let creds = load(&file)?.unwrap_or_default();
    let found = local::find_git_root();
    let root = found
        .as_ref()
        .ok()
        .cloned()
        .flatten()
        .and_then(|r| real(&r));
    let (url, login) = match working_login(&creds, &base, args.workspace, root.as_deref()) {
        Some(found) => {
            println!("already signed in at {base}");
            if args.workspace.is_none() {
                println!("  (for another workspace there: av login {base} --workspace NAME)");
            }
            found
        }
        None => {
            let issuer = Client::new(&base, None, None);
            let start = start(&issuer, &base)?;
            println!(
                "To sign in, open {} and enter the code {}",
                start.verification_uri, start.user_code
            );
            if let Some(link) = &start.verification_uri_complete {
                println!("  or open this link, which carries the code: {link}");
            }
            let wsl = in_wsl();
            if wsl {
                println!(
                    "  You are in WSL: open the link in your Windows browser, then come back here."
                );
            }
            let open = start
                .verification_uri_complete
                .as_deref()
                .unwrap_or(&start.verification_uri);
            let no_browser =
                args.no_browser || std::env::var_os("AV_NO_BROWSER").is_some_and(|v| !v.is_empty());
            if !no_browser {
                open_browser(open, wsl);
            }
            if let Some(workspace) = args.workspace {
                println!("Pick the workspace {workspace} there.");
            }
            println!("Approve it only if you started this login. Waiting...");
            let granted = wait_for_token(&issuer, &start)?;
            change(&file, |creds| keep(creds, &base, granted))?
        }
    };
    println!(
        "signed in as {} in {}; av uses {url}",
        login.account, login.org
    );
    if let Some(wanted) = args.workspace
        && !login.is_for(wanted)
    {
        return Err(local(format!(
            "that is the workspace {}, not {wanted}, so this folder is connected to nothing new. \
             Run this again and pick {wanted} on the page, or with --workspace {}",
            login.org, login.org
        )));
    }
    let Some(root) = root else {
        found?;
        println!("Run `av login {base}` in a git repository to use this login there.");
        return Ok(());
    };
    let kept = chosen_name(&root, &url);
    let name = args.repo_name.or(kept.as_deref());
    let client = Client::new(
        &url,
        Some(login.token.clone()),
        crate::client::caller_from_env()?,
    );
    if name.is_none()
        && let Err(e) = local::refuse_another_project(&client, &url, &root)
    {
        let root_key = root.to_string_lossy();
        change(&file, |creds| {
            creds.names.remove(root_key.as_ref()); // it named a project at another address
            creds.repos.remove(root_key.as_ref());
            Ok(())
        })?;
        return Err(e);
    }
    change(&file, |creds| {
        give_to(creds, &url, args.agents, args.agent_name);
        bind(creds, &root, &url);
        Ok(())
    })?;
    println!("{} now uses {url}", root.display());
    // `av init` leaves an existing Claude Code entry alone; it may hold another login's token
    if args.agents.contains(&Agent::Claude)
        && let Err(e) = local::claude_mcp_remove(false)
    {
        eprintln!("av: {e}");
    }
    if local::local_port(&url).is_none() {
        crate::start::wait_for_workspace(&client)?;
    }
    let repo = local::init(
        &client,
        &url,
        Some(&login.token),
        local::Repo { name, source: None },
        args.agents,
        None,
        args.agent_name,
        false,
        false,
    )?;
    if let (Some(repo), Some(_)) = (&repo, name) {
        choose_name(&root, &url, repo)?;
    }
    if let Some(repo) = &repo {
        local::seed_memory_or_warn(&client, repo, args.seed, args.mine_history);
    }
    if repo.is_some() {
        local::print_next(&client, &url, repo.as_deref());
    } else {
        let named = name.map(|n| format!(" --name {n}")).unwrap_or_default();
        println!(
            "\nNext: run `av send{named}` here to add this project, then start your agent in this \
             folder."
        );
    }
    Ok(())
}

/// Revokes the token (best effort) and forgets the login and the repositories bound to it.
/// `address` is a login's address or the address given to `av login`; with none, the login
/// bound to `cwd`.
pub fn logout(address: Option<&str>, cwd: Option<&Path>) -> Result<()> {
    let file = path();
    let creds = load(&file)?.unwrap_or_default();
    let urls: Vec<String> = match address.map(same_address) {
        Some(a) => creds
            .logins
            .iter()
            .filter(|(url, l)| url.as_str() == a || l.issuer == a)
            .map(|(url, _)| url.clone())
            .collect(),
        None => cwd
            .and_then(|d| bound(&creds, d))
            .filter(|url| creds.logins.contains_key(url.as_str()))
            .into_iter()
            .cloned()
            .collect(),
    };
    if urls.is_empty() {
        return Err(local(match address {
            Some(a) => format!("no stored login for {a}"),
            None => "no login is bound to this directory: name one, `av logout URL`".to_owned(),
        }));
    }
    let mut issuers = BTreeMap::new();
    for url in &urls {
        let login = &creds.logins[url];
        issuers.insert(url.clone(), login.issuer.clone());
        match crate::client::stored_token(&login.token, "the stored token in credentials.json") {
            Ok(token) => {
                let issuer = Client::new(&login.issuer, Some(token), None);
                match issuer.delete("/auth/cli/token") {
                    Ok(_) => println!("token revoked at {}", login.issuer),
                    Err(e) => eprintln!(
                        "av: could not revoke the token at {} ({e}); it is forgotten here",
                        login.issuer
                    ),
                }
            }
            Err(e) => eprintln!(
                "av: could not revoke the token at {} ({e}); it is forgotten here",
                login.issuer
            ),
        }
        println!("signed out of {url}");
        println!(
            "The agent CLIs' own configs still name {url} and, where they hold it, the now \
             revoked token, until `av uninstall` or a new `av login`."
        );
    }
    let unbound = change(&file, |creds| Ok(forget(creds, &issuers)))?;
    if unbound > 0 {
        println!(
            "Every repository that was bound to it ({unbound}) now goes to the default address, \
             {DEFAULT_URL}, unless AV_URL is set."
        );
    }
    Ok(())
}

/// Forgets the logins at the addresses in `issuers` (each with the one given to `av login`), and
/// how many repositories were bound to them.
fn forget(creds: &mut Credentials, issuers: &BTreeMap<String, String>) -> usize {
    creds.logins.retain(|url, _| !issuers.contains_key(url));
    creds
        .sent
        .retain(|_, sent| !issuers.contains_key(&sent.url));
    let mut unbound = 0;
    for (root, url) in std::mem::take(&mut creds.repos) {
        match issuers.get(&url) {
            Some(issuer) => {
                creds.names.remove(&root);
                creds.signed_out.insert(root, issuer.clone());
                unbound += 1;
            }
            None => {
                creds.repos.insert(root, url);
            }
        }
    }
    unbound
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsl_is_known_by_its_kernel_and_opens_the_windows_browser_first() {
        assert!(wsl_kernel("5.15.167.4-microsoft-standard-WSL2\n"));
        assert!(wsl_kernel("4.4.0-19041-Microsoft"));
        assert!(!wsl_kernel("6.8.0-49-generic"));
        if cfg!(target_os = "linux") {
            assert_eq!(openers(true)[0][0], "rundll32.exe");
            assert_eq!(openers(false), [["xdg-open"]]);
        }
    }

    fn creds(dir: &Path, url: &str) -> Credentials {
        let mut c = Credentials::default();
        c.logins.insert(
            url.to_owned(),
            Login {
                issuer: "http://issuer.test".into(),
                token: "fake-stored".into(),
                expires_at: String::new(),
                account: String::new(),
                org: String::new(),
                tools: BTreeSet::new(),
            },
        );
        c.repos.insert(
            real(dir).unwrap().to_string_lossy().into_owned(),
            url.to_owned(),
        );
        c
    }

    #[test]
    fn a_bound_directory_and_its_subdirectories_use_the_stored_login() {
        let repo = tempfile::TempDir::new().unwrap();
        let sub = repo.path().join("a/b");
        std::fs::create_dir_all(&sub).unwrap();
        let c = creds(repo.path(), "http://cell.test/o/acme");
        for dir in [repo.path(), sub.as_path()] {
            let t = pick(&c, None, None, Some(dir));
            assert_eq!(t.url, "http://cell.test/o/acme");
            assert_eq!(t.token.as_deref(), Some("fake-stored"));
            assert!(t.stored.is_some());
        }
    }

    #[test]
    fn an_unbound_directory_gets_the_default_and_no_token() {
        let repo = tempfile::TempDir::new().unwrap();
        let elsewhere = tempfile::TempDir::new().unwrap();
        let c = creds(repo.path(), "http://cell.test/o/acme");
        let t = pick(&c, None, None, Some(elsewhere.path()));
        assert_eq!(t.url, DEFAULT_URL);
        assert_eq!(t.token, None);
        let t = pick(&c, None, None, None);
        assert_eq!((t.url.as_str(), t.token), (DEFAULT_URL, None));
    }

    #[test]
    fn the_stored_token_goes_to_its_own_address_only_and_a_given_one_wins() {
        let repo = tempfile::TempDir::new().unwrap();
        let c = creds(repo.path(), "http://cell.test/o/acme");
        let t = pick(&c, Some("http://other.test"), None, Some(repo.path()));
        assert_eq!((t.url.as_str(), t.token), ("http://other.test", None));
        let t = pick(&c, Some("http://cell.test/o/acme/"), None, None);
        assert_eq!(t.token.as_deref(), Some("fake-stored"));
        let t = pick(&c, None, Some("fake-given".into()), Some(repo.path()));
        assert_eq!(t.url, "http://cell.test/o/acme");
        assert_eq!(t.token.as_deref(), Some("fake-given"));
        assert!(t.stored.is_none());
    }

    #[test]
    fn a_chosen_name_counts_for_its_own_root_and_address() {
        let repo = tempfile::TempDir::new().unwrap();
        let nested = repo.path().join("vendor/nested");
        std::fs::create_dir_all(&nested).unwrap();
        let mut c = creds(repo.path(), "http://cell.test/o/acme");
        let key = c.repos.keys().next().unwrap().clone();
        c.names.insert(key, "orders-app".into());
        let at = |dir: &Path, url: &str| chosen(&c, dir, url).cloned();
        assert_eq!(
            at(repo.path(), "http://cell.test/o/acme/").as_deref(),
            Some("orders-app")
        );
        assert_eq!(at(repo.path(), "http://other.test"), None);
        assert_eq!(
            at(&nested, "http://cell.test/o/acme"),
            None,
            "another repository inside the folder"
        );
    }

    #[test]
    fn a_file_of_an_older_av_loads() {
        let c: Credentials =
            serde_json::from_str(r#"{"logins": {}, "repos": {"/r": "u"}}"#).unwrap();
        assert!(c.names.is_empty());
        assert!(!serde_json::to_string(&c).unwrap().contains("names"));
    }

    #[test]
    fn a_token_goes_over_https_or_to_this_machine_only() {
        for fine in [
            "https://cell.test/o/acme",
            "HTTPS://cell.test",
            "http://localhost:7420",
            "http://127.0.0.1:7420/o/x",
            "http://127.0.0.2",
            "http://[::1]:7420",
            "http://user@127.0.0.1:9",
        ] {
            assert!(token_may_go_to(fine), "{fine}");
        }
        for refused in [
            "http://cell.test",
            "http://localhost.cell.test",
            "http://127.0.0.1.cell.test",
            "http://10.0.0.1:7420",
            "http://127.0.0.1@cell.test",
            r"http://cell.test\@localhost:7420",
            "ftp://127.0.0.1",
            "cell.test",
            "",
        ] {
            assert!(!token_may_go_to(refused), "{refused}");
        }
    }

    #[test]
    fn the_machine_name_comes_from_the_environment_then_the_hostname_command() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(name, _)| *name == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        let cmd = || Some("box-from-command\n".to_owned());
        let all = env(&[
            ("COMPUTERNAME", "win"),
            ("HOSTNAME", "bash"),
            ("HOST", "zsh"),
        ]);
        assert_eq!(pick_machine_name(all, cmd), "win");
        assert_eq!(
            pick_machine_name(env(&[("HOSTNAME", "bash"), ("HOST", "zsh")]), cmd),
            "bash"
        );
        assert_eq!(
            pick_machine_name(env(&[("HOSTNAME", " "), ("HOST", "zsh")]), cmd),
            "zsh"
        );
        assert_eq!(pick_machine_name(env(&[]), cmd), "box-from-command");
        assert_eq!(pick_machine_name(env(&[]), || None), "this machine");
        assert_eq!(
            pick_machine_name(env(&[]), || Some("\n".into())),
            "this machine"
        );
    }

    #[test]
    fn only_a_web_page_is_opened() {
        for fine in ["https://cell.test/cli", "http://127.0.0.1:9/cli?code=A-B"] {
            assert!(web_page(fine), "{fine}");
        }
        for refused in [
            "file:///etc/passwd",
            "-a Calculator",
            "javascript:alert(1)",
            "mailto:x@y",
            "httpx://cell.test",
            " https://cell.test",
            "",
        ] {
            assert!(!web_page(refused), "{refused}");
        }
    }

    #[test]
    fn no_file_means_nothing_stored() {
        let dir = tempfile::TempDir::new().unwrap();
        assert!(
            load(&dir.path().join("credentials.json"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn saving_replaces_the_file_whole_and_removes_it_when_empty() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("av/credentials.json");
        let c = creds(dir.path(), "http://cell.test/o/acme");
        save(&file, &c).unwrap();
        save(&file, &c).unwrap();
        let back = load(&file).unwrap().unwrap();
        assert_eq!(back.logins["http://cell.test/o/acme"].token, "fake-stored");
        assert!(!file.with_extension("json.tmp").exists());
        save(&file, &Credentials::default()).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_send_that_ends_late_does_not_take_back_a_stop() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("credentials.json");
        let url = "http://cell.test/o/acme";
        let root = real(dir.path()).unwrap().to_string_lossy().into_owned();
        let sent = Sent {
            url: url.into(),
            name: "shop".into(),
            stuck: None,
        };
        for _ in 0..300 {
            change(&file, |c| Ok(c.sent.insert(root.clone(), sent.clone()))).unwrap();
            let (late, stop) = std::thread::scope(|s| {
                let why = Some("no room".to_owned());
                let late = s.spawn(|| {
                    change(&file, |c| {
                        still_sent(&mut c.sent, url, dir.path(), why);
                        Ok(())
                    })
                });
                let stop = change(&file, |c| Ok(c.sent.remove(&root)));
                (late.join().unwrap(), stop)
            });
            late.unwrap();
            stop.unwrap();
            let left = load(&file).unwrap().unwrap_or_default().sent;
            assert!(left.is_empty(), "sent again after the stop");
        }
    }
}
