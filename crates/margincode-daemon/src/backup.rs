//! Git backup push. A merge never waits on or fails because of the backup: it
//! starts a push in the background, and failures are stored and retried with backoff.
//!
//! Trunk can also advance from the remote. `POST /v1/repos/{name}/trunk/advance`
//! fetches the remote's `main` (or a named branch) and fast-forwards trunk to it when it descends
//! from trunk, so pull requests merged on the remote come back; a backup with `advance` set does
//! that before each push. Trunk also goes with a rewritten history (`Advance::Rewritten`) while
//! it holds nothing the remote branch did not have before.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use margincode_core::{Advance, AvError, BackupState, ChangeId, Result, without_credentials};
use serde::Deserialize;
use serde_json::json;

use crate::error::{ApiError, ApiResult};
use crate::indexing::{BATCH_FILES, index_changed};
use crate::{AppState, BackupAction, Guarded};

const MAX_BACKOFF: Duration = Duration::from_secs(300);
/// How often the retry loop looks for due repos.
pub const BACKUP_TICK: Duration = Duration::from_secs(5);

/// Wait before the next attempt after `failures` consecutive failures: 1 s, 2 s, 4 s … 300 s.
pub fn backoff(failures: u32) -> Duration {
    if failures == 0 {
        return Duration::ZERO;
    }
    let secs = 1u64.checked_shl(failures - 1).unwrap_or(u64::MAX);
    Duration::from_secs(secs).min(MAX_BACKOFF)
}

/// One push at a time across the daemon: pushes are rare, and two at once for one repo would
/// race on the stored state.
static PUSH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) async fn run_backup(st: &AppState, repo: &str) -> Result<BackupState> {
    let _guard = PUSH_LOCK.lock().await;
    let state = st.pg.backup_state(repo).await?;
    let Some(remote) = state.remote.clone() else {
        return Ok(state);
    };
    if state.advance {
        // a failed or refused advance is logged; the push goes on as it would without it
        let shown = without_credentials(&remote);
        match advance_trunk(st, repo, &remote, &shown, ADVANCE_BRANCH).await {
            Ok(Advance::Diverged {
                trunk,
                remote: theirs,
            }) => tracing::warn!(
                %repo, trunk = %trunk.0, remote = %theirs.0,
                "not advancing trunk: it and the remote's {ADVANCE_BRANCH} have diverged"
            ),
            Ok(_) => {}
            Err(e) => tracing::warn!(
                %repo, error = %without_credentials(&e.to_string()),
                "advancing trunk before the backup failed"
            ),
        }
    }
    match st
        .vcs
        .push_backup(repo, &remote, state.branch.as_deref())
        .await
    {
        Ok(pushed) => st.pg.backup_succeeded(repo, &pushed).await,
        Err(e) => {
            let error = without_credentials(&e.to_string());
            tracing::warn!(%repo, %error, "backup push failed");
            st.pg
                .backup_failed(repo, &error, backoff(state.failures + 1))
                .await
        }
    }
}

pub(crate) fn spawn_backup(st: &AppState, repo: &str) {
    let (st, repo) = (st.clone(), repo.to_owned());
    tokio::spawn(async move {
        if let Err(e) = run_backup(&st, &repo).await {
            tracing::warn!(%repo, error = %e, "backup state could not be stored");
        }
    });
}

pub async fn backup_tick(st: &AppState) -> Result<usize> {
    let due = st.pg.due_backups().await?;
    for repo in &due {
        run_backup(st, repo).await?;
    }
    Ok(due.len())
}

/// At startup: applies `AV_BACKUP_REMOTES` (a changed remote starts clean) and makes every
/// configured backup due, so a push lost to a restart happens now.
pub async fn start_backups(st: &AppState, remotes: &[(String, String)]) -> Result<()> {
    for (repo, url) in remotes {
        if st.pg.backup_state(repo).await?.remote.as_deref() != Some(url.as_str()) {
            st.pg.set_backup_remote(repo, Some(url), None).await?;
        }
    }
    st.pg.mark_backups_due().await
}

/// `state` as clients see it: no credentials in the remote or the last error, also when an older
/// daemon stored them.
pub(crate) fn shown(mut state: BackupState) -> BackupState {
    state.remote = state.remote.as_deref().map(without_credentials);
    state.last_error = state.last_error.as_deref().map(without_credentials);
    state
}

pub(crate) async fn get_backup(
    State(st): State<AppState>,
    Path(repo): Path<String>,
) -> ApiResult<BackupState> {
    Ok(Json(shown(st.pg.backup_state(&repo).await?)))
}

#[derive(Deserialize)]
pub(crate) struct BackupBody {
    /// `null` removes the backup.
    remote: Option<String>,
    /// The remote branch main is pushed to; leave it out for the trunk's own name.
    #[serde(default)]
    branch: Option<String>,
    /// Advance trunk from the remote's `main` before each push; left out = off.
    #[serde(default)]
    advance: bool,
}

/// Sets or clears the remote and branch (setting only a remote means the trunk's name again); a
/// new target is pushed right away.
pub(crate) async fn set_backup(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<BackupBody>,
) -> ApiResult<BackupState> {
    let remote = b.remote.as_deref().map(str::trim).filter(|r| !r.is_empty());
    if let Some(r) = remote {
        margincode_core::check_backup_remote(r)?;
    }
    if let Some(b) = &b.branch {
        margincode_core::check_backup_branch(b)?;
    }
    let shown_remote = remote.map(without_credentials);
    let action = BackupAction::SetTarget {
        remote: shown_remote.as_deref(),
        branch: b.branch.as_deref().filter(|_| remote.is_some()),
        advance: b.advance && remote.is_some(),
    };
    guard(&st, &repo, action).await?;
    let state = st
        .pg
        .set_backup_target(&repo, remote, b.branch.as_deref(), b.advance)
        .await?;
    if state.remote.is_some() {
        spawn_backup(&st, &repo);
    }
    Ok(Json(shown(state)))
}

pub(crate) async fn push_backup(
    State(st): State<AppState>,
    Path(repo): Path<String>,
) -> ApiResult<BackupState> {
    guard(&st, &repo, BackupAction::Push).await?;
    Ok(Json(shown(run_backup(&st, &repo).await?)))
}

/// Asks the `MergeGuard` about a caller's change to `repo`'s backup (`Guarded::Backup`).
pub(crate) async fn guard(st: &AppState, repo: &str, action: BackupAction<'_>) -> Result<()> {
    st.ask_guard(Guarded::Backup { repo, action })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot change the backup: {reason}")))
}

/// The remote branch trunk advances from when none is named.
pub const ADVANCE_BRANCH: &str = "main";

/// Advances `repo`'s trunk from `branch` of `remote` (`Vcs::advance_trunk`), which the event calls
/// `shown`, under the merge lock. When trunk moved it does for main what a merge does: a
/// `trunk:advanced` event (with `rewritten: true` when that was no fast-forward), and main's index
/// and the lean-build config brought to the new trunk, whatever the outcome (`finish_index`).
pub(crate) async fn advance_trunk(
    st: &AppState,
    repo: &str,
    remote: &str,
    shown: &str,
    branch: &str,
) -> Result<Advance> {
    let _guard = crate::flow::MERGE_LOCK.lock().await;
    let outcome = st.vcs.advance_trunk(repo, remote, branch).await?;
    if let Advance::FastForwarded { from, to } | Advance::Rewritten { from, to } = &outcome {
        let mut payload = json!({
            "from": from, "to": to, "remote": shown, "branch": branch,
        });
        if matches!(outcome, Advance::Rewritten { .. }) {
            tracing::info!(%repo, from = %from.0, to = %to.0, "main followed a rewritten history");
            payload["rewritten"] = json!(true);
        }
        st.store
            .add_event(repo, "trunk:advanced", None, payload)
            .await?;
    }
    // not a rewritten history: its commits are the ones mined before, under new ids
    if let Advance::FastForwarded { from, .. } = &outcome {
        crate::history::spawn_mine_after(st, repo, from);
    }
    let (Advance::FastForwarded { to: main, .. }
    | Advance::Rewritten { to: main, .. }
    | Advance::UpToDate { head: main }
    | Advance::Ahead { trunk: main, .. }
    | Advance::Diverged { trunk: main, .. }) = &outcome;
    finish_index(st, repo, main).await?;
    Ok(outcome)
}

/// Brings main's index to `main`, under the merge lock. A daemon that stopped between a move of
/// main and its index left the index at another commit; one query when it did not.
pub(crate) async fn finish_index(st: &AppState, repo: &str, main: &ChangeId) -> Result<()> {
    let indexed = st.index.scope_change(repo, "main").await?;
    if indexed.as_ref() != Some(main) {
        catch_up(st, repo, indexed.as_ref(), main).await?;
        crate::build_cache::ensure_logged(st, repo).await;
    }
    Ok(())
}

/// Brings main's index from the commit it holds (`from`) to `main`, and the memory records whose
/// code that brings in. The index names its new commit last, so all of it is done again when it
/// is cut off.
async fn catch_up(
    st: &AppState,
    repo: &str,
    from: Option<&ChangeId>,
    main: &ChangeId,
) -> Result<()> {
    let changed = match from {
        Some(from) => st.vcs.changed_paths(repo, from, main).await?,
        // cut off while it was indexing: any path may be the old one
        None => {
            let mut all = st.vcs.list_files(repo, main).await?;
            all.extend(st.index.overlay_paths(repo, "main").await?);
            all.sort();
            all.dedup();
            all
        }
    };
    let many = changed.len() > BATCH_FILES;
    for batch in changed.chunks(BATCH_FILES) {
        for w in index_changed(st, repo, "main", main, batch, !many).await? {
            tracing::warn!(%repo, "advance: {w}");
        }
    }
    // also those that a stopped import, or a reindex still running, has not made
    st.index.link_scope(repo, "main").await?;
    crate::memory::settle(st, repo, from, main, &changed).await?;
    main_moved(st, repo, from, main, &changed).await;
    st.index.set_scope_change(repo, "main", main).await
}

/// What follows from a move of main once its index holds `to`, where the files `changed` differ:
/// moved files are kept, and a dispute that rests on code that changed is taken back.
pub(crate) async fn main_moved(
    st: &AppState,
    repo: &str,
    from: Option<&ChangeId>,
    to: &ChangeId,
    changed: &[String],
) {
    if let Some(from) = from {
        note_moves(st, repo, from, to).await;
    }
    crate::reads::drop_disputes(st, repo, to, changed).await;
}

/// Keeps which files moved between two mains, so that a file read at its new place shows the
/// records of its old one. A failure is logged: main has moved, and only those records are missed.
async fn note_moves(st: &AppState, repo: &str, from: &ChangeId, to: &ChangeId) {
    let kept = match st.vcs.renames(repo, from, to).await {
        Ok(moves) if moves.is_empty() => Ok(()),
        Ok(moves) => st.pg.add_moves(repo, to, &moves).await,
        Err(e) => Err(e),
    };
    if let Err(e) = kept {
        tracing::warn!(%repo, error = %e, "looking for moved files failed");
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct AdvanceBody {
    /// Default: the backup remote.
    #[serde(default)]
    remote: Option<String>,
    /// Default: `main`.
    #[serde(default)]
    branch: Option<String>,
}

/// `POST /v1/repos/{name}/trunk/advance`: `200` with the `Advance` (fast-forwarded, rewritten,
/// up to date, or ahead: the remote is behind trunk), `409` with both heads when they diverged,
/// `400` without a remote. A trunk that moved is pushed to the backup as a merge is.
pub(crate) async fn post_advance(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    body: Option<Json<AdvanceBody>>,
) -> std::result::Result<Response, ApiError> {
    let b = body.map(|Json(b)| b).unwrap_or_default();
    let remote = match b.remote.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => r.to_owned(),
        None => st.pg.backup_state(&repo).await?.remote.ok_or_else(|| {
            AvError::Invalid(format!(
                "repo {repo} has no backup remote: name one (`av repo advance {repo} --remote URL`)"
            ))
        })?,
    };
    let branch = b.branch.as_deref().unwrap_or(ADVANCE_BRANCH);
    let shown_remote = without_credentials(&remote);
    let action = BackupAction::Advance {
        remote: &shown_remote,
        branch,
    };
    guard(&st, &repo, action).await?;
    let outcome = advance_trunk(&st, &repo, &remote, &shown_remote, branch).await?;
    Ok(advanced(&st, &repo, branch, outcome))
}

/// The answer to an advance; a trunk that moved is pushed to the backup.
pub(crate) fn advanced(st: &AppState, repo: &str, branch: &str, outcome: Advance) -> Response {
    if let Advance::Diverged {
        trunk,
        remote: theirs,
    } = &outcome
    {
        let error = format!(
            "trunk ({}) and the remote's {branch} ({}) have diverged: neither contains the other; trunk is unchanged",
            short(&trunk.0),
            short(&theirs.0)
        );
        let body = json!({"outcome": "diverged", "trunk": trunk, "remote": theirs, "error": error});
        return (StatusCode::CONFLICT, Json(body)).into_response();
    }
    if matches!(
        outcome,
        Advance::FastForwarded { .. } | Advance::Rewritten { .. }
    ) {
        spawn_backup(st, repo);
    }
    Json(outcome).into_response()
}

fn short(hex: &str) -> &str {
    &hex[..hex.len().min(12)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_caps_at_300s() {
        let secs: Vec<u64> = (0..12).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(secs, [0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
        assert_eq!(backoff(200), MAX_BACKOFF, "no overflow");
    }
}
