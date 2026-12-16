//! Which agent tool and model each session came from, and which records the pre-read hook
//! showed in it (migration 0039): for comparing agents and models later, since history cannot
//! be filled in afterwards. Names, record ids and a path; never the text of a record or of code.
//! `GET /v1/repos/{name}/sessions` reads them back.

use axum::Json;
use axum::extract::{Path, Query, State};
use margincode_core::{RecordId, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiResult;

const MAX_LABEL_CHARS: usize = 64;
const DEFAULT_DAYS: u32 = 30;
const MAX_DAYS: u32 = 365;

/// A tool or model name as a hook sent it, trimmed. An empty one, one over 64 characters or one
/// with a control character is dropped, not refused: a hook must never fail for it.
fn label(v: Option<&str>) -> Option<String> {
    let v = v?.trim();
    let fits =
        !v.is_empty() && v.chars().count() <= MAX_LABEL_CHARS && !v.chars().any(char::is_control);
    fits.then(|| v.to_owned())
}

/// A session that asked for context or for the records at a file.
pub(crate) struct Seen {
    session: String,
    tool: Option<String>,
    model: Option<String>,
}

impl Seen {
    /// `None` without a session: then it is not an agent's session (`av notes`, a person).
    pub(crate) fn of(
        session: Option<&str>,
        tool: Option<&str>,
        model: Option<&str>,
    ) -> Option<Self> {
        let session = session.filter(|s| !s.trim().is_empty())?;
        Some(Seen {
            session: session.to_owned(),
            tool: label(tool),
            model: label(model),
        })
    }

    /// Stores the session and, from `records/at`, the records it was shown at `path`, on a task
    /// of its own as `outcomes::note_read` does, so the answer neither waits for it nor fails
    /// with it.
    pub(crate) fn note(self, st: &AppState, task: TaskId, shown: Option<(&str, &[RecordId])>) {
        let pg = st.pg.clone();
        let shown = shown.map(|(path, ids)| (path.to_owned(), ids.to_vec()));
        tokio::spawn(async move {
            let s = &self.session;
            let mut done = pg
                .note_session(task, s, self.tool.as_deref(), self.model.as_deref())
                .await;
            if let (Ok(()), Some((path, ids))) = (&done, &shown) {
                done = pg.note_shown(task, s, path, ids).await;
            }
            if let Err(e) = done {
                tracing::warn!(task = %task, session = %s, error = %e, "session not stored");
            }
        });
    }
}

#[derive(Deserialize)]
pub(crate) struct SessionsQuery {
    days: Option<u32>,
}

/// The repo's sessions seen in the last `days` (default 30, at most 365), most recent first:
/// task, session, tool, model, first and last seen, and how many records the pre-read hook
/// showed.
pub(crate) async fn list(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<SessionsQuery>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    let days = q.days.unwrap_or(DEFAULT_DAYS).clamp(1, MAX_DAYS);
    let sessions = st.pg.sessions(&repo, days).await?;
    Ok(Json(json!({"days": days, "sessions": sessions})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_trimmed_and_a_bad_one_dropped() {
        assert_eq!(label(Some(" codex ")).as_deref(), Some("codex"));
        assert_eq!(label(Some("é".repeat(64).as_str())), Some("é".repeat(64)));
        assert_eq!(label(Some("m".repeat(65).as_str())), None);
        assert_eq!(label(Some("co\ndex")), None);
        assert_eq!(label(Some("  ")), None);
        assert_eq!(label(None), None);
    }
}
