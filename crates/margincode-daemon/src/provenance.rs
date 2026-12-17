//! Where a record came from (migration 0042, `margincode_core::provenance`): `source`, from how
//! the write reached the daemon, and `outside`, what outside content the writing session's
//! hooks reported before the write. `POST /v1/tasks/{id}/outside` takes those reports.
//!
//! `mcp` is known: the MCP layer marks its own in-process requests (`ViaMcp`), which no HTTP
//! client can. `cli` and `hook` are claims: `av` sends `X-Av-Client: cli` on every request, and a
//! draft (written only by the Stop hook) from it is `hook`; raw HTTP without the header is `None`.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{Extensions, HeaderMap};
use margincode_core::provenance::{OUTSIDE_KINDS, SessionOutside, outside_of, tool_name};
use margincode_core::{AvError, Result, Task, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiResult;

pub(crate) const CLIENT_HEADER: &str = "x-av-client";

/// Set by the MCP layer on the requests a tool call makes in process.
#[derive(Clone, Copy)]
pub(crate) struct ViaMcp;

/// How a write arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Writer {
    mcp: bool,
    cli: bool,
}

/// What a record is stored with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) source: Option<String>,
    pub(crate) outside: Option<Vec<String>>,
}

impl Writer {
    pub(crate) fn of(ext: &Extensions, headers: &HeaderMap) -> Writer {
        Writer {
            mcp: ext.get::<ViaMcp>().is_some(),
            cli: headers
                .get(CLIENT_HEADER)
                .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"cli")),
        }
    }

    pub(crate) fn source(self, draft: bool) -> Option<String> {
        match (self.mcp, self.cli, draft) {
            (true, _, _) => Some("mcp"),
            (false, true, true) => Some("hook"),
            (false, true, false) => Some("cli"),
            (false, false, _) => None,
        }
        .map(str::to_owned)
    }

    /// The record's `outside`: an MCP session cannot be tied to the hooks' session, so an MCP
    /// write to a task takes what every hook session of the task reported, and one to a repo's
    /// memory (which every agent shares) stays unknown. Any other write takes its own
    /// `session`'s; without one it is unknown.
    pub(crate) async fn outside(
        self,
        st: &AppState,
        task: &Task,
        session: Option<&str>,
    ) -> Result<Option<Vec<String>>> {
        if self.mcp {
            if crate::memory::is_memory(task) {
                return Ok(None);
            }
            return Ok(outside_of(&st.pg.task_outside(task.id).await?));
        }
        let Some(session) = session.filter(|s| usable_session(s)) else {
            return Ok(None);
        };
        let row: Option<SessionOutside> = st.pg.session_outside(task.id, session).await?;
        Ok(row.and_then(|r| outside_of(&[r])))
    }

    pub(crate) async fn stamp(
        self,
        st: &AppState,
        task: &Task,
        session: Option<&str>,
        draft: bool,
    ) -> Result<Stamp> {
        Ok(Stamp {
            source: self.source(draft),
            outside: self.outside(st, task, session).await?,
        })
    }
}

/// An importer's source: `import:<name>`.
pub(crate) fn imported(name: &str) -> Stamp {
    Stamp {
        source: Some(format!("import:{name}")),
        outside: None,
    }
}

/// As `sessions::Seen` takes one: not blank, at most 200 characters, no control character.
fn usable_session(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 200 && !s.chars().any(char::is_control)
}

#[derive(Deserialize)]
pub(crate) struct OutsideBody {
    session: String,
    kind: String,
    /// The MCP tool's name, for `kind` `mcp`; dropped for any other kind.
    #[serde(default)]
    tool: Option<String>,
}

/// A hook reports that `session` of the task read outside content (`kind`): no lock and no
/// fence, since it changes no work, only what the session's later records are stored with.
pub(crate) async fn mark(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(b): Json<OutsideBody>,
) -> ApiResult<Value> {
    let kind = b.kind.trim();
    if !OUTSIDE_KINDS.contains(&kind) {
        return Err(AvError::Invalid(format!(
            "kind {kind:?} is not one of {}",
            OUTSIDE_KINDS.join(", ")
        ))
        .into());
    }
    if !usable_session(&b.session) {
        return Err(AvError::Invalid(
            "a session handle: not blank, at most 200 characters, no control character".into(),
        )
        .into());
    }
    let task = st.store.get_task(TaskId(id)).await?;
    let tool = b
        .tool
        .as_deref()
        .filter(|_| kind == "mcp")
        .and_then(tool_name);
    st.pg
        .note_outside(task.id, &b.session, kind, tool.as_deref())
        .await?;
    Ok(Json(json!({"task": task.id, "kind": kind})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn writer(mcp: bool, client: Option<&str>) -> Writer {
        let mut ext = Extensions::new();
        if mcp {
            ext.insert(ViaMcp);
        }
        let mut headers = HeaderMap::new();
        if let Some(c) = client {
            headers.insert(CLIENT_HEADER, c.parse().unwrap());
        }
        Writer::of(&ext, &headers)
    }

    #[test]
    fn the_source_comes_from_how_the_write_arrived() {
        assert_eq!(writer(true, None).source(false).as_deref(), Some("mcp"));
        assert_eq!(
            writer(true, Some("cli")).source(true).as_deref(),
            Some("mcp")
        );
        assert_eq!(
            writer(false, Some("cli")).source(false).as_deref(),
            Some("cli")
        );
        assert_eq!(
            writer(false, Some("CLI")).source(true).as_deref(),
            Some("hook")
        );
        assert_eq!(writer(false, Some("curl")).source(false), None);
        assert_eq!(writer(false, None).source(true), None);
        assert_eq!(
            imported("git-history").source.as_deref(),
            Some("import:git-history")
        );
    }
}
