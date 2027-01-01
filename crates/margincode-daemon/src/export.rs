//! `GET /v1/repos/{name}/export`: every record of a repository, of every task and every state,
//! as newline-delimited JSON (`docs/record-format.md`). Read-only. A header line, then one line
//! per record, oldest first, each with its task and its verdicts, then an end line counting the
//! record lines written, so a reader can tell a whole answer from one cut short. The records are
//! read a page at a time while the answer is written, up to the newest when the export began;
//! the header's count is taken then too. A record whose transaction was still open at that moment
//! (`created_at` is the transaction's start) can be added or left out, so the header's count may
//! differ from the lines; the end line's never does.
//!
//! With `held=false` the records held now (`Record::held`) are left out, with their verdicts,
//! and a task whose text is held (`screen::task_text_held`) is written with `screen::HELD_TEXT`
//! for its title and goal and `screen::HELD_SLUG` for its slug; the header says `"held": false` and the end line counts the records
//! left out (`held_left_out`). Not a complete backup.
//!
//! Before the first line the guard is asked (`Guarded::ReadHeld`, as held records are in it, or
//! `HeldRead::ExportWithoutHeld` with `held=false`), and one export of a repository runs at a
//! time, in either mode: a second is HTTP 429 until the first ends. A caller the guard refuses
//! the full export but allows the one without held records is refused only while a record is
//! held: with none the two hold the same, and the answer is the one it may have, so a record held
//! while it is written is left out.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures::{StreamExt, stream};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use margincode_core::{AvError, RecordId, Result, TaskId, private, screen};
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

/// The repositories an export is being written for: one at a time each, since every page sorts
/// the repository's records.
pub(crate) type Running = Arc<Mutex<HashSet<String>>>;

/// A repository's place in `Running`, given back when the answer's stream is dropped: at its
/// end, on a store error, or when the client goes away.
struct Permit {
    running: Running,
    repo: String,
}

impl Permit {
    fn take(running: &Running, repo: &str) -> Option<Self> {
        let mut set = running.lock().unwrap_or_else(|e| e.into_inner());
        set.insert(repo.to_owned()).then(|| Self {
            running: running.clone(),
            repo: repo.to_owned(),
        })
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut set = self.running.lock().unwrap_or_else(|e| e.into_inner());
        set.remove(&self.repo);
    }
}

#[derive(Deserialize)]
pub(crate) struct ExportQuery {
    page: Option<i64>,
    /// `false`: leave out the records held now.
    held: Option<bool>,
}

pub(crate) async fn export(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ExportQuery>,
) -> std::result::Result<Response, ApiError> {
    if !st.store.list_repos().await?.iter().any(|r| r.name == repo) {
        return Err(AvError::NotFound(format!("repo {repo}")).into());
    }
    let mut with_held = q.held.unwrap_or(true);
    let ask = |what| st.ask_guard(crate::Guarded::ReadHeld { repo: &repo, what });
    let asked = if with_held {
        ask(crate::HeldRead::Export).await
    } else {
        ask(crate::HeldRead::ExportWithoutHeld).await
    };
    if let Err(reason) = asked {
        let none_held = with_held
            && ask(crate::HeldRead::ExportWithoutHeld).await.is_ok()
            && st.pg.export_bounds(&repo).await?.1 == 0;
        if !none_held {
            return Err(AvError::IllegalState(format!("cannot export {repo}: {reason}")).into());
        }
        with_held = false;
    }
    let Some(permit) = Permit::take(&st.exports, &repo) else {
        let error =
            format!("an export of {repo} is already running; run `av export` again once it ends");
        return Ok((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": error })),
        )
            .into_response());
    };
    let page = q.page.unwrap_or(PAGE).clamp(MIN_PAGE, PAGE);
    let (count, held, last) = st.pg.export_bounds(&repo).await?;
    let mut head = json!({
        "format": FORMAT,
        "version": VERSION,
        "repo": repo,
        "exported_at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true),
        "records": count,
    });
    if !with_held {
        head["records"] = json!(count - held);
        head["held"] = json!(false);
    }
    let first = stream::once(async move { Ok::<_, AvError>(format!("{head}\n")) });
    let rest = stream::try_unfold(
        Some((st, repo, last, None::<ExportKey>, (0usize, 0usize), permit)),
        move |state| async move {
            let Some((st, repo, last, after, (written, left), permit)) = state else {
                return Ok(None);
            };
            let page = match last {
                Some(last) if after != Some(last) => {
                    lines(&st, &repo, after, last, page, with_held).await?
                }
                _ => None,
            };
            Ok(Some(match page {
                Some((text, key, n, out)) => {
                    let next = (st, repo, last, Some(key), (written + n, left + out), permit);
                    (text, Some(next))
                }
                None => {
                    let mut end = json!({"end": true, "records": written});
                    if !with_held {
                        end["held_left_out"] = json!(left);
                    }
                    (format!("{end}\n"), None)
                }
            }))
        },
    );
    Ok((
        [(header::CONTENT_TYPE, "application/x-ndjson")],
        Body::from_stream(first.chain(rest)),
    )
        .into_response())
}

/// Evidence is stored as the dream cited it, a quote of code word for word included (key-shaped
/// strings are blanked in it, but not in older rows); the export gives each quote the checks a
/// record's text has: `<private>` spans become
/// `[private]` and key-shaped strings are blanked (unless the secret check is off).
fn clean_quotes(st: &AppState, evidence: &mut Value) {
    for entry in evidence.as_array_mut().into_iter().flatten() {
        if let Some(quote) = entry["quote"].as_str() {
            let stripped = private::strip(quote);
            entry["quote"] = json!(st.pg.blank_secrets(&stripped));
        }
    }
}

/// One page as lines, the key of its last record, how many records it writes and how many held
/// ones it leaves out (none `with_held`); `None` when nothing is left.
async fn lines(
    st: &AppState,
    repo: &str,
    after: Option<ExportKey>,
    last: ExportKey,
    page: i64,
    with_held: bool,
) -> Result<Option<(String, ExportKey, usize, usize)>> {
    let mut recs = st.pg.export_records(repo, after, last, page).await?;
    let Some((newest, _)) = recs.last() else {
        return Ok(None);
    };
    let key = (newest.created_at, newest.id.0);
    let read = recs.len();
    if !with_held {
        recs.retain(|(r, _)| !r.held());
        let tasks: Vec<TaskId> = recs.iter().map(|(_, t)| t.id).collect();
        let text_held = st.store.tasks_text_held(&tasks).await?;
        for (_, task) in recs.iter_mut().filter(|(_, t)| text_held.contains(&t.id)) {
            task.slug = screen::HELD_SLUG.into();
            task.title = screen::HELD_TEXT.into();
            task.goal = screen::HELD_TEXT.into();
        }
    }
    let ids: Vec<_> = recs.iter().map(|(r, _)| r.id).collect();
    let mut verdicts: HashMap<RecordId, Vec<Value>> = HashMap::new();
    for (v, reviews) in st.pg.verdicts_on(&ids).await? {
        let on = verdicts.entry(v.record_id).or_default();
        let hashes = v.anchor_hashes.clone();
        let mut v = json!(v);
        v["anchor_hashes"] = hashes;
        clean_quotes(st, &mut v["evidence"]);
        v["reviews"] = json!(reviews);
        for r in v["reviews"].as_array_mut().into_iter().flatten() {
            clean_quotes(st, &mut r["evidence"]);
        }
        on.push(v);
    }
    let mut text = String::new();
    let n = recs.len();
    for (rec, task) in recs {
        let on = verdicts.remove(&rec.id).unwrap_or_default();
        let mut line = json!(rec);
        line["held"] = json!(rec.held());
        line["task"] = json!(task);
        line["verdicts"] = Value::Array(on);
        text.push_str(&line.to_string());
        text.push('\n');
    }
    Ok(Some((text, key, n, read - n)))
}
