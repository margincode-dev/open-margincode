//! A repository's memory without a task: an agent working in its own checkout records what it
//! learns and reads what others learned, with no `av task start`.
//!
//! As mining does (`history.rs`), the records live on one task per repo (`memory`, owned by
//! `memory`, merged at once, no workspace). Before every write and every pack the task's head is
//! set to `main` and its index overlay is kept empty, so anchors are resolved and hashed and code
//! is read at `main`, and a record written today is flagged once `main` changes its code. `POST /v1/repos/{name}/records` takes decisions, dead
//! ends and notes; `GET /v1/repos/{name}/context` is the pack; `GET
//! /v1/repos/{name}/records/at` what the pre-read hook shows.

use axum::Json;
use axum::extract::{Path, Query, State};
use margincode_core::{AvError, RecordKind, Result, Task};
use margincode_pack::{Pack, PackRequest};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{
    ContextQuery, RecordBody, RecordsAtQuery, refuse_question, superseded_by_task,
    with_main_health, write_record,
};
use crate::error::ApiResult;
use crate::history::{ensure_holding_task, holding_task};

pub const SLUG: &str = "memory";
pub const OWNER: &str = "memory";
pub const TITLE: &str = "Memory";
/// Shown as the Task's Goal in every memory pack: written for the agent reading it.
const GOAL: &str = "No task: you work in your own checkout. This is what agents learned about \
                    this repository. Record what you learn with av record (no task needed).";

/// Two first writes at once would both make a memory task.
static MAKING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The repo's memory task, made when there is none, with its head at `main`. An unknown repo is
/// `NotFound` before anything is made.
async fn at_main(st: &AppState, repo: &str) -> Result<Task> {
    let trunk = st.vcs.trunk(repo).await?;
    let task = match holding_task(st, repo, SLUG, OWNER, TITLE).await? {
        Some(t) => t,
        None => {
            let _one = MAKING.lock().await;
            ensure_holding_task(st, repo, SLUG, OWNER, TITLE, GOAL).await?
        }
    };
    let _guard = st.lock_task(task.id).await;
    // an empty overlay makes the task's index view `main`'s
    crate::indexing::init_task_overlay(st, repo, &task.slug, &trunk).await?;
    let task = st.store.get_task(task.id).await?;
    if task.head_change == trunk {
        return Ok(task);
    }
    st.store.set_head(task.id, &trunk, &[]).await?;
    st.store.get_task(task.id).await
}

pub(crate) async fn post_record(
    State(st): State<AppState>,
    Path(repo): Path<String>,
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
    let task = at_main(&st, &repo).await?;
    let _guard = st.lock_task(task.id).await;
    if let Some(named) = b.supersedes.as_deref() {
        let old = superseded_by_task(&st, &task, named, b.kind, &agent).await?;
        crate::api::guard_supersede(&st, &task, &old, &agent, false).await?;
    }
    let receipt_arg = b.receipt.clone();
    let (record, warnings) = write_record(&st, &task, b).await?;
    let receipt = match &receipt_arg {
        Some(r) => st.store.get_receipt(r).await?["id"].clone(),
        None => Value::Null,
    };
    let mut out = serde_json::to_value(&record).map_err(|e| AvError::Store(e.to_string()))?;
    out["receipt"] = receipt;
    out["warnings"] = json!(warnings);
    out["task"] = json!(format!("{repo}/{}", task.slug));
    Ok(Json(out))
}

pub(crate) async fn context(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ContextQuery>,
) -> ApiResult<Pack> {
    let task = at_main(&st, &repo).await?;
    let req = PackRequest {
        own_checkout: true,
        remote_checkout: false,
        ..q.pack_request(task.id)
    };
    let (_, pack) = crate::api::pack_for_task(&st, task.id, req).await?;
    Ok(Json(with_main_health(&st, task.id, pack).await))
}

pub(crate) async fn records_at(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<RecordsAtQuery>,
) -> ApiResult<margincode_pack::RecordsAt> {
    let task = at_main(&st, &repo).await?;
    let session = q.session.as_deref().filter(|s| !s.trim().is_empty());
    let path = q.path.trim().trim_start_matches("./");
    let answer = st.packer.memory_records_at(task.id, path, session).await?;
    if session.is_some() {
        crate::outcomes::note_read(&st, task.id, path, false);
    }
    Ok(Json(answer))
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
