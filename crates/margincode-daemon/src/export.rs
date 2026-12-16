//! `GET /v1/repos/{name}/export`: every record of a repository, of every task and every state,
//! as newline-delimited JSON (`docs/record-format.md`). Read-only. A header line, then one line
//! per record, oldest first, each with its task and its verdicts. The records are read a page at
//! a time while the answer is written; those written after the export began are left out.

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures::{StreamExt, stream};
use std::collections::HashMap;

use margincode_core::{AvError, RecordId, Result};
use margincode_store::ExportKey;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiError;

pub const FORMAT: &str = "margincode-records";
pub const VERSION: u32 = 1;
/// Records read per query, by default and at most.
const PAGE: i64 = 500;

#[derive(Deserialize)]
pub(crate) struct ExportQuery {
    page: Option<i64>,
}

pub(crate) async fn export(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ExportQuery>,
) -> std::result::Result<Response, ApiError> {
    if !st.store.list_repos().await?.iter().any(|r| r.name == repo) {
        return Err(AvError::NotFound(format!("repo {repo}")).into());
    }
    let page = q.page.unwrap_or(PAGE).clamp(1, PAGE);
    let (count, last) = st.pg.export_bounds(&repo).await?;
    let head = json!({
        "format": FORMAT,
        "version": VERSION,
        "repo": repo,
        "exported_at": chrono::Utc::now(),
        "records": count,
    });
    let first = stream::once(async move { Ok::<_, AvError>(format!("{head}\n")) });
    let rest = stream::try_unfold(
        (st, repo, last, None::<ExportKey>),
        move |(st, repo, last, after)| async move {
            let Some(last) = last else { return Ok(None) };
            if after == Some(last) {
                return Ok(None);
            }
            let text = lines(&st, &repo, after, last, page).await?;
            Ok(text.map(|(text, key)| (text, (st, repo, Some(last), Some(key)))))
        },
    );
    Ok((
        [(header::CONTENT_TYPE, "application/x-ndjson")],
        Body::from_stream(first.chain(rest)),
    )
        .into_response())
}

/// One page as lines, and the key of its last record; `None` when nothing is left.
async fn lines(
    st: &AppState,
    repo: &str,
    after: Option<ExportKey>,
    last: ExportKey,
    page: i64,
) -> Result<Option<(String, ExportKey)>> {
    let recs = st.pg.export_records(repo, after, last, page).await?;
    let Some((newest, _)) = recs.last() else {
        return Ok(None);
    };
    let key = (newest.created_at, newest.id.0);
    let ids: Vec<_> = recs.iter().map(|(r, _)| r.id).collect();
    let mut verdicts: HashMap<RecordId, Vec<Value>> = HashMap::new();
    for (v, reviews) in st.pg.verdicts_on(&ids).await? {
        let on = verdicts.entry(v.record_id).or_default();
        let mut v = json!(v);
        v["reviews"] = json!(reviews);
        on.push(v);
    }
    let mut text = String::new();
    for (rec, task) in recs {
        let on = verdicts.remove(&rec.id).unwrap_or_default();
        let mut line = json!(rec);
        line["task"] = json!(task);
        line["verdicts"] = Value::Array(on);
        text.push_str(&line.to_string());
        text.push('\n');
    }
    Ok(Some((text, key)))
}
