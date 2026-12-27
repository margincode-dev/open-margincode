//! Mines retrieval tasks (Plan 6, E1) from a repo's history: small, single-parent commits that
//! modify one to a few non-test source files. The commit message is the goal, with trailers and
//! links removed. Messages often name the code they change; `retrieval` flags those tasks
//! (`leak`) and reports them separately.

use std::path::Path;
use std::process::Command;

use margincode_core::history;

use crate::Result;
use crate::retrieval::{RetrievalTask, indexable, is_test_path};

pub struct MineArgs {
    /// What to write as each task's `repo_path` (e.g. `~/eval-repos/click`).
    pub repo_path: String,
    pub prefix: String,
    pub since: Option<String>,
    pub max_files: usize,
    pub max_lines: usize,
    pub limit: usize,
}

const MAX_GOAL: usize = 1500;

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git {args:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn goal_from_message(subject: &str, body: &str) -> String {
    history::clean_message(subject, body, MAX_GOAL)
}

pub use margincode_core::history::housekeeping;

/// A commit `mine` keeps: its id, the goal from its message, every path it changed with its
/// `git diff --name-status` letter, and the lines it added and removed in non-test source files.
pub struct MinedCommit {
    pub sha: String,
    pub goal: String,
    pub changed: Vec<(String, String)>,
    pub lines: usize,
}

pub fn mine(repo: &Path, args: &MineArgs) -> Result<Vec<RetrievalTask>> {
    Ok(mined_commits(repo, args, false)?
        .into_iter()
        .map(|c| RetrievalTask {
            name: format!("{}-{}", args.prefix, &c.sha[..7.min(c.sha.len())]),
            repo_path: args.repo_path.clone().into(),
            base_rev: format!("{}^", c.sha),
            fix_rev: c.sha,
            goal: c.goal,
        })
        .collect())
}

/// Newest first (`git log` order), at most `args.limit`. With `nul`, paths are read from
/// `git diff -z`, as they are; without, as `mine` has always read them (git quotes a path with
/// special or non-ASCII characters, and such a path is not counted as a source file).
pub fn mined_commits(repo: &Path, args: &MineArgs, nul: bool) -> Result<Vec<MinedCommit>> {
    let mut log_args = vec!["log", "--no-merges", "--format=%H%x00%P%x00%s%x00%b%x1e"];
    let since;
    if let Some(s) = &args.since {
        since = format!("--since={s}");
        log_args.push(&since);
    }
    let log = git(repo, &log_args)?;
    let mut out = vec![];
    for rec in log.split('\x1e') {
        if out.len() >= args.limit {
            break;
        }
        let f: Vec<&str> = rec.trim_start_matches('\n').splitn(4, '\0').collect();
        let [sha, parents, subject, body] = f[..] else {
            continue;
        };
        // the same rules the import's cold start uses (`margincode_core::history`), but a commit
        // that undoes another says nothing of the code to find
        if history::undoes(subject) {
            continue;
        }
        let Some(goal) =
            history::worth_mining(parents.split_whitespace().count(), subject, body, MAX_GOAL)
        else {
            continue;
        };
        let parent = format!("{sha}^");
        let diff = |kind: &str| {
            let mut a = vec!["diff", kind, "--no-renames"];
            if nul {
                a.push("-z");
            }
            a.extend([parent.as_str(), sha]);
            git(repo, &a)
        };
        let numstat = diff("--numstat")?;
        let status = diff("--name-status")?;
        let changed: Vec<(String, String)> = if nul {
            let fields: Vec<&str> = status.split('\0').collect();
            fields
                .chunks_exact(2)
                .map(|f| (f[0].to_owned(), f[1].to_owned()))
                .collect()
        } else {
            status
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(st, p)| (st.to_owned(), p.to_owned()))
                .collect()
        };
        let modified = changed
            .iter()
            .filter(|(st, p)| st.starts_with('M') && indexable(p) && !is_test_path(p))
            .count();
        if modified == 0 || modified > args.max_files {
            continue;
        }
        let records: Vec<&str> = match nul {
            true => numstat.split('\0').collect(),
            false => numstat.lines().collect(),
        };
        let lines: usize = records
            .iter()
            .filter_map(|l| {
                let mut it = l.split('\t');
                let (a, d, p) = (it.next()?, it.next()?, it.next()?);
                (indexable(p) && !is_test_path(p))
                    .then(|| a.parse::<usize>().unwrap_or(0) + d.parse::<usize>().unwrap_or(0))
            })
            .sum();
        if lines > args.max_lines {
            continue;
        }
        out.push(MinedCommit {
            sha: sha.to_owned(),
            goal,
            changed,
            lines,
        });
    }
    Ok(out)
}
