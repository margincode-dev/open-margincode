//! `av send`: this directory's project, as a git bundle, to a server on another machine
//! (`POST /v1/repos/{name}/import/bundle`), then what its default branch gained since
//! (`POST /v1/repos/{name}/trunk/bundle`), also by itself when a session starts ([`follow`]).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::client::{CliError, Client, Result};
use crate::local;

/// The daemon's `import_bundle::MAX_BUNDLE_BYTES`.
const MAX_BUNDLE_BYTES: u64 = 512 << 20;
/// The branch and the message of the one empty commit `--notes-only` sends.
const NOTES_ONLY: (&str, &str) = ("main", "Notes only: the code stays on its own machine");

pub(crate) fn fail(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

/// The project in this directory: committed files of its default branch only.
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub branch: String,
    /// The full name of the ref sent as `branch`.
    from: String,
    files: usize,
    commits: usize,
    /// Directories git keeps only a commit id for: their code is in another repository.
    submodules: Vec<String>,
}

impl Project {
    /// `notes_only`: a shallow clone will do, as nothing of it is sent.
    pub fn here(name: Option<&str>, notes_only: bool) -> Result<Project> {
        let root = local::git_root()?;
        let git = |args: &[&str]| git(&root, args);
        if git(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_none() {
            return Err(fail(
                "this repository has no commit yet: make one first (`git add -A`, then \
                 `git commit -m start`)",
            ));
        }
        if !notes_only && git(&["rev-parse", "--is-shallow-repository"]).as_deref() == Some("true")
        {
            return Err(fail(
                "this is a shallow clone, without its whole history: run `git fetch --unshallow` \
                 first, or pass --notes-only",
            ));
        }
        let (branch, from) = default_branch(&git)
            .ok_or_else(|| fail("no branch is checked out here: `git switch` to one first"))?;
        let (files, submodules) = committed(&root, &from);
        if !notes_only && let Some(name) = files.iter().find(|n| str::from_utf8(n).is_err()) {
            return Err(fail(format!(
                "a file name in this project is not UTF-8: {}. Rename it (`git mv`) and commit \
                 that first, or pass --notes-only",
                String::from_utf8_lossy(name)
            )));
        }
        Ok(Project {
            name: match name {
                Some(n) => n.to_owned(),
                None => local::folder_name(&root),
            },
            files: files.len(),
            commits: git(&["rev-list", "--count", &from])
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
            submodules,
            root,
            branch,
            from,
        })
    }

    /// `214 files and 1203 commits of main`.
    pub fn contents(&self) -> String {
        let n = |count: usize, what: &str| {
            format!("{count} {what}{}", if count == 1 { "" } else { "s" })
        };
        let without = match self.submodules.as_slice() {
            [] => String::new(),
            [one] => format!(" (without the code of its submodule {one})"),
            [one, rest @ ..] => format!(
                " (without the code of its submodules, {one} and {} more)",
                rest.len()
            ),
        };
        format!(
            "{} and {} of {}{without}",
            n(self.files, "file"),
            n(self.commits, "commit"),
            self.branch
        )
    }

    pub(crate) fn has_commit(&self, id: &str) -> bool {
        git(&self.root, &["cat-file", "-e", &format!("{id}^{{commit}}")]).is_some()
    }

    /// Whether `b` has everything `a` has. Both are commits or refs here.
    pub(crate) fn follows(&self, a: &str, b: &str) -> bool {
        git(&self.root, &["merge-base", "--is-ancestor", a, b]).is_some()
    }
}

/// The names of the files in the commit `at`, as git has them, and its submodules.
fn committed(dir: &Path, at: &str) -> (Vec<Vec<u8>>, Vec<String>) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["ls-tree", "-r", "-z", "--full-tree", at])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let (mut files, mut submodules) = (vec![], vec![]);
    for entry in out.iter().flat_map(|o| o.stdout.split(|b| *b == 0)) {
        // mode SP type SP id TAB name
        let Some(tab) = entry.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let name = &entry[tab + 1..];
        if entry.starts_with(b"160000 ") {
            submodules.push(String::from_utf8_lossy(name).into_owned());
        } else {
            files.push(name.to_vec());
        }
    }
    (files, submodules)
}

/// The trimmed output of `git args` in `dir`, when it succeeds.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The name of the project's default branch and the ref to send for it: the local branch, or the
/// remote's when there is no local one or it is only behind.
fn default_branch(git: &impl Fn(&[&str]) -> Option<String>) -> Option<(String, String)> {
    let exists = |full: &str| git(&["show-ref", "--verify", "--quiet", full]).is_some();
    let local = |name: &str| format!("refs/heads/{name}");
    let at_origin = |name: &str| format!("refs/remotes/origin/{name}");
    // it can still name a branch that was renamed on the web since the clone
    let of_remote = git(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .and_then(|r| r.strip_prefix("origin/").map(str::to_owned))
        .filter(|name| exists(&at_origin(name)) || exists(&local(name)));
    let name = of_remote
        .or_else(|| {
            ["main", "master"]
                .into_iter()
                .find(|n| exists(&local(n)))
                .map(str::to_owned)
        })
        .or_else(|| git(&["symbolic-ref", "--short", "HEAD"]))?;
    let (mine, theirs) = (local(&name), at_origin(&name));
    let behind = || git(&["merge-base", "--is-ancestor", &mine, &theirs]).is_some();
    let from = if exists(&theirs) && (!exists(&mine) || behind()) {
        theirs
    } else {
        mine
    };
    Some((name, from))
}

/// `git` in the repository at `dir`. A git hook or alias in a linked worktree names its own one in
/// the environment, which would go before `dir`.
pub(crate) fn git_at(dir: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(dir);
    for name in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        git.env_remove(name);
    }
    git
}

pub(crate) fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = git_at(dir)
        .args(["-c", "user.name=av", "-c", "user.email=av@localhost"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| fail(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(fail(format!(
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// A bundle of one empty commit, made outside the project: the server then has a repository to
/// keep notes for, and none of its code.
fn empty_bundle(dir: &Path, to: &str) -> Result<()> {
    run_git(dir, &["init", "--quiet", "--bare", "empty"])?;
    let empty = dir.join("empty");
    let tree = run_git(&empty, &["mktree"])?;
    let (branch, message) = NOTES_ONLY;
    let commit = run_git(&empty, &["commit-tree", &tree, "-m", message])?;
    let main = format!("refs/heads/{branch}");
    run_git(&empty, &["update-ref", &main, &commit])?;
    run_git(&empty, &["bundle", "create", "--quiet", to, &main]).map(|_| ())
}

/// A bundle of `refs/heads/{p.branch}` from `base` to `tip`. A bundle names a ref as its
/// repository does, and `tip` can be the remote's branch, so it is made in a repository of its own
/// that borrows the project's objects.
fn newer_bundle(p: &Project, dir: &Path, base: &str, tip: &str, to: &str) -> Result<()> {
    run_git(dir, &["init", "--quiet", "--bare", "newer"])?;
    let newer = dir.join("newer");
    let objects = run_git(&p.root, &["rev-parse", "--git-path", "objects"])?;
    let objects = p.root.join(objects);
    std::fs::write(
        newer.join("objects/info/alternates"),
        format!("{}\n", objects.display()),
    )
    .map_err(|e| fail(format!("cannot prepare what to send: {e}")))?;
    let branch = format!("refs/heads/{}", p.branch);
    run_git(&newer, &["update-ref", &branch, tip])?;
    let range = format!("{base}..{branch}");
    run_git(&newer, &["bundle", "create", "--quiet", to, &range]).map(|_| ())
}

/// Sends `p`, or what is new of it when the server has it, waits for the server to have it and
/// returns the line to print. From then on a session sends its new commits ([`follow`]), unless
/// none of its code is there. `notes_only`: sends none of the code.
pub fn send(client: &Client, p: &Project, notes_only: bool) -> Result<String> {
    let name = &p.name;
    let there = there(client, p)?;
    let mut stuck = None;
    let line = match &there {
        There::No => send_whole(client, p, notes_only)?,
        There::NotesOnly => format!("{name} is already there, for notes only"),
        There::Code { imported: true, .. } => format!("{name} is already there"),
        There::Code { .. } if notes_only => format!(
            "{name} is already there with its code, which stays; no new commit is sent from here"
        ),
        There::Code { head, .. } => match newer(client, p, head)? {
            Some(line) => line,
            None => stuck.insert(another_way(p)).clone(),
        },
    };
    let kept_out = matches!(there, There::NotesOnly | There::Code { imported: true, .. });
    let follows = !notes_only && !kept_out;
    let line = match &stuck {
        None if follows => format!(
            "{line}\nNew commits of {} are sent when a session starts here (`av send --stop` ends \
             that)",
            p.branch
        ),
        _ => line,
    };
    remember(client, p, follows.then_some(stuck))?;
    if local::project_name(client.base(), &p.root) != *name {
        crate::login::choose_name(&p.root, client.base(), name)?;
    }
    Ok(line)
}

/// `av send --newer`, which a session's start runs ([`follow`]): what is new, never a whole
/// project. Nobody reads what it says, so [`stuck`] tells the next session why it failed, unless
/// the server was only away.
pub fn send_newer(client: &Client, p: &Project) -> Result<String> {
    let said = there(client, p).and_then(|there| match there {
        There::Code {
            head,
            imported: false,
            ..
        } => newer(client, p, &head)?.ok_or_else(|| fail(another_way(p))),
        There::No => Err(fail(format!(
            "{} is not there any more: `av send` sends it whole again",
            p.name
        ))),
        There::NotesOnly | There::Code { .. } => {
            Err(fail(format!("{} takes no commit from here", p.name)))
        }
    });
    let away = matches!(
        said,
        Err(CliError::Unreachable { .. }
            | CliError::Api {
                status: 429 | 500..,
                ..
            })
    );
    // `av send --stop` may have come first
    if !away && crate::login::sent_from(client.base(), &p.root).is_some() {
        let stuck = said.as_ref().err().map(ToString::to_string);
        remember(client, p, Some(stuck))?;
    }
    said
}

/// `follows`: a session sends the new commits of `p`, and why the last ones did not go.
fn remember(client: &Client, p: &Project, follows: Option<Option<String>>) -> Result<()> {
    let sent = follows.map(|stuck| crate::login::Sent {
        url: client.base().to_owned(),
        name: p.name.clone(),
        stuck,
    });
    crate::login::set_sent(&p.root, sent)
}

/// What to tell a session in `dir` when new commits of its project do not reach `url` any more.
pub fn stuck(url: &str, dir: &Path) -> Option<String> {
    let why = crate::login::sent_from(url, dir)?.1.stuck?;
    Some(format!(
        "av: the last try to send this project's new commits to its server failed: {why}. Tell \
         the user once; `av send` tries again."
    ))
}

/// `av send --stop`.
pub fn stop(client: &Client) -> Result<String> {
    let root = local::git_root()?;
    let Some((_, sent)) = crate::login::sent_from(client.base(), &root) else {
        return Ok("no new commit is sent from here".into());
    };
    crate::login::set_sent(&root, None)?;
    Ok(format!(
        "new commits of {} stay on this machine; what was sent stays at {}",
        sent.name, sent.url
    ))
}

/// When a session starts in `dir`: sends the new commits of its project, if `av send` sent it to
/// `url`, in a process of its own so that the session does not wait. What it says is in
/// `$AV_HOME/send.log`.
pub fn follow(url: &str, dir: &Path) {
    let Some((root, _)) = crate::login::sent_from(url, dir) else {
        return;
    };
    let run = || -> std::io::Result<()> {
        let log = std::fs::File::create(local::av_home().join("send.log"))?;
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--url", url, "send", "--newer"])
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        // the end of the hook, or Ctrl-C in the agent, does not stop it
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        cmd.spawn().map(|_| ())
    };
    if let Err(e) = run() {
        eprintln!("av: new commits were not sent: {e}");
    }
}

fn send_whole(client: &Client, p: &Project, notes_only: bool) -> Result<String> {
    let name = &p.name;
    let dir = tempfile::tempdir().map_err(|e| fail(format!("no temporary directory: {e}")))?;
    let file = dir.path().join("sent.bundle");
    let to = file.to_string_lossy();
    let branch = if notes_only {
        empty_bundle(dir.path(), &to)?;
        NOTES_ONLY.0
    } else {
        run_git(&p.root, &["bundle", "create", "--quiet", &to, &p.from])?;
        &p.branch
    };
    post(client, p, "import/bundle", branch, &file).map_err(too_old)?;
    crate::wait_import(client, name)?;
    Ok(if notes_only {
        format!("{name} added for notes; your code stays on this machine")
    } else {
        format!("{name} sent: {}", p.contents())
    })
}

/// A server from before `av send` has no such route: the project gets there by its address.
fn too_old(e: CliError) -> CliError {
    match e {
        CliError::Api {
            status: 404,
            message,
            body,
        } if body.is_null() => CliError::Api {
            status: 404,
            message: format!(
                "{message}. Until then, add the project on its board by its address, then run \
                 `av login` here again"
            ),
            body,
        },
        e => e,
    }
}

fn post(client: &Client, p: &Project, route: &str, branch: &str, file: &Path) -> Result<Value> {
    let name = &p.name;
    let size = std::fs::metadata(file)
        .map_err(|e| fail(format!("the bundle was not made: {e}")))?
        .len();
    if size > MAX_BUNDLE_BYTES {
        return Err(fail(format!(
            "what there is to send of {name} is {} MiB with its history, over the {} MiB a server \
             takes: pass --notes-only to keep notes without the code",
            size >> 20,
            MAX_BUNDLE_BYTES >> 20
        )));
    }
    client.post_file(
        &format!("/v1/repos/{}/{route}", crate::urlencode(name)),
        &[("branch", branch)],
        file,
        size,
    )
}

fn another_way(p: &Project) -> String {
    format!(
        "{} there has commits that {} here does not have, so nothing was sent: `av pull` brings \
         them here",
        p.name, p.branch
    )
}

/// Sends what the default branch gained since `head`, the server's newest commit; `None` when the
/// server has commits that the branch does not.
fn newer(client: &Client, p: &Project, head: &str) -> Result<Option<String>> {
    let (name, branch) = (&p.name, &p.branch);
    let tip = run_git(&p.root, &["rev-parse", &p.from])?;
    if p.follows(&tip, head) {
        return Ok(Some(format!("{name} is there and up to date")));
    }
    if !p.follows(head, &tip) {
        return Ok(None);
    }
    let dir = tempfile::tempdir().map_err(|e| fail(format!("no temporary directory: {e}")))?;
    let file = dir.path().join("newer.bundle");
    newer_bundle(p, dir.path(), head, &tip, &file.to_string_lossy())?;
    match post(client, p, "trunk/bundle", branch, &file) {
        Ok(_) => {}
        // it moved since `head` was read
        Err(CliError::Api { status: 409, .. }) => return Ok(None),
        Err(e) => return Err(e),
    }
    let range = format!("{head}..{tip}");
    let n = run_git(&p.root, &["rev-list", "--count", &range])?;
    let s = if n == "1" { "" } else { "s" };
    Ok(Some(format!(
        "{n} new commit{s} of {branch} sent to {name}"
    )))
}

/// Whether the `/log` of a project says that none of its code is there.
pub(crate) fn keeps_only_notes(log: &Value) -> bool {
    let says = |c: &Value| c["description"].as_str().map(str::trim) == Some(NOTES_ONLY.1);
    log["commits"]
        .as_array()
        .is_some_and(|all| all.iter().any(says))
}

/// What the server has under the project's name.
pub(crate) enum There {
    No,
    NotesOnly,
    /// This project.
    Code {
        /// Its newest commit there.
        head: String,
        /// The newest one that is here too.
        shared: String,
        /// The server took it from a path or an address of its own, and follows that.
        imported: bool,
    },
}

/// An error when the server has another project of this name: the two would share one memory.
pub(crate) fn there(client: &Client, p: &Project) -> Result<There> {
    let name = &p.name;
    let repos = client.get("/v1/repos", &[])?;
    let listed = |r: &&Value| r["name"].as_str() == Some(name);
    let Some(repo) = repos.as_array().and_then(|all| all.iter().find(listed)) else {
        return Ok(There::No);
    };
    let path = format!("/v1/repos/{}/log", crate::urlencode(name));
    let log = client.get(&path, &[("limit", "200")])?;
    let commits = log["commits"].as_array().map_or(&[][..], Vec::as_slice);
    if keeps_only_notes(&log) {
        return Ok(There::NotesOnly);
    }
    let ids: Vec<&str> = commits
        .iter()
        .filter_map(|c| c["change"].as_str())
        .collect();
    let Some(shared) = ids.iter().find(|id| p.has_commit(id)) else {
        return Err(fail(format!(
            "the server already has another project called {name}, and nothing was sent: pass \
             --name with another name for this one"
        )));
    };
    Ok(There::Code {
        head: ids[0].to_owned(),
        shared: (*shared).to_owned(),
        imported: !repo["git_source"].is_null(),
    })
}
