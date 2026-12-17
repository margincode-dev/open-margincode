//! Post-merge checks (Plan 5, Scion's "no merge queue: test after merge"). `av runner` runs the
//! repo's check command on every new main and posts the result here; the daemon itself never runs
//! commands. Main's health is the newest result: green, or red since the oldest commit of the
//! current red run, whose task (from the merge marker) is the likely culprit.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use margincode_core::{ChangeId, CheckRow, LogEntry, Result, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::AppState;
use crate::error::ApiResult;

/// The feed event for a check command that was set, changed or cleared. Its payload: `check`,
/// `repo` (the settings' command, which `av runner` and `av bisect` run) or a rule's handle
/// (`conv:N`, `art:N`; `org:N` on the shared level, repo `""`), `by` as the request named the
/// writer, `cleared`, and `sha256`, the new command's hash (null when cleared). The command's
/// text is left out: agents read the feed too, and `av` asks a person on each machine before it
/// runs a new or changed command; it shows `by` only for the command whose hash this is.
pub(crate) const CHANGED: &str = "check:changed";

/// `command` is the check's new command, `None` when it was cleared.
pub(crate) async fn note_change(
    st: &AppState,
    repo: &str,
    check: &str,
    by: &str,
    command: Option<&str>,
) {
    let sha256 = command.map(|c| format!("{:x}", Sha256::digest(c.as_bytes())));
    let payload = json!({"check": check, "by": by, "cleared": command.is_none(), "sha256": sha256});
    if let Err(e) = st.store.add_event(repo, CHANGED, None, payload).await {
        tracing::warn!(error = %e, check, "check change event not written");
    }
}

/// When and by whom each check of `repo` last changed, and to which command's hash (newest event
/// per `check`), as `check_changed_at`, `check_changed_by` and `check_changed_sha256`.
pub(crate) async fn last_changes(st: &AppState, repo: &str) -> Result<HashMap<String, Value>> {
    let mut out = HashMap::new();
    for e in st.store.newest_per_check(repo, CHANGED).await? {
        if let Some(check) = e.payload["check"].as_str() {
            out.insert(
                check.to_owned(),
                json!({"check_changed_at": e.at, "check_changed_by": e.payload["by"],
                       "check_changed_sha256": e.payload["sha256"]}),
            );
        }
    }
    Ok(out)
}

/// `value` (an object) with `check_changed_at`, `check_changed_by` and `check_changed_sha256` of
/// `check`, null when the feed has no change of it.
pub(crate) fn with_change(
    mut value: Value,
    changes: &HashMap<String, Value>,
    check: &str,
) -> Value {
    let change = changes.get(check);
    for key in [
        "check_changed_at",
        "check_changed_by",
        "check_changed_sha256",
    ] {
        value[key] = change.map_or(Value::Null, |c| c[key].clone());
    }
    value
}

/// How far back on main health looks for checked commits.
const HEALTH_DEPTH: usize = 200;

#[derive(Deserialize)]
pub(crate) struct CheckBody {
    change: String,
    command: String,
    exit_code: i32,
    #[serde(default)]
    output_tail: String,
    #[serde(default)]
    runner: String,
}

/// Stores one check result (a re-run of the same command on the same commit replaces it).
pub(crate) async fn post_check(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<CheckBody>,
) -> ApiResult<Value> {
    let row = CheckRow {
        change: st.vcs.resolve_commit(&repo, &b.change).await?.0,
        command: b.command,
        exit_code: b.exit_code,
        output_tail: b
            .output_tail
            .chars()
            .rev()
            .take(4000)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect(),
        runner: b.runner,
        at: chrono::Utc::now(),
    };
    st.store.add_check(&repo, &row).await?;
    Ok(Json(json!({"stored": true, "change": row.change})))
}

/// Per change: its newest result per command (`None` when unchecked).
pub(crate) async fn results_by_change(
    st: &AppState,
    repo: &str,
    commits: &[LogEntry],
) -> Result<HashMap<String, Vec<CheckRow>>> {
    let changes: Vec<String> = commits.iter().map(|c| c.change.0.clone()).collect();
    let mut by: HashMap<String, HashMap<String, CheckRow>> = HashMap::new();
    for row in st.store.checks_for(repo, &changes).await? {
        by.entry(row.change.clone())
            .or_default()
            .insert(row.command.clone(), row);
    }
    Ok(by
        .into_iter()
        .map(|(change, cmds)| (change, cmds.into_values().collect()))
        .collect())
}

pub(crate) fn summary(rows: &[CheckRow]) -> Option<&CheckRow> {
    rows.iter().find(|r| r.exit_code != 0).or(rows.first())
}

/// The task a merge commit's description names (`av task <uuid>` on its last lines).
pub(crate) async fn task_of(st: &AppState, description: &str) -> Option<margincode_core::Task> {
    let id = description
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("av task "))?
        .split_whitespace()
        .next()?;
    let id = uuid::Uuid::parse_str(id).ok()?;
    st.store.get_task(TaskId(id)).await.ok()
}

/// `{main, state: green|red|unknown, checked, since, since_at, task, command, exit_code}`;
/// `since_at` is when the failing result of the `since` commit was posted.
pub(crate) async fn main_health(st: &AppState, repo: &str) -> Result<Value> {
    let main: ChangeId = st.vcs.trunk(repo).await?;
    let commits = st.vcs.trunk_log(repo, HEALTH_DEPTH).await?;
    let results = results_by_change(st, repo, &commits).await?;
    let checked: Vec<(&LogEntry, &CheckRow)> = commits
        .iter()
        .filter_map(|c| Some((c, summary(results.get(&c.change.0)?)?)))
        .collect();
    let Some((newest, row)) = checked.first() else {
        return Ok(json!({"main": main, "state": "unknown"}));
    };
    if row.exit_code == 0 {
        return Ok(json!({"main": main, "state": "green", "checked": newest.change}));
    }
    let (since, failing) = checked
        .iter()
        .take_while(|(_, r)| r.exit_code != 0)
        .last()
        .copied()
        .unwrap_or((newest, row));
    let task = task_of(st, &since.description).await;
    Ok(json!({
        "main": main,
        "state": "red",
        "checked": newest.change,
        "since": since.change,
        "since_at": failing.at,
        "task": task.as_ref().map(|t| &t.slug),
        "task_id": task.as_ref().map(|t| t.id),
        "command": failing.command,
        "exit_code": failing.exit_code,
    }))
}

pub(crate) async fn health(
    State(st): State<AppState>,
    Path(repo): Path<String>,
) -> ApiResult<Value> {
    Ok(Json(main_health(&st, &repo).await?))
}
