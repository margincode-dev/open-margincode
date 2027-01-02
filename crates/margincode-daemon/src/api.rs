use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use margincode_core::*;
use margincode_core::{hidden, private};
use margincode_pack::{CodeDetail, Pack, PackRequest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiResult;
use crate::flow::fence;
use crate::indexing::{
    index_change, init_task_overlay, overlay_head, overlay_needs_reconcile, reconcile_task_overlay,
    update_overlay_changed,
};
use crate::sessions::Seen;

/// Budget of a work pack (start, `context`) when the client names none: agents get small packs and ask for more.
pub(crate) const DEFAULT_BUDGET: u32 = 800;
/// Budget of a handoff or review bundle when the client names none: a reviewer reads all of it.
pub(crate) const BUNDLE_BUDGET: u32 = 4000;
/// Code detail of a work pack when the client names none: agents read a file before editing
/// it, so a body in the pack would be paid for twice.
const DEFAULT_CODE: CodeDetail = CodeDetail::Signatures;

pub fn router(state: AppState) -> Router {
    router_with(state, Router::new())
}

/// `router` plus `extra` routes, which sit behind the same token check (and caller resolution)
/// as `/v1`. Their handlers take `State<AppState>` and find their own services with
/// `AppState::extension`.
pub fn router_with(state: AppState, extra: Router<AppState>) -> Router {
    // `/ui` is a static page with no data in it; what it shows comes from `/v1`, behind the token.
    let open = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ui", get(crate::ui::page));
    let api = routes()
        .merge(extra)
        .route(
            "/mcp",
            post(crate::mcp::post)
                .get(crate::mcp::get)
                .delete(crate::mcp::delete)
                .layer(axum::extract::DefaultBodyLimit::max(
                    crate::mcp::MAX_REQUEST_BYTES,
                )),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::auth::resolve_caller,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::auth::require_token,
        ));
    open.merge(api)
        .layer(axum::middleware::map_response(stamp_version))
        .with_state(state)
}

/// Runs the request on a task of its own. The server drops the request of a client that went
/// away, and one that has moved main must still store what it did.
async fn to_the_end(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> std::result::Result<axum::response::Response, crate::error::ApiError> {
    let caller = crate::ext::current_caller();
    tokio::spawn(crate::ext::CALLER.scope(caller, next.run(req)))
        .await
        .map_err(|e| AvError::Vcs(format!("the request stopped: {e}")).into())
}

/// The daemon's crate version, sent on every response (`X-Av-Version`) and by `/v1/version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Route families `/v1` serves (the first path segment after `/v1`, plus `mcp`).
const ROUTE_FAMILIES: &[&str] = &[
    "repos",
    "reindex",
    "tasks",
    "receipts",
    "events",
    "records",
    "maintenance",
    "agents",
    "backlog",
    "targets",
    "office",
    "attention",
    "disk",
    "gc",
    "footprint",
    "version",
    "mcp",
];

async fn stamp_version(mut res: axum::response::Response) -> axum::response::Response {
    res.headers_mut().insert(
        "x-av-version",
        axum::http::HeaderValue::from_static(VERSION),
    );
    res
}

async fn version(State(st): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "version": VERSION,
        "routes": ROUTE_FAMILIES,
        "plain_records": st.plain_records,
    }))
}

/// Every `/v1` route, without the token check: `router` adds it, and the MCP tools call these
/// in-process after `/mcp` itself passed it.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/version", get(version))
        .route("/v1/repos", get(list_repos).post(add_repo))
        .route("/v1/repos/{name}/import", get(get_import))
        .route(
            "/v1/repos/{name}/history",
            post(crate::history::post_history),
        )
        .route("/v1/repos/{name}/seed", post(crate::seed::post_seed))
        .route(
            "/v1/repos/{name}/import/notes",
            post(crate::import_notes::post_import).layer(axum::extract::DefaultBodyLimit::max(
                crate::import_notes::MAX_REQUEST_BYTES,
            )),
        )
        .route(
            "/v1/repos/{name}/import/bundle",
            post(crate::import_bundle::post_bundle),
        )
        .route(
            "/v1/repos/{name}/import/records",
            post(crate::import_records::post_import).layer(axum::extract::DefaultBodyLimit::max(
                crate::import_records::MAX_REQUEST_BYTES,
            )),
        )
        .route(
            "/v1/reindex",
            post(crate::reindex::reindex).get(crate::reindex::reindex_job),
        )
        .route("/v1/tasks", post(start_task).get(list_tasks))
        .route("/v1/tasks/{id}", get(get_task))
        .route(
            "/v1/tasks/{id}/checkpoint",
            post(checkpoint).layer(axum::extract::DefaultBodyLimit::max(
                crate::remote::MAX_PATCH_BYTES,
            )),
        )
        .route("/v1/tasks/{id}/submit", post(crate::flow::submit))
        .route("/v1/tasks/{id}/unrecorded", get(crate::flow::unrecorded))
        .route("/v1/tasks/{id}/validate", post(crate::flow::validate))
        .route("/v1/tasks/{id}/review", post(crate::flow::review))
        .route(
            "/v1/tasks/{id}/merge",
            post(crate::flow::merge).layer(axum::middleware::from_fn(to_the_end)),
        )
        .route("/v1/tasks/{id}/sync", post(crate::flow::sync))
        .route("/v1/tasks/{id}/widen", post(crate::flow::widen))
        .route(
            "/v1/tasks/{id}/undo",
            post(crate::flow::undo).layer(axum::middleware::from_fn(to_the_end)),
        )
        .route(
            "/v1/tasks/{id}/revert",
            post(crate::flow::revert).layer(axum::middleware::from_fn(to_the_end)),
        )
        .route("/v1/tasks/{id}/handoff", post(crate::flow::handoff))
        .route("/v1/tasks/{id}/claim", post(crate::flow::claim))
        .route("/v1/tasks/{id}/bundle", get(bundle))
        .route("/v1/tasks/{id}/abandon", post(crate::flow::abandon))
        .route("/v1/repos/{name}/search", get(search))
        .route("/v1/repos/{name}/log", get(log))
        .route("/v1/repos/{name}/files/{*path}", get(read_file_at))
        .route("/v1/repos/{name}/tree", get(tree))
        .route("/v1/repos/{name}/diff", get(diff))
        .route("/v1/tasks/{id}/records", post(add_record).get(list_records))
        .route("/v1/tasks/{id}/records/at", get(records_at))
        .route("/v1/tasks/{id}/outside", post(crate::provenance::mark))
        .route("/v1/tasks/{id}/context", get(context))
        .route("/v1/tasks/{id}/items/{item_id}", get(expand))
        .route("/v1/receipts/{id}", get(get_receipt))
        .route(
            "/v1/repos/{name}/conventions",
            post(add_convention).get(list_conventions),
        )
        .route("/v1/events", get(events))
        .route(
            "/v1/repos/{name}/conventions/{id}",
            axum::routing::delete(remove_convention),
        )
        .route("/v1/tasks/{id}/checks", get(task_checks))
        .route("/v1/repos/{name}/checks", post(crate::checks::post_check))
        .route("/v1/repos/{name}/health", get(crate::checks::health))
        .route("/v1/repos/{name}/why", get(crate::derived::why))
        .route("/v1/repos/{name}/memory", get(crate::memory_graph::graph))
        .route("/v1/repos/{name}/export", get(crate::export::export))
        .route(
            "/v1/repos/{name}/records",
            get(crate::memory::record_count).post(crate::memory::post_record),
        )
        .route(
            "/v1/repos/{name}/records/at",
            get(crate::memory::records_at),
        )
        .route(
            "/v1/repos/{name}/records/about",
            post(crate::memory::records_about),
        )
        .route("/v1/repos/{name}/context", get(crate::memory::context))
        .route("/v1/repos/{name}/sessions", get(crate::sessions::list))
        .route(
            "/v1/repos/{name}/items/{item_id}",
            get(crate::memory::expand),
        )
        .route(
            "/v1/repos/{name}/settings",
            get(get_settings).put(put_settings),
        )
        .route(
            "/v1/repos/{name}/backup",
            get(crate::backup::get_backup).post(crate::backup::set_backup),
        )
        .route(
            "/v1/repos/{name}/backup/push",
            post(crate::backup::push_backup),
        )
        .route(
            "/v1/repos/{name}/trunk/advance",
            post(crate::backup::post_advance),
        )
        .route(
            "/v1/repos/{name}/trunk/bundle",
            get(crate::import_bundle::get_newer).post(crate::import_bundle::post_newer),
        )
        .route("/v1/maintenance/prune", post(prune))
        .route("/v1/repos/{name}/outbox", get(outbox))
        .merge(crate::routing_api::routes())
        .merge(crate::office::routes())
        .merge(crate::attention::routes())
        .merge(crate::disk::routes())
        .merge(crate::remote::routes())
        .merge(crate::dream::routes())
        .merge(crate::constitution::routes())
        .merge(crate::outcomes::routes())
        .merge(crate::live::routes())
        .merge(crate::questions::routes())
        .merge(crate::held::routes())
}

const PRUNE_IDLE: std::time::Duration = std::time::Duration::from_secs(30 * 86_400);

/// Deletes the ledgers of sessions idle for 30 days and parse-cache entries no scope uses.
/// Embedding rows still queued for a repo, and whether a semantic layer drains them: the benchmark
/// waits for zero before a session, so packs can use semantic search from the start.
async fn outbox(State(st): State<AppState>, Path(name): Path<String>) -> ApiResult<Value> {
    let pending = st.pg.outbox_count(Some(&name)).await?;
    Ok(Json(
        json!({ "pending": pending, "semantic": st.semantic.is_some() }),
    ))
}

async fn prune(State(st): State<AppState>) -> ApiResult<Value> {
    let sessions = st.pg.prune_sessions(PRUNE_IDLE).await?;
    let parse_cache = st.index.prune_parse_cache().await?;
    Ok(Json(
        json!({ "sessions": sessions, "parse_cache": parse_cache }),
    ))
}

fn clip_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

#[derive(Deserialize)]
struct AddRepo {
    name: String,
    git_source: PathBuf,
    /// `false`: answer `202` with the job at once; the client polls `GET /v1/repos/{name}/import`. The import
    /// runs on its own task either way, so a client that disconnects does not stop it.
    #[serde(default = "yes")]
    wait: bool,
    /// Cold start: after the index, mine at most this many records from the repo's git history (0 mines nothing).
    #[serde(default)]
    mine_history: usize,
}

fn yes() -> bool {
    true
}

pub(crate) type Imports = Arc<Mutex<HashMap<String, ImportJob>>>;

#[derive(Clone, Serialize)]
pub(crate) struct ImportJob {
    name: String,
    /// `running`, `done` or `failed`.
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    main_change: Option<ChangeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    indexed_files: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mined_records: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    started_at: chrono::DateTime<chrono::Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Serialize)]
struct RepoInfo {
    #[serde(flatten)]
    entry: margincode_core::RepoEntry,
    main_change: Option<String>,
}

/// Every imported repo (the `repos` table), with the commit its trunk points at (null if that
/// cannot be read, e.g. the repo's files were removed from the store).
async fn list_repos(State(st): State<AppState>) -> ApiResult<Vec<RepoInfo>> {
    let mut out = Vec::new();
    for entry in st.store.list_repos().await? {
        let main_change = st.vcs.trunk(&entry.name).await.ok().map(|c| c.0);
        out.push(RepoInfo { entry, main_change });
    }
    Ok(Json(out))
}

/// Adds a `repos` row for each repo in the VCS store that has none; returns how many it added.
pub async fn sync_repos(st: &AppState) -> Result<usize> {
    let known: std::collections::HashSet<String> = st
        .store
        .list_repos()
        .await?
        .into_iter()
        .map(|r| r.name)
        .collect();
    crate::import_bundle::clear_staging(st);
    let mut added = 0;
    for name in st.vcs.list_repos().await? {
        if !known.contains(&name) {
            st.store.register_repo(&name, None).await?;
            added += 1;
        }
        // repos imported before the build cache existed get it too
        crate::build_cache::ensure_logged(st, &name).await;
        // build output a stopped daemon left on its way out of or into a workspace
        crate::disk::clear_staging(st, &name).await;
    }
    Ok(added)
}

async fn add_repo(
    State(st): State<AppState>,
    Json(req): Json<AddRepo>,
) -> std::result::Result<(axum::http::StatusCode, Json<ImportJob>), crate::error::ApiError> {
    // an empty name is the shared level of the constitution, and the store root on disk
    if req.name.trim().is_empty() {
        return Err(AvError::Invalid("repo name must not be blank".into()).into());
    }
    // before any job, so `wait: false` (what `av repo add` sends) gets the hint as its answer
    visible_source(&req.git_source)?;
    let (job, run) = start_import(&st, &req.name, req.git_source, None, req.mine_history)?;
    if !req.wait {
        return Ok((axum::http::StatusCode::ACCEPTED, Json(job)));
    }
    match run.await {
        Ok(Ok(_)) => Ok((
            axum::http::StatusCode::OK,
            Json(import_job(&st, &req.name)?),
        )),
        Ok(Err(e)) => Err(e.into()),
        Err(e) => Err(AvError::Index(format!("import of {} stopped: {e}", req.name)).into()),
    }
}

type Imported = (ChangeId, usize, Option<usize>);

/// Imports the git repository `src` as `name` on its own task. `staging` is the directory `src`
/// is in when it was sent by a client: `src` is then no path to remember, and the directory goes
/// when the import ends.
pub(crate) fn start_import(
    st: &AppState,
    name: &str,
    src: PathBuf,
    staging: Option<tempfile::TempDir>,
    mine_history: usize,
) -> Result<(ImportJob, tokio::task::JoinHandle<Result<Imported>>)> {
    let job = ImportJob {
        name: name.to_owned(),
        state: "running",
        main_change: None,
        indexed_files: None,
        mined_records: None,
        error: None,
        started_at: chrono::Utc::now(),
        finished_at: None,
    };
    {
        let mut jobs = st.imports.lock().unwrap_or_else(|e| e.into_inner());
        if jobs.get(name).is_some_and(|j| j.state == "running") {
            return Err(AvError::IllegalState(format!(
                "an import of {name} is already running; poll GET /v1/repos/{name}/import"
            )));
        }
        jobs.insert(name.to_owned(), job.clone());
    }
    let (st, name) = (st.clone(), name.to_owned());
    let run = tokio::spawn(async move {
        let done = import(&st, &name, &src, staging.is_none(), mine_history).await;
        drop(staging);
        let mut jobs = st.imports.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(job) = jobs.get_mut(&name) {
            job.finished_at = Some(chrono::Utc::now());
            match &done {
                Ok((main, files, mined)) => {
                    job.state = "done";
                    job.main_change = Some(main.clone());
                    job.indexed_files = Some(*files);
                    job.mined_records = *mined;
                }
                Err(e) => {
                    job.state = "failed";
                    job.error = Some(e.to_string());
                }
            }
        }
        done
    });
    Ok((job, run))
}

/// Refuses a `git_source` the daemon cannot see: missing, not a directory, or neither a git work tree nor a bare
/// repo. The path is read where the daemon runs, which in Docker is not where the client runs, so the message
/// says so. Only a quick look: git itself still decides whether it can be cloned.
fn visible_source(src: &std::path::Path) -> Result<()> {
    let why = match src.canonicalize() {
        Ok(p)
            if p.join(".git").exists()
                || (p.join("HEAD").is_file() && p.join("objects").is_dir()) =>
        {
            return Ok(());
        }
        Ok(p) if p.is_dir() => "is not a git repository (no .git, and not a bare repo)",
        Ok(_) => "is not a directory",
        Err(_) => "does not exist (or cannot be read)",
    };
    Err(AvError::Invalid(format!(
        "git_source {} {why} on the daemon's side: the daemon reads the path where it runs, not \
         where `av repo add` runs. With the Docker stack (deploy/docker-compose.yml) it sees only \
         the /import mount (the host's AV_IMPORT_ROOT, default ~/projects, read-only): put the \
         repo there and pass /import/<dir>",
        src.display()
    )))
}

/// Main of `name` when an import of it from `source` stopped before main's index was whole: the
/// same import again goes on from there.
async fn cut_off(st: &AppState, name: &str, source: Option<&str>) -> Result<Option<ChangeId>> {
    let mut repos = st.store.list_repos().await?.into_iter();
    let same =
        repos.any(|r| r.name == name && source.is_some() && r.git_source.as_deref() == source);
    if !same || st.index.scope_change(name, "main").await?.is_some() {
        return Ok(None);
    }
    Ok(st.vcs.trunk(name).await.ok())
}

async fn import(
    st: &AppState,
    name: &str,
    src: &std::path::Path,
    remember_source: bool,
    mine_history: usize,
) -> Result<Imported> {
    // the path as imported, for a repository that was not sent here
    let source = remember_source.then(|| src.canonicalize().ok()).flatten();
    let source = source.as_deref().and_then(|p| p.to_str());
    let main = match cut_off(st, name, source).await? {
        Some(main) => main,
        None => st.vcs.init_repo(name, src).await?,
    };
    st.store.register_repo(name, source).await?;
    crate::build_cache::ensure_logged(st, name).await;
    // mining is no reason for an import to fail: that is logged (`av repo mine` can try again)
    let mined = if mine_history > 0 {
        match crate::history::mine(st, name, mine_history, None, true).await {
            Ok(m) => Some(m.records),
            Err(e) => {
                tracing::warn!(repo = name, error = %e, "mining git history failed");
                Some(0)
            }
        }
    } else {
        None
    };
    // last: main's index is what says that the import is whole (`cut_off`)
    let stats = index_change(st, name, "main", &main).await?;
    Ok((main, stats.parsed + stats.cached, mined))
}

fn import_job(st: &AppState, name: &str) -> Result<ImportJob> {
    let jobs = st.imports.lock().unwrap_or_else(|e| e.into_inner());
    jobs.get(name).cloned().ok_or_else(|| {
        AvError::NotFound(format!(
            "no import of {name} since the daemon started (a repo imported before still works)"
        ))
    })
}

/// The state of a repo's import: `running`, `done` (with `main_change` and `indexed_files`) or
/// `failed` (with `error`; the same import can be sent again, and goes on where it stopped when
/// the copy was made).
async fn get_import(State(st): State<AppState>, Path(name): Path<String>) -> ApiResult<ImportJob> {
    Ok(Json(import_job(&st, &name)?))
}

#[derive(Deserialize)]
struct StartTask {
    repo: String,
    title: String,
    goal: String,
    agent: String,
    session: String,
    budget: Option<u32>,
    #[serde(default)]
    pack_mode: PackMode,
    /// The caller works in its own checkout (`av task start --checkout`); see `ContextQuery`.
    #[serde(default)]
    remote_checkout: bool,
}

#[derive(Serialize)]
struct Started {
    task: Task,
    pack: Pack,
    /// The title and goal are held for a person (`screen::task_text_held`): this answer is the
    /// only one that shows them to an agent.
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<String>,
}

/// Test seam (`AppState::with_extension`): when `armed`, after workspace init start notifies
/// `ready` and waits on `proceed` before the pack — so a test can merge main in that gap.
pub struct StartPackPause {
    pub ready: tokio::sync::Notify,
    pub proceed: tokio::sync::Notify,
    pub armed: std::sync::atomic::AtomicBool,
}

/// The `StartPackPause` seam, in both start paths (`start_task` and a start from the backlog).
pub(crate) async fn pause_before_pack(st: &AppState) {
    if let Some(pause) = st.extension::<StartPackPause>()
        && pause.armed.load(std::sync::atomic::Ordering::SeqCst)
    {
        pause.ready.notify_waiters();
        pause.proceed.notified().await;
    }
}

async fn start_task(
    State(st): State<AppState>,
    ext: axum::http::Extensions,
    Json(mut req): Json<StartTask>,
) -> ApiResult<Started> {
    st.own_name(&mut req.agent).await?;
    st.may_act_as(&req.agent).await?;
    // Wait for a turn before anything is written: a client that gives up while queued leaves
    // nothing behind. Then the task is made on a task of its own, so a client that leaves during
    // the copy cannot stop it half done (an open task with no workspace or intent).
    let turn = st
        .starts
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| AvError::Store(format!("start queue closed: {e}")))?;
    let made = {
        let st = st.clone();
        let (repo, title, goal, agent, session) = (
            req.repo.clone(),
            req.title.clone(),
            req.goal.clone(),
            req.agent.clone(),
            req.session.clone(),
        );
        let pack_mode = req.pack_mode;
        tokio::spawn(async move {
            let _turn = turn;
            create_started(&st, repo, title, goal, agent, session, pack_mode).await
        })
    };
    let task = made
        .await
        .map_err(|e| AvError::Store(format!("task start stopped: {e}")))??;
    if ext.get::<crate::task_file::NamedByAgent>().is_some() {
        crate::task_file::name_owner(&st, task.id).await;
    }
    pause_before_pack(&st).await;
    let pack_req = first_pack_request(task.id, req.budget, req.session, req.remote_checkout);
    let (task, pack) = pack_for_task(&st, task.id, pack_req).await?;
    let held = margincode_core::screen::screen(&task.title, &task.goal)
        .map(|h| margincode_core::screen::told(h.as_str()));
    Ok(Json(Started { task, pack, held }))
}

pub(crate) fn first_pack_request(
    task_id: TaskId,
    budget: Option<u32>,
    session: String,
    remote_checkout: bool,
) -> PackRequest {
    PackRequest {
        task_id,
        budget_tokens: budget.unwrap_or(DEFAULT_BUDGET),
        focus: None,
        session: Some(session),
        family: AgentFamily::default(),
        code: DEFAULT_CODE,
        map: true,
        max_code: None,
        remote_checkout,
        own_checkout: false,
    }
}

/// Reconcile under `lock_task`, then build a pack. If main advanced during the pack, reconcile
/// and rebuild once so the pack is not built against a stale overlay.
pub(crate) async fn pack_for_task(
    st: &AppState,
    id: TaskId,
    req: PackRequest,
) -> Result<(Task, Pack)> {
    let _guard = st.lock_task(id).await;
    let task = st.store.get_task(id).await?;
    reconcile_task_overlay(st, &task).await?;
    let mut pending = st.packer.build_uncommitted(req.clone()).await?;
    if overlay_needs_reconcile(st, &task.repo, &task.slug).await? {
        reconcile_task_overlay(st, &task).await?;
        pending = st.packer.build_uncommitted(req).await?;
    }
    let pack = st.packer.commit(pending).await?;
    let task = st.store.get_task(id).await?;
    Ok((task, pack))
}

/// Creates the task, its workspace and index scope, its intent record and its lease. A failure
/// abandons the task, so no open task is left without a workspace. Below the free-space floor
/// (`AV_DISK_MIN_FREE_GB`) it first reclaims, and if still below makes nothing
/// (`InsufficientStorage`, HTTP 507).
pub(crate) async fn create_started(
    st: &AppState,
    repo: String,
    title: String,
    goal: String,
    agent: String,
    session: String,
    pack_mode: PackMode,
) -> Result<Task> {
    crate::disk::ensure_room(st).await?;
    let task = st
        .store
        .create_task(NewTask {
            repo,
            title,
            goal,
            owner_agent: agent.clone(),
        })
        .await?;
    if pack_mode != PackMode::Full {
        st.store.set_pack_mode(task.id, pack_mode).await?;
    }
    // the copy runs outside the per-repo lock, so this keeps other work off the new workspace
    let prepared = {
        let _guard = st.lock_task(task.id).await;
        prepare_workspace(st, &task).await
    };
    let dir = match prepared {
        Ok(dir) => dir,
        Err(e) => {
            let _ = st.store.set_status(task.id, TaskStatus::Abandoned).await;
            return Err(e);
        }
    };
    // the stored goal: its `<private>` spans are gone, and a line that was all private is not
    // the intent's summary
    let goal = task.goal.clone();
    let first = goal.lines().find(|l| !private::only_private(l));
    let summary = clip_chars(first.unwrap_or("").trim(), 200);
    // the body only carries what the summary does not
    let mut body = if goal.trim() == summary {
        String::new()
    } else {
        goal
    };
    // title and goal that trip the screen, alone or only joined, are held text exactly while
    // this intent is held (`screen::task_text_held`): when the intent would not trip it, it
    // carries the title and the goal as joined, so it is held and a person judges both
    if screen::screen(&task.title, &task.goal).is_some()
        && screen::screen(&summary, &body).is_none()
    {
        body = format!("Title: {}\n{}", task.title, task.goal)
            .trim_end()
            .to_owned();
    }
    st.store
        .add_record(NewRecord {
            task_id: task.id,
            kind: RecordKind::Intent,
            summary,
            body,
            change_id: None,
            supersedes: None,
            author_agent: agent,
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        })
        .await?;
    st.store
        .renew_lease(task.id, task.generation, st.lease_secs)
        .await?;
    crate::task_file::write(
        st,
        &dir,
        &task.id.to_string(),
        session,
        task.generation,
        None,
    );
    Ok(task)
}

/// Makes the task's workspace; answers its path in this process.
async fn prepare_workspace(st: &AppState, task: &Task) -> Result<std::path::PathBuf> {
    let copy = std::time::Instant::now();
    let info = st.vcs.create_workspace(&task.repo, &task.slug).await?;
    let copy_ms = crate::disk::ms_since(copy);
    st.store
        .set_workspace(task.id, &st.to_host_path(&info.path), &info.base_change)
        .await?;
    // the repo's built dependencies, so cargo compiles only its own crates
    crate::disk::seed_dependencies(st, task);
    // Overlay on main: O empty when B = T; reconcile fills changed(B, T) when main moved.
    let overlay = std::time::Instant::now();
    init_task_overlay(st, &task.repo, &task.slug, &info.base_change).await?;
    let overlay_ms = crate::disk::ms_since(overlay);
    crate::disk::workspace_ready(st, task, &info.path, copy_ms, overlay_ms).await;
    Ok(info.path)
}

fn task_id(id: Uuid) -> TaskId {
    TaskId(id)
}

async fn changed_for(st: &AppState, task: &Task) -> Result<Vec<String>> {
    if task.base_change.0.is_empty() || task.head_change.0.is_empty() {
        return Ok(vec![]);
    }
    st.vcs
        .changed_paths(&task.repo, &task.base_change, &task.head_change)
        .await
}

/// A title and goal held for a person are `screen::HELD_TEXT` here (`screen::shown_task`), as on
/// every task route; the start's answer, the held list and the export show them.
async fn get_task(State(st): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Value> {
    let task = st.store.get_task(task_id(id)).await?;
    let task = screen::shown_task(&*st.store, task).await?;
    let records = st.store.task_records(task.id).await?;
    let record_count = records.len();
    let changed = changed_for(&st, &task).await?;
    let merge = st.store.merge_state(task.id).await?;
    let verdict = st.store.latest_verdict(task.id, &task.head_change).await?;
    let backup = crate::backup::shown(st.pg.backup_state(&task.repo).await?);
    let next = match task.status {
        TaskStatus::Conflicted => {
            Some(crate::flow::conflicted_next(&st, &task, &changed, &merge.conflicts).await?)
        }
        _ => None,
    };
    let mut answer = json!({
        "task": task, "record_count": record_count, "changed": changed, "merge": merge,
        "backup": backup,
        "verdict": verdict.map(|(reviewer, v)| json!({"reviewer": reviewer, "verdict": v.as_str()})),
    });
    if let Some(next) = next {
        answer["next"] = json!(next);
    }
    // `av notes` publishes neither (`screen::task_text_held`)
    if screen::task_text_held(&records) {
        answer["text_held"] = json!(true);
    }
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct ListTasksQuery {
    repo: Option<String>,
    status: Option<String>,
    limit: Option<usize>,
}

const MAX_TASKS: usize = 500;

/// Tasks newest first, for the dashboard: `?repo=`, `?status=`, `?limit=` (default 200).
async fn list_tasks(
    State(st): State<AppState>,
    Query(q): Query<ListTasksQuery>,
) -> ApiResult<Value> {
    let status = q
        .status
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::parse::<TaskStatus>)
        .transpose()?;
    let limit = q.limit.unwrap_or(200).clamp(1, MAX_TASKS);
    let rows = st.pg.list_tasks(q.repo.as_deref(), status, limit).await?;
    let tasks: Vec<Value> = shown_rows(&st, rows)
        .await?
        .into_iter()
        .map(|r| {
            let mut t = json!(r.task);
            t["created_at"] = json!(r.created_at);
            t["record_count"] = json!(r.record_count);
            t
        })
        .collect();
    Ok(Json(json!({ "tasks": tasks })))
}

/// `rows` with each task as an agent is shown it (`screen::shown_tasks`).
pub(crate) async fn shown_rows(
    st: &AppState,
    mut rows: Vec<margincode_store::TaskSummary>,
) -> Result<Vec<margincode_store::TaskSummary>> {
    screen::shown_tasks(&*st.store, rows.iter_mut().map(|r| &mut r.task)).await?;
    Ok(rows)
}

/// A row's `title` and `slug` as an agent is shown them, for a task of `held`
/// (`IntentStore::tasks_text_held`).
pub(crate) fn hide_held(held: &HashSet<TaskId>, task: Uuid, title: &mut String, slug: &mut String) {
    if held.contains(&TaskId(task)) {
        *title = screen::HELD_TEXT.into();
        *slug = screen::HELD_SLUG.into();
    }
}

/// Every record of a task, oldest first, superseded ones included (`superseded_by` says so);
/// held ones are left out (`GET /v1/repos/{name}/held` lists them for a person).
async fn list_records(State(st): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Value> {
    let task = st.store.get_task(task_id(id)).await?;
    let mut records = st.store.task_records(task.id).await?;
    records.retain(|r| !r.held());
    Ok(Json(
        json!({ "records": with_standing(&st, records).await? }),
    ))
}

pub(crate) fn attach_verdicts(
    v: &mut Value,
    facts: Option<&margincode_core::standing::OriginFacts>,
) {
    let Some(facts) = facts else { return };
    if let Some(verdict) = facts.verdict.as_ref() {
        v["verdict"] = json!(verdict);
        v["verdict"]["handle"] = json!(verdict.handle());
    }
    if !facts.overruled.is_empty() {
        v["overruled"] = facts
            .overruled
            .iter()
            .map(|o| {
                let mut one = json!(o);
                one["handle"] = json!(o.handle());
                one
            })
            .collect();
    }
}

/// Records as JSON, each with `standing` (`{origin, factor}`): what became of its task, and the
/// multiplier that gives its score in packs (`margincode_core::standing`); `verdict` and
/// `overruled` when a verdict is in effect on it.
async fn with_standing(st: &AppState, records: Vec<Record>) -> Result<Vec<Value>> {
    let ids: Vec<RecordId> = records.iter().map(|r| r.id).collect();
    let origins = st.store.record_origins(&ids).await?;
    Ok(records
        .into_iter()
        .map(|r| {
            let standing = origins
                .get(&r.id)
                .filter(|_| !st.plain_records)
                .map(|facts| margincode_core::standing::standing(facts, r.kind, r.created_at));
            let mut v = json!(r);
            if let Some(s) = standing {
                v["standing"] = json!(s);
            }
            attach_verdicts(&mut v, origins.get(&r.id));
            v
        })
        .collect())
}

#[derive(Deserialize)]
pub(crate) struct RecordsAtQuery {
    pub(crate) path: String,
    pub(crate) session: Option<String>,
    /// The agent tool asking (`claude-code`, `codex`, ...), noted with the session.
    pub(crate) tool: Option<String>,
    pub(crate) model: Option<String>,
    /// Without a task: which agent asks and in which checkout (`live::EditsBody`).
    pub(crate) by: Option<String>,
    pub(crate) checkout: Option<String>,
    /// The file has no uncommitted change there.
    #[serde(default)]
    pub(crate) clean: bool,
}

/// What other tasks recorded about one file: for a hook to show an agent as it opens the file, so the why
/// arrives next to the code instead of up front.
async fn records_at(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<RecordsAtQuery>,
) -> ApiResult<margincode_pack::RecordsAt> {
    let session = q.session.as_deref().filter(|s| !s.trim().is_empty());
    let path = q.path.trim().trim_start_matches("./");
    let mut answer = st.packer.records_at(task_id(id), path, session).await?;
    if let Some(session) = session {
        let task = st.store.get_task(task_id(id)).await?;
        let reader = crate::live::Reader::Task(&task);
        crate::live::before_edit(&st, &task.repo, path, reader, session, &mut answer).await;
    }
    // without a session it is not an agent opening the file (`av notes` asks for each changed one)
    if let Some(seen) = Seen::of(session, q.tool.as_deref(), q.model.as_deref()) {
        crate::outcomes::note_read(&st, task_id(id), path, false);
        seen.note(&st, task_id(id), Some((path, &answer.shown)));
    }
    Ok(Json(answer))
}

#[derive(Deserialize)]
struct CheckpointQuery {
    /// The head a remote checkout's patch (the body) was made against.
    base: Option<String>,
}

/// Snapshots the workspace. With `?base=`, the body is a remote checkout's patch, applied first
/// (`remote::checkpoint`); without it the body is ignored.
async fn checkpoint(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<CheckpointQuery>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> std::result::Result<axum::response::Response, crate::error::ApiError> {
    use axum::response::IntoResponse;
    let _guard = st.lock_task(task_id(id)).await;
    let task = st.store.get_task(task_id(id)).await?;
    fence(&st, &task, &headers).await?;
    if let Some(base) = q.base.as_deref().filter(|b| !b.trim().is_empty()) {
        // it names no agent: its files become the work of the task's own
        st.may_act_as(&task.owner_agent).await?;
        return crate::remote::checkpoint(&st, task, base, &body).await;
    }
    let (head, changed, warnings) = snapshot_and_index(&st, &task).await?;
    let answer = json!({ "head_change": head, "changed": changed, "warnings": warnings });
    let answer = crate::live::after_checkpoint(&st, &task, &head, &changed, answer).await;
    Ok(Json(answer).into_response())
}

/// Snapshot the workspace, update the task overlay for what changed, and record the new head.
/// Returns (head, changed paths, indexing warnings). The caller holds `AppState::lock_task`.
pub(crate) async fn snapshot_and_index(
    st: &AppState,
    task: &Task,
) -> Result<(ChangeId, Vec<String>, Vec<String>)> {
    let head = st.vcs.snapshot(&task.repo, &task.slug).await?;
    index_head(st, task, head).await
}

/// The rest of `snapshot_and_index` for a `head` just snapshotted: the overlay and the task's
/// recorded head follow it.
pub(crate) async fn index_head(
    st: &AppState,
    task: &Task,
    head: ChangeId,
) -> Result<(ChangeId, Vec<String>, Vec<String>)> {
    let old_head = task.head_change.clone();
    let changed = st
        .vcs
        .changed_paths(&task.repo, &task.base_change, &head)
        .await?;
    let warnings = update_overlay_changed(st, &task.repo, &task.slug, &old_head, &head).await?;
    st.store.set_head(task.id, &head, &changed).await?;
    Ok((head, changed, warnings))
}

#[derive(Deserialize)]
pub(crate) struct RecordBody {
    pub(crate) kind: RecordKind,
    summary: String,
    body: Option<String>,
    anchors: Option<Vec<Anchor>>,
    pub(crate) agent: String,
    pub(crate) change_id: Option<ChangeId>,
    /// The record this one corrects: the `rec:<hex>` handle a pack prints, a prefix of the id
    /// (6 or more hex characters, hyphens optional) or the full id.
    pub(crate) supersedes: Option<String>,
    /// `rcp:…` of the pack the author worked from.
    pub(crate) receipt: Option<String>,
    /// av wrote it from the agent's closing words (the Stop hook): a note that explains nothing.
    #[serde(default)]
    pub(crate) draft: bool,
    /// The writing agent's session (`.av-task`'s): what its hooks reported it read decides the
    /// record's `outside` (`provenance::Writer::outside`).
    #[serde(default)]
    pub(crate) session: Option<String>,
    /// The writer's hooks could not deliver an outside report (`av` keeps it until they do):
    /// without a kind on the task, the record's `outside` is unknown.
    #[serde(default)]
    pub(crate) outside_lost: bool,
}

/// Everything `write_record` could refuse on that does not depend on the write itself, so a batch
/// (inline records on `submit`) can be checked whole before any of it is written.
/// Answers the record `b` supersedes, when it names one.
pub(crate) async fn check_record(
    st: &AppState,
    task: &Task,
    b: &RecordBody,
) -> Result<Option<RecordId>> {
    refuse_question(b.kind)?;
    margincode_core::check_draft(b.draft, b.kind, b.supersedes.is_some())?;
    // as the store will see it: hidden characters and `<private>` spans gone (`NewRecord::as_stored`)
    let summary = hidden::strip(&b.summary);
    let summary = private::required("this record's summary", &summary)?;
    let body = hidden::strip(b.body.as_deref().unwrap_or_default());
    let body = if b.kind == RecordKind::Validation {
        private::strip_validation_body(&body)
    } else {
        private::strip_body(&body)
    };
    let n = summary.chars().count();
    if n > MAX_SUMMARY_CHARS {
        return Err(AvError::SummaryTooLong(n));
    }
    st.pg.refuse_secret(
        "this record",
        margincode_core::secretscan::in_record(
            &summary,
            &body,
            b.anchors.as_deref().unwrap_or_default(),
        ),
    )?;
    if let Some(rc) = &b.receipt {
        st.store.get_receipt(rc).await?;
    }
    match &b.supersedes {
        Some(s) => {
            let old = superseded_by_task(st, task, s, b.kind, &b.agent).await?;
            guard_supersede(st, task, &old, &b.agent, false).await?;
            Ok(Some(old.id))
        }
        None => Ok(None),
    }
}

/// A question is written by `ask`, which checks it, keeps at most three open and tells the agent
/// what to do; the plain record route would skip all three.
pub(crate) fn refuse_question(kind: RecordKind) -> Result<()> {
    if kind == RecordKind::Question {
        return Err(AvError::IllegalState(
            "a question is asked with the MCP tool `ask` or `av ask`, not as a plain record".into(),
        ));
    }
    Ok(())
}

/// Asks the `MergeGuard` whether `agent`'s new record may supersede `old`
/// (`Guarded::MemoryWrite`), once the daemon's own rules allow it. `answer`: it is a person's
/// answer to a question.
pub(crate) async fn guard_supersede(
    st: &AppState,
    task: &Task,
    old: &Record,
    agent: &str,
    answer: bool,
) -> Result<()> {
    let action = crate::Guarded::MemoryWrite {
        repo: &task.repo,
        action: crate::MemoryAction::Supersede {
            record: old,
            answer,
        },
        by: agent,
        dream: None,
    };
    st.ask_guard(action).await.map_err(|reason| {
        AvError::IllegalState(format!("cannot supersede {}: {reason}", rec_handle(old.id)))
    })
}

/// `rec:<8 hex>`, as packs print a record.
pub(crate) fn rec_handle(id: RecordId) -> String {
    format!("rec:{}", &id.0.simple().to_string()[..8])
}

pub(crate) const MAX_SUPERSEDE_CHAIN: usize = 64;

/// The record a new record of `task`, of kind `by` and by `agent`, names in `supersedes`, when it
/// may supersede it.
/// Superseding hides the old record from packs, the pre-read hook and search, so what one agent may hide
/// is limited here, and again by the store inside the insert (`PgStore`'s `insert_record`), where two
/// tasks superseding one record at once are told apart.
///
/// Refused: a record of another repo (422); a question, but by a note of the agent that asked or
/// of its task's owner (422); a person's answer to a question, which only `answer` corrects (422); what
/// `supersede_refusal` refuses (422); a record that is already superseded (409, naming the live
/// record at the end of the chain when it is short enough to follow).
pub(crate) async fn superseded_by_task(
    st: &AppState,
    task: &Task,
    named: &str,
    by: RecordKind,
    agent: &str,
) -> Result<Record> {
    let named = named.trim();
    let old = st
        .store
        .find_record(named.strip_prefix("rec:").unwrap_or(named))
        .await?;
    let shown = rec_handle(old.id);
    let home = st.store.get_task(old.task_id).await?;
    if home.repo != task.repo {
        return Err(AvError::IllegalState(format!(
            "{shown} is not a record of repo {}",
            task.repo
        )));
    }
    if st.plain_records && old.task_id != task.id {
        return Err(AvError::IllegalState(format!(
            "{shown} is another task's record: this daemon serves plain records (AV_PLAIN_RECORDS), where a task supersedes only its own"
        )));
    }
    if old.kind == RecordKind::Question {
        if by == RecordKind::Decision {
            return Err(AvError::IllegalState(format!(
                "{shown} is a question: a person answers it with `av answer {shown} <option>`; \
                 withdraw it with a note that supersedes it"
            )));
        }
        let profiles = st.store.list_profiles().await?;
        let may = |name: &str| margincode_core::question::same_agent(&profiles, agent, name);
        if !may(&old.author_agent) && !may(&home.owner_agent) {
            return Err(AvError::IllegalState(format!(
                "{shown} was asked by {} on a task {} owns: only one of them withdraws it",
                old.author_agent, home.owner_agent
            )));
        }
    }
    if let Some(q) = crate::questions::answered_question(st, &old).await? {
        let q = rec_handle(q.id);
        return Err(AvError::IllegalState(format!(
            "{shown} is a person's answer to {q}: change it with `av answer {q} <option> --correct`"
        )));
    }
    if let Some(why) = supersede_refusal(old.kind, by, old.task_id == task.id) {
        return Err(AvError::IllegalState(format!(
            "{shown} ({}) cannot be superseded by a record of kind {}: {why}",
            old.kind.as_str(),
            by.as_str()
        )));
    }
    if old.superseded_by.is_some() {
        let mut live = old;
        for _ in 0..MAX_SUPERSEDE_CHAIN {
            match live.superseded_by {
                Some(next) => live = st.store.get_record(next).await?,
                None => break,
            }
        }
        // a chain longer than is followed: the row the walk stopped on is not the live one
        return Err(AvError::Conflict(match live.superseded_by {
            None => format!(
                "{shown} is already superseded; the live record is {} (supersede that one)",
                rec_handle(live.id)
            ),
            Some(_) => format!("{shown} is already superseded"),
        }));
    }
    Ok(old)
}

/// Stores one record of `task`, remembering what the anchored code looked like so later packs can
/// flag the claim when it changes. A record that supersedes another and names no anchors takes
/// the old one's, so the correction is shown wherever the record it corrects was. The caller
/// holds `AppState::lock_task` and has run `fence`.
/// Also answers what it could not make of an anchor's symbol (`qualify_anchors`).
pub(crate) async fn write_record(
    st: &AppState,
    task: &Task,
    b: RecordBody,
    writer: crate::provenance::Writer,
) -> Result<(Record, Vec<String>)> {
    refuse_question(b.kind)?;
    let old = match b.supersedes.as_deref() {
        Some(named) => Some(superseded_by_task(st, task, named, b.kind, &b.agent).await?),
        None => None,
    };
    let mut anchors = b.anchors.unwrap_or_default();
    if let (true, Some(old)) = (anchors.is_empty(), &old) {
        anchors = old.anchors.clone();
    }
    let mut warnings = own_paths(st, task, &mut anchors).await?;
    warnings.extend(qualify_anchors(st, task, &mut anchors).await?);
    let hashes = st.packer.anchor_hashes(task.id, &anchors).await?;
    warnings.extend(missing_files(st, task, &anchors, &hashes).await?);
    let stamp = writer
        .stamp(st, task, b.session.as_deref(), b.draft, b.outside_lost)
        .await?;
    let record = st
        .store
        .add_record_with(
            NewRecord {
                task_id: task.id,
                kind: b.kind,
                summary: b.summary,
                body: b.body.unwrap_or_default(),
                change_id: b.change_id,
                supersedes: old.as_ref().map(|o| o.id),
                author_agent: b.agent,
                anchors,
                draft: b.draft,
                source: stamp.source,
                outside: stamp.outside,
            },
            &hashes,
            b.receipt.as_deref(),
        )
        .await?;
    let said = st.heard.lock().unwrap().said(&task.repo, &record.body);
    if let Some(said) = said {
        // the record is written: without this it only lacks the mark
        if let Err(e) = st.pg.set_said(record.id, &said).await {
            tracing::warn!(error = %e, record = %record.id, "a checked quote was not stored");
        }
    }
    // a held record supersedes once released (`PgStore::release_record` adds the event then)
    if let Some(old) = old.filter(|_| !record.held()) {
        // The feed says who corrected what. The record is written: a failure here is logged.
        let payload = json!({"old": old.id, "new": record.id, "by": record.author_agent});
        if let Err(e) = st
            .store
            .add_event(&task.repo, "record:superseded", Some(task.id), payload)
            .await
        {
            tracing::warn!(error = %e, record = %record.id, "record:superseded event not written");
        }
    }
    Ok((record, warnings))
}

/// Names each anchor's file as the repository does: `./` goes, and so does what a full path has in
/// front of it (agents' own file tools use full paths): the root of the task's workspace or of the
/// checkout the repo was imported from, else, for a checkout elsewhere, all up to a folder named
/// as the repo, when the rest is a file of it. Answers the full paths that are left as given.
pub(crate) async fn own_paths(
    st: &AppState,
    task: &Task,
    anchors: &mut [Anchor],
) -> Result<Vec<String>> {
    let mut warnings = vec![];
    for a in anchors {
        let mut path = a.path.replace('\\', "/");
        while let Some(rest) = path.strip_prefix("./") {
            path = rest.to_owned();
        }
        if path.starts_with('/') || path.get(1..3) == Some(":/") {
            match below_root(st, task, &path).await? {
                Some(own) => path = own,
                None => warnings.push(format!(
                    "anchor `{path}`: this path is not in the project; the record is kept, but \
                     reading the file will not show it (name the file from the repository's root, \
                     e.g. `src/app.py`)"
                )),
            }
        }
        a.path = path;
    }
    Ok(warnings)
}

/// Warns of each anchor that names no file of the project: a folder, a slip, a file av has not
/// seen yet. `own_paths` has told of a full path already.
async fn missing_files(
    st: &AppState,
    task: &Task,
    anchors: &[Anchor],
    hashes: &[Option<String>],
) -> Result<Vec<String>> {
    // as `anchor_hashes` does: a checkpoint may have moved the head since `task` was read
    let task = st.store.get_task(task.id).await?;
    let mut warnings = vec![];
    for (a, _) in anchors.iter().zip(hashes).filter(|(_, h)| h.is_none()) {
        let path = &a.path;
        if path.starts_with('/') || path.get(1..3) == Some(":/") {
            continue;
        }
        let file = st
            .vcs
            .read_file(&task.repo, overlay_head(&task), path)
            .await;
        if matches!(file, Err(AvError::NotFound(_))) {
            warnings.push(format!(
                "anchor `{path}`: the project has no such file (a folder does not count); the \
                 record is kept, and comes up once a file of that name is there"
            ));
        }
    }
    Ok(warnings)
}

async fn below_root(st: &AppState, task: &Task, path: &str) -> Result<Option<String>> {
    let mut repos = st.store.list_repos().await?.into_iter();
    let source = repos
        .find(|r| r.name == task.repo)
        .and_then(|r| r.git_source);
    let workspace = task.workspace_path.to_string_lossy();
    for root in [Some(&*workspace), source.as_deref()].into_iter().flatten() {
        if let Some(rest) = path.strip_prefix(root).and_then(|r| r.strip_prefix('/'))
            && !root.is_empty()
        {
            return Ok(Some(rest.to_owned()));
        }
    }
    let folder = format!("/{}/", task.repo);
    for (at, _) in path.match_indices(&folder) {
        let rest = &path[at + folder.len()..];
        if st
            .vcs
            .read_file(&task.repo, overlay_head(task), rest)
            .await
            .is_ok()
        {
            return Ok(Some(rest.to_owned()));
        }
    }
    Ok(None)
}

/// An anchor names a symbol by its qualified name (`PgStore.create_task`), and `unrecorded` and
/// packs match it exactly. A name that ends exactly one qualified name of the file
/// (`create_task`) is taken as that symbol; one that ends none or several is stored as given,
/// covering no symbol, and the answer says so.
async fn qualify_anchors(
    st: &AppState,
    task: &Task,
    anchors: &mut [Anchor],
) -> Result<Vec<String>> {
    let view = margincode_index::ScopeView::new(&task.repo, &task.slug);
    let mut warnings = vec![];
    for a in anchors.iter_mut() {
        let Some(name) = a.symbol.clone() else {
            continue;
        };
        let syms = st.index.symbols_in(&view, &a.path).await?;
        if syms.is_empty() || syms.iter().any(|s| s.symbol.qname == name) {
            continue;
        }
        let tail = format!(".{name}");
        let mut fits: Vec<&str> = syms
            .iter()
            .map(|s| s.symbol.qname.as_str())
            .filter(|q| q.ends_with(&tail))
            .collect();
        fits.sort_unstable();
        fits.dedup();
        let path = &a.path;
        match fits.as_slice() {
            [one] => a.symbol = Some((*one).to_owned()),
            [] => warnings.push(format!(
                "anchor `{path}:{name}`: {path} has no symbol {name}; the record is kept, but \
                 its anchor covers no symbol (name one as `{path}:Type.name`, or anchor `{path}`)"
            )),
            many => warnings.push(format!(
                "anchor `{path}:{name}` could be {}; the record is kept, but its anchor covers \
                 no symbol (name one, e.g. `{path}:{}`)",
                many.join(", "),
                many[0]
            )),
        }
    }
    Ok(warnings)
}

async fn add_record(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    Json(mut b): Json<RecordBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    st.may_act_as(&b.agent).await?;
    refuse_question(b.kind)?;
    margincode_core::check_draft(b.draft, b.kind, b.supersedes.is_some())?;
    let _guard = st.lock_task(task_id(id)).await;
    let task = st.store.get_task(task_id(id)).await?;
    fence(&st, &task, &headers).await?;
    // Clients without hooks never checkpoint: take the snapshot here, so the anchored code is
    // hashed as it is now and not as it was at the last checkpoint.
    if task.status == TaskStatus::Open {
        snapshot_and_index(&st, &task).await?;
    }
    let receipt_arg = b.receipt.clone();
    if let Some(named) = b.supersedes.as_deref() {
        let old = superseded_by_task(&st, &task, named, b.kind, &b.agent).await?;
        guard_supersede(&st, &task, &old, &b.agent, false).await?;
    }
    let writer = crate::provenance::Writer::of(&ext, &headers);
    let (record, warnings) = write_record(&st, &task, b, writer).await?;
    let receipt = match &receipt_arg {
        Some(r) => st.store.get_receipt(r).await?["id"].clone(),
        None => Value::Null,
    };
    let mut out = serde_json::to_value(&record).map_err(|e| AvError::Store(e.to_string()))?;
    out["receipt"] = receipt;
    out["warnings"] = json!(warnings);
    tell_held(&mut out, &record);
    Ok(Json(out))
}

/// A held record's answer says so in one line (`held`), for the agent that wrote it.
pub(crate) fn tell_held(out: &mut Value, record: &Record) {
    if let Some(reason) = record.held_reason.as_deref().filter(|_| record.held()) {
        out["held"] = json!(margincode_core::screen::told(reason));
    }
}

#[derive(Deserialize)]
struct ConventionBody {
    scope_glob: String,
    text: String,
    #[serde(default)]
    required: bool,
    /// A check command (required conventions only): approval needs it to pass at the head.
    #[serde(default)]
    check: Option<String>,
    /// Who adds it, for the guard (asked about a required one only).
    #[serde(default)]
    by: String,
}

async fn add_convention(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<ConventionBody>,
) -> ApiResult<Value> {
    margincode_store::check_scope_glob(&b.scope_glob)?;
    let check = b.check.filter(|c| !c.trim().is_empty());
    if check.is_some() && !b.required {
        return Err(AvError::Invalid(
            "a check command needs a required convention (--required)".into(),
        )
        .into());
    }
    if b.required {
        let change = crate::RuleChange::Add {
            number: None,
            title: None,
            text: &b.text,
            scope_glob: &b.scope_glob,
            check: check.as_deref().map(str::trim),
        };
        crate::constitution::guard_required(&st, &repo, change, b.by.trim()).await?;
    }
    let id = st
        .store
        .add_convention_with(&NewConvention {
            repo: repo.clone(),
            scope_glob: b.scope_glob,
            text: b.text,
            required: b.required,
            check: check.clone(),
        })
        .await?;
    if let Some(command) = &check {
        let handle = format!("conv:{}", id.0);
        crate::checks::note_change(&st, &repo, &handle, b.by.trim(), Some(command)).await;
    }
    Ok(Json(
        json!({ "id": id.0, "repo": repo, "required": b.required, "check": check }),
    ))
}

#[derive(Deserialize)]
struct ByQuery {
    #[serde(default)]
    by: String,
}

async fn remove_convention(
    State(st): State<AppState>,
    Path((repo, id)): Path<(String, i64)>,
    Query(q): Query<ByQuery>,
) -> ApiResult<Value> {
    let required = st
        .store
        .conventions(&repo)
        .await?
        .into_iter()
        .find(|c| c.id.0 == id && c.required);
    if let Some(c) = &required {
        let change = crate::RuleChange::Remove {
            number: None,
            convention: c,
        };
        crate::constitution::guard_required(&st, &repo, change, q.by.trim()).await?;
    }
    st.store.remove_convention(&repo, ConventionId(id)).await?;
    Ok(Json(json!({"removed": id})))
}

/// The checks `av validate` must run for this task: the articles with a check (shared ones
/// first) and the required conventions with a check command whose glob matches a changed path.
async fn task_checks(State(st): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Value> {
    let task = st.store.get_task(task_id(id)).await?;
    let (changed, wanted) = crate::flow::changed_and_checks(&st, &task).await?;
    let changes = crate::checks::last_changes(&st, &task.repo).await?;
    let checks: Vec<Value> = wanted
        .into_iter()
        .map(|c| {
            let handle = c.handle();
            let check = json!({"convention_id": c.id.0, "article": c.article, "handle": handle,
                   "command": c.check_command, "scope_glob": c.scope_glob, "text": c.text});
            crate::checks::with_change(check, &changes, &handle)
        })
        .collect();
    // `av validate` expands a check's `{crates}` from these
    Ok(Json(
        json!({"checks": checks, "changed": changed, "repo": task.repo}),
    ))
}

async fn get_receipt(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    Ok(Json(st.store.get_receipt(&id).await?))
}

#[derive(Deserialize)]
pub(crate) struct ContextQuery {
    budget: Option<u32>,
    focus: Option<String>,
    session: Option<String>,
    family: Option<AgentFamily>,
    /// `signatures` (default): code items without their bodies; `full`: with them.
    code: Option<CodeDetail>,
    /// `false`: no Map section (file skeletons, repo layout).
    map: Option<bool>,
    /// At most this many code items, the best scored.
    max_code: Option<usize>,
    /// `true`: the caller works in its own checkout (its `.av-task` has `remote`), so the pack
    /// names that checkout, not the daemon's workspace path, which may not exist on its host.
    #[serde(default)]
    remote_checkout: bool,
    /// The agent tool asking (`claude-code`, `codex`, ...) and its model, noted with the session.
    tool: Option<String>,
    model: Option<String>,
    /// The session-start hook says av's outside hook is installed beside it
    /// (`provenance::outside_of`).
    #[serde(default)]
    outside_hook: bool,
}

async fn context(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<ContextQuery>,
) -> ApiResult<Pack> {
    let seen = q.seen();
    let (_, pack) = pack_for_task(&st, task_id(id), q.pack_request(task_id(id))).await?;
    if let Some(seen) = seen {
        seen.note(&st, task_id(id), None);
    }
    Ok(Json(with_main_health(&st, task_id(id), pack).await))
}

impl ContextQuery {
    pub(crate) fn seen(&self) -> Option<Seen> {
        Seen::of(
            self.session.as_deref(),
            self.tool.as_deref(),
            self.model.as_deref(),
        )
        .map(|seen| seen.with_outside_hook(self.outside_hook))
    }

    pub(crate) fn pack_request(self, task_id: TaskId) -> PackRequest {
        PackRequest {
            task_id,
            budget_tokens: self.budget.unwrap_or(DEFAULT_BUDGET),
            focus: self.focus.filter(|f| !f.trim().is_empty()),
            session: self.session.filter(|s| !s.trim().is_empty()),
            family: self.family.unwrap_or_default(),
            code: self.code.unwrap_or(DEFAULT_CODE),
            map: self.map.unwrap_or(true),
            max_code: self.max_code,
            remote_checkout: self.remote_checkout,
            own_checkout: false,
        }
    }
}

/// Puts a warning at the top of a pack while main's post-merge check is red, so no agent builds
/// on a broken main without knowing (a few tokens over budget, only then).
pub(crate) async fn with_main_health(st: &AppState, task: TaskId, mut pack: Pack) -> Pack {
    let Ok(t) = st.store.get_task(task).await else {
        return pack;
    };
    let Ok(h) = crate::checks::main_health(st, &t.repo).await else {
        return pack;
    };
    if h["state"] == "red" {
        let since = h["since"].as_str().unwrap_or_default();
        pack.markdown = format!(
            "> **main is red** since {} (task {}): `{}` exit {}. Check `av health` and `av log` \
             before building on it.\n\n{}",
            &since[..since.len().min(12)],
            h["task"].as_str().unwrap_or("?"),
            h["command"].as_str().unwrap_or_default(),
            h["exit_code"],
            pack.markdown
        );
    }
    pack
}

const MAX_SEARCH: usize = 20;
/// Most records a search answers when none has every word: past the best few they are noise.
const MAX_SOME_WORDS: usize = 5;
const MAX_LOG: usize = 200;

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    limit: Option<usize>,
}

/// The words of a query, and of one like `retry.backoff` or `config/flags.yaml` its parts too.
fn words_and_parts(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .flat_map(|word| std::iter::once(word).chain(word.split(['.', '/', '_', '-'])))
        .map(str::to_owned)
        .collect()
}

/// Fills `records` up to `limit` with those `PgStore::search_records_as_written` finds.
async fn add_as_written(
    st: &AppState,
    repo: &str,
    query: &str,
    any: bool,
    limit: usize,
    records: &mut Vec<Record>,
) -> Result<()> {
    if records.len() < limit {
        let more = st
            .pg
            .search_records_as_written(repo, query, any, limit)
            .await?;
        for r in more {
            if records.len() < limit && !records.iter().any(|f| f.id == r.id) {
                records.push(r);
            }
        }
    }
    Ok(())
}

/// Full-text search over the repo's records, then those that have every word inside a path or a
/// name; superseded ones are hidden. When no record has every word, the best of those with some of
/// them, and `some_words` is true.
async fn search(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Value> {
    let limit = q.limit.unwrap_or(10).clamp(1, MAX_SEARCH);
    let mut records = st.store.search_records_fts(&repo, &q.q, limit).await?;
    add_as_written(&st, &repo, &q.q, false, limit, &mut records).await?;
    let some_words = records.is_empty();
    if some_words {
        let no_task = TaskId(Uuid::nil());
        let words = words_and_parts(&q.q);
        let limit = limit.min(MAX_SOME_WORDS);
        records = st
            .store
            .search_records_any_word(&repo, no_task, &words, limit)
            .await?;
        add_as_written(&st, &repo, &q.q, true, limit, &mut records).await?;
    }
    let some_words = some_words && !records.is_empty();
    let mut homes = HashMap::new();
    for r in &records {
        if let std::collections::hash_map::Entry::Vacant(slot) = homes.entry(r.task_id) {
            slot.insert(crate::history::home(&st.store.get_task(r.task_id).await?));
        }
    }
    let task_ids: Vec<TaskId> = records.iter().map(|r| r.task_id).collect();
    let mut hits = with_standing(&st, records).await?;
    for (hit, task) in hits.iter_mut().zip(task_ids) {
        if let Some(home) = homes[&task] {
            hit["home"] = json!(home);
        }
    }
    Ok(Json(json!({ "records": hits, "some_words": some_words })))
}

#[derive(Deserialize)]
struct LogQuery {
    limit: Option<usize>,
    path: Option<String>,
}

/// Commits of main's history a path log looks through.
const MAX_PATH_LOG_SCAN: usize = 2000;

/// Main's history, newest first: what merged, and the merge commit an undo would restore from.
/// With `?path=`, only the commits that changed that path.
async fn log(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<LogQuery>,
) -> ApiResult<Value> {
    let limit = q.limit.unwrap_or(20).clamp(1, MAX_LOG);
    let commits = match q.path.as_deref() {
        Some(path) => {
            st.vcs
                .path_log(&repo, path, limit, MAX_PATH_LOG_SCAN)
                .await?
        }
        None => st.vcs.trunk_log(&repo, limit).await?,
    };
    // each commit with its post-merge check (the failing one if any), or null
    let results = crate::checks::results_by_change(&st, &repo, &commits).await?;
    let commits: Vec<Value> = commits
        .into_iter()
        .map(|c| {
            let check = results
                .get(&c.change.0)
                .and_then(|rows| crate::checks::summary(rows))
                .map(
                    |r| json!({"command": r.command, "exit_code": r.exit_code, "runner": r.runner}),
                );
            let mut v = json!(c);
            v["check"] = check.unwrap_or(Value::Null);
            v
        })
        .collect();
    Ok(Json(json!({ "commits": commits })))
}

#[derive(Deserialize)]
struct EventsQuery {
    repo: Option<String>,
    /// Events after this id. Without it the feed starts at its current head (nothing old).
    since: Option<i64>,
    /// Seconds to wait for a first event when there is none yet (long-poll), at most 25.
    wait: Option<u64>,
    limit: Option<usize>,
}

pub(crate) const MAX_EVENTS: usize = 500;
const MAX_EVENT_WAIT: std::time::Duration = std::time::Duration::from_secs(25);
/// How often a long-poll looks for new events. Polling the indexed table keeps no wake-up state
/// that a commit could race past.
const EVENT_POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// The lifecycle event feed, oldest first: `{events, next}`, where `next` is the `since` to pass
/// on the following call.
async fn events(State(st): State<AppState>, Query(q): Query<EventsQuery>) -> ApiResult<Value> {
    let repo = q.repo.as_deref();
    let since = match q.since {
        Some(s) => s,
        None => st.store.last_event_id(repo).await?,
    };
    let limit = q.limit.unwrap_or(100).clamp(1, MAX_EVENTS);
    let wait = std::time::Duration::from_secs(q.wait.unwrap_or(0)).min(MAX_EVENT_WAIT);
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        let found = st.store.events_since(repo, since, limit).await?;
        if !found.is_empty() || tokio::time::Instant::now() >= deadline {
            let next = found.last().map_or(since, |e| e.id);
            return Ok(Json(json!({"events": found, "next": next})));
        }
        tokio::time::sleep(EVENT_POLL).await;
    }
}

async fn get_settings(State(st): State<AppState>, Path(repo): Path<String>) -> ApiResult<Value> {
    let s = st.store.repo_settings(&repo).await?;
    settings_answer(&st, &repo, &s).await
}

/// The settings with when and by whom the check command last changed.
async fn settings_answer(st: &AppState, repo: &str, s: &RepoSettings) -> ApiResult<Value> {
    let value = serde_json::to_value(s).map_err(|e| AvError::Store(e.to_string()))?;
    let changes = crate::checks::last_changes(st, repo).await?;
    Ok(Json(crate::checks::with_change(value, &changes, "repo")))
}

#[derive(Deserialize)]
struct SettingsBody {
    carry_globs: Option<Vec<String>>,
    check_command: Option<String>,
    /// `queue` or `propose`: what becomes of a backlog item an agent posts.
    agent_posts: Option<String>,
    /// Who changes them, as the caller says: the check change's event carries it.
    #[serde(default)]
    by: String,
}

/// Updates the given settings; fields left out keep their value. An empty `check_command`
/// clears it.
async fn put_settings(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<SettingsBody>,
) -> ApiResult<Value> {
    let current = st.store.repo_settings(&repo).await?;
    let mut s = current.clone();
    if let Some(globs) = b.carry_globs {
        s.carry_globs = globs;
    }
    if let Some(cmd) = b.check_command {
        s.check_command = Some(cmd).filter(|c| !c.trim().is_empty());
    }
    if let Some(posts) = b.agent_posts {
        s.agent_posts = posts.trim().parse()?;
    }
    let action = crate::Guarded::SettingsWrite {
        repo: &repo,
        current: &current,
        proposed: &s,
    };
    st.ask_guard(action).await.map_err(|reason| {
        AvError::IllegalState(format!("cannot change the settings of {repo}: {reason}"))
    })?;
    st.store.set_repo_settings(&repo, &s).await?;
    if s.check_command != current.check_command {
        let command = s.check_command.as_deref();
        crate::checks::note_change(&st, &repo, "repo", b.by.trim(), command).await;
    }
    settings_answer(&st, &repo, &s).await
}

#[derive(Deserialize)]
struct NotesQuery {
    #[serde(default)]
    notes: Option<u8>,
}

/// Every convention of the repo, oldest first (articles are not listed); with `?notes=1` also
/// the free notes on the repo's rules (`constitution::rule_notes`, which lists main's files).
async fn list_conventions(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<NotesQuery>,
) -> ApiResult<Value> {
    let mut out = json!({"conventions": st.store.conventions(&repo).await?});
    if q.notes == Some(1) {
        out["notes"] = json!(crate::constitution::rule_notes(&st, &repo).await?);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
struct AtQuery {
    at: Option<String>,
    /// `raw=1`: the file's bytes as the response body instead of JSON.
    #[serde(default)]
    raw: Option<u8>,
}

/// `at` as a commit: `main` (the default) is trunk, `task:<slug>` is that task's last checkpoint
/// (its base before the first one), and anything else is taken as a commit id or a unique prefix
/// of one.
pub(crate) async fn resolve_at(st: &AppState, repo: &str, at: Option<&str>) -> Result<ChangeId> {
    match at.unwrap_or("main") {
        "main" => st.vcs.trunk(repo).await,
        at => match at.strip_prefix("task:") {
            Some(slug) => {
                let t = st.store.task_by_slug(repo, slug).await?;
                Ok(if t.head_change.0.is_empty() {
                    t.base_change
                } else {
                    t.head_change
                })
            }
            None if !at.is_empty() && at.bytes().all(|b| b.is_ascii_hexdigit()) => {
                st.vcs.resolve_commit(repo, at).await
            }
            None => Err(AvError::Invalid(format!(
                "{at:?} is not main, task:<slug> or a commit id"
            ))),
        },
    }
}

/// One file at a commit, without a workspace: `content` when it is UTF-8 text, else `binary`;
/// with `raw=1` the bytes themselves (how `av runner` materializes a tree).
async fn read_file_at(
    State(st): State<AppState>,
    Path((repo, path)): Path<(String, String)>,
    Query(q): Query<AtQuery>,
) -> std::result::Result<axum::response::Response, crate::error::ApiError> {
    use axum::response::IntoResponse;
    let at = resolve_at(&st, &repo, q.at.as_deref()).await?;
    let bytes = st.vcs.read_file(&repo, &at, &path).await?;
    if q.raw == Some(1) {
        return Ok((
            [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
            bytes,
        )
            .into_response());
    }
    let size = bytes.len();
    Ok(Json(match String::from_utf8(bytes) {
        Ok(text) => json!({"path": path, "at": at, "bytes": size, "content": text}),
        Err(_) => json!({"path": path, "at": at, "bytes": size, "binary": true}),
    })
    .into_response())
}

/// Every file at a commit (`.gitignore`-filtered), without a workspace.
async fn tree(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<AtQuery>,
) -> ApiResult<Value> {
    let at = resolve_at(&st, &repo, q.at.as_deref()).await?;
    let files = st.vcs.list_files(&repo, &at).await?;
    Ok(Json(json!({"at": at, "files": files})))
}

#[derive(Deserialize)]
struct DiffQuery {
    from: String,
    to: Option<String>,
    max_files: Option<usize>,
    max_file_bytes: Option<usize>,
    max_total_bytes: Option<usize>,
}

/// Cuts `s` at a line end (or UTF-8 char boundary if the first line exceeds `limit`) within `limit` bytes.
fn cut_diff(s: &str, limit: usize) -> &str {
    if s.len() <= limit {
        return s;
    }
    let mut end = limit;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    match s[..end].rfind('\n') {
        Some(nl) => &s[..=nl],
        None => &s[..end],
    }
}

/// Per changed path between two commits (each `main`, `task:<slug>` or a commit id; `to`
/// defaults to main): `added`, `deleted` or `modified`, with a unified diff for text files.
/// Optional `max_files`, `max_file_bytes`, and `max_total_bytes` bounds stop reading and diffing
/// early and report `total_files` and `truncated`.
async fn diff(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<DiffQuery>,
) -> ApiResult<Value> {
    let from = resolve_at(&st, &repo, Some(&q.from)).await?;
    let to = resolve_at(&st, &repo, q.to.as_deref()).await?;
    let mut paths = st.vcs.changed_paths(&repo, &from, &to).await?;
    let total_files = paths.len();
    let bounded =
        q.max_files.is_some() || q.max_file_bytes.is_some() || q.max_total_bytes.is_some();
    let mut truncated = false;
    if let Some(max_files) = q.max_files
        && paths.len() > max_files
    {
        paths.truncate(max_files);
        truncated = true;
    }
    let present = |r: Result<Vec<u8>>| match r {
        Ok(bytes) => Ok(Some(bytes)),
        Err(AvError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    };
    let text = |x: &Option<Vec<u8>>| match x {
        None => Some(String::new()),
        Some(bytes) => String::from_utf8(bytes.clone()).ok(),
    };
    let mut files = Vec::with_capacity(paths.len());
    if !bounded {
        let read = |change: ChangeId, paths: Vec<String>| {
            let st = st.clone();
            let repo = repo.clone();
            async move { st.vcs.read_files(&repo, &change, &paths).await }
        };
        let (old, new) =
            futures::try_join!(read(from.clone(), paths.clone()), read(to.clone(), paths))?;
        for ((path, a), (_, b)) in old.into_iter().zip(new) {
            let (a, b) = (present(a)?, present(b)?);
            let status = match (&a, &b) {
                (None, _) => "added",
                (_, None) => "deleted",
                _ => "modified",
            };
            let diff = match (text(&a), text(&b)) {
                (Some(a), Some(b)) => json!(margincode_pack::diff::unified_diff(&path, &a, &b)),
                _ => Value::Null,
            };
            files.push(
                json!({"path": path, "status": status, "diff": diff, "binary": diff.is_null()}),
            );
        }
        return Ok(Json(json!({"from": from, "to": to, "files": files})));
    }
    let mut used_bytes = 0usize;
    for path in paths {
        if let Some(max_total) = q.max_total_bytes
            && used_bytes >= max_total
        {
            truncated = true;
            break;
        }
        let one = vec![path.clone()];
        let (old, new) = futures::try_join!(
            st.vcs.read_files(&repo, &from, &one),
            st.vcs.read_files(&repo, &to, &one),
        )?;
        let a = present(old.into_iter().next().expect("one path").1)?;
        let b = present(new.into_iter().next().expect("one path").1)?;
        let status = match (&a, &b) {
            (None, _) => "added",
            (_, None) => "deleted",
            _ => "modified",
        };
        let (diff, file_truncated) = match (text(&a), text(&b)) {
            (Some(a), Some(b)) => {
                let raw = margincode_pack::diff::unified_diff(&path, &a, &b);
                let rem_total = q
                    .max_total_bytes
                    .map_or(usize::MAX, |m| m.saturating_sub(used_bytes));
                let limit = q.max_file_bytes.unwrap_or(usize::MAX).min(rem_total);
                let kept = cut_diff(&raw, limit);
                let cut = kept.len() < raw.len();
                if cut {
                    truncated = true;
                }
                used_bytes += kept.len();
                (json!(kept), cut)
            }
            _ => (Value::Null, false),
        };
        files.push(json!({
            "path": path, "status": status, "diff": diff,
            "binary": diff.is_null(), "truncated": file_truncated,
        }));
    }
    Ok(Json(json!({
        "from": from, "to": to, "files": files,
        "total_files": total_files, "truncated": truncated,
    })))
}

#[derive(Deserialize)]
struct BundleQuery {
    kind: Option<String>,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    /// As `ContextQuery`'s.
    #[serde(default)]
    remote_checkout: bool,
}

/// `?kind=handoff` (default) or `?kind=pr`: the review bundle with tests, risks and checklist.
async fn bundle(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Query(q): Query<BundleQuery>,
) -> ApiResult<margincode_pack::Bundle> {
    let kind = q.kind.as_deref().unwrap_or("handoff");
    if kind != "handoff" && kind != "pr" {
        return Err(AvError::Invalid(format!(
            "unknown bundle kind {kind:?}; expected handoff or pr"
        ))
        .into());
    }
    let req = margincode_pack::BundleRequest {
        task_id: task_id(id),
        budget_tokens: q.budget.unwrap_or(BUNDLE_BUDGET),
        family: q.family.unwrap_or_default(),
        remote_checkout: q.remote_checkout,
    };
    let _guard = st.lock_task(task_id(id)).await;
    let task = st.store.get_task(task_id(id)).await?;
    reconcile_task_overlay(&st, &task).await?;
    let bundle = if kind == "pr" {
        st.packer.pr_bundle(req).await?
    } else {
        st.packer.handoff_bundle(req).await?
    };
    Ok(Json(bundle))
}

#[derive(Deserialize)]
pub(crate) struct ExpandQuery {
    session: Option<String>,
}

/// With `?session=`, the expansion is charged to that session (and capped by `AV_EXPAND_CAP_TOKENS`).
pub(crate) async fn expand(
    State(st): State<AppState>,
    Path((id, item_id)): Path<(Uuid, String)>,
    Query(q): Query<ExpandQuery>,
) -> ApiResult<Value> {
    Ok(Json(
        expand_item(&st, task_id(id), &item_id, q, false).await?,
    ))
}

/// `memory`: `task` is a repo's memory task, whose records are judged as its packs judge them.
pub(crate) async fn expand_item(
    st: &AppState,
    task: TaskId,
    item_id: &str,
    q: ExpandQuery,
    memory: bool,
) -> Result<Value> {
    let answer = match q.session.filter(|s| !s.trim().is_empty()) {
        Some(session) => {
            let (p, cap) = (&st.packer, st.expand_cap);
            let e = if memory {
                p.memory_expand_charged(task, item_id, &session, cap)
                    .await?
            } else {
                p.expand_charged(task, item_id, &session, cap).await?
            };
            json!({
                "full": e.full,
                "tokens": e.tokens,
                "session_expand_tokens": e.session_expand_tokens,
            })
        }
        None => {
            let full = if memory {
                st.packer.memory_expand(task, item_id).await?
            } else {
                st.packer.expand(task, item_id).await?
            };
            json!({ "full": full })
        }
    };
    crate::outcomes::note_expand(st, task, item_id);
    Ok(answer)
}
