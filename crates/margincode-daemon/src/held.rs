//! Records the write screen held (`margincode_core::screen`), a dream's `suspect` verdict or a
//! person by hand: listed for a person, held and released by one; and records a person removes
//! for good. No MCP tool offers these routes, but any holder of the daemon's token can call them
//! (Community has one shared token and no guard by default); a daemon built on Margincode limits
//! who lists them with `Guarded::ReadHeld`, who holds with `Guarded::HoldRecord`, who releases
//! with `Guarded::ReleaseHeld` and who removes with `Guarded::RemoveRecord`.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use margincode_core::history::MINED_AUTHOR;
use margincode_core::{AvError, Record, Result};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::rec_handle;
use crate::error::ApiResult;
use crate::{AppState, history, import_notes, seed};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/repos/{name}/held", get(list))
        .route("/v1/records/{id}/release", post(release))
        .route("/v1/records/{id}/hold", post(hold))
        .route("/v1/records/{id}/remove", post(remove))
}

/// What a removed record's body keeps: where an import read it, so that the next one skips it.
pub(crate) fn origin(author: &str, body: &str) -> Option<String> {
    match author {
        MINED_AUTHOR => history::origin(body),
        seed::AUTHOR => seed::origin(body),
        import_notes::AUTHOR => import_notes::origin(body),
        _ => None,
    }
}

/// The record a person named: `rec:<hex>`, a hex prefix or the full id.
async fn named(st: &AppState, id: &str) -> Result<Record> {
    let id = id.trim();
    st.store
        .find_record(id.strip_prefix("rec:").unwrap_or(id))
        .await
}

pub(crate) fn not_removed(rec: &Record) -> Result<()> {
    if rec.removed_at.is_some() {
        let shown = rec_handle(rec.id);
        return Err(AvError::IllegalState(format!(
            "{shown} was removed by a person"
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
struct HoldBody {
    by: String,
    reason: String,
}

/// The most characters of a reason a person gives for a hold by hand.
const MAX_HOLD_REASON: usize = 200;

/// A person holds a record by hand (`rec:<hex>`, a hex prefix or the full id), as the write
/// screen holds one: `hold` is `held`, or `already held` (the first reason is kept). `reason`
/// is one line of 1 to 200 characters once hidden characters are removed; 422 when the guard
/// refuses (`Guarded::HoldRecord`).
async fn hold(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(b): Json<HoldBody>,
) -> ApiResult<Value> {
    let by = b.by.trim();
    if by.is_empty() {
        return Err(AvError::Invalid("a hold names who holds it (`by`)".into()).into());
    }
    let reason = margincode_core::hidden::strip(&b.reason);
    let reason = reason.trim();
    if reason.is_empty()
        || reason.chars().count() > MAX_HOLD_REASON
        || reason.chars().any(char::is_control)
    {
        return Err(AvError::Invalid(format!(
            "a hold gives a reason: one line of 1 to {MAX_HOLD_REASON} characters"
        ))
        .into());
    }
    let rec = named(&st, &id).await?;
    not_removed(&rec)?;
    let shown = rec_handle(rec.id);
    st.ask_guard(crate::Guarded::HoldRecord { record: &rec, by })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot hold {shown}: {reason}")))?;
    let (now, stored) = st
        .pg
        .hold_by_person(rec.id, &margincode_core::screen::by_person(reason), by)
        .await?;
    Ok(Json(json!({
        "id": rec.id, "handle": shown, "reason": stored,
        "hold": if now { "held" } else { "already held" },
    })))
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
    Ok(Json(
        json!({ "held": held, "suspected": suspected(&st, &repo).await? }),
    ))
}

/// The `suspect` verdicts that wait for a person and did not hold their record: past the run's
/// cap (`why`: `cap`), or on a record a person released once (`released`, with who did).
async fn suspected(st: &AppState, repo: &str) -> Result<Vec<Value>> {
    let mut out = vec![];
    for v in st
        .pg
        .list_verdicts(repo, Some("proposed"), None, None, 1000)
        .await?
    {
        if v.verdict != "suspect" || v.holds {
            continue;
        }
        let r = st.store.get_record(v.record_id).await?;
        if r.held() {
            continue;
        }
        let mut entry = json!({
            "verdict": crate::dream::vd_handle(v.id), "record": rec_handle(r.id),
            "kind": r.kind.as_str(), "summary": r.summary, "reason": v.reason,
            "by": v.author_agent, "dream": v.dream_id, "created_at": v.created_at,
            "why": if r.released_at.is_some() { "released" } else { "cap" },
        });
        if let Some(by) = &r.released_by {
            entry["released_by"] = json!(by);
        }
        out.push(entry);
    }
    Ok(out)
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
    let rec = named(&st, &id).await?;
    not_removed(&rec)?;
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

#[derive(Deserialize)]
struct RemoveBody {
    by: String,
    /// Say what would go, and write nothing.
    #[serde(default)]
    dry_run: bool,
}

/// A person removes a record for good (`rec:<hex>`, a hex prefix or the full id;
/// `PgStore::remove_record`): `remove` is `removed`, or `already removed`. `related` names the
/// records that may hold the same words, which stay, and `rules` the rules made from it, which
/// stay too. A dry run (`would be removed`) also shows the `record`. 422 when the guard refuses
/// (`Guarded::RemoveRecord`) or the record is of a kind that cannot go.
async fn remove(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(b): Json<RemoveBody>,
) -> ApiResult<Value> {
    let by = b.by.trim();
    if by.is_empty() {
        return Err(AvError::Invalid("a removal names who removes it (`by`)".into()).into());
    }
    let rec = named(&st, &id).await?;
    let shown = rec_handle(rec.id);
    st.ask_guard(crate::Guarded::RemoveRecord { record: &rec, by })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot remove {shown}: {reason}")))?;
    let origin = origin(&rec.author_agent, &rec.body);
    // an import reads what is here first: a record removed while it runs would come back
    let _importing = import_notes::IMPORTING.lock().await;
    let done = st
        .pg
        .remove_record(rec.id, &origin.unwrap_or_default(), by, b.dry_run)
        .await?;
    let related: Vec<Value> = done
        .related
        .iter()
        .map(|r| {
            json!({"id": r.id, "handle": rec_handle(r.id), "kind": r.kind.as_str(),
                   "summary": r.summary, "why": r.why})
        })
        .collect();
    let rules: Vec<Value> = done
        .rules
        .iter()
        .map(|c| json!({"handle": c.handle(), "text": c.text}))
        .collect();
    let mut out = json!({
        "id": rec.id, "handle": shown, "related": related, "rules": rules,
        "remove": match (done.already, b.dry_run) {
            (true, _) => "already removed",
            (false, true) => "would be removed",
            (false, false) => "removed",
        },
    });
    if b.dry_run && !done.already {
        out["record"] = json!(rec);
    }
    Ok(Json(out))
}
