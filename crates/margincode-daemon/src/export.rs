//! `GET /v1/repos/{name}/export`: every record of a repository, of every task and every state,
//! as newline-delimited JSON (`docs/record-format.md`). Read-only. A header line, then one line
//! per record, oldest first, each with its task and its verdicts. The records are read a page at
//! a time while the answer is written, up to the newest when the export began; the header's count
//! is taken then too. A record whose transaction was still open at that moment (`created_at` is
//! the transaction's start) can be added or left out, so the count may differ from the lines.

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures::{StreamExt, stream};
use std::collections::HashMap;

use margincode_core::{AvError, RecordId, Result, private};
use margincode_store::ExportKey;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiError;

pub const FORMAT: &str = "margincode-records";
pub const VERSION: u32 = 1;
/// Records read per query, by default and at most.
const PAGE: i64 = 500;
/// The smallest page a caller may ask for: each page sorts the repository's records again.
const MIN_PAGE: i64 = 50;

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
    let page = q.page.unwrap_or(PAGE).clamp(MIN_PAGE, PAGE);
    let (count, last) = st.pg.export_bounds(&repo).await?;
    let head = json!({
        "format": FORMAT,
        "version": VERSION,
        "repo": repo,
        "exported_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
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

/// Evidence is stored as the dream cited it, a quote of code word for word included, without
/// the checks a record's text has; the export gives each quote those: `<private>` spans become
/// `[private]` and key-shaped strings are blanked (unless the secret check is off).
fn clean_quotes(st: &AppState, evidence: &mut Value) {
    for entry in evidence.as_array_mut().into_iter().flatten() {
        if let Some(quote) = entry["quote"].as_str() {
            let stripped = private::strip(quote);
            entry["quote"] = json!(st.pg.blank_secrets(&stripped));
        }
    }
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
        clean_quotes(st, &mut v["evidence"]);
        v["reviews"] = json!(reviews);
        for r in v["reviews"].as_array_mut().into_iter().flatten() {
            clean_quotes(st, &mut r["evidence"]);
        }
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
