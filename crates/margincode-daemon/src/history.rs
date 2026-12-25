//! Cold start from git history: an imported repo's commits become records, so day one of a repo
//! is not empty (Plan 13 Phase 2). Opt-in: `av repo add --mine-history N`, `av init
//! --mine-history N`, or later `av repo mine NAME` (`POST /v1/repos/{name}/history`).
//!
//! Each commit worth mining (`margincode_core::history::worth_mining`: one parent, not housekeeping,
//! a message that says something, at most `MAX_FILES` files) becomes one `note` written by
//! `MINED_AUTHOR` (`git`), with the commit as its `change_id`, the subject as its summary, the
//! rest of the message as its body and the files the commit touched as its anchors. They belong
//! to one task per repo, `git-history` (owned by `git`, status merged, no workspace), so no table
//! changes. A commit already mined is skipped, so mining again adds only what is new. Once a repo
//! was mined, each fast-forward of its main mines what it brought (`spawn_mine_after`).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::{Path, State};
use margincode_core::history::{self, MINED_AUTHOR};
use margincode_core::{
    Anchor, AvError, ChangeId, LogEntry, MAX_SUMMARY_CHARS, NewRecord, NewTask, RecordKind, Result,
    Task, TaskStatus,
};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::error::ApiResult;

/// The title (and so the slug, `git-history`) of the task that holds a repo's mined records.
pub const HISTORY_TITLE: &str = "Git history";
pub const HISTORY_SLUG: &str = "git-history";
pub const HISTORY_GOAL: &str = "Records mined from the repository's git history: one note per \
                                commit worth keeping, anchored to the files it touched.";
/// Most records one mining run writes (and the default of `av repo mine`).
pub const MAX_MINE: usize = 5000;
pub const DEFAULT_MINE: usize = 500;
/// A commit touching more files than this is a sweep (a rename, a reformat), not one decision.
pub const MAX_FILES: usize = 25;
/// Commits looked at per record wanted: merges and housekeeping are skipped, not counted.
const SCAN_FACTOR: usize = 4;
/// Message text kept per record (the subject is the summary, the rest the body).
const MAX_MESSAGE: usize = 2000;

const LINE: &str = "Mined from git commit ";

/// What a removed note's body keeps (`held::origin`): the last line, its commit.
pub(crate) fn origin(body: &str) -> Option<String> {
    let line = body.lines().last()?;
    let commit = line.strip_prefix(LINE)?.strip_suffix('.')?;
    let hex = commit.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then(|| line.to_owned())
}

/// One mining run at a time in this daemon: two would both see a commit as new.
pub(crate) static MINING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mined {
    pub records: usize,
    pub scanned: usize,
    /// Commits skipped because an earlier run mined them.
    pub already: usize,
    /// The task holding the repo's mined records (`repo/git-history`).
    pub task: Option<String>,
}

pub(crate) async fn history_task(st: &AppState, repo: &str) -> Result<Option<Task>> {
    holding_task(st, repo, HISTORY_SLUG, MINED_AUTHOR, HISTORY_TITLE).await
}

/// The merged task `owner` keeps imported records on: at `slug`, or, when an agent's task took
/// that slug first, the one of `owner` with `title`.
pub(crate) async fn holding_task(
    st: &AppState,
    repo: &str,
    slug: &str,
    owner: &str,
    title: &str,
) -> Result<Option<Task>> {
    match st.store.task_by_slug(repo, slug).await {
        Ok(t) if t.owner_agent == owner && is_holding(&t) => return Ok(Some(t)),
        Ok(_) | Err(AvError::NotFound(_)) => {}
        Err(e) => return Err(e),
    }
    // the slug was taken by a task of an agent's: ours got a suffix
    let rows = st
        .pg
        .list_tasks(Some(repo), Some(TaskStatus::Merged), 500)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| r.task)
        .find(|t| t.owner_agent == owner && t.title == title && is_holding(t)))
}

/// Made by `ensure_holding_task`: merged without ever having a workspace, which no agent's task
/// is.
pub(crate) fn is_holding(task: &Task) -> bool {
    task.status == TaskStatus::Merged && task.base_change.0.is_empty()
}

/// Where a holding task's records come from, as `av search` names it; none for an agent's task.
pub(crate) fn home(task: &Task) -> Option<&'static str> {
    if !is_holding(task) {
        return None;
    }
    match (task.owner_agent.as_str(), task.title.as_str()) {
        (crate::memory::OWNER, crate::memory::TITLE) => Some("memory"),
        (MINED_AUTHOR, HISTORY_TITLE) => Some("git history"),
        (crate::seed::AUTHOR, crate::seed::TITLE) => Some("rule file"),
        (crate::import_notes::AUTHOR, crate::import_notes::TITLE) => Some("claude-mem import"),
        _ => None,
    }
}

/// `holding_task`, made (merged at once, no workspace) when there is none.
pub(crate) async fn ensure_holding_task(
    st: &AppState,
    repo: &str,
    slug: &str,
    owner: &str,
    title: &str,
    goal: &str,
) -> Result<Task> {
    if let Some(t) = holding_task(st, repo, slug, owner, title).await? {
        return Ok(t);
    }
    let t = st
        .store
        .create_task(NewTask {
            repo: repo.to_owned(),
            title: title.to_owned(),
            goal: goal.to_owned(),
            owner_agent: owner.to_owned(),
        })
        .await?;
    // never open: nothing may claim, route or resume it
    st.store.set_status(t.id, TaskStatus::Merged).await?;
    st.store.get_task(t.id).await
}

/// Mines what a fast-forward from `from` brought, in the background, when a person had this
/// repo's history mined before (then its task exists). A failure is logged.
pub(crate) fn spawn_mine_after(st: &AppState, repo: &str, from: &ChangeId) {
    let (st, repo, from) = (st.clone(), repo.to_owned(), from.clone());
    tokio::spawn(async move {
        let mined = match history_task(&st, &repo).await {
            Ok(Some(_)) => mine(&st, &repo, DEFAULT_MINE, Some(&from), false)
                .await
                .map(|_| ()),
            other => other.map(|_| ()),
        };
        if let Err(e) = mined {
            tracing::warn!(%repo, error = %e, "mining the new commits failed");
        }
    });
}

/// Drops `from` and its ancestors from `commits`, as far as `commits` goes back.
fn after(mut commits: Vec<LogEntry>, from: &ChangeId) -> Vec<LogEntry> {
    let parents: HashMap<&ChangeId, &[ChangeId]> = commits
        .iter()
        .map(|c| (&c.change, &c.parents[..]))
        .collect();
    let mut old = HashSet::new();
    let mut next = vec![from.clone()];
    while let Some(c) = next.pop() {
        next.extend(parents.get(&c).into_iter().copied().flatten().cloned());
        old.insert(c);
    }
    commits.retain(|c| !old.contains(&c.change));
    commits
}

/// Mines at most `limit` new records from the history of `repo`'s trunk, newest commits first;
/// with `from`, only from the commits trunk has and `from` has not. With `in_all`, the commits
/// mined before count too, so asking again reaches no further back.
pub(crate) async fn mine(
    st: &AppState,
    repo: &str,
    limit: usize,
    from: Option<&ChangeId>,
    in_all: bool,
) -> Result<Mined> {
    let limit = limit.min(MAX_MINE);
    if limit == 0 {
        return Ok(Mined::default());
    }
    let _one = MINING.lock().await;
    let task = ensure_holding_task(
        st,
        repo,
        HISTORY_SLUG,
        MINED_AUTHOR,
        HISTORY_TITLE,
        HISTORY_GOAL,
    )
    .await?;
    let done: HashSet<String> = st
        .store
        .task_records(task.id)
        .await?
        .into_iter()
        .filter_map(|r| r.change_id.map(|c| c.0))
        .collect();
    let mut commits = st
        .vcs
        .history(repo, limit.saturating_mul(SCAN_FACTOR))
        .await?;
    if let Some(from) = from {
        commits = after(commits, from);
    }
    let mut out = Mined {
        task: Some(format!("{repo}/{}", task.slug)),
        ..Mined::default()
    };
    let mut notes = vec![];
    for c in commits {
        if notes.len() + if in_all { out.already } else { 0 } >= limit {
            break;
        }
        out.scanned += 1;
        if done.contains(&c.change.0) {
            out.already += 1;
            continue;
        }
        // the whole message, so a span may cross from the subject into the body, and before
        // the summary is cut
        let description = margincode_core::private::strip(&c.description);
        let (subject, body) = history::split_message(&description);
        // a subject that was all private is left in git; one literally `[private]` is not
        // private text and is mined as before
        if matches!(description, Cow::Owned(_)) && margincode_core::private::only_private(subject) {
            continue;
        }
        let Some(text) = history::worth_mining(c.parents.len(), subject, body, MAX_MESSAGE) else {
            continue;
        };
        let mut paths = st.vcs.changed_paths(repo, &c.parents[0], &c.change).await?;
        if paths.is_empty() || paths.len() > MAX_FILES {
            continue;
        }
        paths.sort();
        let short: String = c.change.0.chars().take(12).collect();
        let rest = text
            .split_once('\n')
            .map(|(_, r)| r.trim())
            .unwrap_or_default();
        let body = if rest.is_empty() {
            format!("{LINE}{short}.")
        } else {
            format!("{rest}\n\n{LINE}{short}.")
        };
        let note = NewRecord {
            task_id: task.id,
            kind: RecordKind::Note,
            summary: history::clip_chars(subject.trim(), MAX_SUMMARY_CHARS),
            body,
            change_id: Some(c.change.clone()),
            supersedes: None,
            author_agent: MINED_AUTHOR.to_owned(),
            anchors: paths
                .into_iter()
                .map(|path| Anchor { path, symbol: None })
                .collect(),
            draft: false,
            source: crate::provenance::imported(HISTORY_SLUG).source,
            outside: None,
        };
        // a commit message holding a key is left in git, not copied into a record
        if st.pg.check_record(&note).is_err() {
            continue;
        }
        notes.push(note);
    }
    // the oldest first, so that the newest commit is the newest note wherever notes are listed
    for note in notes.into_iter().rev() {
        st.store.add_record(note).await?;
        out.records += 1;
    }
    Ok(out)
}

#[derive(Deserialize)]
pub(crate) struct MineBody {
    limit: Option<usize>,
}

pub(crate) async fn post_history(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<MineBody>,
) -> ApiResult<Mined> {
    st.vcs.trunk(&repo).await?; // an unknown repo is 404 before any task is made
    Ok(Json(
        mine(&st, &repo, b.limit.unwrap_or(DEFAULT_MINE), None, false).await?,
    ))
}
