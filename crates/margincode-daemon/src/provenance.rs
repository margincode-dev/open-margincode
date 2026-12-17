//! Where a record came from (migration 0042, `margincode_core::provenance`): `source`, from how
//! the write reached the daemon, and `outside`, what outside content the task's sessions' hooks
//! reported before the write (`outside_of` says when that may be `[]`).
//! `POST /v1/tasks/{id}/outside` takes those reports.
//!
//! `mcp` is known: the MCP layer marks its own in-process requests (`ViaMcp`), which no HTTP
//! client can. `cli` and `hook` are claims: `av` sends `X-Av-Client: cli` on every request, and a
//! draft (written only by the Stop hook) from it is `hook`; raw HTTP without the header is `None`.
//! The session a write names is a claim too.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{Extensions, HeaderMap};
use margincode_core::provenance::{COVERED_TOOLS, OUTSIDE_KINDS, WrittenBy, outside_of, tool_name};
use margincode_core::{AvError, Result, Task, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiResult;

pub(crate) const CLIENT_HEADER: &str = "x-av-client";

/// Set by the MCP layer on the requests a tool call makes in process: whether the session's
/// client named itself Claude Code (`clientInfo.name`).
#[derive(Clone, Copy)]
pub(crate) struct ViaMcp {
    pub(crate) claude_code: bool,
}

impl ViaMcp {
    pub(crate) fn of(client: Option<&str>) -> ViaMcp {
        ViaMcp {
            claude_code: client.is_some_and(|c| COVERED_TOOLS.contains(&c)),
        }
    }
}

/// How a write arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Writer {
    /// `Some(claude_code)` for an MCP write.
    mcp: Option<bool>,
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
            mcp: ext.get::<ViaMcp>().map(|m| m.claude_code),
            cli: headers
                .get(CLIENT_HEADER)
                .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"cli")),
        }
    }

    pub(crate) fn source(self, draft: bool) -> Option<String> {
        match (self.mcp.is_some(), self.cli, draft) {
            (true, _, _) => Some("mcp"),
            (false, true, true) => Some("hook"),
            (false, true, false) => Some("cli"),
            (false, false, _) => None,
        }
        .map(str::to_owned)
    }

    fn written_by(self, session: Option<&str>) -> WrittenBy<'_> {
        match (self.mcp, session.filter(|s| usable_session(s))) {
            (Some(claude_code), _) => WrittenBy::Mcp { claude_code },
            (None, Some(s)) => WrittenBy::Session(s),
            (None, None) => WrittenBy::Unknown,
        }
    }

    /// The record's `outside` (`outside_of`) from every session of the task; a repo's memory,
    /// which every agent shares, stays unknown.
    async fn outside(
        st: &AppState,
        task: &Task,
        by: WrittenBy<'_>,
        lost: bool,
    ) -> Result<Option<Vec<String>>> {
        if crate::memory::is_memory(task) {
            return Ok(None);
        }
        Ok(outside_of(&st.pg.task_outside(task.id).await?, by, lost))
    }

    /// A write by an agent working on the task: `session` is the one it names (`.av-task`'s),
    /// `lost` that its hooks could not deliver a report.
    pub(crate) async fn stamp(
        self,
        st: &AppState,
        task: &Task,
        session: Option<&str>,
        draft: bool,
        lost: bool,
    ) -> Result<Stamp> {
        Ok(Stamp {
            source: self.source(draft),
            outside: Self::outside(st, task, self.written_by(session), lost).await?,
        })
    }

    /// A write by someone who is not one of the task's sessions (a review finding, an answer):
    /// the task's kinds, else unknown.
    pub(crate) async fn stamp_foreign(self, st: &AppState, task: &Task) -> Result<Stamp> {
        Ok(Stamp {
            source: self.source(false),
            outside: Self::outside(st, task, WrittenBy::Unknown, false).await?,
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
    /// What the session read (`OUTSIDE_KINDS`).
    #[serde(default)]
    kind: Option<String>,
    /// The MCP tool's name, for `kind` `mcp`; dropped for any other kind.
    #[serde(default)]
    tool: Option<String>,
    /// The agent tool whose outside hook sends this: the hook runs, so the session is covered
    /// (`agent_sessions.outside_hook`). A claim, as the session is.
    #[serde(default)]
    installed: Option<String>,
}

/// A hook reports that `session` of the task read outside content (`kind`), or that its outside
/// hook runs (`installed`): no lock and no fence, since it changes no work, only what the task's
/// later records are stored with.
pub(crate) async fn mark(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(b): Json<OutsideBody>,
) -> ApiResult<Value> {
    let kind = b.kind.as_deref().map(str::trim);
    if let Some(kind) = kind
        && !OUTSIDE_KINDS.contains(&kind)
    {
        return Err(AvError::Invalid(format!(
            "kind {kind:?} is not one of {}",
            OUTSIDE_KINDS.join(", ")
        ))
        .into());
    }
    let installed = match b.installed.as_deref() {
        Some(t) => Some(crate::sessions::label(Some(t)).ok_or_else(|| {
            AvError::Invalid("installed: an agent tool's name, at most 64 characters".into())
        })?),
        None => None,
    };
    if kind.is_none() && installed.is_none() {
        return Err(AvError::Invalid("a report needs kind or installed".into()).into());
    }
    if !usable_session(&b.session) {
        return Err(AvError::Invalid(
            "a session handle: not blank, at most 200 characters, no control character".into(),
        )
        .into());
    }
    let task = st.store.get_task(TaskId(id)).await?;
    if let Some(agent_tool) = &installed {
        st.pg
            .note_session(task.id, &b.session, Some(agent_tool), None)
            .await?;
        st.pg.note_outside_hook(task.id, &b.session).await?;
    }
    if let Some(kind) = kind {
        let tool = b
            .tool
            .as_deref()
            .filter(|_| kind == "mcp")
            .and_then(tool_name);
        st.pg
            .note_outside(task.id, &b.session, kind, tool.as_deref())
            .await?;
    }
    Ok(Json(
        json!({"task": task.id, "kind": kind, "installed": installed}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn writer(mcp: bool, client: Option<&str>) -> Writer {
        let mut ext = Extensions::new();
        if mcp {
            ext.insert(ViaMcp::of(Some("claude-code")));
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
