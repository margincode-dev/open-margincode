//! Records the write screen held (`margincode_core::screen`): listed for a person and released by
//! one. No MCP tool offers these routes, but any holder of the daemon's token can call them
//! (Community has one shared token and no guard by default); a daemon built on Margincode limits
//! who lists them with `Guarded::ReadHeld` and who releases with `Guarded::ReleaseHeld`.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use margincode_core::AvError;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::api::rec_handle;
use crate::error::ApiResult;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/repos/{name}/held", get(list))
        .route("/v1/records/{id}/release", post(release))
}

/// The repo's held records, oldest first.
async fn list(State(st): State<AppState>, Path(repo): Path<String>) -> ApiResult<Value> {
    if !st.store.list_repos().await?.iter().any(|r| r.name == repo) {
        return Err(AvError::NotFound(format!("repo {repo}")).into());
    }
    let what = crate::HeldRead::List;
    st.ask_guard(crate::Guarded::ReadHeld { repo: &repo, what })
        .await
        .map_err(|reason| {
            AvError::IllegalState(format!("cannot list the held records of {repo}: {reason}"))
        })?;
    let mut held = vec![];
    for r in st.pg.held_records(&repo).await? {
        let task = st.store.get_task(r.task_id).await?;
        held.push(json!({
            "id": r.id, "handle": rec_handle(r.id), "kind": r.kind.as_str(),
            "summary": r.summary, "reason": r.held_reason, "author": r.author_agent,
            "task": task.slug, "created_at": r.created_at, "source": r.source,
            "outside": r.outside,
        }));
    }
    Ok(Json(json!({ "held": held })))
}

#[derive(Deserialize)]
struct ReleaseBody {
    by: String,
}

/// A person releases a held record (`rec:<hex>`, a hex prefix or the full id): 422 when it is
/// not held or the guard refuses (`Guarded::ReleaseHeld`). `superseded` is the record it
/// supersedes now: none, with a `note`, when the one it named has had another successor since.
async fn release(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(b): Json<ReleaseBody>,
) -> ApiResult<Value> {
    let by = b.by.trim();
    if by.is_empty() {
        return Err(AvError::Invalid("a release names who releases it (`by`)".into()).into());
    }
    let named = id.trim();
    let rec = st
        .store
        .find_record(named.strip_prefix("rec:").unwrap_or(named))
        .await?;
    let shown = rec_handle(rec.id);
    if !rec.held() {
        return Err(AvError::IllegalState(format!("{shown} is not held for a person")).into());
    }
    st.ask_guard(crate::Guarded::ReleaseHeld { record: &rec, by })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot release {shown}: {reason}")))?;
    let released = st.pg.release_record(rec.id, by).await?;
    let mut out = json!({
        "id": released.id, "handle": shown, "released_at": released.released_at,
        "released_by": released.released_by, "superseded": released.supersedes.map(rec_handle),
    });
    match (rec.supersedes, released.supersedes) {
        (Some(named), None) => {
            out["note"] = json!(format!(
                "{} has another successor since, so {shown} was released superseding nothing",
                rec_handle(named)
            ));
        }
        (Some(_), Some(_)) => {
            // what answering would have done (`questions::answer`)
            if let Some(q) = crate::questions::answered_question(&st, &released).await? {
                let task = st.store.get_task(q.task_id).await?;
                crate::questions::tell_answered(&st, &task.repo, &q, &released).await;
            }
        }
        _ => {}
    }
    Ok(Json(out))
}
