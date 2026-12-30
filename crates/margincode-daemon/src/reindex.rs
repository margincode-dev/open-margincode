//! `POST /v1/reindex` and the worker's tick, which serialize on one Postgres advisory lock, and the
//! refill of an index that lost its notes.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use margincode_core::{
    Anchor, AvError, ChangeId, NewOutbox, OutboxOp, Result, SemanticKind, TaskId,
};
use margincode_index::{IndexStats, is_indexable};
use margincode_pack::{code_hash, symbol_hashes};
use margincode_store::PgStore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::pool::PoolConnection;
use sqlx::postgres::Postgres;

use crate::AppState;
use crate::error::{ApiError, ApiResult};
use crate::worker::{DrainStats, OutboxWorker};

pub const SEMANTIC_LOCK_KEY: i64 = 7_420_002;

fn serr(e: sqlx::Error) -> AvError {
    AvError::Store(e.to_string())
}

/// The lock is session-scoped: lock and unlock must run on the same pooled connection.
async fn unlock(conn: &mut PoolConnection<Postgres>) {
    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(SEMANTIC_LOCK_KEY)
        .execute(&mut **conn)
        .await;
}

/// One worker tick: skipped (`None`) while a reindex holds the lock.
pub async fn worker_tick(pool: &PgPool, worker: &OutboxWorker) -> Result<Option<DrainStats>> {
    let mut conn = pool.acquire().await.map_err(serr)?;
    let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(SEMANTIC_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await
        .map_err(serr)?;
    if !got {
        return Ok(None);
    }
    let result = worker.drain_once().await;
    unlock(&mut conn).await;
    result.map(Some)
}

/// The last reindex asked for with `wait: false`, by repo (`""` for all of them).
pub(crate) type Reindexes = Arc<Mutex<HashMap<String, ReindexJob>>>;

#[derive(Clone, Serialize)]
pub(crate) struct ReindexJob {
    /// `running`, `done` or `failed`.
    state: &'static str,
    #[serde(flatten)]
    report: Option<ReindexReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Deserialize, Default)]
pub(crate) struct ReindexRequest {
    repo: Option<String>,
    /// `false`: answer `202` at once; the client polls `GET /v1/reindex`. The reindex runs on a
    /// task of its own either way, so a client that goes away does not stop it.
    wait: Option<bool>,
}

#[derive(Clone, Serialize)]
pub(crate) struct ReindexReport {
    repo: Option<String>,
    /// Files of main whose symbols were extracted again; unchanged files are skipped by content
    /// hash, so this is 0 unless the index was out of date (e.g. after migration 0020).
    code_files_reindexed: usize,
    enqueued: usize,
    upserted: usize,
    /// Rows left for the worker, which goes on with them (an embedder that refuses for a while).
    left: i64,
    degraded: Vec<String>,
}

pub(crate) async fn reindex(
    State(st): State<AppState>,
    body: Option<Json<ReindexRequest>>,
) -> std::result::Result<(StatusCode, Json<Value>), ApiError> {
    let Json(ask) = body.unwrap_or_default();
    let repo = ask.repo.filter(|r| !r.trim().is_empty());
    if ask.wait.unwrap_or(true) {
        let report = locked_run(&st, repo).await?;
        return Ok((StatusCode::OK, Json(json!(report))));
    }
    let key = repo.clone().unwrap_or_default();
    let running = ReindexJob {
        state: "running",
        report: None,
        error: None,
    };
    let last = jobs(&st).insert(key.clone(), running.clone());
    if last.is_none_or(|job| job.state != "running") {
        tokio::spawn(async move {
            let (state, report, error) = match locked_run(&st, repo).await {
                Ok(report) => ("done", Some(report), None),
                Err(e) => ("failed", None, Some(e.to_string())),
            };
            let job = ReindexJob {
                state,
                report,
                error,
            };
            jobs(&st).insert(key, job);
        });
    }
    Ok((StatusCode::ACCEPTED, Json(json!(running))))
}

fn jobs(st: &AppState) -> std::sync::MutexGuard<'_, HashMap<String, ReindexJob>> {
    st.reindexes.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Deserialize)]
pub(crate) struct JobQuery {
    #[serde(default)]
    repo: String,
}

/// The last reindex of `repo` (or of all) asked for with `wait: false`, while it runs with how
/// many rows are left. In memory: a daemon that started since knows none.
pub(crate) async fn reindex_job(
    State(st): State<AppState>,
    Query(q): Query<JobQuery>,
) -> ApiResult<Value> {
    let job = jobs(&st).get(&q.repo).cloned();
    let job = job.ok_or_else(|| AvError::NotFound("no reindex since the daemon started".into()))?;
    let mut answer = json!(job);
    if job.state == "running" {
        let repo = Some(q.repo.as_str()).filter(|r| !r.is_empty());
        answer["left"] = json!(st.pg.outbox_count(repo).await?);
    }
    Ok(Json(answer))
}

/// [`run`] under the lock, on a task of its own: a caller that is dropped would leave the lock on
/// a pooled connection and the work half done.
async fn locked_run(st: &AppState, repo: Option<String>) -> Result<ReindexReport> {
    let st = st.clone();
    let run = tokio::spawn(async move {
        let mut conn = st.pg.pool().acquire().await.map_err(serr)?;
        sqlx::query("SELECT pg_advisory_lock($1)")
            .bind(SEMANTIC_LOCK_KEY)
            .execute(&mut *conn)
            .await
            .map_err(serr)?;
        let result = run(&st, repo.as_deref()).await;
        unlock(&mut conn).await;
        result
    });
    run.await
        .map_err(|e| AvError::Index(format!("the reindex stopped: {e}")))?
}

/// Queues everything for the vector index again when it lost its notes: it holds less than half of
/// the records that Postgres has and no longer queues for it (a volume that was wiped, a restored
/// backup). Packs would go on without the older notes and nobody would know. It drops nothing, as
/// [`reindex`] does: nobody asked for it, and another daemon may use the same Qdrant. Returns
/// whether it did.
pub async fn refill_if_lost(st: &AppState) -> Result<bool> {
    let Some(vectors) = &st.vectors else {
        return Ok(false);
    };
    let want = st.pg.count_embedded_records().await?;
    let have = vectors.count(SemanticKind::Record).await?;
    if have * 2 >= want {
        return Ok(false);
    }
    let rows = rebuild_rows(st, None).await?;
    let queued = rows.len();
    tracing::warn!(
        have,
        want,
        queued,
        "the search index lost notes: filling it again"
    );
    let mut tx = st.pg.pool().begin().await.map_err(serr)?;
    for rows in rows.chunks(1000) {
        PgStore::enqueue_many(&mut *tx, rows).await?;
    }
    tx.commit().await.map_err(serr)?;
    Ok(true)
}

async fn run(st: &AppState, repo: Option<&str>) -> Result<ReindexReport> {
    let (code_files_reindexed, code_degraded) = refresh_main(st, repo).await?;
    // what is queued before the read below is in it; what is written meanwhile stays queued
    let queued: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM outbox WHERE $1::text IS NULL OR repo = $1")
            .bind(repo)
            .fetch_all(st.pg.pool())
            .await
            .map_err(serr)?;
    let rows = rebuild_rows(st, repo).await?;
    let enqueued = rows.len();
    let mut tx = st.pg.pool().begin().await.map_err(serr)?;
    sqlx::query("DELETE FROM outbox WHERE id = ANY($1)")
        .bind(&queued)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
    for rows in rows.chunks(1000) {
        PgStore::enqueue_many(&mut *tx, rows).await?;
    }
    tx.commit().await.map_err(serr)?;

    let mut report = ReindexReport {
        repo: repo.map(str::to_owned),
        code_files_reindexed,
        enqueued,
        upserted: 0,
        left: enqueued as i64,
        degraded: code_degraded,
    };
    let (Some(embedder), Some(vectors), Some(worker)) =
        (st.embedder.clone(), st.vectors.clone(), st.worker())
    else {
        report.degraded.push("semantic".into());
        return Ok(report);
    };
    // One repo: drop only its points. All repos: recreate the collections at the embedder's
    // current dimension (the recovery path after a model change).
    let prepared = match repo {
        Some(r) => vectors.delete_repo(r).await,
        None => match embedder.dimension().await {
            Ok(dim) => vectors.recreate(dim).await,
            Err(e) => Err(e),
        },
    };
    if let Err(e) = prepared {
        tracing::warn!(error = %e, "reindex: vector index unavailable");
        report.degraded.push("semantic".into());
        return Ok(report);
    }
    loop {
        let stats = worker.drain_once().await?;
        report.upserted += stats.done;
        report.left = st.pg.outbox_count(repo).await?;
        // Stop when nothing more can be claimed now (failed rows wait for their backoff).
        if stats.done == 0 || report.left == 0 {
            break;
        }
    }
    if report.left > 0 {
        report.degraded.push("semantic".into());
    }
    Ok(report)
}

/// Brings main's code index of `repo` (or every repo) up to date with trunk; returns how many
/// files were extracted again, and a `code index of <repo>: …` entry per repo that failed (the
/// others still run). Task scopes catch up as their files change.
async fn refresh_main(st: &AppState, repo: Option<&str>) -> Result<(usize, Vec<String>)> {
    let repos: Vec<String> = match repo {
        Some(r) => vec![r.to_owned()],
        None => sqlx::query_scalar(
            // a repo whose files no version could read before has a scope and no files
            "SELECT repo FROM index_files WHERE scope = 'main'
             UNION SELECT repo FROM index_scopes WHERE scope = 'main' ORDER BY repo",
        )
        .fetch_all(st.pg.pool())
        .await
        .map_err(serr)?,
    };
    let (mut reindexed, mut degraded) = (0, vec![]);
    for r in repos {
        match refresh_repo(st, &r).await {
            Ok(s) => reindexed += s.parsed + s.cached,
            Err(e) if repo.is_none() => {
                tracing::warn!(repo = %r, error = %e, "reindex: code index not refreshed");
                degraded.push(format!("code index of {r}: {e}"));
            }
            Err(e) => return Err(e),
        }
    }
    Ok((reindexed, degraded))
}

/// `index_change` of trunk, without the merge lock; then what main moved by in the meantime.
async fn refresh_repo(st: &AppState, repo: &str) -> Result<IndexStats> {
    let trunk = st.vcs.trunk(repo).await?;
    let stats = crate::indexing::index_change(st, repo, "main", &trunk).await?;
    let _guard = crate::flow::MERGE_LOCK.lock().await;
    let trunk = st.vcs.trunk(repo).await?;
    crate::backup::finish_index(st, repo, &trunk).await?;
    Ok(stats)
}

/// At start-up, before anything is served: a version that could not read a file kept the hash of
/// the whole file for a note on one of its functions. Where that is still the code on main, or at
/// the head of the note's open task, the function's own hash takes its place. A file is read once
/// per commit, and parsed only while a note still has its old hash: 900
/// notes in 300 files took 2.8 s at the first start and 10 ms at each later one.
pub async fn rehash_newly_read(st: &AppState) -> Result<()> {
    type Files = BTreeMap<String, Vec<(String, String)>>;
    let mut repos: BTreeMap<String, HashMap<Option<ChangeId>, Files>> = BTreeMap::new();
    for a in st.pg.symbol_anchors_not_indexed().await? {
        if !is_indexable(&a.path) {
            continue;
        }
        let heads = repos.entry(a.repo).or_default();
        // `None` is trunk
        for change in [None].into_iter().chain(a.head.map(Some)) {
            let files = heads.entry(change).or_default();
            let of = files.entry(a.path.clone()).or_default();
            of.push((a.symbol.clone(), a.hashes.clone()));
        }
    }
    for (repo, heads) in repos {
        for (change, files) in heads {
            if let Err(e) = rehash_at(st, &repo, change, &files).await {
                tracing::warn!(repo, error = %e, "old hashes of notes not looked at");
            }
        }
    }
    Ok(())
}

/// `files`: by path, the symbols noted there with the hashes kept of them.
async fn rehash_at(
    st: &AppState,
    repo: &str,
    change: Option<ChangeId>,
    files: &BTreeMap<String, Vec<(String, String)>>,
) -> Result<()> {
    let change = match change {
        Some(head) => head,
        None => st.vcs.trunk(repo).await?,
    };
    let paths: Vec<String> = files.keys().cloned().collect();
    for (path, bytes) in st.vcs.read_files(repo, &change, &paths).await? {
        let Ok(bytes) = bytes else { continue };
        let was = code_hash(&bytes);
        let old = files[&path].iter().filter(|(_, kept)| kept.contains(&was));
        let old: BTreeSet<&String> = old.map(|(symbol, _)| symbol).collect();
        if old.is_empty() {
            continue;
        }
        let own = symbol_hashes(&path, &bytes);
        for symbol in old {
            if let Some(now) = own.get(symbol).filter(|now| **now != was) {
                let symbol = Some(symbol.clone());
                let path = path.clone();
                st.pg
                    .rehash_anchor(repo, &Anchor { path, symbol }, &was, now)
                    .await?;
            }
        }
    }
    Ok(())
}

/// Every embeddable entity of `repo` (or all repos), as upserts. Code chunks follow the
/// embedding rule: `main`, plus a task scope's chunks only for the paths that task changed.
async fn rebuild_rows(st: &AppState, repo: Option<&str>) -> Result<Vec<NewOutbox>> {
    let mut rows = vec![];
    let mut task_repo: HashMap<TaskId, String> = HashMap::new();
    for rec in st.pg.list_records_for_embed(repo).await? {
        if let Entry::Vacant(slot) = task_repo.entry(rec.task_id) {
            slot.insert(st.store.get_task(rec.task_id).await?.repo);
        }
        let text = if rec.body.trim().is_empty() {
            rec.summary.clone()
        } else {
            format!("{}\n{}", rec.summary, rec.body)
        };
        rows.push(NewOutbox {
            kind: SemanticKind::Record,
            op: OutboxOp::Upsert,
            entity_id: rec.id.0.to_string(),
            repo: task_repo[&rec.task_id].clone(),
            task_id: Some(rec.task_id),
            record_id: Some(rec.id),
            symbol_id: None,
            convention_id: None,
            path: None,
            change_id: rec.change_id.clone(),
            superseded: rec.superseded_by.is_some(),
            text: Some(text),
        });
    }
    for c in st.pg.list_all_conventions(repo).await? {
        rows.push(NewOutbox {
            kind: SemanticKind::Convention,
            op: OutboxOp::Upsert,
            entity_id: c.id.0.to_string(),
            repo: c.repo.clone(),
            task_id: None,
            record_id: None,
            symbol_id: None,
            convention_id: Some(c.id),
            path: None,
            change_id: None,
            superseded: false,
            text: Some(c.text.clone()),
        });
    }
    let mut touched: HashMap<TaskId, HashSet<String>> = HashMap::new();
    for chunk in st.index.list_code_chunks(repo).await? {
        if chunk.scope != "main" {
            let Some(tid) = chunk.task_id else { continue };
            if let Entry::Vacant(slot) = touched.entry(tid) {
                slot.insert(st.store.touched_paths(tid).await?.into_iter().collect());
            }
            if !touched[&tid].contains(&chunk.path) {
                continue;
            }
        }
        rows.push(NewOutbox {
            kind: SemanticKind::CodeChunk,
            op: OutboxOp::Upsert,
            entity_id: chunk.symbol_id.0.to_string(),
            repo: chunk.repo.clone(),
            task_id: chunk.task_id,
            record_id: None,
            symbol_id: Some(chunk.symbol_id),
            convention_id: None,
            path: Some(chunk.path.clone()),
            change_id: chunk.change_id.clone(),
            superseded: false,
            text: Some(chunk.text.clone()),
        });
    }
    Ok(rows)
}
