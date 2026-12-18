//! Which agent tool and model each session came from, and which records the pre-read hook
//! showed in it (migration 0039): for comparing agents and models later, since history cannot
//! be filled in afterwards. Names, record ids and a path; never the text of a record or of code.
//! `GET /v1/repos/{name}/sessions` reads them back, once the guard allows it
//! (`Guarded::ReadSessions`). The rows are kept, not pruned with the
//! 30-day ledger (the history is the point): roughly 250 bytes, indexes included, for each
//! session and for each record shown.

use axum::Json;
use axum::extract::{Path, Query, State};
use margincode_core::{AvError, RecordId, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::error::ApiResult;

const MAX_LABEL_CHARS: usize = 64;
const MAX_SESSION_CHARS: usize = 200;
const LOGGED_SESSION_CHARS: usize = 40;
const DEFAULT_DAYS: u32 = 30;
const MAX_DAYS: u32 = 365;
const DEFAULT_LIMIT: u32 = 500;
const MAX_LIMIT: u32 = 5000;

/// A tool or model name as a hook sent it, trimmed. An empty one, one over 64 characters or one
/// with a control character is dropped, not refused: a hook must never fail for it.
pub(crate) fn label(v: Option<&str>) -> Option<String> {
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
    outside_hook: bool,
}

impl Seen {
    /// `None` without a session: then it is not an agent's session (`av notes`, a person). Also
    /// `None` for a session over 200 characters or with a control character: no hook sends one,
    /// and it is dropped rather than refused.
    pub(crate) fn of(
        session: Option<&str>,
        tool: Option<&str>,
        model: Option<&str>,
    ) -> Option<Self> {
        let session = session.filter(|s| {
            !s.trim().is_empty()
                && s.chars().count() <= MAX_SESSION_CHARS
                && !s.chars().any(char::is_control)
        })?;
        Some(Seen {
            session: session.to_owned(),
            tool: label(tool),
            model: label(model),
            outside_hook: false,
        })
    }

    /// The session-start hook said av's outside hook is installed beside it.
    pub(crate) fn with_outside_hook(mut self, outside_hook: bool) -> Self {
        self.outside_hook = outside_hook;
        self
    }

    /// Stores the session and, from `records/at`, the records it was shown at `path`, on a task
    /// of its own as `outcomes::note_read` does, so the answer neither waits for it nor fails
    /// with it.
    pub(crate) fn note(self, st: &AppState, task: TaskId, shown: Option<(&str, &[RecordId])>) {
        let pg = st.pg.clone();
        let shown = shown.map(|(path, ids)| (path.to_owned(), ids.to_vec()));
        // an MCP session id is the handle that acts as the session: the sessions route, which
        // any token holder reads, lists only a digest of it
        let live_mcp = st
            .mcp
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&self.session);
        let session = if live_mcp {
            mcp_digest(&self.session)
        } else {
            self.session
        };
        tokio::spawn(async move {
            let s = &session;
            let mut done = pg
                .note_session(task, s, self.tool.as_deref(), self.model.as_deref())
                .await;
            if done.is_ok() && self.outside_hook {
                done = pg.note_outside_hook(task, s).await;
            }
            if let (Ok(()), Some((path, ids))) = (&done, &shown) {
                done = pg.note_shown(task, s, path, ids).await;
            }
            if let Err(e) = done {
                let s: String = s.chars().take(LOGGED_SESSION_CHARS).collect();
                tracing::warn!(task = %task, session = %s, error = %e, "session not stored");
            }
        });
    }
}

/// `mcp-` and the first 16 hex digits of the id's SHA-256: stable for the session, not usable
/// as its handle.
fn mcp_digest(sid: &str) -> String {
    let hex = format!("{:x}", Sha256::digest(sid.as_bytes()));
    format!("mcp-{}", &hex[..16])
}

#[derive(Deserialize)]
pub(crate) struct SessionsQuery {
    days: Option<u32>,
    limit: Option<u32>,
}

/// The repo's sessions seen in the last `days` (default 30, at most 365), most recent first, at
/// most `limit` (default 500, at most 5000): task, session, tool, model, first and last seen, and
/// how many records the pre-read hook showed. 422 when the guard refuses
/// (`Guarded::ReadSessions`), asked before any row is read.
pub(crate) async fn list(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<SessionsQuery>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    st.ask_guard(crate::Guarded::ReadSessions { repo: &repo })
        .await
        .map_err(|reason| {
            AvError::IllegalState(format!("cannot list the sessions of {repo}: {reason}"))
        })?;
    let days = q.days.unwrap_or(DEFAULT_DAYS).clamp(1, MAX_DAYS);
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let sessions = st.pg.sessions(&repo, days, limit).await?;
    Ok(Json(
        json!({"days": days, "limit": limit, "sessions": sessions}),
    ))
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

    #[test]
    fn a_session_too_long_or_with_a_control_character_is_not_noted() {
        let at = |s: &str| Seen::of(Some(s), None, None).map(|seen| seen.session);
        assert_eq!(at(&"s".repeat(200)), Some("s".repeat(200)));
        assert!(at(&"s".repeat(201)).is_none());
        assert!(at(&"s".repeat(4096)).is_none());
        assert!(at("s\u{1}x").is_none());
        assert!(at(" ").is_none());
    }

    #[test]
    fn an_mcp_handle_is_kept_as_a_short_digest() {
        let short = mcp_digest("0b7c1e1e-4a4e-4b8e-9c1a-2f6f1d5d7a10");
        assert_eq!(short.len(), "mcp-".len() + 16);
        assert!(short.starts_with("mcp-"), "{short}");
        assert_eq!(short, mcp_digest("0b7c1e1e-4a4e-4b8e-9c1a-2f6f1d5d7a10"));
        assert_ne!(short, mcp_digest("another"));
    }
}
