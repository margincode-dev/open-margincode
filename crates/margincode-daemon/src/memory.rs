//! A repository's memory without a task: an agent working in its own checkout records what it
//! learns and reads what others learned, with no `av task start`.
//!
//! As mining does (`history.rs`), the records live on one task per repo (`memory`, owned by
//! `memory`, merged at once, no workspace). Before every write and every pack the task's head is
//! set to `main` and its index overlay is kept empty (`follow_main`), so anchors are resolved and
//! hashed and code is read at `main`, and a record written today is flagged once `main` changes
//! its code. `POST /v1/repos/{name}/records` takes decisions, dead ends and notes and `GET` counts
//! them; `GET /v1/repos/{name}/context` is the pack; `GET /v1/repos/{name}/records/at` what the
//! pre-read hook shows; `GET /v1/repos/{name}/items/{id}` expands an id either showed.

use axum::Json;
use axum::extract::{Path, Query, State};
use margincode_core::{Advance, AvError, RecordKind, Result, Task, without_credentials};
use margincode_pack::{Pack, PackRequest};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Instant;

use crate::AppState;
use crate::api::{
    ContextQuery, ExpandQuery, RecordBody, RecordsAtQuery, refuse_question, superseded_by_task,
    with_main_health, write_record,
};
use crate::error::ApiResult;
use crate::history::{ensure_holding_task, holding_task, is_holding};

pub const SLUG: &str = "memory";
pub const OWNER: &str = "memory";
pub const TITLE: &str = "Memory";
/// Shown as the Task's Goal in every memory pack: written for the agent reading it.
const GOAL: &str = "No task: you work in your own checkout. This is what agents learned about \
                    this repository. Record what you learn with av record (no task needed).";

/// How often a memory pack may start bringing main up to the checkout (`follow_checkout`).
pub const FOLLOW_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

/// When each repo last started following its checkout; `None` for a repo whose Vcs cannot name
/// trunk's branch, which is not asked again.
pub(crate) type Followed = std::sync::Arc<std::sync::Mutex<HashMap<String, Option<Instant>>>>;

/// Two first writes at once would both make a memory task.
static MAKING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The repo's memory task, made when there is none. An unknown repo is `NotFound` before
/// anything is made.
async fn memory_task(st: &AppState, repo: &str) -> Result<Task> {
    st.vcs.trunk(repo).await?;
    match holding_task(st, repo, SLUG, OWNER, TITLE).await? {
        Some(t) => Ok(t),
        None => {
            let _one = MAKING.lock().await;
            ensure_holding_task(st, repo, SLUG, OWNER, TITLE, GOAL).await
        }
    }
}

pub(crate) fn is_memory(task: &Task) -> bool {
    task.owner_agent == OWNER && task.title == TITLE && is_holding(task)
}

/// Moves the memory task's head to `main` and keeps its index view `main`'s: an overlay row
/// with no paths, its `main_at` following `main`, so nothing a task overlay pins is ever kept.
/// Caller holds `lock_task`; `task` may have been read before it.
pub(crate) async fn follow_main(st: &AppState, task: &Task) -> Result<Task> {
    let trunk = st.vcs.trunk(&task.repo).await?;
    let task = st.store.get_task(task.id).await?;
    st.index
        .ensure_overlay(&task.repo, &task.slug, &trunk)
        .await?;
    st.index.clear_overlay(&task.repo, &task.slug).await?;
    if let Some(t) = st.index.scope_change(&task.repo, "main").await? {
        st.index
            .set_overlay_main_at(&task.repo, &task.slug, &t)
            .await?;
    }
    if task.head_change == trunk {
        return Ok(task);
    }
    st.store.set_head(task.id, &trunk, &[]).await?;
    st.store.get_task(task.id).await
}

pub(crate) async fn post_record(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    headers: axum::http::HeaderMap,
    ext: axum::http::Extensions,
    Json(mut b): Json<RecordBody>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    refuse_question(b.kind)?;
    memory_kind(b.kind)?;
    margincode_core::check_draft(b.draft, b.kind, b.supersedes.is_some())?;
    b.agent = b.agent.trim().to_owned();
    let agent = b.agent.clone();
    if agent.is_empty() {
        return Err(AvError::Invalid("a record names its agent".into()).into());
    }
    st.may_act_as(&agent).await?;
    let task = memory_task(&st, &repo).await?;
    let _guard = st.lock_task(task.id).await;
    let task = follow_main(&st, &task).await?;
    if let Some(named) = b.supersedes.as_deref() {
        let old = superseded_by_task(&st, &task, named, b.kind, &agent).await?;
        crate::api::guard_supersede(&st, &task, &old, &agent, false).await?;
    }
    let receipt_arg = b.receipt.clone();
    let writer = crate::provenance::Writer::of(&ext, &headers);
    let (record, warnings) = write_record(&st, &task, b, writer).await?;
    let receipt = match &receipt_arg {
        Some(r) => st.store.get_receipt(r).await?["id"].clone(),
        None => Value::Null,
    };
    let mut out = serde_json::to_value(&record).map_err(|e| AvError::Store(e.to_string()))?;
    out["receipt"] = receipt;
    out["warnings"] = json!(warnings);
    out["task"] = json!(format!("{repo}/{}", task.slug));
    crate::api::tell_held(&mut out, &record);
    Ok(Json(out))
}

/// How many records the repo's memory holds, 0 before it has a memory task (none is made):
/// what the Stop hook compares with the count at session start.
pub(crate) async fn record_count(
    State(st): State<AppState>,
    Path(repo): Path<String>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    let task = holding_task(&st, &repo, SLUG, OWNER, TITLE).await?;
    let records = match &task {
        Some(t) => st.store.count_task_records(t.id).await?,
        None => 0,
    };
    Ok(Json(
        json!({"task": task.map(|t| t.id), "records": records}),
    ))
}

pub(crate) async fn context(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ContextQuery>,
) -> ApiResult<Pack> {
    // `pack_for_task` follows main under the task's lock
    let task = memory_task(&st, &repo).await?;
    let seen = q.seen();
    let req = PackRequest {
        own_checkout: true,
        remote_checkout: false,
        ..q.pack_request(task.id)
    };
    let (_, pack) = crate::api::pack_for_task(&st, task.id, req).await?;
    if let Some(seen) = seen {
        seen.note(&st, task.id, None);
    }
    // after the pack, which reads main as it is: the next one reads the advanced main
    follow_checkout(&st, &repo).await;
    Ok(Json(with_main_health(&st, task.id, pack).await))
}

pub(crate) async fn records_at(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<RecordsAtQuery>,
) -> ApiResult<margincode_pack::RecordsAt> {
    let task = memory_task(&st, &repo).await?;
    {
        let _guard = st.lock_task(task.id).await;
        follow_main(&st, &task).await?;
    }
    let session = q.session.as_deref().filter(|s| !s.trim().is_empty());
    let path = q.path.trim().trim_start_matches("./");
    let answer = st.packer.memory_records_at(task.id, path, session).await?;
    if let Some(seen) = crate::sessions::Seen::of(session, q.tool.as_deref(), q.model.as_deref()) {
        crate::outcomes::note_read(&st, task.id, path, false);
        seen.note(&st, task.id, Some((path, &answer.shown)));
    }
    Ok(Json(answer))
}

/// `av expand` of an id a memory pack or the pre-read hook showed.
pub(crate) async fn expand(
    State(st): State<AppState>,
    Path((repo, item_id)): Path<(String, String)>,
    Query(q): Query<ExpandQuery>,
) -> ApiResult<Value> {
    let task = memory_task(&st, &repo).await?;
    {
        let _guard = st.lock_task(task.id).await;
        follow_main(&st, &task).await?;
    }
    Ok(Json(
        crate::api::expand_item(&st, task.id, &item_id, q, true).await?,
    ))
}

/// Without tasks main only moves when someone advances it, while the person commits in the
/// checkout the repo was imported from. So a memory pack starts, at most once per
/// `follow_interval`, a background fast-forward of trunk from that checkout's trunk branch:
/// the next pack reads the new main. Only a source on this machine (`local_remote`: a path, a
/// Windows drive or `file://`): a repo imported from a network URL keeps its main. The daemon's
/// own advance, as before a backup push, so the guard is not asked. A diverged checkout or a
/// failure is logged and otherwise ignored; a Vcs that cannot name trunk's branch (the trait's
/// default) is logged once, and that repo is not followed until the daemon restarts.
async fn follow_checkout(st: &AppState, repo: &str) {
    {
        let mut followed = st.followed.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        match followed.get(repo) {
            Some(None) => return,
            Some(Some(at)) if now.duration_since(*at) < st.follow_interval => return,
            _ => {}
        }
        followed.insert(repo.to_owned(), Some(now));
    }
    let Ok(repos) = st.store.list_repos().await else {
        return;
    };
    let Some(source) = repos
        .into_iter()
        .find(|r| r.name == repo)
        .and_then(|r| r.git_source)
        .and_then(|s| margincode_core::local_remote(&s).map(str::to_owned))
    else {
        return;
    };
    let branch = match st.vcs.trunk_branch(repo).await {
        Ok(branch) => branch,
        Err(e) => {
            tracing::warn!(%repo, error = %e, "cannot follow the checkout: trunk's branch is unknown");
            let mut followed = st.followed.lock().unwrap_or_else(|e| e.into_inner());
            followed.insert(repo.to_owned(), None);
            return;
        }
    };
    let (st, repo) = (st.clone(), repo.to_owned());
    tokio::spawn(async move {
        match crate::backup::advance_trunk(&st, &repo, &source, &source, &branch).await {
            Ok(Advance::FastForwarded { .. }) => {
                crate::backup::spawn_backup(&st, &repo);
                if let Err(e) = follow_after_advance(&st, &repo).await {
                    tracing::warn!(%repo, error = %e, "memory did not follow the advance");
                }
            }
            Ok(Advance::Diverged { trunk, remote }) => tracing::warn!(
                %repo, trunk = %trunk.0, checkout = %remote.0,
                "not following the checkout: main and its {branch} have diverged"
            ),
            Ok(_) => {}
            Err(e) => tracing::warn!(
                %repo, error = %without_credentials(&e.to_string()),
                "following the checkout failed"
            ),
        }
    });
}

/// The memory task follows the main an advance made, as the next memory call would.
pub(crate) async fn follow_after_advance(st: &AppState, repo: &str) -> Result<()> {
    if let Some(task) = holding_task(st, repo, SLUG, OWNER, TITLE).await? {
        let _guard = st.lock_task(task.id).await;
        follow_main(st, &task).await?;
    }
    Ok(())
}

/// What a repo's memory takes: an intent, a review and the rest belong to a task.
fn memory_kind(kind: RecordKind) -> Result<()> {
    match kind {
        RecordKind::Decision | RecordKind::Attempt | RecordKind::Note => Ok(()),
        k => Err(AvError::Invalid(format!(
            "a {} belongs to a task (av task start); without one, av records a decision, an \
             attempt (dead end) or a note",
            k.as_str()
        ))),
    }
}
