//! `GET /v1/repos/{name}/memory`: a repository's memory as a graph, for the dashboard's Memory
//! view. Read-only. Nodes are the newest [`CAP`] decisions, dead ends and notes (superseded ones
//! too, so a correction links to what it replaced) and the files and symbols they are anchored
//! to; the page lays them out.
//!
//! A record's state is the first that holds: `corrected` (a newer record supersedes it), `hidden`
//! (its verdict in effect is `duplicate` or `outdated`), `disputed` (that verdict is `disputed`,
//! or an agreed `conflict` overrules it, named in `overruled`), `reverted` (its task's merge was
//! reverted after it was written), `anchor_gone` and `code_changed` (its anchored code on `main`
//! now against what it, or a `confirmed` verdict, saw; not for work still under way, whose code
//! is not on `main`), else `current`.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::{Path, Query, State};
use margincode_core::standing::{EffectiveVerdict, Origin, VerdictKind, standing};
use margincode_core::{Anchor, AvError, Record};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::api::rec_handle;
use crate::error::ApiResult;

/// The most records one answer carries, newest first.
pub(crate) const CAP: usize = 400;

#[derive(Deserialize)]
pub(crate) struct GraphQuery {
    limit: Option<usize>,
}

pub(crate) async fn graph(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<GraphQuery>,
) -> ApiResult<Value> {
    if !st.store.list_repos().await?.iter().any(|r| r.name == repo) {
        return Err(AvError::NotFound(format!("repo {repo}")).into());
    }
    let cap = q.limit.unwrap_or(CAP).clamp(1, CAP);
    let (recs, truncated) = st.pg.memory_records(&repo, cap).await?;
    let ids: Vec<_> = recs.iter().map(|(r, _)| r.id).collect();
    let origins = st.store.record_origins(&ids).await?;
    let trunk = st.vcs.trunk(&repo).await?;

    let mut records = Vec::with_capacity(recs.len());
    let mut files: BTreeMap<&str, usize> = BTreeMap::new();
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    // one lookup per anchor on main: records share files and symbols
    let mut on_main: HashMap<Anchor, Option<String>> = HashMap::new();
    for (rec, slug) in &recs {
        let facts = origins.get(&rec.id);
        let verdict = facts.and_then(|f| f.verdict.as_ref());
        let overruled = facts.map(|f| f.overruled.as_slice()).unwrap_or_default();
        let origin = facts.map(|f| standing(f, rec.kind, rec.created_at).origin);
        let state = if rec.superseded_by.is_some() {
            "corrected"
        } else if verdict.is_some_and(|v| v.kind.hides()) {
            "hidden"
        } else if verdict.is_some_and(|v| v.kind == VerdictKind::Disputed) || !overruled.is_empty()
        {
            "disputed"
        } else if origin == Some(Origin::Reverted) {
            "reverted"
        } else if origin == Some(Origin::Open) || rec.anchors.is_empty() {
            // work under way: its code is not on main yet
            "current"
        } else {
            let mut now = Vec::with_capacity(rec.anchors.len());
            for a in &rec.anchors {
                if !on_main.contains_key(a) {
                    let h = st
                        .packer
                        .anchor_hashes_on_main(&repo, &trunk, std::slice::from_ref(a))
                        .await;
                    on_main.insert(a.clone(), h.into_iter().next().flatten());
                }
                now.push(on_main[a].clone());
            }
            if now.iter().any(Option::is_none) {
                "anchor_gone"
            } else if code_changed(rec, verdict, &now) {
                "code_changed"
            } else {
                "current"
            }
        };
        *counts.entry(state).or_default() += 1;
        for a in &rec.anchors {
            *files.entry(a.path.as_str()).or_default() += 1;
        }
        records.push(json!({
            "id": rec_handle(rec.id),
            "kind": rec.kind,
            "summary": rec.summary,
            "author": rec.author_agent,
            "created_at": rec.created_at,
            "task": slug,
            "state": state,
            "origin": origin.map(Origin::as_str),
            "verdict": verdict.map(|v| json!({"kind": v.kind, "reason": v.reason})),
            "overruled": overruled.iter().map(|o| json!({"rule": o.rule, "reason": o.reason})).collect::<Vec<_>>(),
            "supersedes": rec.supersedes.map(rec_handle),
            "anchors": rec.anchors,
        }));
    }
    Ok(Json(json!({
        "repo": repo,
        "commit": trunk.0,
        "truncated": truncated,
        "counts": counts,
        "files": files.len(),
        "records": records,
    })))
}

/// Whether the anchored code on `main` (`now`) differs from what a `confirmed` verdict saw, or
/// else from what the record saw when it was written.
fn code_changed(rec: &Record, verdict: Option<&EffectiveVerdict>, now: &[Option<String>]) -> bool {
    let seen = verdict
        .filter(|v| v.kind == VerdictKind::Confirmed)
        .map(|v| v.anchor_hashes.as_slice());
    crate::dream::changed_since(seen, None, &rec.anchor_hashes, now)
}
