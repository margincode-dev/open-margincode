//! `av send`: this directory's project, as a git bundle, to a server on another machine
//! (`POST /v1/repos/{name}/import/bundle`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::client::{CliError, Client, Result};
use crate::local;

/// The daemon's `import_bundle::MAX_BUNDLE_BYTES`.
const MAX_BUNDLE_BYTES: u64 = 512 << 20;
/// The branch and the message of the one empty commit `--notes-only` sends.
const NOTES_ONLY: (&str, &str) = ("main", "Notes only: the code stays on its own machine");

fn fail(m: impl Into<String>) -> CliError {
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
}

impl Project {
    /// `notes_only`: a shallow clone will do, as nothing of it is sent.
    pub fn here(name: Option<&str>, notes_only: bool) -> Result<Project> {
        let root = local::git_root().map_err(|e| match e {
            CliError::Local(_) => fail(
                "this directory is not in a git repository: go to your project's directory, \
                 or make it one with `git init` and a first commit",
            ),
            e => e,
        })?;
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
        let count = |text: Option<String>| text.map_or(0, |t| t.lines().count());
        Ok(Project {
            name: match name {
                Some(n) => n.to_owned(),
                None => local::repo_name(local::main_checkout(&root).as_deref().unwrap_or(&root)),
            },
            files: count(git(&["ls-tree", "-r", "--name-only", &from])),
            commits: git(&["rev-list", "--count", &from])
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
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
        format!(
            "{} and {} of {}",
            n(self.files, "file"),
            n(self.commits, "commit"),
            self.branch
        )
    }

    fn has_commit(&self, id: &str) -> bool {
        git(&self.root, &["cat-file", "-e", &format!("{id}^{{commit}}")]).is_some()
    }
}

/// The trimmed output of `git args` in `dir`, when it succeeds.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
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
    let of_remote = git(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .and_then(|r| r.strip_prefix("origin/").map(str::to_owned));
    let name = of_remote
        .or_else(|| {
            ["main", "master"]
                .into_iter()
                .find(|n| exists(&local(n)))
                .map(str::to_owned)
        })
        .or_else(|| git(&["symbolic-ref", "--short", "HEAD"]))?;
    let (mine, theirs) = (local(&name), format!("refs/remotes/origin/{name}"));
    let behind = || git(&["merge-base", "--is-ancestor", &mine, &theirs]).is_some();
    let from = if exists(&theirs) && (!exists(&mine) || behind()) {
        theirs
    } else {
        mine
    };
    Some((name, from))
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dir)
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

/// Sends `p` unless the server has it, and waits for the import. The line to print.
pub fn send(client: &Client, p: &Project, notes_only: bool) -> Result<String> {
    let name = &p.name;
    if let Some(line) = already_there(client, p)? {
        return Ok(line);
    }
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
    let size = std::fs::metadata(&file)
        .map_err(|e| fail(format!("the bundle was not made: {e}")))?
        .len();
    if size > MAX_BUNDLE_BYTES {
        return Err(fail(format!(
            "{name} is {} MiB with its history, over the {} MiB a server takes: pass --notes-only \
             to keep notes without the code",
            size >> 20,
            MAX_BUNDLE_BYTES >> 20
        )));
    }
    client.post_file(
        &format!("/v1/repos/{}/import/bundle", crate::urlencode(name)),
        &[("branch", branch)],
        &file,
        size,
    )?;
    crate::wait_import(client, name)?;
    Ok(if notes_only {
        format!("{name} added for notes; your code stays on this machine")
    } else {
        format!("{name} sent: {}", p.contents())
    })
}

/// The line to print when the server has a repository of this name that is this project; an error
/// when it is another one: the two would share one memory.
fn already_there(client: &Client, p: &Project) -> Result<Option<String>> {
    let name = &p.name;
    let repos = client.get("/v1/repos", &[])?;
    let listed = |r: &serde_json::Value| r["name"].as_str() == Some(name);
    if !repos.as_array().is_some_and(|all| all.iter().any(listed)) {
        return Ok(None);
    }
    let path = format!("/v1/repos/{}/log", crate::urlencode(name));
    let log = client.get(&path, &[("limit", "200")])?;
    let commits = log["commits"].as_array().map_or(&[][..], Vec::as_slice);
    if commits
        .iter()
        .any(|c| c["description"].as_str().map(str::trim) == Some(NOTES_ONLY.1))
    {
        return Ok(Some(format!("{name} is already there, for notes only")));
    }
    if commits
        .iter()
        .filter_map(|c| c["change"].as_str())
        .any(|id| p.has_commit(id))
    {
        return Ok(Some(format!("{name} is already there")));
    }
    Err(fail(format!(
        "the server already has another project called {name}, and nothing was sent: pass --name \
         with another name for this one"
    )))
}
