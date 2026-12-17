//! Which agent tool and model each session came from (`agent_sessions`) and which records the
//! pre-read hook showed in it (`record_shows`). Names, ids and paths only, never text.

use chrono::{DateTime, Utc};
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
}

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

    /// The repo's sessions seen within the last `days`, most recent first, at most `limit`.
    pub async fn sessions(&self, repo: &str, days: u32, limit: u32) -> Result<Vec<AgentSession>> {
        let rows = sqlx::query(
            "SELECT s.task_id, s.session, s.tool, s.model, s.first_seen, s.last_seen,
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
                })
            })
            .collect()
    }
}
