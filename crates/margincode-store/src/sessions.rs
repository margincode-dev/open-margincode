//! Which agent tool and model each session came from (`agent_sessions`) and which records the
//! pre-read hook showed in it (`record_shows`), and what outside content its hooks reported it
//! read (migration 0042). Names, ids, paths and kinds only, never text.

use chrono::{DateTime, Utc};
use margincode_core::provenance::SessionOutside;
use margincode_core::*;
use serde::Serialize;
use sqlx::Row;

use crate::pg::{PgStore, serr};

#[derive(Debug, Clone, Serialize)]
pub struct AgentSession {
    pub task_id: TaskId,
    pub session: String,
    pub tool: Option<String>,
    pub model: Option<String>,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    /// Records the pre-read hook showed in this session.
    pub shown: i64,
    /// The kinds of outside content its hooks reported (`provenance::OUTSIDE_KINDS`), sorted.
    pub outside_kinds: Vec<String>,
    /// Other MCP servers' tools it called.
    pub outside_tools: Vec<String>,
    pub outside_first: Option<DateTime<Utc>>,
    pub outside_last: Option<DateTime<Utc>>,
    /// Its start hook said av's outside hook is installed beside it.
    pub outside_hook: bool,
}

/// Most MCP tool names kept per session.
const MAX_OUTSIDE_TOOLS: i32 = 32;

impl PgStore {
    /// Notes that `session` of `task` asked for context: moves `last_seen`, and a given tool or
    /// model replaces the stored one (an absent one keeps it).
    pub async fn note_session(
        &self,
        task: TaskId,
        session: &str,
        tool: Option<&str>,
        model: Option<&str>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO agent_sessions (task_id, session, tool, model) VALUES ($1, $2, $3, $4)
             ON CONFLICT (task_id, session) DO UPDATE
               SET tool = COALESCE(EXCLUDED.tool, agent_sessions.tool),
                   model = COALESCE(EXCLUDED.model, agent_sessions.model),
                   last_seen = now()",
        )
        .bind(task.0)
        .bind(session)
        .bind(tool)
        .bind(model)
        .execute(self.pool())
        .await
        .map_err(serr)?;
        Ok(())
    }

    /// The records the pre-read hook showed `session` of `task` at `path`; a record already
    /// noted for the session keeps its first path and time.
    pub async fn note_shown(
        &self,
        task: TaskId,
        session: &str,
        path: &str,
        records: &[RecordId],
    ) -> Result<()> {
        if records.is_empty() {
            return Ok(());
        }
        let ids: Vec<uuid::Uuid> = records.iter().map(|r| r.0).collect();
        sqlx::query(
            "INSERT INTO record_shows (task_id, session, record_id, path)
             SELECT $1, $2, id, $3 FROM unnest($4::uuid[]) AS id
             ON CONFLICT DO NOTHING",
        )
        .bind(task.0)
        .bind(session)
        .bind(path)
        .bind(&ids)
        .execute(self.pool())
        .await
        .map_err(serr)?;
        Ok(())
    }

    /// Notes that `session` of `task` read outside content of `kind` (and, for `mcp`, called
    /// `tool`): adds the kind and the tool once each, keeps the first time and moves the last.
    pub async fn note_outside(
        &self,
        task: TaskId,
        session: &str,
        kind: &str,
        tool: Option<&str>,
    ) -> Result<()> {
        let tools: Vec<&str> = tool.into_iter().collect();
        sqlx::query(
            "INSERT INTO agent_sessions (task_id, session, outside_kinds, outside_tools,
                                         outside_first, outside_last)
             VALUES ($1, $2, ARRAY[$3], $4, now(), now())
             ON CONFLICT (task_id, session) DO UPDATE
               SET outside_kinds = ARRAY(SELECT DISTINCT k FROM unnest(
                       coalesce(agent_sessions.outside_kinds, '{}') || $3) AS k ORDER BY k),
                   outside_tools = CASE
                       WHEN cardinality($4::text[]) = 0
                         OR $4 <@ coalesce(agent_sessions.outside_tools, '{}')
                         OR cardinality(agent_sessions.outside_tools) >= $5
                       THEN agent_sessions.outside_tools
                       ELSE coalesce(agent_sessions.outside_tools, '{}') || $4 END,
                   outside_first = coalesce(agent_sessions.outside_first, now()),
                   outside_last = now(),
                   last_seen = now()",
        )
        .bind(task.0)
        .bind(session)
        .bind(kind)
        .bind(&tools)
        .bind(MAX_OUTSIDE_TOOLS)
        .execute(self.pool())
        .await
        .map_err(serr)?;
        Ok(())
    }

    /// Notes that the start hook of `session` of `task` said the outside hook is installed.
    pub async fn note_outside_hook(&self, task: TaskId, session: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO agent_sessions (task_id, session, outside_hook) VALUES ($1, $2, true)
             ON CONFLICT (task_id, session) DO UPDATE SET outside_hook = true",
        )
        .bind(task.0)
        .bind(session)
        .execute(self.pool())
        .await
        .map_err(serr)?;
        Ok(())
    }

    /// What every session of `task` reported, MCP sessions (`mcp-` digests) included.
    pub async fn task_outside(&self, task: TaskId) -> Result<Vec<SessionOutside>> {
        type Row = (String, Option<String>, Option<Vec<String>>, bool);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT session, tool, outside_kinds, outside_hook FROM agent_sessions
             WHERE task_id = $1 ORDER BY session",
        )
        .bind(task.0)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        Ok(rows
            .into_iter()
            .map(|(session, tool, kinds, outside_hook)| SessionOutside {
                session,
                tool,
                kinds: kinds.unwrap_or_default(),
                outside_hook,
            })
            .collect())
    }

    /// The repo's sessions seen within the last `days`, most recent first, at most `limit`.
    pub async fn sessions(&self, repo: &str, days: u32, limit: u32) -> Result<Vec<AgentSession>> {
        let rows = sqlx::query(
            "SELECT s.task_id, s.session, s.tool, s.model, s.first_seen, s.last_seen,
                    s.outside_kinds, s.outside_tools, s.outside_first, s.outside_last,
                    s.outside_hook,
                    (SELECT count(*) FROM record_shows r
                      WHERE r.task_id = s.task_id AND r.session = s.session) AS shown
             FROM agent_sessions s JOIN tasks t ON t.id = s.task_id
             WHERE t.repo = $1 AND s.last_seen > now() - make_interval(days => $2)
             ORDER BY s.last_seen DESC, s.session
             LIMIT $3",
        )
        .bind(repo)
        .bind(days as i32)
        .bind(i64::from(limit))
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(AgentSession {
                    task_id: TaskId(r.try_get("task_id").map_err(serr)?),
                    session: r.try_get("session").map_err(serr)?,
                    tool: r.try_get("tool").map_err(serr)?,
                    model: r.try_get("model").map_err(serr)?,
                    first_seen: r.try_get("first_seen").map_err(serr)?,
                    last_seen: r.try_get("last_seen").map_err(serr)?,
                    shown: r.try_get("shown").map_err(serr)?,
                    outside_kinds: r
                        .try_get::<Option<Vec<String>>, _>("outside_kinds")
                        .map_err(serr)?
                        .unwrap_or_default(),
                    outside_tools: r
                        .try_get::<Option<Vec<String>>, _>("outside_tools")
                        .map_err(serr)?
                        .unwrap_or_default(),
                    outside_first: r.try_get("outside_first").map_err(serr)?,
                    outside_last: r.try_get("outside_last").map_err(serr)?,
                    outside_hook: r.try_get("outside_hook").map_err(serr)?,
                })
            })
            .collect()
    }
}
