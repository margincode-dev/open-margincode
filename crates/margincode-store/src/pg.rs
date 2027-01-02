use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use globset::Glob;
use margincode_core::hidden;
use margincode_core::private;
use margincode_core::routing::{self, BacklogEntry, BacklogState};
use margincode_core::*;
use sqlx::postgres::{PgPool, PgPoolOptions, PgRow};
use sqlx::{Connection, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PgStore {
    pool: PgPool,
    /// `AV_RECORD_SECRET_CHECK`: refuse key-shaped text in what agents share for good (on unless
    /// turned off with `with_record_secret_check`).
    refuse_secrets: bool,
    /// `AV_TASK_RECORDS_MAX`: a task with this many records has every further one held for a
    /// person (`screen::MANY_RECORDS`); `0` (the default here) holds none.
    task_records_max: u32,
    /// Asked who is a person before the names seen at work are (`said_by_a_person`).
    people: Arc<RwLock<Option<Arc<dyn People>>>>,
}

pub(crate) fn serr(e: sqlx::Error) -> AvError {
    AvError::Store(e.to_string())
}

fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(40).collect();
    let slug = slug.trim_end_matches('-').to_owned();
    if slug.is_empty() { "task".into() } else { slug }
}

/// A task's slug names its jj workspace, which `margincode-vcs` caps at 100 bytes; `create_task`
/// may add a suffix of up to 11 (`-4294967295`).
const MAX_TASK_SLUG_BYTES: usize = 89;

/// `slugify`, cut to a name `margincode-vcs` accepts for a task's workspace with any suffix, and
/// never `main` or `default`, which belong to the repo's own workspace.
pub(crate) fn task_slug(title: &str) -> String {
    let slug = slugify(title);
    let slug = slug[..slug.floor_char_boundary(MAX_TASK_SLUG_BYTES)].trim_end_matches('-');
    if slug == "main" || slug == "default" {
        format!("{slug}-task")
    } else {
        slug.to_owned()
    }
}

fn task_from_row(r: &PgRow) -> Result<Task> {
    let status: String = r.try_get("status").map_err(serr)?;
    Ok(Task {
        id: TaskId(r.try_get("id").map_err(serr)?),
        repo: r.try_get("repo").map_err(serr)?,
        slug: r.try_get("slug").map_err(serr)?,
        title: r.try_get("title").map_err(serr)?,
        goal: r.try_get("goal").map_err(serr)?,
        status: status.parse()?,
        owner_agent: r.try_get("owner_agent").map_err(serr)?,
        base_change: ChangeId(r.try_get("base_change").map_err(serr)?),
        head_change: ChangeId(r.try_get("head_change").map_err(serr)?),
        workspace_path: PathBuf::from(r.try_get::<String, _>("workspace_path").map_err(serr)?),
        generation: r.try_get("generation").map_err(serr)?,
        lease_expires: r.try_get("lease_expires").map_err(serr)?,
        pack_mode: match r.try_get::<String, _>("pack_mode").map_err(serr)?.as_str() {
            "task_only" => PackMode::TaskOnly,
            _ => PackMode::Full,
        },
    })
}

/// Columns of `backlog` aliased `b`. `waiting_on`: titles of the items in `after_ids` whose task
/// is not merged (an item nobody took has no task, and a dropped one never gets a merged one, so
/// both keep it waiting).
const BACKLOG_COLS: &str = "b.id, b.repo, b.title, b.goal, b.needs, b.prefer, b.priority, \
    b.reserve_secs, b.created_at, b.state, b.task_id, b.taken_by, b.taken_at, b.posted_by, \
    b.after_ids, \
    COALESCE((SELECT array_agg(d.title ORDER BY d.created_at, d.id)
              FROM backlog d LEFT JOIN tasks t ON t.id = d.task_id
              WHERE d.id = ANY(b.after_ids) AND t.status IS DISTINCT FROM 'merged'),
             '{}') AS waiting_on, \
    b.target_id, (SELECT g.title FROM targets g WHERE g.id = b.target_id) AS target, \
    b.why, b.accepted_by, b.accepted_at";

/// A backlog row `b` that was taken and whose task was abandoned.
const TASK_ABANDONED: &str = "(b.state = 'taken' AND EXISTS
    (SELECT 1 FROM tasks t WHERE t.id = b.task_id AND t.status = 'abandoned'))";

fn backlog_from_row(r: &PgRow) -> Result<BacklogEntry> {
    let state: String = r.try_get("state").map_err(serr)?;
    Ok(BacklogEntry {
        item: routing::BacklogItem {
            id: r.try_get("id").map_err(serr)?,
            repo: r.try_get("repo").map_err(serr)?,
            title: r.try_get("title").map_err(serr)?,
            goal: r.try_get("goal").map_err(serr)?,
            needs: r.try_get("needs").map_err(serr)?,
            prefer: r.try_get("prefer").map_err(serr)?,
            priority: r.try_get("priority").map_err(serr)?,
            reserve_secs: r.try_get("reserve_secs").map_err(serr)?,
            created_at: r.try_get("created_at").map_err(serr)?,
            after: r.try_get("after_ids").map_err(serr)?,
        },
        state: state.parse()?,
        task_id: r
            .try_get::<Option<Uuid>, _>("task_id")
            .map_err(serr)?
            .map(TaskId),
        taken_by: r.try_get("taken_by").map_err(serr)?,
        taken_at: r.try_get("taken_at").map_err(serr)?,
        posted_by: r.try_get("posted_by").map_err(serr)?,
        waiting_on: r.try_get("waiting_on").map_err(serr)?,
        target_id: r.try_get("target_id").map_err(serr)?,
        target: r.try_get("target").map_err(serr)?,
        why: r.try_get("why").map_err(serr)?,
        accepted_by: r.try_get("accepted_by").map_err(serr)?,
        accepted_at: r.try_get("accepted_at").map_err(serr)?,
    })
}

/// A target with its progress: `TARGET_SELECT ... WHERE ... TARGET_GROUP`.
const TARGET_SELECT: &str = "SELECT g.id, g.repo, g.title, g.detail, g.status, g.due, g.created_by, \
    g.created_at, \
    count(b.id) FILTER (WHERE b.state IN ('queued', 'taken')) AS items, \
    count(b.id) FILTER (WHERE b.state = 'queued') AS queued, \
    count(b.id) FILTER (WHERE b.state = 'taken' AND t.status IS DISTINCT FROM 'merged') AS working, \
    count(b.id) FILTER (WHERE b.state = 'taken' AND t.status = 'merged') AS merged, \
    count(b.id) FILTER (WHERE b.state = 'proposed') AS proposed \
    FROM targets g LEFT JOIN backlog b ON b.target_id = g.id LEFT JOIN tasks t ON t.id = b.task_id";
const TARGET_GROUP: &str = "GROUP BY g.id";

fn target_from_row(r: &PgRow) -> Result<routing::Target> {
    let status: String = r.try_get("status").map_err(serr)?;
    let title: String = r.try_get("title").map_err(serr)?;
    Ok(routing::Target {
        id: r.try_get("id").map_err(serr)?,
        repo: r.try_get("repo").map_err(serr)?,
        slug: slugify(&title),
        title,
        detail: r.try_get("detail").map_err(serr)?,
        status: status.parse()?,
        due: r.try_get("due").map_err(serr)?,
        created_by: r.try_get("created_by").map_err(serr)?,
        created_at: r.try_get("created_at").map_err(serr)?,
        items: r.try_get("items").map_err(serr)?,
        queued: r.try_get("queued").map_err(serr)?,
        working: r.try_get("working").map_err(serr)?,
        merged: r.try_get("merged").map_err(serr)?,
        proposed: r.try_get("proposed").map_err(serr)?,
    })
}

async fn get_target(pool: &PgPool, id: Uuid) -> Result<routing::Target> {
    let row = sqlx::query(&format!("{TARGET_SELECT} WHERE g.id = $1 {TARGET_GROUP}"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("target {id}")))?;
    target_from_row(&row)
}

/// The target `reference` names (see `IntentStore::resolve_target`). Several targets of one slug:
/// the only active one, else the reference is refused.
async fn resolve_target(pool: &PgPool, repo: Option<&str>, reference: &str) -> Result<Uuid> {
    let reference = reference.trim();
    let within = repo.map(|r| format!(" in {r}")).unwrap_or_default();
    if let Ok(id) = reference.parse::<Uuid>() {
        return sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM targets WHERE id = $1 AND ($2::text IS NULL OR repo = $2)",
        )
        .bind(id)
        .bind(repo)
        .fetch_optional(pool)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("target {id}{within}")));
    }
    let rows = sqlx::query(
        "SELECT id, title, status FROM targets WHERE ($1::text IS NULL OR repo = $1)
         ORDER BY created_at, id",
    )
    .bind(repo)
    .fetch_all(pool)
    .await
    .map_err(serr)?;
    let mut found = Vec::new();
    for r in &rows {
        let title: String = r.try_get("title").map_err(serr)?;
        if slugify(&title) == reference {
            let status: String = r.try_get("status").map_err(serr)?;
            found.push((r.try_get::<Uuid, _>("id").map_err(serr)?, status));
        }
    }
    let active: Vec<Uuid> = found
        .iter()
        .filter(|(_, s)| s == "active")
        .map(|(id, _)| *id)
        .collect();
    match (found.as_slice(), active.as_slice()) {
        ([(id, _)], _) | (_, [id]) => Ok(*id),
        ([], _) => Err(AvError::NotFound(format!(
            "target {reference:?}{within} (a target id or the slug of its title)"
        ))),
        (many, _) => Err(AvError::Invalid(format!(
            "{reference:?} names {} targets{within}; use a target id{}",
            many.len(),
            if repo.is_none() {
                " or name the repo"
            } else {
                ""
            }
        ))),
    }
}

/// The target of `repo` that `reference` names, refused unless it is active.
async fn active_target(pool: &PgPool, repo: &str, reference: &str) -> Result<Uuid> {
    let id = resolve_target(pool, Some(repo), reference).await?;
    let t = get_target(pool, id).await?;
    if t.status != routing::TargetStatus::Active {
        return Err(AvError::IllegalState(format!(
            "target {:?} is {}; only an active target takes items (av target reopen)",
            t.title,
            t.status.as_str()
        )));
    }
    Ok(id)
}

/// The backlog item of `repo` that `reference` names: an id, or the slug of a title (also the
/// slug of the task made from an item). Several items of one slug: the reference is refused.
async fn resolve_after(pool: &PgPool, repo: &str, reference: &str) -> Result<Uuid> {
    let reference = reference.trim();
    if let Ok(id) = reference.parse::<Uuid>() {
        return match sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM backlog WHERE id = $1 AND repo = $2",
        )
        .bind(id)
        .bind(repo)
        .fetch_optional(pool)
        .await
        .map_err(serr)?
        {
            Some(id) => Ok(id),
            None => Err(AvError::Invalid(format!(
                "after: no backlog item {id} in {repo}"
            ))),
        };
    }
    let rows = sqlx::query(
        "SELECT b.id, b.title, t.slug FROM backlog b LEFT JOIN tasks t ON t.id = b.task_id
         WHERE b.repo = $1 AND b.state <> 'dropped'
         ORDER BY b.created_at, b.id",
    )
    .bind(repo)
    .fetch_all(pool)
    .await
    .map_err(serr)?;
    let mut found = Vec::new();
    for r in &rows {
        let title: String = r.try_get("title").map_err(serr)?;
        let slug: Option<String> = r.try_get("slug").map_err(serr)?;
        if slugify(&title) == reference || slug.as_deref() == Some(reference) {
            found.push(r.try_get::<Uuid, _>("id").map_err(serr)?);
        }
    }
    match found.as_slice() {
        [id] => Ok(*id),
        [] => Err(AvError::Invalid(format!(
            "after: no backlog item {reference:?} in {repo} (an item id or the slug of its title)"
        ))),
        many => Err(AvError::Invalid(format!(
            "after: {reference:?} names {} items in {repo}; use an item id",
            many.len()
        ))),
    }
}

fn clean_tags(tags: &[String]) -> Result<Vec<String>> {
    tags.iter().map(|t| routing::clean_tag(t)).collect()
}

fn non_blank(what: &str, v: &str) -> Result<String> {
    let v = v.trim();
    if v.is_empty() {
        return Err(AvError::Invalid(format!("{what} must not be blank")));
    }
    Ok(v.to_owned())
}

/// `NotFound` for a missing backlog row, else `IllegalState` with `why`.
async fn backlog_refusal(pool: &PgPool, id: Uuid, why: &str) -> AvError {
    match sqlx::query_scalar::<_, String>("SELECT state FROM backlog WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(state)) => AvError::IllegalState(format!("backlog item {id} is {state}: {why}")),
        Ok(None) => AvError::NotFound(format!("backlog item {id}")),
        Err(e) => serr(e),
    }
}

/// Tasks (of repo `$1`, or all) with `since`: when each entered its current status. A
/// transition's event carries `{"to": status}`, `set_status` writes `status:<status>`; a task with
/// neither (older than the feed) counts from its creation.
const STATUS_SINCE: &str = "SELECT t.*, COALESCE(
        (SELECT max(e.at) FROM events e
         WHERE e.task_id = t.id
           AND (e.payload->>'to' = t.status OR e.kind = 'status:' || t.status)),
        t.created_at) AS since
    FROM tasks t
    WHERE ($1::text IS NULL OR t.repo = $1)";

const TASK_COLS: &str = "id, repo, slug, title, goal, status, owner_agent, base_change, head_change, \
                         workspace_path, generation, lease_expires, pack_mode";

#[derive(Debug, Clone)]
pub struct TaskInFlight {
    pub task: Task,
    /// Its newest transition into its status (an approval, which keeps a task in review, does
    /// not count; a claim, which brings a handed-off task back, counts as entering `open`), else
    /// its creation.
    pub since: chrono::DateTime<chrono::Utc>,
    /// For a task in review: when it was approved at its current head (an `approve` after its
    /// newest submit or undo), else `None`.
    pub approved_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone)]
pub struct TaskSummary {
    pub task: Task,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub record_count: i64,
}

pub(crate) const CONVENTION_COLS: &str =
    "id, repo, scope_glob, text, required, check_command, source, article, title";

pub(crate) fn convention_from_row(r: &PgRow) -> Result<Convention> {
    Ok(Convention {
        id: ConventionId(r.try_get("id").map_err(serr)?),
        repo: r.try_get("repo").map_err(serr)?,
        scope_glob: r.try_get("scope_glob").map_err(serr)?,
        text: r.try_get("text").map_err(serr)?,
        required: r.try_get("required").map_err(serr)?,
        check_command: r.try_get("check_command").map_err(serr)?,
        source: r.try_get("source").map_err(serr)?,
        article: r.try_get("article").map_err(serr)?,
        title: r.try_get("title").map_err(serr)?,
    })
}

/// The one check of a convention's path glob, for one written by hand and one a `promote`
/// verdict proposes.
pub fn check_scope_glob(scope_glob: &str) -> Result<()> {
    Glob::new(scope_glob)
        .map(|_| ())
        .map_err(|e| AvError::Invalid(format!("bad glob {scope_glob}: {e}")))
}

impl PgStore {
    /// Writes a convention (its glob already checked) and queues it for the semantic index,
    /// inside the caller's transaction. `source` is empty for one a person wrote.
    pub(crate) async fn insert_convention(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        repo: &str,
        scope_glob: &str,
        text: &str,
        source: &str,
    ) -> Result<ConventionId> {
        PgStore::insert_convention_with(tx, repo, scope_glob, text, source, false, None).await
    }

    async fn insert_convention_with(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        repo: &str,
        scope_glob: &str,
        text: &str,
        source: &str,
        required: bool,
        check: Option<&str>,
    ) -> Result<ConventionId> {
        let (id,): (i64,) = sqlx::query_as(
            "INSERT INTO conventions (repo, scope_glob, text, source, required, check_command)
             VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
        )
        .bind(repo)
        .bind(scope_glob)
        .bind(text)
        .bind(source)
        .bind(required)
        .bind(check)
        .fetch_one(&mut **tx)
        .await
        .map_err(serr)?;
        PgStore::enqueue(
            &mut **tx,
            &NewOutbox {
                kind: SemanticKind::Convention,
                op: OutboxOp::Upsert,
                entity_id: id.to_string(),
                repo: repo.to_owned(),
                task_id: None,
                record_id: None,
                symbol_id: None,
                convention_id: Some(ConventionId(id)),
                path: None,
                change_id: None,
                superseded: false,
                text: Some(text.to_owned()),
            },
        )
        .await?;
        Ok(ConventionId(id))
    }

    /// Puts a taken item whose task was abandoned back to `queued` with no task, so `next` starts
    /// a new task from it. Also returns the abandoned task, which the item no longer names.
    pub async fn requeue_backlog(&self, id: Uuid) -> Result<(BacklogEntry, TaskId)> {
        let row = sqlx::query(&format!(
            "WITH old AS (SELECT id, task_id FROM backlog WHERE id = $1 FOR UPDATE)
             UPDATE backlog AS b SET state = 'queued', task_id = NULL, taken_by = NULL,
                 taken_at = NULL
             FROM old
             WHERE b.id = old.id AND {TASK_ABANDONED}
             RETURNING {BACKLOG_COLS}, old.task_id AS abandoned_task"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        match row {
            Some(row) => Ok((
                backlog_from_row(&row)?,
                TaskId(row.try_get("abandoned_task").map_err(serr)?),
            )),
            None => Err(backlog_refusal(
                &self.pool,
                id,
                "only a taken item whose task was abandoned can be requeued",
            )
            .await),
        }
    }

    /// The status of each of `ids` that names a task.
    pub async fn task_statuses(&self, ids: &[Uuid]) -> Result<HashMap<Uuid, String>> {
        let rows = sqlx::query("SELECT id, status FROM tasks WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(&self.pool)
            .await
            .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok((
                    r.try_get("id").map_err(serr)?,
                    r.try_get("status").map_err(serr)?,
                ))
            })
            .collect()
    }

    /// Tasks newest first, optionally of one repo and one status, with how many records each has.
    pub async fn list_tasks(
        &self,
        repo: Option<&str>,
        status: Option<TaskStatus>,
        limit: usize,
    ) -> Result<Vec<TaskSummary>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, created_at,
                    (SELECT count(*) FROM records r WHERE r.task_id = tasks.id) AS record_count
             FROM tasks
             WHERE ($1::text IS NULL OR repo = $1) AND ($2::text IS NULL OR status = $2)
             ORDER BY created_at DESC, id DESC LIMIT $3"
        ))
        .bind(repo)
        .bind(status.map(|s| s.as_str()))
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(TaskSummary {
                    task: task_from_row(r)?,
                    created_at: r.try_get("created_at").map_err(serr)?,
                    record_count: r.try_get("record_count").map_err(serr)?,
                })
            })
            .collect()
    }

    /// How many decisions, dead ends and notes agents of `repo` can be given, whatever their task,
    /// and how many of them were read from its git history.
    pub async fn count_notes(&self, repo: &str) -> Result<(i64, i64)> {
        sqlx::query_as(&format!(
            "SELECT count(*), count(*) FILTER (WHERE r.author_agent = $2)
             FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.kind IN ('decision', 'attempt', 'note')
               AND {NOT_HELD} AND {NOT_SUPERSEDED}"
        ))
        .bind(repo)
        .bind(margincode_core::history::MINED_AUTHOR)
        .fetch_one(&self.pool)
        .await
        .map_err(serr)
    }

    /// The tasks `owner` holds open, in every repo, by repo and slug.
    pub async fn open_tasks_of(&self, owner: &str) -> Result<Vec<Task>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS} FROM tasks WHERE owner_agent = $1 AND status = 'open'
             ORDER BY repo, slug"
        ))
        .bind(owner)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(task_from_row).collect()
    }

    /// Takes an open or conflicted task from its agent, whatever its lease, for the next one:
    /// `handed_off`, owned by `r`'s author under a new generation, so the agent's later writes are
    /// refused, with `r` as the handoff record. No agent is kept from it, the last one neither.
    pub async fn put_back(&self, r: NewRecord) -> Result<Task> {
        use margincode_core::lifecycle::{Event, next};
        let r = r.as_stored()?;
        r.validate()?;
        self.check_record(&r)?;
        let from = self.get_task(r.task_id).await?.status;
        let to = next(from, Event::PutBack)?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        set_status_reporting(&mut tx, r.task_id, from, to, Event::PutBack).await?;
        sqlx::query(
            "UPDATE tasks SET owner_agent = $2, generation = generation + 1, lease_expires = NULL,
                    needs = '{}', prefer = NULL, needs_set_at = now()
             WHERE id = $1",
        )
        .bind(r.task_id.0)
        .bind(&r.author_agent)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
        insert_record(&mut tx, &r, &[], None, self.task_records_max).await?;
        tx.commit().await.map_err(serr)?;
        self.get_task(r.task_id).await
    }

    /// Deletes the ledgers and expand totals of sessions that wrote nothing for `idle`; returns
    /// how many sessions were removed.
    pub async fn prune_sessions(&self, idle: std::time::Duration) -> Result<u64> {
        let secs = idle.as_secs_f64();
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let gone: Vec<String> = sqlx::query_scalar(
            "WITH idle AS (
                 SELECT session FROM ledger GROUP BY session
                 HAVING max(last_seen) < now() - make_interval(secs => $1)
               UNION
                 SELECT session FROM ledger_sessions s
                 WHERE last_seen < now() - make_interval(secs => $1)
                   AND NOT EXISTS (SELECT 1 FROM ledger l WHERE l.session = s.session
                                   AND l.last_seen >= now() - make_interval(secs => $1))
             )
             SELECT session FROM idle",
        )
        .bind(secs)
        .fetch_all(&mut *tx)
        .await
        .map_err(serr)?;
        for table in ["ledger", "ledger_sessions"] {
            sqlx::query(&format!("DELETE FROM {table} WHERE session = ANY($1)"))
                .bind(&gone)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        }
        tx.commit().await.map_err(serr)?;
        Ok(gone.len() as u64)
    }

    /// Connects (pool of 8) and runs migrations.
    pub async fn connect(url: &str) -> Result<Self> {
        Self::connect_with(url, 8).await
    }

    pub async fn connect_with(url: &str, max_connections: u32) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections.max(1))
            .connect(url)
            .await
            .map_err(serr)?;
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|e| AvError::Store(e.to_string()))?;
        Ok(Self {
            pool,
            refuse_secrets: true,
            task_records_max: 0,
            people: Arc::default(),
        })
    }

    /// `false` stores key-shaped text as it comes (`AV_RECORD_SECRET_CHECK=off`).
    pub fn with_record_secret_check(mut self, on: bool) -> Self {
        self.refuse_secrets = on;
        self
    }

    /// Asks `people` who is a person from now on, for every clone of this store.
    pub fn set_people(&self, people: Arc<dyn People>) {
        *self.people.write().unwrap_or_else(|e| e.into_inner()) = Some(people);
    }

    /// Holds every record of a task past its first `n` (`AV_TASK_RECORDS_MAX`; `0`: no cap).
    pub fn with_task_records_max(mut self, n: u32) -> Self {
        self.task_records_max = n;
        self
    }

    /// `Invalid` naming the kind when `found` is a credential shape and the check is on.
    pub fn refuse_secret(&self, what: &str, found: Option<secretscan::SecretKind>) -> Result<()> {
        match found {
            Some(kind) if self.refuse_secrets => Err(kind.refusal(what)),
            _ => Ok(()),
        }
    }

    /// Program output with its key-shaped strings blanked (`secretscan::redact`), unless the
    /// check is off: nobody wrote that text, so it is stored blanked rather than refused.
    pub fn blank_secrets<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        if self.refuse_secrets {
            secretscan::redact(text)
        } else {
            std::borrow::Cow::Borrowed(text)
        }
    }

    /// `refuse_secret` over a record's free text (`NewRecord::secret_like`).
    pub fn check_record(&self, r: &NewRecord) -> Result<()> {
        self.refuse_secret("this record", r.secret_like())
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Runs an extension's migrations in its own Postgres `schema` (created if missing, with its own
    /// `_sqlx_migrations`), so their numbers never meet the daemon's. While they run the search path
    /// is `schema, public`: an unqualified `CREATE TABLE` lands in `schema`, the daemon's tables still
    /// resolve; queries afterwards name the schema. The connection is closed, not returned to the
    /// pool, so none keeps that search path.
    pub async fn migrate_extension(
        &self,
        schema: &str,
        migrator: &sqlx::migrate::Migrator,
    ) -> Result<()> {
        let valid = (1..=63).contains(&schema.len())
            && schema.starts_with(|c: char| c.is_ascii_lowercase())
            && schema
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !schema.starts_with("pg_")
            && !matches!(schema, "public" | "information_schema");
        if !valid {
            return Err(AvError::Invalid(format!(
                "extension schema {schema:?}: use 1-63 of a-z, 0-9 and _, starting with a letter; \
                 not public, information_schema or pg_*"
            )));
        }
        let mut conn = self.pool.acquire().await.map_err(serr)?.detach();
        let run = async {
            sqlx::query(&format!("CREATE SCHEMA IF NOT EXISTS \"{schema}\""))
                .execute(&mut conn)
                .await
                .map_err(serr)?;
            sqlx::query(&format!("SET search_path TO \"{schema}\", public"))
                .execute(&mut conn)
                .await
                .map_err(serr)?;
            migrator
                .run(&mut conn)
                .await
                .map_err(|e| AvError::Store(format!("extension {schema}: {e}")))
        }
        .await;
        let _ = conn.close().await;
        run
    }

    pub(crate) async fn hydrate_records(&self, rows: Vec<PgRow>) -> Result<Vec<Record>> {
        let mut out: Vec<Record> = Vec::with_capacity(rows.len());
        for r in &rows {
            let kind: String = r.try_get("kind").map_err(serr)?;
            out.push(Record {
                id: RecordId(r.try_get("id").map_err(serr)?),
                created_at: r.try_get("created_at").map_err(serr)?,
                task_id: TaskId(r.try_get("task_id").map_err(serr)?),
                kind: kind.parse()?,
                summary: r.try_get("summary").map_err(serr)?,
                body: r.try_get("body").map_err(serr)?,
                change_id: r
                    .try_get::<Option<String>, _>("change_id")
                    .map_err(serr)?
                    .map(ChangeId),
                supersedes: r
                    .try_get::<Option<Uuid>, _>("supersedes")
                    .map_err(serr)?
                    .map(RecordId),
                superseded_by: r
                    .try_get::<Option<Uuid>, _>("superseded_by")
                    .map_err(serr)?
                    .map(RecordId),
                author_agent: r.try_get("author_agent").map_err(serr)?,
                anchors: vec![],
                anchor_hashes: vec![],
                draft: r.try_get("draft").map_err(serr)?,
                held_reason: r.try_get("held_reason").map_err(serr)?,
                released_at: r.try_get("released_at").map_err(serr)?,
                released_by: r.try_get("released_by").map_err(serr)?,
                removed_at: r.try_get("removed_at").map_err(serr)?,
                removed_by: r.try_get("removed_by").map_err(serr)?,
                source: r.try_get("source").map_err(serr)?,
                outside: r.try_get("outside").map_err(serr)?,
            });
        }
        let ids: Vec<Uuid> = out.iter().map(|r| r.id.0).collect();
        let anchor_rows = sqlx::query("SELECT record_id, path, symbol, content_hash FROM anchors WHERE record_id = ANY($1) ORDER BY path COLLATE \"C\", symbol COLLATE \"C\"")
            .bind(&ids)
            .fetch_all(&self.pool)
            .await
            .map_err(serr)?;
        let mut by_record: HashMap<Uuid, Vec<(Anchor, Option<String>)>> = HashMap::new();
        for a in anchor_rows {
            by_record
                .entry(a.try_get("record_id").map_err(serr)?)
                .or_default()
                .push((
                    Anchor {
                        path: a.try_get("path").map_err(serr)?,
                        symbol: a.try_get("symbol").map_err(serr)?,
                    },
                    a.try_get("content_hash").map_err(serr)?,
                ));
        }
        for r in &mut out {
            (r.anchors, r.anchor_hashes) = by_record
                .remove(&r.id.0)
                .unwrap_or_default()
                .into_iter()
                .unzip();
        }
        Ok(out)
    }

    /// The memory graph's records: the newest `cap` decisions, dead ends and notes of `repo`,
    /// superseded ones included, newest first, each with its task's slug; and whether more exist.
    pub async fn memory_records(
        &self,
        repo: &str,
        cap: usize,
    ) -> Result<(Vec<(Record, String)>, bool)> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS}, t.slug FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.kind IN ('decision', 'attempt', 'note') AND {NOT_HELD}
             ORDER BY r.created_at DESC, r.id DESC LIMIT $2"
        ))
        .bind(repo)
        .bind(cap as i64 + 1)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        let truncated = rows.len() > cap;
        let rows: Vec<PgRow> = rows.into_iter().take(cap).collect();
        let slugs = rows
            .iter()
            .map(|r| r.try_get::<String, _>("slug").map_err(serr))
            .collect::<Result<Vec<_>>>()?;
        let recs = self.hydrate_records(rows).await?;
        Ok((recs.into_iter().zip(slugs).collect(), truncated))
    }

    /// How many records `repo` has, every kind of every task but removed ones, how many of them
    /// are held now (`Record::held`), and the export key (`created_at`, `id`) of the newest; read in one
    /// statement.
    pub async fn export_bounds(&self, repo: &str) -> Result<(i64, i64, Option<ExportKey>)> {
        let row = sqlx::query(&format!(
            "SELECT count(*) OVER () AS n, count(*) FILTER (WHERE NOT {NOT_HELD}) OVER () AS held,
                    r.created_at, r.id
             FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.removed_at IS NULL
             ORDER BY r.created_at DESC, r.id DESC LIMIT 1"
        ))
        .bind(repo)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        match row {
            None => Ok((0, 0, None)),
            Some(r) => Ok((
                r.try_get("n").map_err(serr)?,
                r.try_get("held").map_err(serr)?,
                Some((
                    r.try_get("created_at").map_err(serr)?,
                    r.try_get("id").map_err(serr)?,
                )),
            )),
        }
    }

    /// At most `limit` records of `repo` after the key `after` and up to `last`, oldest first,
    /// each with its task; none that was removed.
    pub async fn export_records(
        &self,
        repo: &str,
        after: Option<ExportKey>,
        last: ExportKey,
        limit: i64,
    ) -> Result<Vec<(Record, ExportTask)>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS}, t.slug, t.title, t.goal, t.status, t.owner_agent,
                    (SELECT max(e.at) FROM events e
                     WHERE e.repo = t.repo AND e.kind = 'revert' AND e.task_id = t.id)
                      AS reverted_at
             FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.removed_at IS NULL
               AND ($2::timestamptz IS NULL OR (r.created_at, r.id) > ($2, $3))
               AND (r.created_at, r.id) <= ($4, $5)
             ORDER BY r.created_at, r.id LIMIT $6"
        ))
        .bind(repo)
        .bind(after.map(|a| a.0))
        .bind(after.map(|a| a.1))
        .bind(last.0)
        .bind(last.1)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        let tasks = rows
            .iter()
            .map(|r| {
                Ok(ExportTask {
                    id: TaskId(r.try_get("task_id").map_err(serr)?),
                    slug: r.try_get("slug").map_err(serr)?,
                    title: r.try_get("title").map_err(serr)?,
                    goal: r.try_get("goal").map_err(serr)?,
                    status: r.try_get("status").map_err(serr)?,
                    owner_agent: r.try_get("owner_agent").map_err(serr)?,
                    reverted_at: r.try_get("reverted_at").map_err(serr)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let recs = self.hydrate_records(rows).await?;
        Ok(recs.into_iter().zip(tasks).collect())
    }
}

/// A record's place in an export: its `created_at` and `id`.
pub type ExportKey = (chrono::DateTime<chrono::Utc>, Uuid);

/// The task a record belongs to, as an export shows it: nothing of its workspace.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportTask {
    pub id: TaskId,
    pub slug: String,
    pub title: String,
    pub goal: String,
    pub status: String,
    pub owner_agent: String,
    /// When its merge was last reverted.
    pub reverted_at: Option<chrono::DateTime<chrono::Utc>>,
}

pub(crate) const RECORD_COLS: &str = "r.id, r.task_id, r.kind, r.summary, r.body, r.change_id, r.supersedes, r.author_agent, r.created_at, r.draft,
    r.held_reason, r.released_at, r.released_by, r.removed_at, r.removed_by, r.source, r.outside,
    (SELECT n.id FROM records n WHERE n.supersedes = r.id AND (n.held_reason IS NULL OR n.released_at IS NOT NULL)
     ORDER BY n.created_at LIMIT 1) AS superseded_by";

/// `r` is neither held for a person nor removed by one (`Record::held`): what every reader for
/// another agent adds.
pub(crate) const NOT_HELD: &str =
    "(r.removed_at IS NULL AND (r.held_reason IS NULL OR r.released_at IS NOT NULL))";

/// Nothing supersedes `r`. A held record supersedes nothing until it is released; a removed one
/// still does.
pub(crate) const NOT_SUPERSEDED: &str =
    "NOT EXISTS (SELECT 1 FROM records n WHERE n.supersedes = r.id
                   AND (n.held_reason IS NULL OR n.released_at IS NOT NULL))";

impl PgStore {
    /// Keeps that the files of `moves` (old path, new path) moved in main's `change`, once.
    pub async fn add_moves(
        &self,
        repo: &str,
        change: &ChangeId,
        moves: &[(String, String)],
    ) -> Result<()> {
        let (old, new): (Vec<&str>, Vec<&str>) =
            moves.iter().map(|(o, n)| (o.as_str(), n.as_str())).unzip();
        sqlx::query(
            "INSERT INTO file_moves (repo, old_path, new_path, change_id)
             SELECT $1, o, n, $4 FROM unnest($2::text[], $3::text[]) AS m (o, n)
             ON CONFLICT DO NOTHING",
        )
        .bind(repo)
        .bind(old)
        .bind(new)
        .bind(&change.0)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    /// `anchors`, of a record written at `written`, each on the path that its file has on main now.
    pub async fn moved_since(
        &self,
        repo: &str,
        written: chrono::DateTime<chrono::Utc>,
        mut anchors: Vec<Anchor>,
    ) -> Result<Vec<Anchor>> {
        for a in &mut anchors {
            a.path = sqlx::query_scalar(
                "WITH RECURSIVE place (path, since) AS (
                   SELECT $2::text, $3::timestamptz
                   UNION ALL
                   SELECT next.new_path, next.moved_at FROM place p CROSS JOIN LATERAL (
                     SELECT m.new_path, m.moved_at FROM file_moves m
                     WHERE m.repo = $1 AND m.old_path = p.path AND m.moved_at > p.since
                     ORDER BY m.moved_at LIMIT 1) next
                 )
                 SELECT path FROM place ORDER BY since DESC LIMIT 1",
            )
            .bind(repo)
            .bind(&a.path)
            .bind(written)
            .fetch_one(&self.pool)
            .await
            .map_err(serr)?;
        }
        Ok(anchors)
    }
}

/// One record's anchor on a symbol (`PgStore::symbol_anchors_not_indexed`).
pub struct UnindexedAnchor {
    pub repo: String,
    pub path: String,
    pub symbol: String,
    /// The head of the record's task while that is open.
    pub head: Option<ChangeId>,
    /// Every hash kept of the record's code, its own and its verdicts', as text to search.
    pub hashes: String,
}

impl PgStore {
    /// The symbols that records are anchored to in files main's index does not hold.
    pub async fn symbol_anchors_not_indexed(&self) -> Result<Vec<UnindexedAnchor>> {
        sqlx::query_as(
            "SELECT t.repo, a.path, a.symbol,
                    CASE WHEN t.status NOT IN ('merged', 'abandoned')
                         THEN nullif(t.head_change, '') END AS head,
                    concat_ws(' ', a.content_hash,
                              (SELECT string_agg(v.anchor_hashes::text, ' ')
                               FROM record_verdicts v WHERE v.record_id = r.id)) AS hashes
             FROM anchors a
             JOIN records r ON r.id = a.record_id
             JOIN tasks t ON t.id = r.task_id
             WHERE a.symbol IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM index_files f
                               WHERE f.repo = t.repo AND f.scope = 'main' AND f.path = a.path)",
        )
        .fetch_all(&self.pool)
        .await
        .map(
            |rows: Vec<(String, String, String, Option<String>, String)>| {
                let row = |(repo, path, symbol, head, hashes): (_, _, _, Option<_>, _)| {
                    let head = head.map(ChangeId);
                    UnindexedAnchor {
                        repo,
                        path,
                        symbol,
                        head,
                        hashes,
                    }
                };
                rows.into_iter().map(row).collect()
            },
        )
        .map_err(serr)
    }

    /// Where a record of `repo` or a verdict on one saw `a` as `was`, it saw it as `now`: the same
    /// code, which the index reads in another way.
    pub async fn rehash_anchor(&self, repo: &str, a: &Anchor, was: &str, now: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        for sql in [
            "UPDATE anchors a SET content_hash = $5
             FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE r.id = a.record_id AND t.repo = $1
               AND a.path = $2 AND a.symbol = $3 AND a.content_hash = $4",
            // a verdict's hashes are in the order `hydrate_records` gives the anchors in
            "UPDATE record_verdicts v
             SET anchor_hashes = jsonb_set(v.anchor_hashes, ARRAY[n.at::text], to_jsonb($5::text))
             FROM (SELECT a.record_id, a.path, a.symbol,
                          (row_number() OVER (PARTITION BY a.record_id ORDER BY
                              a.path COLLATE \"C\", a.symbol COLLATE \"C\"))::int - 1 AS at
                   FROM anchors a
                   JOIN records r ON r.id = a.record_id
                   JOIN tasks t ON t.id = r.task_id
                   WHERE t.repo = $1) n
             WHERE v.record_id = n.record_id AND n.path = $2 AND n.symbol = $3
               AND v.anchor_hashes ->> n.at = $4",
        ] {
            sqlx::query(sql)
                .bind(repo)
                .bind(&a.path)
                .bind(&a.symbol)
                .bind(was)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        }
        tx.commit().await.map_err(serr)
    }
}

#[async_trait]
impl IntentStore for PgStore {
    async fn add_verdict(
        &self,
        task: TaskId,
        reviewer: &str,
        verdict: Verdict,
        head: &ChangeId,
        base: Option<&ChangeId>,
        carried_from: Option<&ChangeId>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO review_verdicts (task_id, reviewer, verdict, head_change, base_change, carried_from)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(task.0)
        .bind(reviewer)
        .bind(verdict.as_str())
        .bind(&head.0)
        .bind(base.map(|b| &b.0))
        .bind(carried_from.map(|c| &c.0))
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn latest_verdict_any(&self, task: TaskId) -> Result<Option<VerdictRow>> {
        let row = sqlx::query(
            "SELECT reviewer, verdict, head_change, base_change, carried_from, created_at
             FROM review_verdicts WHERE task_id = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(task.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        row.map(|r| verdict_row(&r)).transpose()
    }

    async fn round_verdict_at(&self, task: TaskId, head: &ChangeId) -> Result<Option<VerdictRow>> {
        let row = sqlx::query(
            "SELECT reviewer, verdict, head_change, base_change, carried_from, created_at
             FROM review_verdicts
             WHERE task_id = $1 AND head_change = $2
               AND created_at > coalesce(
                   (SELECT max(e.at) FROM events e WHERE e.task_id = $1 AND e.kind = 'submit'),
                   '-infinity')
             ORDER BY id DESC LIMIT 1",
        )
        .bind(task.0)
        .bind(&head.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        row.map(|r| verdict_row(&r)).transpose()
    }

    async fn submitted_head(&self, task: TaskId) -> Result<Option<ChangeId>> {
        let change: Option<Option<String>> = sqlx::query_scalar(
            "SELECT change FROM events WHERE task_id = $1 AND kind = 'submit'
             ORDER BY id DESC LIMIT 1",
        )
        .bind(task.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        Ok(change.flatten().map(ChangeId))
    }

    async fn human_verdict_at(&self, task: TaskId, head: &ChangeId) -> Result<Option<VerdictRow>> {
        let row = sqlx::query(
            "SELECT reviewer, verdict, head_change, base_change, carried_from, created_at
             FROM review_verdicts
             WHERE task_id = $1 AND head_change = $2 AND reviewer <> 'av' ORDER BY id DESC LIMIT 1",
        )
        .bind(task.0)
        .bind(&head.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        row.map(|r| verdict_row(&r)).transpose()
    }

    async fn add_check(&self, repo: &str, c: &CheckRow) -> Result<()> {
        sqlx::query(
            "INSERT INTO checks (repo, change, command, exit_code, output_tail, runner)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (repo, change, command) DO UPDATE
             SET exit_code = $4, output_tail = $5, runner = $6, at = now()",
        )
        .bind(repo)
        .bind(&c.change)
        .bind(&c.command)
        .bind(c.exit_code)
        // a runner's captured output: blanked, never refused (`blank_secrets`); program output,
        // so `<private>` tags in it are not stripped
        .bind(self.blank_secrets(&c.output_tail).as_ref())
        .bind(&c.runner)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn checks_for(&self, repo: &str, changes: &[String]) -> Result<Vec<CheckRow>> {
        let rows = sqlx::query(
            "SELECT change, command, exit_code, output_tail, runner, at FROM checks
             WHERE repo = $1 AND change = ANY($2) ORDER BY at, id",
        )
        .bind(repo)
        .bind(changes)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(CheckRow {
                    change: r.try_get("change").map_err(serr)?,
                    command: r.try_get("command").map_err(serr)?,
                    exit_code: r.try_get("exit_code").map_err(serr)?,
                    output_tail: r.try_get("output_tail").map_err(serr)?,
                    runner: r.try_get("runner").map_err(serr)?,
                    at: r.try_get("at").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn derived_get(
        &self,
        repo: &str,
        kind: &str,
        change: &ChangeId,
        key: &str,
    ) -> Result<Option<serde_json::Value>> {
        sqlx::query_scalar(
            "SELECT value FROM derived WHERE repo = $1 AND kind = $2 AND change = $3 AND key = $4",
        )
        .bind(repo)
        .bind(kind)
        .bind(&change.0)
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)
    }

    async fn derived_put(
        &self,
        repo: &str,
        kind: &str,
        change: &ChangeId,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO derived (repo, kind, change, key, value) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (repo, kind, change, key) DO UPDATE SET value = $5, computed_at = now()",
        )
        .bind(repo)
        .bind(kind)
        .bind(&change.0)
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn repo_settings(&self, repo: &str) -> Result<RepoSettings> {
        let row = sqlx::query(
            "SELECT carry_globs, check_command, agent_posts FROM repo_settings WHERE repo = $1",
        )
        .bind(repo)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        Ok(match row {
            Some(r) => RepoSettings {
                carry_globs: r.try_get("carry_globs").map_err(serr)?,
                check_command: r.try_get("check_command").map_err(serr)?,
                agent_posts: r
                    .try_get::<String, _>("agent_posts")
                    .map_err(serr)?
                    .parse()?,
            },
            None => RepoSettings::default(),
        })
    }

    async fn set_repo_settings(&self, repo: &str, settings: &RepoSettings) -> Result<()> {
        for g in &settings.carry_globs {
            Glob::new(g).map_err(|e| AvError::Invalid(format!("bad glob {g:?}: {e}")))?;
        }
        sqlx::query(
            "INSERT INTO repo_settings (repo, carry_globs, check_command, agent_posts)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (repo) DO UPDATE SET carry_globs = $2, check_command = $3,
                                              agent_posts = $4",
        )
        .bind(repo)
        .bind(&settings.carry_globs)
        .bind(&settings.check_command)
        .bind(settings.agent_posts.as_str())
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn latest_verdict(
        &self,
        task: TaskId,
        head: &ChangeId,
    ) -> Result<Option<(String, Verdict)>> {
        let row = sqlx::query(
            "SELECT reviewer, verdict FROM review_verdicts
             WHERE task_id = $1 AND head_change = $2 ORDER BY id DESC LIMIT 1",
        )
        .bind(task.0)
        .bind(&head.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        row.map(|r| {
            let verdict: String = r.try_get("verdict").map_err(serr)?;
            Ok((r.try_get("reviewer").map_err(serr)?, verdict.parse()?))
        })
        .transpose()
    }

    async fn merge_state(&self, task: TaskId) -> Result<MergeState> {
        let row = sqlx::query(
            "SELECT pre_merge_commit, merge_commit, merged_by, conflicts FROM tasks WHERE id = $1",
        )
        .bind(task.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("task {task}")))?;
        let change = |col: &str| -> Result<Option<ChangeId>> {
            Ok(row
                .try_get::<Option<String>, _>(col)
                .map_err(serr)?
                .map(ChangeId))
        };
        Ok(MergeState {
            pre_merge: change("pre_merge_commit")?,
            merge_commit: change("merge_commit")?,
            merged_by: row.try_get("merged_by").map_err(serr)?,
            conflicts: row.try_get("conflicts").map_err(serr)?,
        })
    }

    async fn set_merge_state(&self, task: TaskId, state: &MergeState) -> Result<()> {
        let n = sqlx::query(
            "UPDATE tasks SET pre_merge_commit = $2, merge_commit = $3, merged_by = $4, conflicts = $5,
                    merged_at = CASE WHEN $3::text IS NULL THEN NULL ELSE now() END
             WHERE id = $1",
        )
        .bind(task.0)
        .bind(state.pre_merge.as_ref().map(|c| c.0.as_str()))
        .bind(state.merge_commit.as_ref().map(|c| c.0.as_str()))
        .bind(state.merged_by.as_deref())
        .bind(&state.conflicts)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("task {task}")));
        }
        Ok(())
    }

    async fn builds_on(&self, task: TaskId) -> Result<Option<TaskId>> {
        let on: Option<Option<uuid::Uuid>> =
            sqlx::query_scalar("SELECT builds_on FROM tasks WHERE id = $1")
                .bind(task.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(serr)?;
        Ok(on.flatten().map(TaskId))
    }

    async fn set_builds_on(&self, task: TaskId, on: Option<TaskId>) -> Result<()> {
        sqlx::query("UPDATE tasks SET builds_on = $2 WHERE id = $1")
            .bind(task.0)
            .bind(on.map(|t| t.0))
            .execute(&self.pool)
            .await
            .map_err(serr)?;
        Ok(())
    }

    async fn create_task(&self, mut t: NewTask) -> Result<Task> {
        let seen = margincode_core::hidden::strip;
        t.title = private::strip(&seen(&t.title)).into_owned();
        t.goal = private::required("this task's goal", &seen(&t.goal))?.into_owned();
        self.refuse_secret(
            "this task's title or goal",
            secretscan::first_secret([t.title.as_str(), t.goal.as_str()]),
        )?;
        // the slug names the workspace and the held task's commits (`task <slug>`), so a title
        // the screen holds does not make it
        let base = if margincode_core::screen::screen(&t.title, &t.goal).is_some() {
            margincode_core::screen::HELD_SLUG.to_owned()
        } else {
            task_slug(&t.title)
        };
        let id = Uuid::new_v4();
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let slug = insert_task(&mut tx, id, &t, &base, TaskStatus::Open, None).await?;
        insert_event(
            &mut tx,
            &t.repo,
            "started",
            Some(TaskId(id)),
            None,
            serde_json::json!({"agent": t.owner_agent, "slug": slug}),
        )
        .await?;
        tx.commit().await.map_err(serr)?;
        self.get_task(TaskId(id)).await
    }

    async fn get_task(&self, id: TaskId) -> Result<Task> {
        let row = sqlx::query(&format!("SELECT {TASK_COLS} FROM tasks WHERE id = $1"))
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(serr)?
            .ok_or_else(|| AvError::NotFound(format!("task {id}")))?;
        task_from_row(&row)
    }

    async fn task_by_slug(&self, repo: &str, slug: &str) -> Result<Task> {
        let row = sqlx::query(&format!(
            "SELECT {TASK_COLS} FROM tasks WHERE repo = $1 AND slug = $2"
        ))
        .bind(repo)
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("task {slug} in repo {repo}")))?;
        task_from_row(&row)
    }

    async fn tasks_with_slug(&self, slug: &str) -> Result<Vec<Task>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS} FROM tasks WHERE slug = $1 ORDER BY repo, id"
        ))
        .bind(slug)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(task_from_row).collect()
    }

    async fn set_status(&self, id: TaskId, status: TaskStatus) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let row = sqlx::query("UPDATE tasks SET status = $2 WHERE id = $1 RETURNING repo")
            .bind(id.0)
            .bind(status.as_str())
            .fetch_optional(&mut *tx)
            .await
            .map_err(serr)?
            .ok_or_else(|| AvError::NotFound(format!("task {id}")))?;
        let repo: String = row.try_get("repo").map_err(serr)?;
        insert_event(
            &mut tx,
            &repo,
            &format!("status:{}", status.as_str()),
            Some(id),
            None,
            serde_json::json!({}),
        )
        .await?;
        tx.commit().await.map_err(serr)
    }

    async fn transition(
        &self,
        id: TaskId,
        event: margincode_core::lifecycle::Event,
    ) -> Result<TaskStatus> {
        let from = self.get_task(id).await?.status;
        let to = margincode_core::lifecycle::next(from, event)?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        set_status_reporting(&mut tx, id, from, to, event).await?;
        tx.commit().await.map_err(serr)?;
        Ok(to)
    }

    async fn transition_with_record(
        &self,
        id: TaskId,
        event: margincode_core::lifecycle::Event,
        r: NewRecord,
    ) -> Result<(TaskStatus, Record)> {
        let r = r.as_stored()?;
        r.validate()?;
        self.check_record(&r)?;
        let from = self.get_task(id).await?.status;
        let to = margincode_core::lifecycle::next(from, event)?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        set_status_reporting(&mut tx, id, from, to, event).await?;
        let record_id = insert_record(&mut tx, &r, &[], None, self.task_records_max).await?;
        tx.commit().await.map_err(serr)?;
        Ok((to, self.get_record(record_id).await?))
    }

    async fn claim_task(&self, id: TaskId, agent: &str, lease_secs: u64) -> Result<Task> {
        let row = sqlx::query(&format!(
            "UPDATE tasks
             SET status = CASE WHEN status = 'conflicted' THEN 'conflicted' ELSE 'open' END,
                 owner_agent = $2, generation = generation + 1,
                 lease_expires = now() + make_interval(secs => $3),
                 needs = '{{}}', prefer = NULL, needs_set_at = NULL
             WHERE id = $1 AND owner_agent <> $2
               AND (status = 'handed_off'
                    OR (status IN ('open', 'conflicted')
                        AND (lease_expires IS NULL OR lease_expires < now())))
             RETURNING {TASK_COLS}"
        ))
        .bind(id.0)
        .bind(agent)
        .bind(lease_secs as f64)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        if let Some(row) = row {
            let task = task_from_row(&row)?;
            let mut tx = self.pool.begin().await.map_err(serr)?;
            insert_event(
                &mut tx,
                &task.repo,
                margincode_core::lifecycle::Event::Claim.feed_kind(),
                Some(task.id),
                Some(&task.head_change.0),
                serde_json::json!({"agent": agent, "generation": task.generation}),
            )
            .await?;
            tx.commit().await.map_err(serr)?;
            return Ok(task);
        }
        // explain the refusal from the current row
        let t = self.get_task(id).await?;
        Err(AvError::IllegalState(if t.owner_agent == agent {
            format!("task {} is already yours ({agent})", t.slug)
        } else if matches!(t.status, TaskStatus::Open | TaskStatus::Conflicted) {
            format!(
                "{} holds task {} with a lease until {}; it can be claimed once the lease \
                 expires or after a handoff",
                t.owner_agent,
                t.slug,
                t.lease_expires
                    .map(|l| l.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                    .unwrap_or_default()
            )
        } else {
            format!(
                "only a handed-off task, or an open or conflicted one whose lease expired, can be claimed; \
                 task {} is {}",
                t.slug,
                t.status.as_str()
            )
        }))
    }

    async fn renew_lease(&self, id: TaskId, generation: i64, lease_secs: u64) -> Result<bool> {
        let n = sqlx::query(
            "UPDATE tasks SET lease_expires = now() + make_interval(secs => $3)
             WHERE id = $1 AND generation = $2",
        )
        .bind(id.0)
        .bind(generation)
        .bind(lease_secs as f64)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        Ok(n > 0)
    }

    async fn set_pack_mode(&self, id: TaskId, mode: PackMode) -> Result<()> {
        let n = sqlx::query("UPDATE tasks SET pack_mode = $2 WHERE id = $1")
            .bind(id.0)
            .bind(mode.as_str())
            .execute(&self.pool)
            .await
            .map_err(serr)?
            .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("task {id}")));
        }
        Ok(())
    }

    async fn put_profile(&self, p: &routing::Profile) -> Result<()> {
        let name = non_blank("an agent name", &p.name)?;
        let (best, can) = (clean_tags(&p.best)?, clean_tags(&p.can)?);
        let aliases: Vec<String> = p
            .aliases
            .iter()
            .map(|a| non_blank("an alias", a))
            .collect::<Result<_>>()?;
        if p.max_open.is_some_and(|m| m < 1) {
            return Err(AvError::Invalid(
                "max_open must be at least 1 (leave it out for no limit)".into(),
            ));
        }
        sqlx::query(
            "INSERT INTO agent_profiles
                 (name, best, can, cost_rank, aliases, max_open, managed_by, paused)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (name) DO UPDATE
             SET best = $2, can = $3, cost_rank = $4, aliases = $5, max_open = $6,
                 managed_by = $7, paused = $8",
        )
        .bind(name)
        .bind(best)
        .bind(can)
        .bind(p.cost_rank)
        .bind(aliases)
        .bind(p.max_open)
        .bind(&p.managed_by)
        .bind(p.paused)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn register_repo(&self, name: &str, git_source: Option<&str>) -> Result<()> {
        let name = non_blank("repo", name)?;
        sqlx::query(
            "INSERT INTO repos (name, git_source) VALUES ($1, $2)
             ON CONFLICT (name) DO UPDATE SET git_source = COALESCE(repos.git_source, $2)",
        )
        .bind(name)
        .bind(git_source)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(())
    }

    async fn list_repos(&self) -> Result<Vec<RepoEntry>> {
        let rows = sqlx::query("SELECT name, git_source, added_at FROM repos ORDER BY name")
            .fetch_all(&self.pool)
            .await
            .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(RepoEntry {
                    name: r.try_get("name").map_err(serr)?,
                    git_source: r.try_get("git_source").map_err(serr)?,
                    added_at: r.try_get("added_at").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn list_profiles(&self) -> Result<Vec<routing::Profile>> {
        let rows = sqlx::query(
            "SELECT name, best, can, cost_rank, aliases, max_open, managed_by, paused
             FROM agent_profiles ORDER BY cost_rank, name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(routing::Profile {
                    name: r.try_get("name").map_err(serr)?,
                    best: r.try_get("best").map_err(serr)?,
                    can: r.try_get("can").map_err(serr)?,
                    cost_rank: r.try_get("cost_rank").map_err(serr)?,
                    aliases: r.try_get("aliases").map_err(serr)?,
                    max_open: r.try_get("max_open").map_err(serr)?,
                    managed_by: r.try_get("managed_by").map_err(serr)?,
                    paused: r.try_get("paused").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn ask_level(&self, agent: &str) -> Result<Option<question::AskLevel>> {
        let level: Option<Option<String>> = sqlx::query_scalar(
            "SELECT ask_level FROM agent_profiles WHERE name = $1 OR $1 = ANY(aliases)
             ORDER BY name = $1 DESC, name LIMIT 1",
        )
        .bind(agent.trim())
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        level.flatten().map(|l| l.parse()).transpose()
    }

    async fn set_ask_level(&self, name: &str, level: Option<question::AskLevel>) -> Result<()> {
        let name = non_blank("an agent name", name)?;
        let n = sqlx::query("UPDATE agent_profiles SET ask_level = $2 WHERE name = $1")
            .bind(&name)
            .bind(level.map(|l| l.as_str()))
            .execute(&self.pool)
            .await
            .map_err(serr)?
            .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("agent {name}")));
        }
        Ok(())
    }

    async fn open_questions(&self, repo: Option<&str>) -> Result<Vec<Record>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE r.kind = 'question' AND ($1::text IS NULL OR t.repo = $1) AND {NOT_HELD}
               AND t.status NOT IN ('merged', 'abandoned')
               AND {NOT_SUPERSEDED}
             ORDER BY r.created_at, r.id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn delete_profile(&self, name: &str, force: bool) -> Result<()> {
        let name = non_blank("an agent name", name)?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let deleted = sqlx::query(
            "DELETE FROM agent_profiles
             WHERE name = $1
               AND ($2 OR NOT EXISTS (
                   SELECT 1 FROM tasks
                   WHERE owner_agent = $1
                     AND status IN ('open', 'handed_off', 'in_review', 'conflicted')))",
        )
        .bind(&name)
        .bind(force)
        .execute(&mut *tx)
        .await
        .map_err(serr)?
        .rows_affected();
        if deleted == 0 {
            // either there is no such profile or live work kept it; tell which, in the same
            // transaction
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM agent_profiles WHERE name = $1)")
                    .bind(&name)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(serr)?;
            return Err(if exists {
                AvError::Conflict(format!(
                    "agent {name} owns open, handed-off, in-review or conflicted tasks; pass force=true to remove the profile anyway"
                ))
            } else {
                AvError::NotFound(format!("agent {name}"))
            });
        }
        tx.commit().await.map_err(serr)?;
        Ok(())
    }

    async fn count_open_tasks(&self, owner: &str) -> Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM tasks WHERE owner_agent = $1 AND status = 'open'")
            .bind(owner)
            .fetch_one(&self.pool)
            .await
            .map_err(serr)
    }

    async fn post_backlog(&self, item: routing::NewBacklogItem) -> Result<BacklogEntry> {
        // a person says yes to what they can see of it
        let seen = |text: &str| private::strip(&hidden::strip(text)).into_owned();
        let (repo, title, goal) = (
            non_blank("repo", &item.repo)?,
            non_blank("title", &seen(&item.title))?,
            non_blank(
                "goal",
                &private::required("this item's goal", &hidden::strip(&item.goal))?,
            )?,
        );
        let why = item.why.as_deref().map(seen);
        self.refuse_secret(
            "this backlog item",
            secretscan::first_secret([&title, &goal, why.as_deref().unwrap_or_default()]),
        )?;
        let needs = clean_tags(&item.needs)?;
        let prefer = item
            .prefer
            .as_deref()
            .map(|p| non_blank("prefer", p))
            .transpose()?;
        if item.reserve_secs < 0 {
            return Err(AvError::Invalid("reserve_secs must not be negative".into()));
        }
        let mut after = Vec::new();
        for reference in &item.after {
            let id = resolve_after(&self.pool, &repo, reference).await?;
            if !after.contains(&id) {
                after.push(id);
            }
        }
        let target = match item.target.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => Some(active_target(&self.pool, &repo, t).await?),
            _ => None,
        };
        let why = why.as_deref().map(str::trim).filter(|w| !w.is_empty());
        if let Some(w) = why
            && w.chars().count() > routing::WHY_MAX
        {
            return Err(AvError::Invalid(format!(
                "why has {} characters; at most {}",
                w.chars().count(),
                routing::WHY_MAX
            )));
        }
        let state = if item.propose {
            BacklogState::Proposed
        } else {
            BacklogState::Queued
        };
        let row = sqlx::query(&format!(
            "INSERT INTO backlog AS b (id, repo, title, goal, needs, prefer, priority,
                                       reserve_secs, posted_by, after_ids, target_id, state, why)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             RETURNING {BACKLOG_COLS}"
        ))
        .bind(Uuid::new_v4())
        .bind(repo)
        .bind(title)
        .bind(goal)
        .bind(needs)
        .bind(prefer)
        .bind(item.priority)
        .bind(item.reserve_secs)
        .bind(item.posted_by)
        .bind(after)
        .bind(target)
        .bind(state.as_str())
        .bind(why)
        .fetch_one(&self.pool)
        .await
        .map_err(serr)?;
        backlog_from_row(&row)
    }

    async fn list_backlog(
        &self,
        repo: Option<&str>,
        state: Option<BacklogState>,
    ) -> Result<Vec<BacklogEntry>> {
        let rows = sqlx::query(&format!(
            "SELECT {BACKLOG_COLS} FROM backlog b
             WHERE ($1::text IS NULL OR b.repo = $1) AND ($2::text IS NULL OR b.state = $2)
             ORDER BY b.created_at, b.id"
        ))
        .bind(repo)
        .bind(state.map(BacklogState::as_str))
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(backlog_from_row).collect()
    }

    async fn get_backlog(&self, id: Uuid) -> Result<BacklogEntry> {
        let row = sqlx::query(&format!(
            "SELECT {BACKLOG_COLS} FROM backlog b WHERE b.id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("backlog item {id}")))?;
        backlog_from_row(&row)
    }

    async fn drop_backlog(&self, id: Uuid) -> Result<()> {
        let n = sqlx::query(&format!(
            "UPDATE backlog b SET state = 'dropped'
             WHERE b.id = $1 AND (b.state IN ('queued', 'proposed') OR {TASK_ABANDONED})"
        ))
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            return Err(backlog_refusal(
                &self.pool,
                id,
                "only a queued or proposed item, or one whose task was abandoned, can be dropped",
            )
            .await);
        }
        Ok(())
    }

    async fn accept_backlog(&self, id: Uuid, by: &str) -> Result<BacklogEntry> {
        let by = non_blank("by", by)?;
        let row = sqlx::query(&format!(
            "UPDATE backlog AS b SET state = 'queued', accepted_by = $2, accepted_at = now()
             WHERE b.id = $1 AND b.state = 'proposed'
             RETURNING {BACKLOG_COLS}"
        ))
        .bind(id)
        .bind(by)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        match row {
            Some(row) => backlog_from_row(&row),
            None => {
                Err(backlog_refusal(&self.pool, id, "only a proposed item can be accepted").await)
            }
        }
    }

    async fn take_backlog(&self, id: Uuid, agent: &str) -> Result<bool> {
        let n = sqlx::query(
            "UPDATE backlog SET state = 'taken', taken_by = $2, taken_at = now()
             WHERE id = $1 AND state = 'queued'",
        )
        .bind(id)
        .bind(agent)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        Ok(n == 1)
    }

    async fn untake_backlog(&self, id: Uuid) -> Result<()> {
        let n = sqlx::query(
            "UPDATE backlog SET state = 'queued', taken_by = NULL, taken_at = NULL
             WHERE id = $1 AND state = 'taken' AND task_id IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            return Err(backlog_refusal(
                &self.pool,
                id,
                "only a taken item without a task can be put back",
            )
            .await);
        }
        Ok(())
    }

    async fn link_backlog_task(&self, id: Uuid, task: TaskId) -> Result<()> {
        let n = sqlx::query("UPDATE backlog SET task_id = $2 WHERE id = $1 AND state = 'taken'")
            .bind(id)
            .bind(task.0)
            .execute(&self.pool)
            .await
            .map_err(serr)?
            .rows_affected();
        if n == 0 {
            return Err(backlog_refusal(&self.pool, id, "only a taken item can get a task").await);
        }
        Ok(())
    }

    async fn set_backlog_target(&self, id: Uuid, target: Option<&str>) -> Result<BacklogEntry> {
        let repo: String = sqlx::query_scalar("SELECT repo FROM backlog WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(serr)?
            .ok_or_else(|| AvError::NotFound(format!("backlog item {id}")))?;
        let target = match target.map(str::trim) {
            Some(t) if !t.is_empty() => Some(active_target(&self.pool, &repo, t).await?),
            _ => None,
        };
        let row = sqlx::query(&format!(
            "UPDATE backlog AS b SET target_id = $2 WHERE b.id = $1 AND b.state <> 'dropped'
             RETURNING {BACKLOG_COLS}"
        ))
        .bind(id)
        .bind(target)
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        match row {
            Some(row) => backlog_from_row(&row),
            None => {
                Err(backlog_refusal(&self.pool, id, "a dropped item counts toward no target").await)
            }
        }
    }

    async fn add_target(&self, t: routing::NewTarget) -> Result<routing::Target> {
        let repo = non_blank("repo", &t.repo)?;
        let title = non_blank("title", &private::strip(&t.title))?;
        let detail = private::strip(&t.detail);
        if title.chars().count() > routing::TARGET_TITLE_MAX {
            return Err(AvError::Invalid(format!(
                "title must be at most {} characters",
                routing::TARGET_TITLE_MAX
            )));
        }
        self.refuse_secret(
            "this target's title or detail",
            secretscan::first_secret([title.as_str(), &detail]),
        )?;
        let created_by = non_blank("created_by", &t.created_by)?;
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO targets (id, repo, title, detail, due, created_by)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(repo)
        .bind(title)
        .bind(detail.trim())
        .bind(t.due)
        .bind(created_by)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        get_target(&self.pool, id).await
    }

    async fn list_targets(
        &self,
        repo: Option<&str>,
        status: Option<routing::TargetStatus>,
    ) -> Result<Vec<routing::Target>> {
        let rows = sqlx::query(&format!(
            "{TARGET_SELECT}
             WHERE ($1::text IS NULL OR g.repo = $1) AND ($2::text IS NULL OR g.status = $2)
             {TARGET_GROUP} ORDER BY g.created_at, g.id"
        ))
        .bind(repo)
        .bind(status.map(routing::TargetStatus::as_str))
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(target_from_row).collect()
    }

    async fn set_target_status(
        &self,
        id: Uuid,
        status: routing::TargetStatus,
    ) -> Result<routing::Target> {
        let n = sqlx::query("UPDATE targets SET status = $2 WHERE id = $1")
            .bind(id)
            .bind(status.as_str())
            .execute(&self.pool)
            .await
            .map_err(serr)?
            .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("target {id}")));
        }
        get_target(&self.pool, id).await
    }

    async fn resolve_target(&self, repo: Option<&str>, reference: &str) -> Result<Uuid> {
        resolve_target(&self.pool, repo, reference).await
    }

    async fn set_handoff_needs(
        &self,
        id: TaskId,
        needs: &[String],
        prefer: Option<&str>,
    ) -> Result<()> {
        let needs = clean_tags(needs)?;
        let prefer = prefer.map(|p| non_blank("prefer", p)).transpose()?;
        let n = sqlx::query(
            "UPDATE tasks SET needs = $2, prefer = $3, needs_set_at = now()
             WHERE id = $1 AND status = 'handed_off'",
        )
        .bind(id.0)
        .bind(needs)
        .bind(prefer)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            let t = self.get_task(id).await?;
            return Err(AvError::IllegalState(format!(
                "task {} is {}; only a handed-off task can name what its next agent needs",
                t.slug,
                t.status.as_str()
            )));
        }
        Ok(())
    }

    async fn handed_off_tasks(&self, repo: Option<&str>) -> Result<Vec<routing::HandedOff>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, needs, prefer,
                    COALESCE(needs_set_at, 'epoch'::timestamptz) AS needs_set_at
             FROM tasks
             WHERE status = 'handed_off' AND ($1::text IS NULL OR repo = $1)
             ORDER BY needs_set_at, id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(routing::HandedOff {
                    task: task_from_row(r)?,
                    needs: r.try_get("needs").map_err(serr)?,
                    prefer: r.try_get("prefer").map_err(serr)?,
                    since: r.try_get("needs_set_at").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn abandoned_tasks(
        &self,
        repo: Option<&str>,
        lease_secs: u64,
    ) -> Result<Vec<routing::Stale>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, since FROM (
                SELECT *, COALESCE(lease_expires,
                                   created_at + make_interval(secs => $2)) AS since
                FROM tasks
                WHERE status = 'open' AND ($1::text IS NULL OR repo = $1)
             ) t
             WHERE since < now()
             ORDER BY since, id"
        ))
        .bind(repo)
        .bind(lease_secs as f64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(routing::Stale {
                    task: task_from_row(r)?,
                    since: r.try_get("since").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn reclaimable_tasks(&self, older_than_secs: u64) -> Result<Vec<Task>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS} FROM ({STATUS_SINCE}) t
             WHERE status IN ('merged', 'abandoned')
               AND since <= now() - make_interval(secs => $2)
             ORDER BY since, id"
        ))
        .bind(None::<String>)
        .bind(older_than_secs as f64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(task_from_row).collect()
    }

    async fn tasks_with_status_since(
        &self,
        repo: Option<&str>,
    ) -> Result<Vec<(Task, chrono::DateTime<chrono::Utc>)>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, since FROM ({STATUS_SINCE}) t ORDER BY repo, slug"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| Ok((task_from_row(r)?, r.try_get("since").map_err(serr)?)))
            .collect()
    }

    async fn add_event(
        &self,
        repo: &str,
        kind: &str,
        task: Option<TaskId>,
        payload: serde_json::Value,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        insert_event(&mut tx, repo, kind, task, None, payload).await?;
        tx.commit().await.map_err(serr)
    }

    async fn conflicted_tasks(
        &self,
        repo: Option<&str>,
        lease_secs: u64,
    ) -> Result<Vec<routing::Stale>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, since FROM (
                SELECT *, COALESCE(lease_expires,
                                   created_at + make_interval(secs => $2)) AS since
                FROM tasks
                WHERE status = 'conflicted' AND ($1::text IS NULL OR repo = $1)
             ) t
             ORDER BY since, id"
        ))
        .bind(repo)
        .bind(lease_secs as f64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(routing::Stale {
                    task: task_from_row(r)?,
                    since: r.try_get("since").map_err(serr)?,
                })
            })
            .collect()
    }

    async fn set_workspace(&self, id: TaskId, path: &Path, base: &ChangeId) -> Result<()> {
        let n = sqlx::query("UPDATE tasks SET workspace_path = $2, base_change = $3, head_change = $3 WHERE id = $1")
            .bind(id.0)
            .bind(path.to_string_lossy().as_ref())
            .bind(&base.0)
            .execute(&self.pool)
            .await
            .map_err(serr)?
            .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("task {id}")));
        }
        Ok(())
    }

    async fn set_head(&self, id: TaskId, head: &ChangeId, touched: &[String]) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let before: Option<(String, String)> =
            sqlx::query_as("SELECT repo, head_change FROM tasks WHERE id = $1 FOR UPDATE")
                .bind(id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(serr)?;
        let Some((repo, old_head)) = before else {
            return Err(AvError::NotFound(format!("task {id}")));
        };
        sqlx::query("UPDATE tasks SET head_change = $2 WHERE id = $1")
            .bind(id.0)
            .bind(&head.0)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        if old_head != head.0 {
            // a checkpoint: the head moved, so subscribers learn of the new work without polling
            insert_event(
                &mut tx,
                &repo,
                "checkpoint",
                Some(id),
                Some(&head.0),
                serde_json::json!({ "from": old_head, "touched": touched.len() }),
            )
            .await?;
        }
        sqlx::query("DELETE FROM task_touched WHERE task_id = $1")
            .bind(id.0)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        sqlx::query("INSERT INTO task_touched (task_id, path) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING")
            .bind(id.0)
            .bind(touched)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        tx.commit().await.map_err(serr)
    }

    async fn touched_paths(&self, id: TaskId) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT path FROM task_touched WHERE task_id = $1 ORDER BY path COLLATE \"C\"",
        )
        .bind(id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        Ok(rows.into_iter().map(|(p,)| p).collect())
    }

    async fn live_tasks_touching(
        &self,
        repo: &str,
        paths: &[String],
        exclude: TaskId,
    ) -> Result<Vec<Task>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS} FROM tasks t
             WHERE t.repo = $1 AND t.status NOT IN ('merged', 'abandoned') AND t.id <> $2
               AND EXISTS (SELECT 1 FROM task_touched x WHERE x.task_id = t.id AND x.path = ANY($3))
             ORDER BY t.created_at, t.slug COLLATE \"C\""
        ))
        .bind(repo)
        .bind(exclude.0)
        .bind(paths)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(task_from_row).collect()
    }

    async fn live_tasks(&self, repo: &str) -> Result<Vec<(Task, Vec<String>)>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS},
                    ARRAY(SELECT x.path FROM task_touched x WHERE x.task_id = t.id
                          ORDER BY x.path COLLATE \"C\") AS touched
             FROM tasks t
             WHERE t.repo = $1 AND t.status NOT IN ('merged', 'abandoned')
             ORDER BY t.created_at, t.slug COLLATE \"C\""
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| Ok((task_from_row(r)?, r.try_get("touched").map_err(serr)?)))
            .collect()
    }

    async fn add_record_with(
        &self,
        r: NewRecord,
        anchor_hashes: &[Option<String>],
        receipt: Option<&str>,
    ) -> Result<Record> {
        let r = r.as_stored()?;
        r.validate()?;
        self.check_record(&r)?;
        if !anchor_hashes.is_empty() && anchor_hashes.len() != r.anchors.len() {
            return Err(AvError::Invalid(format!(
                "{} anchor hashes for {} anchors",
                anchor_hashes.len(),
                r.anchors.len()
            )));
        }
        // Receipts are immutable once written, so resolving one ahead of the transaction is safe;
        // this also rejects a malformed, unknown or ambiguous id before anything is written.
        let receipt_hex = match receipt {
            Some(rc) => {
                let shown = self.get_receipt(rc).await?;
                let shown = shown["id"].as_str().unwrap_or_default();
                Some(format!("{}%", shown.trim_start_matches("rcp:")))
            }
            None => None,
        };
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let record_id = insert_record(
            &mut tx,
            &r,
            anchor_hashes,
            receipt_hex,
            self.task_records_max,
        )
        .await?;
        tx.commit().await.map_err(serr)?;
        self.get_record(record_id).await
    }

    async fn task_records(&self, id: TaskId) -> Result<Vec<Record>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r WHERE r.task_id = $1 ORDER BY r.created_at, r.id"
        ))
        .bind(id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn tasks_text_held(&self, ids: &[TaskId]) -> Result<HashSet<TaskId>> {
        let ids: Vec<Uuid> = ids.iter().map(|t| t.0).collect();
        // each task's first intent, in `task_records`' order, decides (`screen::task_text_held`)
        let held: Vec<Uuid> = sqlx::query_scalar(&format!(
            "SELECT f.task_id FROM (
                 SELECT DISTINCT ON (r.task_id) r.task_id, NOT {NOT_HELD} AS held
                 FROM records r WHERE r.task_id = ANY($1) AND r.kind = 'intent'
                 ORDER BY r.task_id, r.created_at, r.id
             ) f WHERE f.held"
        ))
        .bind(&ids)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        Ok(held.into_iter().map(TaskId).collect())
    }

    async fn count_task_records(&self, id: TaskId) -> Result<i64> {
        sqlx::query_scalar("SELECT count(*) FROM records WHERE task_id = $1")
            .bind(id.0)
            .fetch_one(&self.pool)
            .await
            .map_err(serr)
    }

    async fn records_anchored_to(
        &self,
        repo: &str,
        paths: &[String],
        symbols: &[String],
    ) -> Result<Vec<Record>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND {NOT_HELD}
               AND {NOT_SUPERSEDED}
               AND EXISTS (SELECT 1 FROM anchors a WHERE a.record_id = r.id
                           AND (a.path = ANY($2) OR a.symbol = ANY($3)))
             ORDER BY r.created_at, r.id"
        ))
        .bind(repo)
        .bind(paths)
        .bind(symbols)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn former_paths(
        &self,
        repo: &str,
        path: &str,
    ) -> Result<Vec<(String, chrono::DateTime<chrono::Utc>)>> {
        // each step goes back in time, so a file that moved there and back ends the walk
        sqlx::query_as(
            "WITH RECURSIVE former (path, until) AS (
               SELECT $2::text, 'infinity'::timestamptz
               UNION
               SELECT m.old_path, m.moved_at FROM file_moves m JOIN former f
                 ON m.repo = $1 AND m.new_path = f.path AND m.moved_at < f.until
             )
             SELECT path, max(until) FROM former WHERE until < 'infinity' GROUP BY path",
        )
        .bind(repo)
        .bind(path)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)
    }

    async fn recent_records(&self, repo: &str, limit: usize) -> Result<Vec<Record>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.kind IN ('decision', 'attempt', 'note') AND {NOT_HELD}
               AND {NOT_SUPERSEDED}
             ORDER BY (r.draft OR r.author_agent = $3), r.created_at DESC, r.id DESC
             LIMIT $2"
        ))
        .bind(repo)
        .bind(limit as i64)
        .bind(margincode_core::history::MINED_AUTHOR)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn imported_records(&self, repo: &str, limit: usize) -> Result<Vec<Record>> {
        let of = |author: &str| {
            format!(
                "(SELECT {RECORD_COLS} FROM records r JOIN tasks t ON t.id = r.task_id
                  WHERE t.repo = $1 AND r.kind = 'note' AND r.author_agent = {author} AND {NOT_HELD}
                    AND {NOT_SUPERSEDED}
                  ORDER BY r.created_at DESC, r.id DESC LIMIT $2)"
            )
        };
        let rows = sqlx::query(&format!("{} UNION ALL {}", of("$3"), of("$4")))
            .bind(repo)
            .bind(limit as i64)
            .bind(margincode_core::history::MINED_AUTHOR)
            .bind(margincode_core::rulefile::AUTHOR)
            .fetch_all(&self.pool)
            .await
            .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn record_origins(
        &self,
        ids: &[RecordId],
    ) -> Result<HashMap<RecordId, margincode_core::standing::OriginFacts>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
        let state = crate::dreams::VERDICT_STATE;
        let counts = crate::dreams::verdict_counts();
        let rows = sqlx::query(&format!(
            "SELECT r.id, t.status,
                    (SELECT max(e.at) FROM events e
                     WHERE e.task_id = t.id AND e.kind = 'revert') AS reverted_at,
                    ev.id AS verdict_id, ev.verdict, ev.reason, ev.anchor_hashes, ov.overruled,
                    wd.id AS was_disputed
             FROM records r JOIN tasks t ON t.id = r.task_id
             LEFT JOIN LATERAL (
               SELECT v.id, v.record_id, v.verdict, v.canonical, v.created_at, v.reason,
                      v.anchor_hashes
               FROM record_verdicts v
               WHERE v.record_id = r.id AND v.verdict NOT IN ('promote', 'conflict', 'suspect')
                 AND ({state}) = 'effective'
               ORDER BY v.created_at DESC, v.id LIMIT 1
             ) ev ON {counts}
             LEFT JOIN LATERAL (
               SELECT jsonb_agg(jsonb_build_object(
                        'id', v.id, 'reason', v.reason,
                        'rule', CASE WHEN c.article IS NULL THEN 'conv:' || c.id
                                     WHEN c.repo = '' THEN 'org:' || c.article
                                     ELSE 'art:' || c.article END)
                      ORDER BY c.article IS NULL, c.repo <> '', c.article, c.id) AS overruled
               FROM record_verdicts v JOIN conventions c ON c.id = v.against
               WHERE v.record_id = r.id AND v.verdict = 'conflict' AND ({state}) = 'effective'
             ) ov ON true
             LEFT JOIN LATERAL (
               SELECT v.id FROM record_verdicts v
               JOIN record_verdicts b ON b.retracts = v.id
               WHERE v.record_id = r.id AND v.verdict = 'disputed'
                 AND b.author_agent = $2 AND b.reason = $3
                 AND (ev.created_at IS NULL OR v.created_at > ev.created_at)
               ORDER BY v.created_at DESC, v.id LIMIT 1
             ) wd ON true
             WHERE r.id = ANY($1)"
        ))
        .bind(&ids)
        .bind(crate::dreams::DAEMON)
        .bind(crate::dreams::CODE_CHANGED)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                let status: String = r.try_get("status").map_err(serr)?;
                let kind: Option<String> = r.try_get("verdict").map_err(serr)?;
                let verdict = match kind
                    .as_deref()
                    .and_then(margincode_core::standing::VerdictKind::parse)
                {
                    Some(kind) => {
                        let hashes: serde_json::Value = r.try_get("anchor_hashes").map_err(serr)?;
                        Some(margincode_core::standing::EffectiveVerdict {
                            id: r.try_get("verdict_id").map_err(serr)?,
                            kind,
                            reason: r.try_get("reason").map_err(serr)?,
                            anchor_hashes: serde_json::from_value(hashes).unwrap_or_default(),
                        })
                    }
                    None => None,
                };
                let overruled: Option<serde_json::Value> = r.try_get("overruled").map_err(serr)?;
                let overruled = match overruled {
                    Some(list) => {
                        serde_json::from_value(list).map_err(|e| AvError::Store(e.to_string()))?
                    }
                    None => vec![],
                };
                Ok((
                    RecordId(r.try_get("id").map_err(serr)?),
                    margincode_core::standing::OriginFacts {
                        status: status.parse()?,
                        reverted_at: r.try_get("reverted_at").map_err(serr)?,
                        verdict,
                        overruled,
                        was_disputed: r.try_get("was_disputed").map_err(serr)?,
                    },
                ))
            })
            .collect()
    }

    async fn said_by_a_person(&self, ids: &[RecordId]) -> Result<HashMap<RecordId, String>> {
        let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
        let answers: Vec<(Uuid, String, Option<String>, String)> = sqlx::query_as(
            "WITH RECURSIVE chain (id, earlier, links) AS (
               SELECT id, supersedes, 1 FROM records
               WHERE id = ANY($1) AND kind = 'decision' AND supersedes IS NOT NULL
               UNION ALL
               SELECT c.id, o.supersedes, c.links + 1 FROM chain c
               JOIN records o ON o.id = c.earlier AND o.kind = 'decision'
               WHERE c.links <= $2)
             SELECT r.id, r.author_agent, r.source, r.body FROM chain c
             JOIN records q ON q.id = c.earlier AND q.kind = 'question'
             JOIN records r ON r.id = c.id",
        )
        .bind(&ids)
        .bind(question::MAX_CORRECTIONS as i32)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        if answers.is_empty() {
            return Ok(HashMap::new());
        }
        // not what a person writes too: a review, a correction, an import, a released answer
        let agents: Vec<String> = sqlx::query_scalar(
            "SELECT owner_agent FROM tasks
             UNION
             SELECT author_agent FROM records
             WHERE kind NOT IN ('review', 'validation') AND supersedes IS NULL
               AND held_reason IS NULL AND (source IS NULL OR source NOT LIKE 'import:%')",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        let agents = agents.iter().map(|a| question::fold_name(a)).collect();
        let profiles = self.list_profiles().await?;
        let mut known: HashMap<String, Option<bool>> = HashMap::new();
        let people = self
            .people
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(people) = people {
            for (_, by, ..) in &answers {
                if !known.contains_key(by) {
                    known.insert(by.clone(), people.is_person(by).await);
                }
            }
        }
        let nobody = HashSet::new();
        Ok(answers
            .into_iter()
            .filter(|(_, by, source, _)| {
                let agents = match known.get(by).copied().flatten() {
                    Some(false) => return false,
                    Some(true) => &nobody,
                    None => &agents,
                };
                question::from_a_person(by, source.as_deref(), &profiles, agents)
            })
            .map(|(id, .., body)| {
                let words = question::comment(&body).unwrap_or_default();
                (RecordId(id), words.to_owned())
            })
            .collect())
    }

    async fn get_record(&self, id: RecordId) -> Result<Record> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r WHERE r.id = $1"
        ))
        .bind(id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AvError::NotFound(format!("record {id}")))
    }

    async fn find_record(&self, id_or_prefix: &str) -> Result<Record> {
        let typed = id_or_prefix.trim().to_lowercase();
        // an id is matched without its hyphens, so a prefix may run past the first one whether
        // it was copied with them (a full id) or without (a pack's handle and more)
        let p = typed.replace('-', "");
        if p.len() < 6 || !p.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AvError::Invalid(format!(
                "record id prefix must be >= 6 hex chars: {id_or_prefix:?}"
            )));
        }
        let ids: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM records WHERE replace(id::text, '-', '') LIKE $1 LIMIT 2",
        )
        .bind(format!("{p}%"))
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        match ids.as_slice() {
            [] => Err(AvError::NotFound(format!("record {p}"))),
            [(id,)] => self.get_record(RecordId(*id)).await,
            _ => Err(AvError::Invalid(format!("record prefix {p} is ambiguous"))),
        }
    }

    async fn add_convention(
        &self,
        repo: &str,
        scope_glob: &str,
        text: &str,
    ) -> Result<ConventionId> {
        check_scope_glob(scope_glob)?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let id = PgStore::insert_convention(&mut tx, repo, scope_glob, text, "").await?;
        tx.commit().await.map_err(serr)?;
        Ok(id)
    }

    async fn add_convention_with(&self, c: &NewConvention) -> Result<ConventionId> {
        check_scope_glob(&c.scope_glob)?;
        let check = c.check.as_deref().map(str::trim).filter(|k| !k.is_empty());
        if check.is_some() && !c.required {
            return Err(AvError::Invalid(
                "a check command needs a required convention (--required)".into(),
            ));
        }
        let mut tx = self.pool.begin().await.map_err(serr)?;
        let id = PgStore::insert_convention_with(
            &mut tx,
            &c.repo,
            &c.scope_glob,
            &c.text,
            "",
            c.required,
            check,
        )
        .await?;
        tx.commit().await.map_err(serr)?;
        Ok(id)
    }

    async fn constitution(&self, level: ConstitutionLevel<'_>) -> Result<Constitution> {
        self.read_constitution(level).await
    }

    async fn amendments(&self, level: ConstitutionLevel<'_>) -> Result<Vec<Amendment>> {
        self.read_amendments(level).await
    }

    async fn amend_constitution(
        &self,
        level: ConstitutionLevel<'_>,
        change: &ArticleChange,
        by: &str,
        reason: &str,
    ) -> Result<Amendment> {
        self.write_amendment(level, change, by, reason).await
    }

    async fn set_convention_required(&self, id: ConventionId, required: bool) -> Result<()> {
        let done =
            sqlx::query("UPDATE conventions SET required = $2 WHERE id = $1 AND article IS NULL")
                .bind(id.0)
                .bind(required)
                .execute(&self.pool)
                .await
                .map_err(serr)?;
        if done.rows_affected() == 0 {
            return Err(AvError::NotFound(format!("convention {}", id.0)));
        }
        Ok(())
    }

    async fn events_since(
        &self,
        repo: Option<&str>,
        since: i64,
        limit: usize,
    ) -> Result<Vec<AvEvent>> {
        let rows = sqlx::query(
            "SELECT id, repo, kind, task_id, change, payload, at FROM events
             WHERE id > $1 AND ($2::text IS NULL OR repo = $2) ORDER BY id LIMIT $3",
        )
        .bind(since)
        .bind(repo)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(event_from_row).collect()
    }

    async fn newest_per_check(&self, repo: &str, kind: &str) -> Result<Vec<AvEvent>> {
        // events_repo_kind_id (0041) finds the rows of the kind without reading the repo's feed
        let rows = sqlx::query(
            "SELECT DISTINCT ON (payload->>'check') id, repo, kind, task_id, change, payload, at
             FROM events WHERE repo IN ($1, '') AND kind = $2
             ORDER BY payload->>'check', id DESC",
        )
        .bind(repo)
        .bind(kind)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(event_from_row).collect()
    }

    async fn last_event_id(&self, repo: Option<&str>) -> Result<i64> {
        sqlx::query_scalar(
            "SELECT COALESCE(max(id), 0) FROM events WHERE $1::text IS NULL OR repo = $1",
        )
        .bind(repo)
        .fetch_one(&self.pool)
        .await
        .map_err(serr)
    }

    async fn conventions(&self, repo: &str) -> Result<Vec<Convention>> {
        let rows = sqlx::query(&format!(
            "SELECT {CONVENTION_COLS} FROM conventions
             WHERE repo = $1 AND removed_at IS NULL AND article IS NULL ORDER BY id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter().map(convention_from_row).collect()
    }

    async fn set_convention_check(&self, id: ConventionId, command: Option<&str>) -> Result<()> {
        let n = sqlx::query(
            "UPDATE conventions SET check_command = $2 WHERE id = $1 AND article IS NULL",
        )
        .bind(id.0)
        .bind(command.filter(|c| !c.trim().is_empty()))
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            return Err(AvError::NotFound(format!("convention {}", id.0)));
        }
        Ok(())
    }

    async fn remove_convention(&self, repo: &str, id: ConventionId) -> Result<()> {
        let n = sqlx::query(
            "UPDATE conventions SET removed_at = now()
             WHERE id = $1 AND repo = $2 AND removed_at IS NULL AND article IS NULL",
        )
        .bind(id.0)
        .bind(repo)
        .execute(&self.pool)
        .await
        .map_err(serr)?
        .rows_affected();
        if n == 0 {
            let article: Option<(String, i32)> = sqlx::query_as(
                "SELECT repo, article FROM conventions
                 WHERE id = $1 AND article IS NOT NULL AND removed_at IS NULL",
            )
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(serr)?;
            if let Some((owner, number)) = article {
                return Err(AvError::IllegalState(format!(
                    "conv:{} is {} of the constitution, not a convention: only an amendment \
                     repeals it",
                    id.0,
                    article_handle(owner.is_empty(), number)
                )));
            }
            return Err(AvError::NotFound(format!(
                "convention {} in repo {repo}",
                id.0
            )));
        }
        Ok(())
    }

    async fn conventions_for(&self, repo: &str, paths: &[String]) -> Result<Vec<Convention>> {
        let rows = sqlx::query(&format!(
            "SELECT {CONVENTION_COLS} FROM conventions
             WHERE (repo = $1 OR (repo = '' AND article IS NOT NULL)) AND removed_at IS NULL
             ORDER BY article IS NULL, repo <> '', article, id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        let mut out = vec![];
        for row in &rows {
            let c = convention_from_row(row)?;
            let matcher = Glob::new(&c.scope_glob)
                .map_err(|e| AvError::Store(e.to_string()))?
                .compile_matcher();
            if paths.iter().any(|p| matcher.is_match(p)) {
                out.push(c);
            }
        }
        Ok(out)
    }

    async fn ledger_get(&self, session: &str) -> Result<HashMap<String, Tier>> {
        let rows = sqlx::query("SELECT item_id, tier FROM ledger WHERE session = $1")
            .bind(session)
            .fetch_all(&self.pool)
            .await
            .map_err(serr)?;
        let mut out = HashMap::new();
        for r in rows {
            let tier: String = r.try_get("tier").map_err(serr)?;
            out.insert(r.try_get("item_id").map_err(serr)?, tier.parse()?);
        }
        Ok(out)
    }

    async fn add_receipt(&self, r: NewReceipt) -> Result<String> {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO context_receipts
               (id, task_id, session, head_change, packer_version, budget, tokens, items, omitted)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(id)
        .bind(r.task_id.0)
        .bind(&r.session)
        .bind(&r.head_change.0)
        .bind(r.packer_version as i32)
        .bind(r.budget as i32)
        .bind(r.tokens as i32)
        .bind(serde_json::to_value(&r.items).map_err(|e| AvError::Store(e.to_string()))?)
        .bind(serde_json::to_value(&r.omitted).map_err(|e| AvError::Store(e.to_string()))?)
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        Ok(format!("rcp:{}", &id.simple().to_string()[..8]))
    }

    async fn get_receipt(&self, id_or_prefix: &str) -> Result<serde_json::Value> {
        let p = id_or_prefix
            .trim()
            .trim_start_matches("rcp:")
            .to_lowercase();
        if p.len() < 6 || !p.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Err(AvError::Invalid(format!(
                "receipt id prefix must be >= 6 hex chars: {id_or_prefix:?}"
            )));
        }
        let rows: Vec<(serde_json::Value,)> = sqlx::query_as(
            "SELECT json_build_object(
                'id', 'rcp:' || left(replace(id::text, '-', ''), 8),
                'task_id', task_id, 'session', session, 'head_change', head_change,
                'packer_version', packer_version, 'budget', budget, 'tokens', tokens,
                'items', items, 'omitted', omitted, 'created_at', created_at)::jsonb
             FROM context_receipts WHERE replace(id::text, '-', '') LIKE $1 LIMIT 2",
        )
        .bind(format!("{}%", p.replace('-', "")))
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        match rows.as_slice() {
            [] => Err(AvError::NotFound(format!("receipt {p}"))),
            [(v,)] => Ok(v.clone()),
            _ => Err(AvError::Invalid(format!("receipt prefix {p} is ambiguous"))),
        }
    }

    async fn charge_expand(
        &self,
        session: &str,
        tokens: u64,
        cap: Option<u64>,
    ) -> Result<Option<u64>> {
        // Racing charges on one session queue on the row lock and each re-checks the cap against
        // the committed total, so the total never passes it. No row back means refused.
        let total: Option<(i64,)> = sqlx::query_as(
            "INSERT INTO ledger_sessions (session, expand_tokens)
             SELECT $1, $2 WHERE $3::bigint IS NULL OR $2 <= $3
             ON CONFLICT (session) DO UPDATE
               SET expand_tokens = ledger_sessions.expand_tokens + EXCLUDED.expand_tokens,
                   last_seen = now()
               WHERE $3::bigint IS NULL
                  OR ledger_sessions.expand_tokens + EXCLUDED.expand_tokens <= $3
             RETURNING expand_tokens",
        )
        .bind(session)
        .bind(tokens as i64)
        .bind(cap.map(|c| c.min(i64::MAX as u64) as i64))
        .fetch_optional(&self.pool)
        .await
        .map_err(serr)?;
        Ok(total.map(|(t,)| t as u64))
    }

    async fn expand_tokens(&self, session: &str) -> Result<u64> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT expand_tokens FROM ledger_sessions WHERE session = $1")
                .bind(session)
                .fetch_optional(&self.pool)
                .await
                .map_err(serr)?;
        Ok(row.map_or(0, |(t,)| t as u64))
    }

    async fn set_anchor_hashes(&self, record: RecordId, hashes: &[Option<String>]) -> Result<()> {
        let rec = self.get_record(record).await?;
        let mut tx = self.pool.begin().await.map_err(serr)?;
        for (a, h) in rec.anchors.iter().zip(hashes) {
            sqlx::query(
                "UPDATE anchors SET content_hash = $4
                 WHERE record_id = $1 AND path = $2 AND symbol IS NOT DISTINCT FROM $3",
            )
            .bind(record.0)
            .bind(&a.path)
            .bind(&a.symbol)
            .bind(h)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        }
        tx.commit().await.map_err(serr)
    }

    async fn cite_receipt(&self, record: RecordId, receipt: &str) -> Result<()> {
        let full: String = self.get_receipt(receipt).await?["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let done = sqlx::query(
            "UPDATE records SET receipt_id =
               (SELECT id FROM context_receipts WHERE replace(id::text, '-', '') LIKE $2 LIMIT 1)
             WHERE id = $1",
        )
        .bind(record.0)
        .bind(format!("{}%", full.trim_start_matches("rcp:")))
        .execute(&self.pool)
        .await
        .map_err(serr)?;
        if done.rows_affected() == 0 {
            return Err(AvError::NotFound(format!("record {}", record.0)));
        }
        Ok(())
    }

    async fn ledger_put(&self, session: &str, sent: &[(String, Tier)]) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        for (item, tier) in sent {
            sqlx::query(
                "INSERT INTO ledger (session, item_id, tier) VALUES ($1,$2,$3)
                 ON CONFLICT (session, item_id) DO UPDATE SET last_seen = now(), tier = CASE
                   WHEN array_position(ARRAY['handle','summary','full'], EXCLUDED.tier)
                      > array_position(ARRAY['handle','summary','full'], ledger.tier)
                   THEN EXCLUDED.tier ELSE ledger.tier END",
            )
            .bind(session)
            .bind(item)
            .bind(tier.as_str())
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        }
        tx.commit().await.map_err(serr)
    }

    async fn search_records_fts(
        &self,
        repo: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<Record>> {
        if query.trim().is_empty() {
            return Ok(vec![]);
        }
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r
             JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND {NOT_HELD}
               AND r.tsv @@ plainto_tsquery('english', $2)
               AND {NOT_SUPERSEDED}
             ORDER BY ts_rank(r.tsv, plainto_tsquery('english', $2)) DESC, r.created_at DESC, r.summary COLLATE \"C\", r.id
             LIMIT $3"
        ))
        .bind(repo)
        .bind(query)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    async fn search_records_any_word(
        &self,
        repo: &str,
        task: TaskId,
        terms: &[String],
        limit: usize,
    ) -> Result<Vec<Record>> {
        if terms.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        // Each term is parsed on its own (so no term can be read as query syntax), its lexemes
        // joined by OR; a stop word gives an empty query and is left out. The rank is divided by
        // 1 + log(length) (`ts_rank`'s 1): a long commit message holds a few words of any query.
        let rows = sqlx::query(&format!(
            "WITH q AS (
                 SELECT string_agg(p::text, ' | ' ORDER BY t)::tsquery AS q
                 FROM unnest($3::text[]) AS t, plainto_tsquery('english', t) AS p
                 WHERE numnode(p) > 0
             )
             SELECT {RECORD_COLS} FROM records r
             JOIN tasks t ON t.id = r.task_id
             CROSS JOIN q
             WHERE t.repo = $1 AND r.task_id <> $2 AND {NOT_HELD}
               AND r.tsv @@ q.q
               AND {NOT_SUPERSEDED}
             ORDER BY ts_rank(r.tsv, q.q, 1) DESC, r.created_at DESC, r.summary COLLATE \"C\", r.id
             LIMIT $4"
        ))
        .bind(repo)
        .bind(task.0)
        .bind(terms)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }
}

fn verdict_row(r: &PgRow) -> Result<VerdictRow> {
    let verdict: String = r.try_get("verdict").map_err(serr)?;
    let opt = |col: &str| -> Result<Option<ChangeId>> {
        Ok(r.try_get::<Option<String>, _>(col)
            .map_err(serr)?
            .map(ChangeId))
    };
    Ok(VerdictRow {
        reviewer: r.try_get("reviewer").map_err(serr)?,
        verdict: verdict.parse()?,
        head: ChangeId(r.try_get("head_change").map_err(serr)?),
        base: opt("base_change")?,
        carried_from: opt("carried_from")?,
        at: Some(r.try_get("created_at").map_err(serr)?),
    })
}

/// Advisory lock taken by every event insert: event ids then commit in the order they were
/// drawn, so a reader paging by `id > since` never skips one that committed late.
const EVENTS_LOCK: i64 = 0x6176_6576_656e_7473; // "avevents"

fn event_from_row(r: &PgRow) -> Result<AvEvent> {
    Ok(AvEvent {
        id: r.try_get("id").map_err(serr)?,
        repo: r.try_get("repo").map_err(serr)?,
        kind: r.try_get("kind").map_err(serr)?,
        task_id: r
            .try_get::<Option<Uuid>, _>("task_id")
            .map_err(serr)?
            .map(TaskId),
        change: r.try_get("change").map_err(serr)?,
        payload: r.try_get("payload").map_err(serr)?,
        at: r.try_get("at").map_err(serr)?,
    })
}

pub(crate) async fn insert_event(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    repo: &str,
    kind: &str,
    task: Option<TaskId>,
    change: Option<&str>,
    payload: serde_json::Value,
) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(EVENTS_LOCK)
        .execute(&mut **tx)
        .await
        .map_err(serr)?;
    sqlx::query(
        "INSERT INTO events (repo, kind, task_id, change, payload) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(repo)
    .bind(kind)
    .bind(task.map(|t| t.0))
    .bind(change.filter(|c| !c.is_empty()))
    .bind(payload)
    .execute(&mut **tx)
    .await
    .map_err(serr)?;
    Ok(())
}

/// The conditional status update of a lifecycle transition, and its feed event, inside `tx`.
/// `merged` reports the merge commit (stored by `set_merge_state` just before), any other event
/// the task's head.
async fn set_status_reporting(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: TaskId,
    from: TaskStatus,
    to: TaskStatus,
    event: margincode_core::lifecycle::Event,
) -> Result<()> {
    let row = sqlx::query(
        "UPDATE tasks SET status = $3 WHERE id = $1 AND status = $2
         RETURNING repo, head_change, merge_commit",
    )
    .bind(id.0)
    .bind(from.as_str())
    .bind(to.as_str())
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?
    .ok_or_else(|| {
        AvError::IllegalState(format!(
            "task {id} changed status while {event:?} was being applied; reload and retry"
        ))
    })?;
    let repo: String = row.try_get("repo").map_err(serr)?;
    let change: Option<String> = if event == margincode_core::lifecycle::Event::MergeOk {
        row.try_get("merge_commit").map_err(serr)?
    } else {
        row.try_get("head_change").map_err(serr)?
    };
    insert_event(
        tx,
        &repo,
        event.feed_kind(),
        Some(id),
        change.as_deref(),
        serde_json::json!({"from": from.as_str(), "to": to.as_str()}),
    )
    .await
}

/// Inserts a task at the slug `base`, or at `base-2`, `base-3`, … when it is taken, and returns
/// its slug. `created_at` `None` is now.
pub(crate) async fn insert_task(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    t: &NewTask,
    base: &str,
    status: TaskStatus,
    created_at: Option<chrono::DateTime<chrono::Utc>>,
) -> Result<String> {
    let mut n = 1u32;
    loop {
        let slug = if n == 1 {
            base.to_owned()
        } else {
            format!("{base}-{n}")
        };
        let inserted = sqlx::query(
            "INSERT INTO tasks (id, repo, slug, title, goal, owner_agent, status, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,COALESCE($8, now()))
             ON CONFLICT (repo, slug) DO NOTHING",
        )
        .bind(id)
        .bind(&t.repo)
        .bind(&slug)
        .bind(&t.title)
        .bind(&t.goal)
        .bind(&t.owner_agent)
        .bind(status.as_str())
        .bind(created_at)
        .execute(&mut **tx)
        .await
        .map_err(serr)?
        .rows_affected();
        if inserted == 1 {
            return Ok(slug);
        }
        n += 1;
    }
}

async fn insert_record(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    r: &NewRecord,
    anchor_hashes: &[Option<String>],
    receipt_hex: Option<String>,
    task_records_max: u32,
) -> Result<RecordId> {
    let id = Uuid::new_v4();
    // a holding task (mined history, a repo's memory, a seed or an import: merged, with no
    // base) is shared by every agent, so it is not capped
    let (repo, holding): (String, bool) = sqlx::query_as(
        "SELECT repo, status = 'merged' AND base_change = '' FROM tasks WHERE id = $1",
    )
    .bind(r.task_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?
    .ok_or_else(|| AvError::NotFound(format!("task {}", r.task_id)))?;
    let mut held = r.held().map(|h| h.as_str());
    if task_records_max > 0 && !holding {
        // the task's row is locked, so of two inserts at once the second counts the first's
        sqlx::query("SELECT 1 FROM tasks WHERE id = $1 FOR UPDATE")
            .bind(r.task_id.0)
            .execute(&mut **tx)
            .await
            .map_err(serr)?;
        let written: i64 = sqlx::query_scalar("SELECT count(*) FROM records WHERE task_id = $1")
            .bind(r.task_id.0)
            .fetch_one(&mut **tx)
            .await
            .map_err(serr)?;
        if held.is_none() && written >= i64::from(task_records_max) {
            held = Some(margincode_core::screen::MANY_RECORDS);
        }
    }
    if r.kind == RecordKind::Question {
        // the task's row is locked, so of two inserts at once the second counts the first's
        sqlx::query("SELECT 1 FROM tasks WHERE id = $1 FOR UPDATE")
            .bind(r.task_id.0)
            .execute(&mut **tx)
            .await
            .map_err(serr)?;
        let open: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM records q WHERE q.task_id = $1 AND q.kind = 'question'
               AND NOT EXISTS (SELECT 1 FROM records n WHERE n.supersedes = q.id
                               AND (n.held_reason IS NULL OR n.released_at IS NOT NULL))",
        )
        .bind(r.task_id.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(serr)?;
        if open >= question::MAX_OPEN_QUESTIONS as i64 {
            return Err(AvError::IllegalState(format!(
                "task {} already has {open} open questions: answer or withdraw one first",
                r.task_id
            )));
        }
    }
    let superseded = match r.supersedes {
        Some(old) => Some((old, superseded_task(tx, &repo, r, old).await?)),
        None => None,
    };
    let row = RecordRow {
        id,
        created_at: None,
        held,
        receipt_hex,
    };
    insert_record_row(tx, r, row, anchor_hashes).await?;
    let record_id = RecordId(id);
    // a held record is embedded, and supersedes, once a person releases it
    // (`PgStore::release_record`)
    match held {
        None => {
            enqueue_record_upsert(tx, &repo, record_id, r, r.change_id.clone()).await?;
            if let Some((old, old_task)) = superseded {
                enqueue_supersede(tx, &repo, old, old_task).await?;
            }
        }
        Some(h) => {
            let payload = serde_json::json!({"record": record_id, "reason": h,
                                             "by": r.author_agent});
            insert_event(tx, &repo, "record:held", Some(r.task_id), None, payload).await?;
        }
    }
    Ok(record_id)
}

/// The task of the record `old`, once `r`, a record of `repo`, may supersede it.
///
/// Superseding hides the old record from every pack and search of its repo, so what may
/// supersede what is enforced here, whoever the caller is: only a record of the same repo,
/// only what `supersede_refusal` allows, and one successor per record. The old record's row is
/// locked first, so of two inserts superseding it at once the second waits for the first to
/// commit, then sees its record and is refused (callers that check beforehand, like the
/// daemon, cannot tell them apart: they hold a lock per task). A record's row is never deleted, so
/// what is read here still holds when the outbox row is written.
pub(crate) async fn superseded_task(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    repo: &str,
    r: &NewRecord,
    old: RecordId,
) -> Result<Uuid> {
    let (old_repo, old_task, old_kind): (String, Uuid, String) = sqlx::query_as(
        "SELECT t.repo, r.task_id, r.kind FROM records r
         JOIN tasks t ON t.id = r.task_id WHERE r.id = $1 FOR UPDATE OF r",
    )
    .bind(old.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?
    .ok_or_else(|| AvError::NotFound(format!("record {old}")))?;
    if old_repo != repo {
        return Err(AvError::IllegalState(format!(
            "record {old} is not a record of repo {repo}, so it cannot be superseded there"
        )));
    }
    let old_kind: RecordKind = old_kind.parse()?;
    if let Some(why) = supersede_refusal(old_kind, r.kind, old_task == r.task_id.0) {
        return Err(AvError::IllegalState(format!(
            "record {old} ({}) cannot be superseded by a record of kind {}: {why}",
            old_kind.as_str(),
            r.kind.as_str()
        )));
    }
    let successor: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM records WHERE supersedes = $1
               AND (held_reason IS NULL OR released_at IS NOT NULL) LIMIT 1",
    )
    .bind(old.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?;
    if let Some(by) = successor {
        return Err(AvError::Conflict(format!(
            "record {old} is already superseded, by record {}",
            RecordId(by)
        )));
    }
    Ok(old_task)
}

/// What a record's row holds beside its `NewRecord`.
pub(crate) struct RecordRow<'a> {
    pub(crate) id: Uuid,
    /// `None` is now.
    pub(crate) created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub(crate) held: Option<&'a str>,
    pub(crate) receipt_hex: Option<String>,
}

/// The one INSERT of a record and its anchors.
pub(crate) async fn insert_record_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    r: &NewRecord,
    row: RecordRow<'_>,
    anchor_hashes: &[Option<String>],
) -> Result<()> {
    let outside = r.outside.clone().map(|mut kinds| {
        kinds.sort();
        kinds.dedup();
        kinds
    });
    sqlx::query(
        "INSERT INTO records (id, task_id, kind, summary, body, change_id, supersedes, author_agent,
                              receipt_id, draft, held_reason, source, outside, created_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,
                 (SELECT c.id FROM context_receipts c
                  WHERE replace(c.id::text, '-', '') LIKE $9 LIMIT 1), $10, $11, $12, $13,
                 COALESCE($14, now()))",
    )
    .bind(row.id)
    .bind(r.task_id.0)
    .bind(r.kind.as_str())
    .bind(&r.summary)
    .bind(&r.body)
    .bind(r.change_id.as_ref().map(|c| c.0.clone()))
    .bind(r.supersedes.map(|s| s.0))
    .bind(&r.author_agent)
    .bind(row.receipt_hex)
    .bind(r.draft)
    .bind(row.held)
    .bind(&r.source)
    .bind(outside)
    .bind(row.created_at)
    .execute(&mut **tx)
    .await
    .map_err(serr)?;
    for (i, a) in r.anchors.iter().enumerate() {
        sqlx::query(
            "INSERT INTO anchors (record_id, path, symbol, content_hash) VALUES ($1,$2,$3,$4)",
        )
        .bind(row.id)
        .bind(&a.path)
        .bind(&a.symbol)
        .bind(anchor_hashes.get(i).cloned().flatten())
        .execute(&mut **tx)
        .await
        .map_err(serr)?;
    }
    Ok(())
}

pub(crate) async fn enqueue_supersede(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    repo: &str,
    old: RecordId,
    old_task: Uuid,
) -> Result<()> {
    PgStore::enqueue(
        &mut **tx,
        &NewOutbox {
            kind: SemanticKind::Record,
            op: OutboxOp::Supersede,
            entity_id: old.to_string(),
            repo: repo.to_owned(),
            task_id: Some(TaskId(old_task)),
            record_id: Some(old),
            symbol_id: None,
            convention_id: None,
            path: None,
            change_id: None,
            superseded: true,
            text: None,
        },
    )
    .await
}

pub(crate) async fn enqueue_record_upsert(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    repo: &str,
    record_id: RecordId,
    r: &NewRecord,
    change_id: Option<ChangeId>,
) -> Result<()> {
    let text = if r.body.is_empty() {
        r.summary.clone()
    } else {
        format!("{}\n{}", r.summary, r.body)
    };
    PgStore::enqueue(
        &mut **tx,
        &NewOutbox {
            kind: SemanticKind::Record,
            op: OutboxOp::Upsert,
            entity_id: record_id.to_string(),
            repo: repo.to_owned(),
            task_id: Some(r.task_id),
            record_id: Some(record_id),
            symbol_id: None,
            convention_id: None,
            path: None,
            change_id,
            superseded: false,
            text: Some(text),
        },
    )
    .await
}

/// The most words [`PgStore::search_records_as_written`] looks for: each is one more read of
/// every note, and a longer query is a sentence, for which full-text search does.
const MAX_WORDS_AS_WRITTEN: usize = 12;
/// The longest query it looks for: Postgres refuses a pattern of some ten thousand characters.
const MAX_QUERY_AS_WRITTEN: usize = 1000;

/// Matches `word` where it stands as a word: next to it there may be anything but a letter or a
/// digit. One that is not all ASCII matches anywhere, as Japanese puts no space between words.
fn as_word(word: &str) -> String {
    let mut escaped = String::new();
    for c in word.chars() {
        if c.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    if word.is_ascii() {
        format!("(^|[^a-z0-9]){escaped}($|[^a-z0-9])")
    } else {
        escaped
    }
}

impl PgStore {
    /// The records of `repo` in which the words of `query` stand as written, but for their case:
    /// all of them, or with `any` at least one. Those with the most words come first, then the
    /// newest. Finds what full-text search cannot: it takes a path, a dotted name and a run of
    /// Japanese for one word each. The words it leaves out ("the") are left out here too, and so
    /// are superseded and held records. Nothing for more than `MAX_WORDS_AS_WRITTEN` words or
    /// `MAX_QUERY_AS_WRITTEN` bytes.
    pub async fn search_records_as_written(
        &self,
        repo: &str,
        query: &str,
        any: bool,
        limit: usize,
    ) -> Result<Vec<Record>> {
        let has = if any { "ANY" } else { "ALL" };
        let words: Vec<&str> = query
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .collect();
        if words.len() > MAX_WORDS_AS_WRITTEN || query.len() > MAX_QUERY_AS_WRITTEN {
            return Ok(vec![]);
        }
        let patterns: Vec<String> = words.iter().map(|w| as_word(w)).collect();
        let rows = sqlx::query(&format!(
            "WITH w AS (
                 SELECT array_agg(p) AS patterns FROM unnest($2::text[], $3::text[]) AS u(word, p)
                 WHERE numnode(plainto_tsquery('english', word)) > 0
             )
             SELECT {RECORD_COLS} FROM records r
             JOIN tasks t ON t.id = r.task_id
             CROSS JOIN w
             WHERE t.repo = $1 AND {NOT_HELD}
               AND (r.summary || ' ' || r.body) ~* {has}(w.patterns)
               AND {NOT_SUPERSEDED}
             ORDER BY (SELECT count(*) FROM unnest(w.patterns) AS p
                       WHERE (r.summary || ' ' || r.body) ~* p) DESC, r.created_at DESC, r.id
             LIMIT $4"
        ))
        .bind(repo)
        .bind(&words)
        .bind(&patterns)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    /// The records of `repo` held for a person and not yet released, oldest first.
    pub async fn held_records(&self, repo: &str) -> Result<Vec<Record>> {
        let rows = sqlx::query(&format!(
            "SELECT {RECORD_COLS} FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 AND r.removed_at IS NULL AND NOT {NOT_HELD}
             ORDER BY r.created_at, r.id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        self.hydrate_records(rows).await
    }

    /// Releases a held record: from now on it is shown as any other record, embedded, and it
    /// supersedes the record it names. The one UPDATE of a record's text row besides
    /// `cite_receipt`: it sets `released_at` and `released_by` once, and clears `supersedes` when
    /// the record it names has had another successor since (the release supersedes nothing then;
    /// `record:released` names that record as `superseded_since`). `IllegalState` when it is not
    /// held (or was released already).
    pub async fn release_record(&self, id: RecordId, by: &str) -> Result<Record> {
        let mut tx = self.pool.begin().await.map_err(serr)?;
        // the target's row first, as `insert_record` locks it, so a release and an insert that
        // supersede the same record wait for each other
        let mut target: Option<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT o.id, o.task_id FROM records r JOIN records o ON o.id = r.supersedes
             WHERE r.id = $1 FOR UPDATE OF o",
        )
        .bind(id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?;
        let mut superseded_since = None;
        if let Some((old, _)) = target {
            let successor: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM records WHERE supersedes = $1 AND id <> $2
                   AND (held_reason IS NULL OR released_at IS NOT NULL) LIMIT 1",
            )
            .bind(old)
            .bind(id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(serr)?;
            if successor.is_some() {
                superseded_since = Some(RecordId(old));
                target = None;
            }
        }
        let row = sqlx::query(
            "UPDATE records r SET released_at = now(), released_by = $2,
                    supersedes = CASE WHEN $3 THEN NULL ELSE r.supersedes END
             FROM tasks t
             WHERE r.id = $1 AND t.id = r.task_id
               AND r.held_reason IS NOT NULL AND r.released_at IS NULL
             RETURNING t.repo, r.task_id, r.kind, r.summary, r.body, r.change_id, r.author_agent",
        )
        .bind(id.0)
        .bind(by)
        .bind(superseded_since.is_some())
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?;
        let Some(row) = row else {
            self.get_record(id).await?;
            return Err(AvError::IllegalState(format!(
                "record {id} is not held for a person"
            )));
        };
        let kind: String = row.try_get("kind").map_err(serr)?;
        let released = NewRecord {
            task_id: TaskId(row.try_get("task_id").map_err(serr)?),
            kind: kind.parse()?,
            summary: row.try_get("summary").map_err(serr)?,
            body: row.try_get("body").map_err(serr)?,
            change_id: None,
            supersedes: None,
            author_agent: row.try_get("author_agent").map_err(serr)?,
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        };
        let repo: String = row.try_get("repo").map_err(serr)?;
        let change_id = row
            .try_get::<Option<String>, _>("change_id")
            .map_err(serr)?
            .map(ChangeId);
        enqueue_record_upsert(&mut tx, &repo, id, &released, change_id).await?;
        let mut payload = serde_json::json!({"record": id, "by": by});
        if let Some(old) = superseded_since {
            payload["superseded_since"] = serde_json::json!(old);
        }
        insert_event(
            &mut tx,
            &repo,
            "record:released",
            Some(released.task_id),
            None,
            payload,
        )
        .await?;
        if let Some((old, old_task)) = target {
            enqueue_supersede(&mut tx, &repo, RecordId(old), old_task).await?;
            let payload =
                serde_json::json!({"old": RecordId(old), "new": id, "by": released.author_agent});
            insert_event(
                &mut tx,
                &repo,
                "record:superseded",
                Some(released.task_id),
                None,
                payload,
            )
            .await?;
        }
        tx.commit().await.map_err(serr)?;
        self.get_record(id).await
    }
}

impl PgStore {
    /// Open, in-review, handed-off and conflicted tasks (of `repo`, or all), oldest `since`
    /// first, each with when it entered its status and, in review, when it was approved. The
    /// dashboard's rules, server-side (`GET /v1/attention`); `tasks_with_status_since` differs
    /// in counting an approval as entering review.
    pub async fn tasks_in_flight(&self, repo: Option<&str>) -> Result<Vec<TaskInFlight>> {
        let rows = sqlx::query(&format!(
            "SELECT {TASK_COLS}, COALESCE(s.s_at, t.created_at) AS since,
                    CASE WHEN t.status = 'in_review' AND v.v_kind = 'approve' THEN v.v_at END
                        AS approved_at
             FROM tasks t
             LEFT JOIN LATERAL (
                SELECT e.at AS s_at FROM events e
                WHERE e.repo = t.repo AND e.task_id = t.id
                  AND ((e.payload->>'to' = t.status
                        AND (e.payload->>'from') IS DISTINCT FROM t.status)
                       OR e.kind = 'status:' || t.status
                       OR (e.kind = 'claim' AND t.status = 'open'))
                ORDER BY e.id DESC LIMIT 1
             ) s ON true
             LEFT JOIN LATERAL (
                SELECT e.at AS v_at, e.kind AS v_kind FROM events e
                WHERE e.repo = t.repo AND e.task_id = t.id
                  AND e.kind IN ('approve', 'submit', 'undo')
                ORDER BY e.id DESC LIMIT 1
             ) v ON true
             WHERE t.status IN ('open', 'in_review', 'handed_off', 'conflicted')
               AND ($1::text IS NULL OR t.repo = $1)
             ORDER BY since, t.id"
        ))
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(TaskInFlight {
                    task: task_from_row(r)?,
                    since: r.try_get("since").map_err(serr)?,
                    approved_at: r.try_get("approved_at").map_err(serr)?,
                })
            })
            .collect()
    }

    /// What `agent` did, newest first, from what the store already keeps: the records it wrote,
    /// the tasks it started and claimed, its review verdicts, the submits it made (a submit is the task owner's, and
    /// the owner changes only by a claim, so a submit with no later claim of its task is the
    /// current owner's) and the merges it made. `repo` keeps one repo's entries.
    pub async fn agent_timeline(
        &self,
        agent: &str,
        repo: Option<&str>,
        limit: i64,
    ) -> Result<Vec<TimelineItem>> {
        let rows = sqlx::query(&format!(
            "SELECT x.at, x.kind, x.task_id, t.repo, t.slug, t.title, x.text FROM (
                 SELECT r.created_at AS at, r.kind, r.task_id,
                        CASE WHEN {NOT_HELD} THEN r.summary ELSE '' END AS text, r.id::text AS k
                 FROM records r WHERE r.author_agent = $1
               UNION ALL
                 SELECT e.at, e.kind, e.task_id, '', e.id::text
                 FROM events e
                 WHERE e.kind IN ('started', 'claim') AND e.payload->>'agent' = $1
                   AND e.task_id IS NOT NULL
               UNION ALL
                 SELECT e.at, e.kind, e.task_id, '', e.id::text
                 FROM events e JOIN tasks o ON o.id = e.task_id
                 WHERE e.kind = 'submit' AND o.owner_agent = $1
                   AND NOT EXISTS (SELECT 1 FROM events c
                                   WHERE c.task_id = e.task_id AND c.kind = 'claim' AND c.id > e.id)
               UNION ALL
                 SELECT v.created_at, v.verdict, v.task_id, '', v.id::text
                 FROM review_verdicts v WHERE v.reviewer = $1
               UNION ALL
                 SELECT m.merged_at, 'merged', m.id, '', m.id::text
                 FROM tasks m WHERE m.merged_by = $1 AND m.merged_at IS NOT NULL
             ) x JOIN tasks t ON t.id = x.task_id
             WHERE ($2::text IS NULL OR t.repo = $2)
             ORDER BY x.at DESC, x.kind, x.k DESC
             LIMIT $3"
        ))
        .bind(agent)
        .bind(repo)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok(TimelineItem {
                    at: r.try_get("at").map_err(serr)?,
                    kind: r.try_get("kind").map_err(serr)?,
                    task_id: r.try_get("task_id").map_err(serr)?,
                    repo: r.try_get("repo").map_err(serr)?,
                    slug: r.try_get("slug").map_err(serr)?,
                    title: r.try_get("title").map_err(serr)?,
                    text: r.try_get("text").map_err(serr)?,
                })
            })
            .collect()
    }
}
