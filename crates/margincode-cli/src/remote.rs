//! Plan 14: a task's checkout on another host than the daemon's. The checkout is a plain git
//! repository the CLI makes (`av remote clone`); its commit `Remote::commit` holds exactly the
//! daemon's head `Remote::base`. A checkpoint sends `git diff` from that commit to the files as
//! they are now (`POST /v1/tasks/{id}/checkpoint?base=`); the daemon applies it to the workspace it
//! owns and snapshots it. When the daemon's head has moved (409), `pull` fetches the change since
//! the base (`GET /v1/tasks/{id}/patch?from=`), moves the checkout onto it and puts the local edits
//! back with a three-way apply; the checkpoint is then sent again.
//!
//! The CLI runs git here, on the agent's host; the daemon runs none of it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::client::{CliError, Client, Result};
use crate::taskfile::{self, Remote, TaskFile};

fn local(e: impl std::fmt::Display) -> CliError {
    CliError::Local(e.to_string())
}

/// Settings every git command here runs with: exact bytes (no line-ending or filter conversion),
/// git's own path quoting, an identity for the CLI's commits.
const GIT_CONFIG: &[&str] = &[
    "-c",
    "core.autocrlf=false",
    "-c",
    "core.safecrlf=false",
    "-c",
    "core.quotepath=on",
    "-c",
    "user.name=av",
    "-c",
    "user.email=av@localhost",
    "-c",
    "commit.gpgsign=false",
];

/// `git diff` as the daemon reads it (`margincode_vcs::patch`).
const DIFF: &[&str] = &[
    "diff",
    "--binary",
    "--full-index",
    "--no-renames",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

struct Git<'a> {
    dir: &'a Path,
    /// `GIT_INDEX_FILE`, for building a commit without touching the checkout's own index.
    index: Option<PathBuf>,
}

impl<'a> Git<'a> {
    fn new(dir: &'a Path) -> Self {
        Git { dir, index: None }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.current_dir(self.dir)
            .args(GIT_CONFIG)
            .args(args)
            .stdin(Stdio::null());
        if let Some(i) = &self.index {
            c.env("GIT_INDEX_FILE", i);
        }
        c
    }

    fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        let out = self
            .command(args)
            .output()
            .map_err(|e| local(format!("cannot run git: {e}")))?;
        if !out.status.success() {
            return Err(local(format!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(out.stdout)
    }

    fn line(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.run(args)?).trim().to_owned())
    }

    fn apply(&self, args: &[&str], patch: &[u8]) -> Result<(bool, String)> {
        let file = self.dir.join(".git/av-apply.diff");
        std::fs::write(&file, patch).map_err(local)?;
        let path = file.to_string_lossy().into_owned();
        let mut all = vec!["apply"];
        all.extend_from_slice(args);
        all.push(&path);
        let out = self
            .command(&all)
            .output()
            .map_err(|e| local(format!("cannot run git: {e}")))?;
        let _ = std::fs::remove_file(&file);
        Ok((
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ))
    }
}

/// Hooks may checkpoint while a command does. A budgeted hook gives up once its budget runs out
/// instead of waiting behind another command's lock, and counts the wait against that budget.
fn lock(client: &Client, dir: &Path) -> Result<std::fs::File> {
    let at = dir.join(".git/av-lock");
    let Some(budget) = client.budget_left() else {
        return margincode_agentrun::slots::wait_for(&at, 1, Duration::from_millis(100), || {})
            .map_err(|e| local(format!("locking {}: {e}", at.display())));
    };
    let started = Instant::now();
    let deadline = started + budget;
    loop {
        if let Some(slot) = margincode_agentrun::slots::take(&at, 1)
            .map_err(|e| local(format!("locking {}: {e}", at.display())))?
        {
            client.charge_budget(started.elapsed());
            return Ok(slot);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            client.charge_budget(started.elapsed());
            return Err(local(format!(
                "checkout lock {} is held; gave up after the hook's budget",
                at.display()
            )));
        }
        std::thread::sleep(left.min(Duration::from_millis(100)));
    }
}

/// The task's head as a patch from `from` (the empty tree when `None`): (patch, head, tree).
fn fetch(
    client: &Client,
    task: &str,
    from: Option<&str>,
) -> Result<(Vec<u8>, String, Option<String>)> {
    let query: Vec<(&str, &str)> = from.map(|f| vec![("from", f)]).unwrap_or_default();
    let (bytes, headers) = client.get_bytes_with(
        &format!("/v1/tasks/{task}/patch"),
        &query,
        &["x-av-head", "x-av-tree"],
    )?;
    let head = headers
        .first()
        .cloned()
        .flatten()
        .ok_or_else(|| local("the daemon sent no X-Av-Head; it is older than this av"))?;
    Ok((bytes, head, headers.get(1).cloned().flatten()))
}

/// Built in a separate index; warns when its tree is not the daemon's `tree`.
fn commit_of(
    dir: &Path,
    parent: Option<&str>,
    patch: &[u8],
    head: &str,
    tree: Option<&str>,
) -> Result<String> {
    let index = dir.join(".git/av-index");
    let _ = std::fs::remove_file(&index);
    let git = Git {
        dir,
        index: Some(index.clone()),
    };
    match parent {
        Some(p) => git.run(&["read-tree", p])?,
        None => git.run(&["read-tree", "--empty"])?,
    };
    if !patch.is_empty() {
        let (ok, stderr) = git.apply(&["--cached", "--binary", "--whitespace=nowarn"], patch)?;
        if !ok {
            let _ = std::fs::remove_file(&index);
            return Err(local(format!(
                "the daemon's patch does not apply to this checkout ({stderr}); clone the task again"
            )));
        }
    }
    let mine = git.line(&["write-tree"])?;
    let _ = std::fs::remove_file(&index);
    if let Some(t) = tree
        && t != mine
    {
        eprintln!(
            "av: warning: this checkout's files at {} differ from the daemon's (tree {mine}, daemon {t})",
            short(head)
        );
    }
    let message = format!("av: {head}");
    let mut args = vec!["commit-tree", mine.as_str(), "-m", message.as_str()];
    if let Some(p) = parent {
        args.extend(["-p", p]);
    }
    git.line(&args)
}

fn short(id: &str) -> &str {
    &id[..id.len().min(12)]
}

/// Checked before a start or a claim too, so a bad DIR takes no work.
pub fn check_empty(dir: &Path) -> Result<()> {
    if dir.exists() && std::fs::read_dir(dir).map_err(local)?.next().is_some() {
        return Err(local(format!("{} exists and is not empty", dir.display())));
    }
    Ok(())
}

/// Names the task's owner in `.av-task`, not the cloner: a clone does not take the claim.
pub fn clone(client: &Client, task: &str, dir: &Path, session: &str) -> Result<Value> {
    let r = client.get(&format!("/v1/tasks/{task}"), &[])?;
    let t = &r["task"];
    let id = t["id"].as_str().unwrap_or(task).to_owned();
    check_empty(dir)?;
    std::fs::create_dir_all(dir).map_err(local)?;
    // git runs in `dir`, so every path handed to it (the separate index) must not be relative
    let dir = &std::path::absolute(dir).map_err(local)?;
    let git = Git::new(dir);
    git.run(&["init", "-q"])?;
    // what a workspace's snapshot leaves out is never part of a change here either
    let info = dir.join(".git/info");
    std::fs::create_dir_all(&info).map_err(local)?;
    std::fs::write(info.join("exclude"), taskfile::AGENT_IGNORES).map_err(local)?;
    // the checkout's bytes are the daemon's bytes: no line-ending or filter conversion
    std::fs::write(info.join("attributes"), "* -text -filter -ident\n").map_err(local)?;
    let (patch, head, tree) = fetch(client, &id, None)?;
    let commit = commit_of(dir, None, &patch, &head, tree.as_deref())?;
    git.run(&["update-ref", "HEAD", &commit])?;
    git.run(&["reset", "-q", "--hard"])?;
    let mut tf = taskfile::handed_out(client, t, session, t["generation"].as_i64());
    tf.remote = Some(Remote {
        base: head.clone(),
        commit,
        url: Some(client.base().to_owned()),
    });
    taskfile::write(dir, &tf).map_err(local)?;
    Ok(json!({"task": t, "head_change": head}))
}

/// Where a project keeps the checkouts nobody named a folder for: in the project, so that an
/// agent opened there may write to them, and out of its git status.
pub const TASKS_DIR: &str = ".av/tasks";

/// `TASKS_DIR` of the project `cwd` is in, also from inside one of its checkouts.
fn tasks_dir(cwd: &Path) -> Result<PathBuf> {
    let root = crate::local::checkout_root(cwd).unwrap_or(cwd);
    if let Some(tasks) = root.parent().filter(|p| p.ends_with(TASKS_DIR)) {
        return Ok(tasks.to_owned());
    }
    if root.join(".git").exists() {
        let git = Git::new(root);
        let exclude = root.join(git.line(&["rev-parse", "--git-path", "info/exclude"])?);
        let ours = format!("/{TASKS_DIR}/");
        let mut text = std::fs::read_to_string(&exclude).unwrap_or_default();
        if !text.lines().any(|l| l.trim() == ours) {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&ours);
            text.push('\n');
            if let Some(dir) = exclude.parent() {
                std::fs::create_dir_all(dir).map_err(local)?;
            }
            std::fs::write(&exclude, text).map_err(local)?;
        }
    }
    Ok(root.join(TASKS_DIR))
}

/// `slug` when it is the name of one folder. The server sent it, and may lead nowhere else on this
/// computer.
fn folder_name(slug: &str) -> Result<&str> {
    let leads = |c: char| matches!(c, '/' | '\\' | ':') || c.is_control();
    if slug.trim_matches(['.', ' ']).is_empty() || slug.contains(leads) {
        return Err(local(format!(
            "the server calls the task {slug:?}, which names no folder"
        )));
    }
    Ok(slug)
}

/// The checkout of `task` in the project `cwd` is in, handed out as `session`: the one it had, brought up to the
/// daemon's head with its edits kept, else a new one named after the task.
pub fn checkout_here(client: &Client, task: &Value, session: &str, cwd: &Path) -> Result<PathBuf> {
    let id = task["id"].as_str().unwrap_or_default();
    let slug = folder_name(task["slug"].as_str().unwrap_or(id))?;
    let tasks = tasks_dir(&std::path::absolute(cwd).map_err(local)?)?;
    tidy(client, &tasks);
    for n in 1.. {
        let dir = match n {
            1 => tasks.join(slug),
            n => tasks.join(format!("{slug}-{n}")),
        };
        let had = taskfile::find(&dir).filter(|(at, tf)| *at == dir && tf.task == id);
        if let Some((_, TaskFile { remote, .. })) = had
            && remote.is_some()
        {
            let pulled = pull(client, &dir)?;
            let mut tf = taskfile::handed_out(client, task, session, task["generation"].as_i64());
            tf.remote = read_tf(&dir)?.1.into();
            taskfile::write(&dir, &tf).map_err(local)?;
            if !pulled.conflicts.is_empty() {
                eprintln!(
                    "av: warning: your edits meet the daemon's changes in: {}; resolve the \
                     conflict markers there",
                    pulled.conflicts.join(", ")
                );
            }
            return Ok(dir);
        }
        if check_empty(&dir).is_ok() {
            clone(client, id, &dir, session)?;
            return Ok(dir);
        }
    }
    unreachable!("some number is free")
}

/// How long the checkout of a task that ended stays, and how many are asked about at once.
const KEPT: Duration = Duration::from_secs(24 * 3600);
const TIDIED: usize = 20;

/// Removes checkouts in `tasks` whose task merged or was abandoned, when all of their work was
/// sent. What cannot be told is left alone.
fn tidy(client: &Client, tasks: &Path) {
    let Ok(dirs) = std::fs::read_dir(tasks) else {
        return;
    };
    let old = dirs.flatten().map(|d| d.path()).filter(|dir| {
        std::fs::metadata(dir.join(taskfile::NAME))
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT))
    });
    for dir in old.take(TIDIED) {
        if ended_and_sent(client, &dir).unwrap_or(false)
            && let Err(e) = std::fs::remove_dir_all(&dir)
        {
            eprintln!("av: warning: {} was not removed: {e}", dir.display());
        }
    }
}

fn ended_and_sent(client: &Client, dir: &Path) -> Result<bool> {
    let (tf, r) = read_tf(dir)?;
    if r.url.as_deref() != Some(client.base()) {
        return Ok(false);
    }
    let git = Git::new(dir);
    if git.line(&["rev-parse", "HEAD"])? != r.commit
        || !git.line(&["status", "--porcelain"])?.is_empty()
    {
        return Ok(false);
    }
    let task = client.get(&format!("/v1/tasks/{}", tf.task), &[])?;
    Ok(matches!(
        task["task"]["status"].as_str(),
        Some("merged" | "abandoned")
    ))
}

pub struct Pulled {
    pub head: String,
    pub moved: bool,
    /// Files where the local edits and the daemon's changes met; they hold conflict markers.
    pub conflicts: Vec<String>,
}

pub fn pull(client: &Client, dir: &Path) -> Result<Pulled> {
    let _lock = lock(client, dir)?;
    pull_locked(client, dir)
}

fn read_tf(dir: &Path) -> Result<(TaskFile, Remote)> {
    let (_, tf) = taskfile::find(dir).ok_or(CliError::NoTask)?;
    let r = tf
        .remote
        .clone()
        .ok_or_else(|| local("not a remote checkout (make one with `av remote clone`)"))?;
    Ok((tf, r))
}

fn pull_locked(client: &Client, dir: &Path) -> Result<Pulled> {
    let (mut tf, r) = read_tf(dir)?;
    let git = Git::new(dir);
    let (patch, head, tree) = fetch(client, &tf.task, Some(&r.base))?;
    if head == r.base && patch.is_empty() {
        return Ok(Pulled {
            head,
            moved: false,
            conflicts: vec![],
        });
    }
    // the local edits, kept as a commit (so nothing is lost whatever happens next) and a patch
    git.run(&["add", "-A"])?;
    let now = git.line(&["write-tree"])?;
    let base_tree = git.line(&["rev-parse", &format!("{}^{{tree}}", r.commit)])?;
    let edits = if now != base_tree {
        let mut args = DIFF.to_vec();
        args.extend([r.commit.as_str(), now.as_str()]);
        let saved = git.line(&[
            "commit-tree",
            &now,
            "-p",
            &r.commit,
            "-m",
            "av: local edits",
        ])?;
        Some((git.run(&args)?, saved))
    } else {
        None
    };
    let commit = commit_of(dir, Some(&r.commit), &patch, &head, tree.as_deref())?;
    git.run(&["update-ref", "HEAD", &commit])?;
    git.run(&["reset", "-q", "--hard", &commit])?;
    tf.remote = Some(Remote {
        base: head.clone(),
        commit,
        url: Some(client.base().to_owned()),
    });
    taskfile::write(dir, &tf).map_err(local)?;
    let mut conflicts = vec![];
    if let Some((edits, saved)) = edits {
        let (ok, stderr) = git.apply(&["--3way", "--binary", "--whitespace=nowarn"], &edits)?;
        if !ok {
            let unmerged = git.line(&["diff", "--name-only", "--diff-filter=U"])?;
            conflicts = unmerged.lines().map(str::to_owned).collect();
            if conflicts.is_empty() {
                return Err(local(format!(
                    "pulled to {} but your edits did not go back on ({stderr}); they are in commit {saved} (`git checkout {saved} -- .`)",
                    short(&head)
                )));
            }
        }
    }
    Ok(Pulled {
        head,
        moved: true,
        conflicts,
    })
}

/// On a stale base it pulls and sends once more. Returns the daemon's answer.
pub fn checkpoint(client: &Client, dir: &Path, generation: Option<i64>) -> Result<Value> {
    let _lock = lock(client, dir)?;
    let mut pulled = false;
    loop {
        let (mut tf, r) = read_tf(dir)?;
        let git = Git::new(dir);
        git.run(&["add", "-A"])?;
        let tree = git.line(&["write-tree"])?;
        let mut args = vec!["diff", "--cached"];
        args.extend_from_slice(&DIFF[1..]);
        args.push(&r.commit);
        let patch = git.run(&args)?;
        let sent = client.post_bytes(
            &format!("/v1/tasks/{}/checkpoint", tf.task),
            &[("base", &r.base)],
            &patch,
            generation,
        );
        let v = match sent {
            Ok(v) => v,
            Err(CliError::Api {
                status: 409, body, ..
            }) if !pulled && body["head_change"].is_string() => {
                let p = pull_locked(client, dir)?;
                if !p.conflicts.is_empty() {
                    return Err(local(format!(
                        "the daemon's head moved to {} and changed lines you also changed in: {}; \
                         resolve the conflict markers there, then `av checkpoint` again",
                        short(&p.head),
                        p.conflicts.join(", ")
                    )));
                }
                pulled = true;
                continue;
            }
            Err(e) => return Err(e),
        };
        let head = v["head_change"].as_str().unwrap_or_default().to_owned();
        let theirs = v["tree"].as_str();
        let commit = if theirs == Some(tree.as_str()) {
            let message = format!("av: {head}");
            let c = git.line(&["commit-tree", &tree, "-p", &r.commit, "-m", &message])?;
            git.run(&["update-ref", "HEAD", &c])?;
            c
        } else {
            // the daemon kept something else (a file its ignores drop, a conflict): take its
            // files as the base and leave the difference as a local edit
            let (p, h, t) = fetch(client, &tf.task, Some(&r.base))?;
            let c = commit_of(dir, Some(&r.commit), &p, &h, t.as_deref())?;
            git.run(&["update-ref", "HEAD", &c])?;
            git.run(&["reset", "-q", &c])?;
            c
        };
        tf.remote = Some(Remote {
            base: head,
            commit,
            url: Some(client.base().to_owned()),
        });
        taskfile::write(dir, &tf).map_err(local)?;
        return Ok(v);
    }
}

/// Checkpoints `task`: from a remote checkout (the nearest `.av-task` from `cwd` says so) through
/// a patch, else by asking the daemon to snapshot its workspace.
pub fn checkpoint_task(
    client: &Client,
    task: &str,
    generation: Option<i64>,
    cwd: &Path,
) -> Result<Value> {
    // a hook that would send nothing takes no lock and runs no git
    if let Some(e) = client.given_up() {
        return Err(e);
    }
    if let Some((dir, tf)) = taskfile::find(cwd)
        && tf.task == task
        && tf.remote.is_some()
    {
        return checkpoint(client, &dir, generation);
    }
    client.post_as(
        &format!("/v1/tasks/{task}/checkpoint"),
        &json!({}),
        generation,
    )
}

/// Whether `cwd` is in a checkout of `task`: packs and bundles asked for there name the checkout,
/// not the daemon's workspace (`remote_checkout`).
pub fn checkout_of(task: &str, cwd: &Path) -> bool {
    taskfile::find(cwd).is_some_and(|(_, tf)| tf.task == task && tf.remote.is_some())
}

/// Before a command the daemon answers from its workspace (submit, record, handoff, sync).
pub fn push_if_remote(
    client: &Client,
    task: &str,
    generation: Option<i64>,
    cwd: &Path,
) -> Result<bool> {
    match taskfile::find(cwd) {
        Some((dir, tf)) if tf.task == task && tf.remote.is_some() => {
            crate::print_notices(&checkpoint(client, &dir, generation)?);
            Ok(true)
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_whose_name_leads_out_of_the_tasks_folder_gets_no_checkout() {
        let project = tempfile::tempdir().unwrap();
        let client = Client::new("http://127.0.0.1:9", None, None);
        let outside = project.path().join("outside");
        for name in [
            "",
            ".",
            "..",
            "../../outside",
            "a/b",
            "a/",
            "/tmp/x",
            r"..\x",
            r"C:\x",
        ] {
            let task = json!({"id": "0b5c", "slug": name});
            let e = checkout_here(&client, &task, "s", project.path()).unwrap_err();
            assert!(e.to_string().contains("names no folder"), "{name}: {e}");
        }
        assert!(!outside.exists());
        let task = json!({"id": "0b5c", "slug": "größe-2"});
        let e = checkout_here(&client, &task, "s", project.path()).unwrap_err();
        assert!(matches!(e, CliError::Unreachable { .. }), "{e}");
    }
}
