//! Margincode daemon: HTTP API over the VCS engine, intent store, code index and context packer.

mod api;
mod attention;
mod auth;
mod backup;
mod build_cache;
mod checks;
mod constitution;
mod deps_cache;
mod derived;
mod disk;
mod dream;
mod embed_choice;
mod embedded_pg;
mod error;
mod export;
mod ext;
mod flow;
mod heard;
mod held;
mod history;
mod import_bundle;
mod import_notes;
mod import_records;
mod indexing;
mod live;
pub mod looking;
mod mcp;
mod memory;
mod memory_graph;
mod office;
mod outcomes;
mod outdated;
mod overlap;
mod provenance;
mod questions;
mod reindex;
mod remote;
mod routing_api;
mod seed;
mod serve;
mod sessions;
mod task_file;
mod ui;
mod wiring;
mod worker;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use margincode_core::Semantic;
use margincode_core::{IntentStore, TaskId, Vcs};
use margincode_index::CodeIndex;
use margincode_pack::Packer;
use margincode_semantic::{Embedder, SemanticSearch, VectorIndex};
use margincode_store::PgStore;

pub use api::{StartPackPause, router, router_with, sync_repos};
pub use attention::AttentionLimits;
pub use backup::{BACKUP_TICK, backoff, backup_tick, start_backups};
pub use disk::RECLAIM_TICK;
pub use embed_choice::EmbedChoice;
pub use embedded_pg::EmbeddedPg;
pub use ext::{
    AllowAll, BESIDE_MEMORY_MAX, BESIDE_MEMORY_WAIT, BackupAction, Caller, CallerResolver,
    CheckpointHook, ExtTool, Guarded, HeldRead, MemoryAction, MemoryHook, MergeGuard, NoCaller,
    NoCheckpointHook, NoMemoryHook, NoUsage, ProfileAction, RuleChange, RuleKind, ToolAnnotations,
    ToolHandler, UsageReport, UsageSink, current_caller,
};
pub use reindex::{SEMANTIC_LOCK_KEY, refill_if_lost, rehash_newly_read, worker_tick};
pub use remote::MAX_PATCH_BYTES;
pub use serve::{BoxError, run_with, serve_with, shutdown_signal};
pub use wiring::{Config, build_state, embed_authorization};
pub use worker::{DrainStats, OutboxWorker};

#[derive(Clone)]
pub struct AppState {
    pub(crate) vcs: Arc<dyn Vcs>,
    pub(crate) store: Arc<dyn IntentStore>,
    pub(crate) index: Arc<dyn CodeIndex>,
    pub(crate) packer: Arc<Packer>,
    /// Where workspaces live inside this process (container path).
    pub(crate) ws_root: PathBuf,
    /// The same directory as the host sees it; this is what clients are told.
    pub(crate) ws_host_root: PathBuf,
    /// Concrete store: outbox, reindex listings and the advisory lock need Postgres itself.
    pub(crate) pg: Arc<PgStore>,
    pub(crate) semantic: Option<Arc<dyn Semantic>>,
    pub(crate) embedder: Option<Arc<dyn Embedder>>,
    pub(crate) vectors: Option<Arc<dyn VectorIndex>>,
    /// `AV_EXPAND_CAP_TOKENS`: per-session limit on tokens pulled through `expand`.
    pub(crate) expand_cap: Option<u64>,
    /// `AV_LEASE_SECS`: how long a claim lasts without a fenced write renewing it.
    pub(crate) lease_secs: u64,
    /// `AV_ATTN_*`: when a waiting task or a footprint needs attention (`GET /v1/attention`).
    pub(crate) attention: AttentionLimits,
    /// `AV_TOKEN`: when set, every route but `/healthz` and `/ui` needs it as a bearer token.
    pub(crate) token: Option<String>,
    /// `AV_ALLOWED_HOSTS`: names beyond loopback a token-less daemon answers as `Host` and
    /// `Origin` (`auth::foreign`), lower case, without a port.
    pub(crate) allowed_hosts: Vec<String>,
    /// `AV_WS_RETAIN_SECS`: how long a merged or abandoned task's workspace stays; `None` = for
    /// good, `Some(0)` = removed by the merge or abandon itself.
    pub(crate) ws_retain: Option<u64>,
    pub(crate) reclaim_tick: std::time::Duration,
    pub(crate) reclaim_failed: disk::FailedReclaims,
    /// `AV_DISK_MIN_FREE_GB`: the free space under `ws_root` below which the daemon reclaims on
    /// its own and makes no new task workspace (`disk::Floor`; off unless set).
    pub(crate) floor: disk::Floor,
    /// `AV_BUILD_CACHE_MAX_GB` and `AV_BUILD_IDLE_SECS`: the most build output one repo keeps,
    /// and what the last enforcement left over it (`disk::Budget`; off unless set).
    pub(crate) budget: disk::Budget,
    /// Where the jj store lives (`AV_STORE_ROOT`), for `GET /v1/disk`; `None` when not known.
    pub(crate) store_root: Option<PathBuf>,
    /// Lite mode's own Postgres directory (`AV_PG_DIR`), for `GET /v1/disk`.
    pub(crate) pg_dir: Option<PathBuf>,
    /// `AV_BUILD_CACHE`: lean cargo settings and a shared dependency cache per repo (`build_cache`, `deps_cache`).
    pub(crate) build_cache: bool,
    /// `AV_PLAIN_RECORDS`: packs and record lists without the correction lines and the origin
    /// standing (`Packer::with_plain_records`), and no superseding another task's record.
    pub(crate) plain_records: bool,
    /// `AV_DREAM_SUSPECT_MAX` (default 5): how many records one dream run may hold for a person
    /// with `suspect` verdicts; past it a `suspect` is stored and listed, not applied.
    pub(crate) dream_suspect_max: u32,
    /// `AV_ASK_LEVEL`: how far an agent whose profile names no level goes without an answer.
    pub(crate) ask_level: margincode_core::question::AskLevel,
    /// What sessions reported adding outside any task workspace (`POST /v1/footprint`), newest
    /// first, one per session, in memory only.
    pub(crate) footprints: disk::Footprints,
    /// What people typed to agents lately, as fingerprints, to check a record that quotes them.
    pub(crate) heard: Arc<Mutex<heard::Heard>>,
    /// Edits of sessions without a task, and what was said about live work (`live.rs`).
    pub(crate) live: Arc<Mutex<live::Live>>,
    /// Open MCP sessions (`/mcp`), by `Mcp-Session-Id`.
    pub(crate) mcp: mcp::Sessions,
    task_locks: Arc<Mutex<HashMap<TaskId, Arc<tokio::sync::Mutex<()>>>>>,
    guard: Arc<dyn MergeGuard>,
    pub(crate) callers: Arc<dyn ext::CallerResolver>,
    /// A `CallerResolver` was set: a request without a caller is then nobody this daemon knows.
    pub(crate) callers_bound: bool,
    /// Agent names callers were given in place of the ones they asked for (`own_name`), in memory:
    /// `av` reads them (`GET /v1/agents`) right after the request that was given one.
    given_names: Arc<Mutex<Vec<GivenName>>>,
    pub(crate) checkpoint_hook: Arc<dyn ext::CheckpointHook>,
    pub(crate) memory_hook: Arc<dyn ext::MemoryHook>,
    /// Limits concurrent task-start index copies: each holds a pooled connection, so a burst
    /// would take every connection and other requests would fail with `pool timed out`.
    pub(crate) starts: Arc<tokio::sync::Semaphore>,
    pub(crate) imports: api::Imports,
    pub(crate) reindexes: reindex::Reindexes,
    pub(crate) exports: export::Running,
    /// Reviews offered by `next`, by task: who was offered it and until when.
    pub(crate) reviews: routing_api::Reviews,
    pub(crate) overlaps: overlap::Waiting,
    pub(crate) seen_looking: looking::Seen,
    pub(crate) max_wait: std::time::Duration,
    pub(crate) wait_tick: std::time::Duration,
    /// How often a memory pack may start bringing its repo's trunk up to the checkout it was
    /// imported from (`memory::follow_checkout`), and when each repo last did.
    pub(crate) follow_interval: std::time::Duration,
    pub(crate) followed: memory::Followed,
    /// Bumped when what `next` may hand out changes in a way no event records: a backlog post
    /// or drop, a profile change. Waiting `next` calls watch it (and the event feed).
    pub(crate) work: Arc<tokio::sync::watch::Sender<u64>>,
    pub(crate) mcp_tools: Arc<Vec<ext::ExtTool>>,
    pub(crate) usage: Arc<dyn ext::UsageSink>,
    extensions: ext::Extensions,
    events: ext::EventFeed,
    shutdown: Arc<tokio::sync::watch::Sender<bool>>,
    reclaim_passes: Arc<tokio::sync::watch::Sender<u64>>,
}

#[derive(Debug, PartialEq, Eq)]
struct GivenName {
    caller: Caller,
    given: String,
    asked: String,
}

/// `AV_DREAM_SUSPECT_MAX` when unset.
pub const DREAM_SUSPECT_MAX: u32 = 5;

/// `AV_TASK_RECORDS_MAX` when unset.
pub const TASK_RECORDS_MAX: u32 = 200;

impl AppState {
    /// No semantic layer: `POST /v1/reindex` only rebuilds the outbox.
    pub fn new(
        vcs: Arc<dyn Vcs>,
        store: Arc<PgStore>,
        index: Arc<dyn CodeIndex>,
        ws_root: PathBuf,
        ws_host_root: PathBuf,
    ) -> Self {
        let dyn_store: Arc<dyn IntentStore> = store.clone();
        let starts = default_start_limit(store.pool().options().get_max_connections());
        let packer = Arc::new(Packer::new(vcs.clone(), dyn_store.clone(), index.clone()));
        Self {
            vcs,
            store: dyn_store,
            index,
            packer,
            ws_root,
            ws_host_root,
            pg: store,
            semantic: None,
            embedder: None,
            vectors: None,
            expand_cap: None,
            lease_secs: wiring::DEFAULT_LEASE_SECS,
            attention: AttentionLimits::default(),
            token: None,
            allowed_hosts: Vec::new(),
            ws_retain: Some(wiring::DEFAULT_WS_RETAIN_SECS),
            reclaim_tick: disk::RECLAIM_TICK,
            reclaim_failed: Arc::default(),
            floor: disk::Floor::default(),
            budget: disk::Budget::default(),
            store_root: None,
            pg_dir: None,
            build_cache: true,
            plain_records: false,
            dream_suspect_max: DREAM_SUSPECT_MAX,
            ask_level: margincode_core::question::AskLevel::Balanced,
            footprints: Arc::default(),
            heard: Arc::default(),
            live: Arc::default(),
            mcp: Arc::default(),
            task_locks: Arc::default(),
            guard: Arc::new(AllowAll),
            callers: Arc::new(ext::NoCaller),
            callers_bound: false,
            given_names: Arc::default(),
            checkpoint_hook: Arc::new(ext::NoCheckpointHook),
            memory_hook: Arc::new(ext::NoMemoryHook),
            starts: Arc::new(tokio::sync::Semaphore::new(starts)),
            imports: Arc::default(),
            reindexes: Arc::default(),
            exports: Arc::default(),
            reviews: Arc::default(),
            overlaps: Arc::default(),
            seen_looking: Arc::default(),
            max_wait: std::time::Duration::from_secs(routing_api::MAX_WAIT_SECS),
            wait_tick: routing_api::WAIT_TICK,
            follow_interval: memory::FOLLOW_INTERVAL,
            followed: Arc::default(),
            work: Arc::new(tokio::sync::watch::channel(0).0),
            mcp_tools: Arc::default(),
            usage: Arc::new(ext::NoUsage),
            extensions: ext::Extensions::default(),
            events: ext::EventFeed::default(),
            shutdown: Arc::new(tokio::sync::watch::channel(false).0),
            reclaim_passes: Arc::new(tokio::sync::watch::channel(0).0),
        }
    }

    /// A handle that turns `true` when the daemon starts shutting down, so an extension's
    /// background task stops with it: `shutdown.wait_for(|down| *down).await`. A state not served
    /// through `serve_with` never signals it.
    pub fn shutdown(&self) -> tokio::sync::watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    /// Completed reclaim-loop passes; stays 0 when the loop is not running.
    pub fn reclaim_passes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.reclaim_passes.subscribe()
    }

    pub(crate) fn count_reclaim_pass(&self) {
        self.reclaim_passes.send_modify(|n| *n += 1);
    }

    pub(crate) fn signal_shutdown(&self) {
        self.shutdown.send_replace(true);
    }

    /// At most `n` records held by `suspect` verdicts per dream run (`AV_DREAM_SUSPECT_MAX`);
    /// `0` stores suspects and holds none.
    pub fn with_dream_suspect_max(mut self, n: u32) -> Self {
        self.dream_suspect_max = n;
        self
    }

    /// At most `n` task starts copy an index at once (`AV_MAX_CONCURRENT_STARTS`).
    pub fn with_start_limit(mut self, n: usize) -> Self {
        self.starts = Arc::new(tokio::sync::Semaphore::new(n.max(1)));
        self
    }

    /// Keeps an extension's service in the state, one per type; handlers added with
    /// `router_with` get it back with `extension`.
    pub fn with_extension<T: Send + Sync + 'static>(mut self, value: Arc<T>) -> Self {
        self.extensions.insert(value);
        self
    }

    pub fn extension<T: Send + Sync + 'static>(&self) -> Option<Arc<T>> {
        self.extensions.get()
    }

    /// Adds `tools` to `/mcp`, after the Community tools. Panics on a name a Community tool or an
    /// earlier extension tool already has: a bug in the extension, found at start-up.
    pub fn with_mcp_tools(mut self, tools: Vec<ext::ExtTool>) -> Self {
        let mut all = self.mcp_tools.as_ref().clone();
        for t in tools {
            assert!(
                !mcp::community_tool_names().contains(&t.name)
                    && all.iter().all(|o| o.name != t.name),
                "MCP tool name already taken: {}",
                t.name
            );
            all.push(t);
        }
        self.mcp_tools = Arc::new(all);
        self
    }

    /// The level of an agent whose profile names none (`AV_ASK_LEVEL`, default `balanced`).
    pub fn with_ask_level(mut self, level: margincode_core::question::AskLevel) -> Self {
        self.ask_level = level;
        self
    }

    /// Sets the ask level of the existing profile `name`, as `PUT /v1/agents/{name}` does with
    /// `ask_level`; `None` gives it the daemon's default again. A managed profile may be set here:
    /// `put_profile` leaves the level as it is.
    pub async fn set_ask_level(
        &self,
        name: &str,
        level: Option<margincode_core::question::AskLevel>,
    ) -> margincode_core::Result<()> {
        self.store.set_ask_level(name, level).await
    }

    pub fn with_usage_sink(mut self, sink: Arc<dyn ext::UsageSink>) -> Self {
        self.usage = sink;
        self
    }

    /// Creates or updates an agent profile, as `PUT /v1/agents/{name}` does, so an extension's
    /// own notion of an agent can drive Community routing without a second table. With
    /// `managed_by` set the profile is the extension's: the API refuses to overwrite it (409)
    /// until a put with `managed_by: None` lets it go.
    pub async fn put_profile(
        &self,
        profile: &margincode_core::routing::Profile,
    ) -> margincode_core::Result<()> {
        self.store.put_profile(profile).await?;
        self.work_changed();
        Ok(())
    }

    /// The queued backlog items that would change what an unmerged task changes, by id, with that
    /// task's slug, as `next` last saw them.
    pub fn overlapping_backlog(&self) -> HashMap<uuid::Uuid, String> {
        let overlaps = self.overlaps.lock().unwrap_or_else(|e| e.into_inner());
        overlaps
            .iter()
            .map(|(id, (_, task))| (*id, task.clone()))
            .collect()
    }

    /// Amends `repo`'s own constitution, as `POST`, `PUT` and `DELETE
    /// /v1/repos/{name}/constitution/articles…` do, without asking the guard and without the
    /// routes' rule on agent names: an extension that knows who `by` is writes through here while
    /// its guard refuses the routes. The store's limits and its one lock still hold.
    pub async fn amend_constitution(
        &self,
        repo: &str,
        change: &margincode_core::ArticleChange,
        by: &str,
        reason: &str,
    ) -> margincode_core::Result<margincode_core::Amendment> {
        crate::constitution::amend(
            self,
            margincode_core::ConstitutionLevel::Repo(repo),
            change,
            by,
            reason,
        )
        .await
    }

    /// Amends the shared (organisation) level, whose articles (`org:N`) every repository's
    /// constitution starts with. No Community route writes it; only this does.
    pub async fn amend_shared_constitution(
        &self,
        change: &margincode_core::ArticleChange,
        by: &str,
        reason: &str,
    ) -> margincode_core::Result<margincode_core::Amendment> {
        crate::constitution::amend(
            self,
            margincode_core::ConstitutionLevel::Shared,
            change,
            by,
            reason,
        )
        .await
    }

    /// The articles in force at `level`, as `GET /v1/repos/{name}/constitution` answers them
    /// (for `Shared`, the shared level alone, which needs no repository).
    pub async fn constitution(
        &self,
        level: margincode_core::ConstitutionLevel<'_>,
    ) -> margincode_core::Result<margincode_core::Constitution> {
        self.store.constitution(level).await
    }

    /// Every amendment at `level`, oldest first (for a repository, the shared level's too).
    pub async fn constitution_history(
        &self,
        level: margincode_core::ConstitutionLevel<'_>,
    ) -> margincode_core::Result<Vec<margincode_core::Amendment>> {
        self.store.amendments(level).await
    }

    /// Adds a convention, required or not, as `POST /v1/repos/{name}/conventions` does, without
    /// asking the guard.
    pub async fn add_convention(
        &self,
        convention: &margincode_core::NewConvention,
    ) -> margincode_core::Result<margincode_core::ConventionId> {
        let id = self.store.add_convention_with(convention).await?;
        if let Some(command) = &convention.check {
            let handle = format!("conv:{}", id.0);
            crate::checks::note_change(self, &convention.repo, &handle, "", Some(command)).await;
        }
        Ok(id)
    }

    /// Removes a convention, as `DELETE /v1/repos/{name}/conventions/{id}` does, without asking
    /// the guard. An article's row is refused: an amendment repeals it.
    pub async fn remove_convention(
        &self,
        repo: &str,
        id: margincode_core::ConventionId,
    ) -> margincode_core::Result<()> {
        self.store.remove_convention(repo, id).await
    }

    /// Takes task `id` from its agent and puts it up for the next one, with its code and records,
    /// as `by`, a person: neither the agent's lease nor its records are asked for, and what it
    /// writes afterwards is refused ("claim lost"). Any agent may claim it, the last one too.
    /// `IllegalState` unless it is open or conflicted. Without asking the guard.
    pub async fn put_back(
        &self,
        id: TaskId,
        by: &str,
    ) -> margincode_core::Result<margincode_core::Task> {
        flow::put_back(self, id, by).await
    }

    pub(crate) fn work_changed(&self) {
        self.work.send_modify(|n| *n = n.wrapping_add(1));
    }

    /// Asks `guard` before every submit, approval and merge, after the lifecycle rules pass.
    pub fn with_merge_guard(mut self, guard: Arc<dyn MergeGuard>) -> Self {
        self.guard = guard;
        self
    }

    /// Finds the caller of every request behind the token; the guard is told it (`check_as`).
    pub fn with_caller_resolver(mut self, resolver: Arc<dyn ext::CallerResolver>) -> Self {
        self.callers = resolver;
        self.callers_bound = true;
        self
    }

    /// Asks the guard about `action`, with the caller of the request being served.
    pub(crate) async fn ask_guard(&self, action: Guarded<'_>) -> std::result::Result<(), String> {
        self.guard
            .check_as(action, ext::current_caller().as_ref())
            .await
    }

    /// Makes `name`, what this request calls its own agent, the name that agent goes by
    /// (`CallerResolver::agent_name`). Every route whose body names its own agent calls this
    /// before it uses the name.
    pub(crate) async fn own_name(&self, name: &mut String) -> margincode_core::Result<()> {
        let Some(caller) = ext::current_caller() else {
            return Ok(());
        };
        let given = self
            .callers
            .agent_name(&caller, name)
            .await
            .map_err(margincode_core::AvError::IllegalState)?;
        if given != *name {
            let asked = std::mem::replace(name, given.clone());
            let entry = GivenName {
                caller,
                given,
                asked: asked.trim().to_owned(),
            };
            let mut all = self.given_names.lock().unwrap_or_else(|e| e.into_inner());
            if !all.contains(&entry) {
                all.push(entry);
            }
        }
        Ok(())
    }

    /// Makes `name`, whom this request calls the author of an instruction, the one that is stored
    /// (`CallerResolver::author`).
    pub(crate) async fn author(&self, name: &mut String) -> margincode_core::Result<()> {
        self.own_name(name).await?;
        let caller = ext::current_caller();
        let said = self.callers.author(caller.as_ref(), name).await;
        *name = said.map_err(margincode_core::AvError::IllegalState)?;
        Ok(())
    }

    /// `CallerResolver::is_own` for the caller of this request.
    pub(crate) async fn is_own(&self, name: &str) -> margincode_core::Result<Option<bool>> {
        let Some(caller) = ext::current_caller() else {
            return Ok(None);
        };
        let own = self.callers.is_own(&caller, name).await;
        own.map_err(margincode_core::AvError::IllegalState)
    }

    /// The names the caller of this request was given, each with the one it asked for.
    pub(crate) fn given_names(&self) -> Vec<(String, String)> {
        let Some(caller) = ext::current_caller() else {
            return vec![];
        };
        let all = self.given_names.lock().unwrap_or_else(|e| e.into_inner());
        all.iter()
            .filter(|g| g.caller == caller)
            .map(|g| (g.given.clone(), g.asked.clone()))
            .collect()
    }

    /// Whether this request's agent works on another computer (`CallerResolver::works_elsewhere`).
    pub(crate) fn caller_elsewhere(&self) -> bool {
        ext::current_caller().is_some_and(|c| self.callers.works_elsewhere(&c))
    }

    /// Asks the guard whether the caller may act as `agent` (`Guarded::ActAs`); a refusal is
    /// `IllegalState` (HTTP 422).
    pub(crate) async fn may_act_as(&self, agent: &str) -> margincode_core::Result<()> {
        self.ask_guard(Guarded::ActAs { agent })
            .await
            .map_err(|reason| {
                margincode_core::AvError::IllegalState(format!("cannot act as {agent}: {reason}"))
            })
    }

    /// Asked after every checkpoint; what it answers is added to the checkpoint's answer
    /// (`notices` reach the agent through the MCP tool and the `post-edit` hook).
    pub fn with_checkpoint_hook(mut self, hook: Arc<dyn ext::CheckpointHook>) -> Self {
        self.checkpoint_hook = hook;
        self
    }

    /// Asked when an agent's session with no task reads a repository's memory; what it answers
    /// stands below the pack.
    pub fn with_memory_hook(mut self, hook: Arc<dyn ext::MemoryHook>) -> Self {
        self.memory_hook = hook;
        self
    }

    /// Wraps the version-control engine: `layer` gets the engine built so far (jj) and returns the
    /// one the daemon uses from here on. Call it from `run_with`'s `customize` step, so the outbox
    /// worker, backup loop and disk sweep see the layered engine; the packer is rebuilt on it.
    /// Only `sync_repos` runs on the bare engine before `customize`; it keeps nothing.
    pub fn with_vcs_layer(mut self, layer: impl FnOnce(Arc<dyn Vcs>) -> Arc<dyn Vcs>) -> Self {
        self.vcs = layer(self.vcs);
        self.rebuild_packer()
    }

    fn rebuild_packer(mut self) -> Self {
        self.packer = Arc::new(
            Packer::with_semantic(
                self.vcs.clone(),
                self.store.clone(),
                self.index.clone(),
                self.semantic.clone(),
            )
            .with_plain_records(self.plain_records),
        );
        self
    }

    /// Records as they were before agents could correct each other's and before a record carried
    /// its task's outcome (`AV_PLAIN_RECORDS`, default off); verdicts still act.
    pub fn with_plain_records(mut self, on: bool) -> Self {
        self.plain_records = on;
        self.rebuild_packer()
    }

    /// Lifecycle events (`GET /v1/events`, of every repo) committed from now on, in process.
    /// A follower that lags or restarts reads what it missed with `events_after`.
    pub async fn subscribe_events(
        &self,
    ) -> margincode_core::Result<tokio::sync::broadcast::Receiver<margincode_core::AvEvent>> {
        self.events.subscribe(self.store.clone()).await
    }

    /// Events of every repo with an id above `after`, oldest first, at most `limit` (1 to 500).
    /// A follower that keeps its last handled id catches up with this at start and after
    /// `RecvError::Lagged`; an event can come both from here and from the feed, so skip ids at or
    /// below the cursor.
    pub async fn events_after(
        &self,
        after: i64,
        limit: usize,
    ) -> margincode_core::Result<Vec<margincode_core::AvEvent>> {
        let limit = limit.clamp(1, api::MAX_EVENTS);
        self.store.events_since(None, after, limit).await
    }

    /// The newest event id of every repo (0 when there is none), where a new follower starts.
    pub async fn last_event_id(&self) -> margincode_core::Result<i64> {
        self.store.last_event_id(None).await
    }

    /// Serializes the workspace operations of one task (snapshot → re-index → store head), so a
    /// slower request can never store an older head or index older content after a newer one.
    /// Per process: the daemon is the only writer.
    pub(crate) async fn lock_task(&self, id: TaskId) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            let mut map = self.task_locks.lock().unwrap_or_else(|e| e.into_inner());
            map.retain(|_, l| Arc::strong_count(l) > 1); // drop idle locks
            map.entry(id).or_default().clone()
        };
        lock.lock_owned().await
    }

    /// Requires `token` on every route but `/healthz` and `/ui`; `None` leaves the API open.
    pub fn with_token(mut self, token: Option<String>) -> Self {
        self.token = token.filter(|t| !t.trim().is_empty());
        self
    }

    /// Without a token, also answers these hosts (`AV_ALLOWED_HOSTS`) as `Host` and `Origin`; a
    /// port is ignored.
    pub fn with_allowed_hosts(mut self, hosts: Vec<String>) -> Self {
        self.allowed_hosts = hosts
            .iter()
            .map(|h| auth::host_name(h))
            .filter(|h| !h.is_empty())
            .collect();
        self
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn with_max_wait(mut self, max: std::time::Duration) -> Self {
        self.max_wait = max;
        self
    }

    /// How often a waiting `next` looks again when nothing woke it (default `WAIT_TICK`, 10 s):
    /// what only time releases (a lease running out, a review reservation ending) waits for it.
    pub fn with_wait_tick(mut self, tick: std::time::Duration) -> Self {
        self.wait_tick = tick;
        self
    }

    /// How often a memory pack may start an advance of its repo's trunk from the checkout it
    /// was imported from (default `memory::FOLLOW_INTERVAL`, 60 s).
    pub fn with_follow_interval(mut self, every: std::time::Duration) -> Self {
        self.follow_interval = every;
        self
    }

    /// How long a merged or abandoned task's workspace stays on disk (`AV_WS_RETAIN_SECS`):
    /// `None` keeps it, `Some(0)` removes it with the merge or abandon.
    pub fn with_ws_retain(mut self, secs: Option<u64>) -> Self {
        self.ws_retain = secs;
        self
    }

    pub fn with_reclaim_tick(mut self, tick: std::time::Duration) -> Self {
        self.reclaim_tick = tick;
        self
    }

    /// The free-space floor in bytes (`AV_DISK_MIN_FREE_GB`; `0`, the default here, turns it
    /// off): below it the daemon reclaims finished tasks' workspaces and the build caches itself,
    /// and refuses to make a new task workspace (HTTP 507) while still below.
    pub fn with_disk_min_free(self, bytes: u64) -> Self {
        self.set_disk_min_free(bytes);
        self
    }

    /// Changes the free-space floor of a running daemon (and every clone of this state); tests
    /// plant one far above the real free space.
    pub fn set_disk_min_free(&self, bytes: u64) {
        self.floor.set(bytes);
    }

    /// The build budget per repo in bytes (`AV_BUILD_CACHE_MAX_GB`; `0`, the default, turns it
    /// off): over it the reclaim tick and `POST /v1/gc` remove build output (finished tasks'
    /// `target/`, then idle ones, then the deps cache) until the repo is under it.
    pub fn with_build_budget(self, bytes: u64) -> Self {
        self.set_build_budget(bytes);
        self
    }

    /// Changes the build budget of a running daemon (and every clone of this state).
    pub fn set_build_budget(&self, bytes: u64) {
        self.budget.set(bytes);
    }

    /// How long an unfinished task's `target/` must be untouched before the build budget may
    /// remove it (`AV_BUILD_IDLE_SECS`, default 1800).
    pub fn with_build_idle(self, secs: u64) -> Self {
        self.budget.set_idle(secs);
        self
    }

    /// The store root and lite mode's Postgres directory, reported by `GET /v1/disk`.
    pub fn with_disk_paths(mut self, store_root: Option<PathBuf>, pg_dir: Option<PathBuf>) -> Self {
        self.store_root = store_root;
        self.pg_dir = pg_dir;
        self
    }

    /// Whether a cargo repo's task workspaces share one build cache (`AV_BUILD_CACHE`, default on).
    pub fn with_build_cache(mut self, on: bool) -> Self {
        self.build_cache = on;
        self
    }

    /// The thresholds of `GET /v1/attention` (`AV_ATTN_*`).
    pub fn with_attention(mut self, limits: AttentionLimits) -> Self {
        self.attention = limits;
        self
    }

    pub fn with_lease_secs(mut self, secs: u64) -> Self {
        self.lease_secs = secs;
        self
    }

    pub fn with_expand_cap(mut self, cap: Option<u64>) -> Self {
        self.expand_cap = cap;
        self
    }

    /// Packs search `semantic` (and fall back to full-text when it fails). Does not start a worker.
    pub fn with_semantic(mut self, semantic: Arc<dyn Semantic>) -> Self {
        self.semantic = Some(semantic);
        self.rebuild_packer()
    }

    /// Embedder + vector index: packs search them, `reindex` and `worker` write to them.
    pub fn with_index_backend(
        mut self,
        embedder: Arc<dyn Embedder>,
        vectors: Arc<dyn VectorIndex>,
    ) -> Self {
        self.embedder = Some(embedder.clone());
        self.vectors = Some(vectors.clone());
        self.with_semantic(Arc::new(SemanticSearch::new(embedder, vectors)))
    }

    /// The outbox worker for this state's backends; `None` when no backend is configured.
    pub fn worker(&self) -> Option<OutboxWorker> {
        Some(OutboxWorker::new(
            self.pg.clone(),
            self.index.clone(),
            self.embedder.clone()?,
            self.vectors.clone()?,
        ))
    }

    /// The Postgres pool: the worker loop's advisory lock, and an extension's own queries.
    pub fn pool(&self) -> &sqlx::PgPool {
        self.pg.pool()
    }

    /// Runs an extension's migrations in its own Postgres `schema` (see
    /// `PgStore::migrate_extension`); call it once at start-up, before serving. Build the
    /// migrator with `sqlx::migrate!` in the extension's crate.
    pub async fn migrate_extension(
        &self,
        schema: &str,
        migrator: &sqlx::migrate::Migrator,
    ) -> margincode_core::Result<()> {
        self.pg.migrate_extension(schema, migrator).await
    }

    pub(crate) fn to_local_path(&self, p: &Path) -> PathBuf {
        match p.strip_prefix(&self.ws_host_root) {
            Ok(rel) => self.ws_root.join(rel),
            Err(_) => p.to_path_buf(),
        }
    }

    pub(crate) fn to_host_path(&self, p: &Path) -> PathBuf {
        match p.strip_prefix(&self.ws_root) {
            Ok(rel) => self.ws_host_root.join(rel),
            Err(_) => p.to_path_buf(),
        }
    }
}

/// A quarter of the pool copies at once, so the rest serves every other request.
pub(crate) fn default_start_limit(pool_size: u32) -> usize {
    (pool_size as usize / 4).max(1)
}
