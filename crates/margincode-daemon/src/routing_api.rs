//! Plan 8: agent profiles, the backlog and `next` (HTTP). The rules that pick an item for an
//! agent are `margincode_core::routing`; this module only moves data and starts or claims tasks.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Path, Query, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use margincode_core::question::fold_name;
use margincode_core::routing::{
    self, AgentPosts, BacklogEntry, BacklogItem, BacklogState, NewBacklogItem, NewTarget, Profile,
    Target, TargetStatus,
};
use margincode_core::*;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::api::{create_started, first_pack_request, pack_for_task};
use crate::error::ApiResult;
use crate::flow::{claim_as, resume_as};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/agents", get(list_agents))
        .route("/v1/agents/{name}", put(put_agent).delete(delete_agent))
        .route("/v1/agents/{name}/usage", post(post_usage))
        .route("/v1/backlog", post(post_backlog).get(list_backlog))
        .route("/v1/backlog/next", post(next))
        .route("/v1/backlog/{id}", delete(drop_backlog))
        .route("/v1/backlog/{id}/accept", post(accept_backlog))
        .route("/v1/backlog/{id}/requeue", post(requeue_backlog))
        .route("/v1/backlog/{id}/target", put(put_backlog_target))
        .route("/v1/targets", get(list_targets).post(post_target))
        .route("/v1/targets/{target}", put(put_target))
}

async fn list_agents(State(st): State<AppState>) -> ApiResult<Value> {
    let mut agents = vec![];
    for p in st.store.list_profiles().await? {
        agents.push(with_ask_level(&st, &p).await?);
    }
    // `av` lets a checkout's owner go on under every name listed for it here
    for (given, asked) in st.given_names() {
        match agents.iter_mut().find(|a| a["name"] == given) {
            Some(a) => {
                if let Some(aliases) = a["aliases"].as_array_mut() {
                    aliases.push(json!(asked));
                }
            }
            None => agents.push(json!({
                "name": given, "aliases": [asked], "best": [], "can": [],
                "cost_rank": default_cost_rank(), "max_open": null, "managed_by": null,
                "paused": false, "ask_level": null,
            })),
        }
    }
    Ok(Json(json!({ "agents": agents })))
}

/// A profile as the routes show it: with its ask level (`null`: the daemon's default).
async fn with_ask_level(st: &AppState, p: &Profile) -> margincode_core::Result<Value> {
    let mut v = serde_json::to_value(p).map_err(|e| AvError::Store(e.to_string()))?;
    v["ask_level"] = json!(st.store.ask_level(&p.name).await?.map(|l| l.as_str()));
    Ok(v)
}

#[derive(Deserialize)]
struct AgentBody {
    #[serde(default)]
    best: Vec<String>,
    #[serde(default)]
    can: Vec<String>,
    #[serde(default = "default_cost_rank")]
    cost_rank: i32,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    max_open: Option<i32>,
    /// `ask_first`, `balanced` or `carry_on`; left out, the daemon's default (`AV_ASK_LEVEL`).
    #[serde(default)]
    ask_level: Option<String>,
    #[serde(default)]
    paused: bool,
}

fn default_cost_rank() -> i32 {
    5
}

async fn put_agent(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Json(b): Json<AgentBody>,
) -> ApiResult<Value> {
    let name = name.trim().to_owned();
    let ask_level = b
        .ask_level
        .as_deref()
        .map(margincode_core::question::AskLevel::named)
        .transpose()?;
    // a profile an extension manages is changed there, never by a put that knows nothing of it,
    // nor shadowed by a name or a new alias that is one of its names in any case; an alias the
    // profile already has stays, since a managed profile may have taken it later
    let profiles = st.store.list_profiles().await?;
    let current = profiles.iter().find(|p| p.name == name).cloned();
    let kept: Vec<String> = current
        .iter()
        .flat_map(|p| p.aliases.iter().map(|a| fold_name(a)))
        .collect();
    let given: Vec<String> = std::iter::once(fold_name(&name))
        .chain(
            b.aliases
                .iter()
                .map(|a| fold_name(a))
                .filter(|a| !kept.contains(a)),
        )
        .collect();
    let managed = profiles.into_iter().find(|p| {
        p.managed_by.is_some()
            && std::iter::once(&p.name)
                .chain(&p.aliases)
                .any(|n| given.contains(&fold_name(n)))
    });
    if let Some(p) = managed {
        return Err(AvError::Conflict(format!(
            "agent {} is managed by {}; change it there",
            p.name,
            p.managed_by.unwrap_or_default()
        ))
        .into());
    }
    let profile = Profile {
        name: name.clone(),
        best: b.best,
        can: b.can,
        cost_rank: b.cost_rank,
        aliases: b.aliases,
        max_open: b.max_open,
        managed_by: None,
        paused: b.paused,
    };
    let action = crate::ProfileAction::Put {
        profile: &profile,
        current: current.as_ref(),
    };
    may_write_profile(&st, &name, action, "change").await?;
    // through the state, which wakes waiting `next` calls the change may now fit
    st.put_profile(&profile).await?;
    st.store.set_ask_level(&name, ask_level).await?;
    let stored = st
        .store
        .list_profiles()
        .await?
        .into_iter()
        .find(|p| p.name == name);
    let agent = match &stored {
        Some(p) => with_ask_level(&st, p).await?,
        None => Value::Null,
    };
    Ok(Json(json!({ "agent": agent })))
}

/// Asks the guard about a write to the profile `agent`; a refusal is `IllegalState` (HTTP 422).
async fn may_write_profile(
    st: &AppState,
    agent: &str,
    action: crate::ProfileAction<'_>,
    verb: &str,
) -> margincode_core::Result<()> {
    st.ask_guard(crate::Guarded::ProfileWrite { agent, action })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot {verb} agent {agent}: {reason}")))
}

#[derive(Deserialize)]
struct DeleteAgentQuery {
    #[serde(default)]
    force: bool,
}

/// Removes a profile. Unknown name is 404. A profile an extension manages is a conflict, as
/// `PUT` is. An agent that still owns open, handed-off, in-review or conflicted work is a
/// conflict unless `force=true` (the tasks themselves stay).
async fn delete_agent(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<DeleteAgentQuery>,
) -> ApiResult<Value> {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(AvError::Invalid("an agent name must not be blank".into()).into());
    }
    let stored = st
        .store
        .list_profiles()
        .await?
        .into_iter()
        .find(|p| p.name == name);
    let Some(profile) = stored else {
        return Err(AvError::NotFound(format!("agent {name}")).into());
    };
    if let Some(manager) = &profile.managed_by {
        return Err(AvError::Conflict(format!(
            "agent {name} is managed by {manager}; change it there"
        ))
        .into());
    }
    let action = crate::ProfileAction::Delete {
        current: &profile,
        force: q.force,
    };
    may_write_profile(&st, &name, action, "remove").await?;
    st.store.delete_profile(&name, q.force).await?;
    st.work_changed();
    Ok(Json(json!({ "removed": name })))
}

#[derive(Deserialize)]
struct UsageBody {
    task_id: Option<String>,
    session: Option<String>,
    model: Option<String>,
    call_id: Option<String>,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    cache_write_tokens: u64,
    cost_usd: Option<f64>,
}

/// An agent reports what a call used. The daemon stores nothing: it hands the report to the
/// usage sink an extension set (`NoUsage` otherwise), which may refuse it (422).
async fn post_usage(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Json(b): Json<UsageBody>,
) -> ApiResult<Value> {
    let mut agent = name.trim().to_owned();
    st.own_name(&mut agent).await?;
    let report = crate::UsageReport {
        agent,
        task_id: b.task_id,
        session: b.session,
        model: b.model,
        call_id: b.call_id,
        input_tokens: b.input_tokens,
        output_tokens: b.output_tokens,
        cache_read_tokens: b.cache_read_tokens,
        cache_write_tokens: b.cache_write_tokens,
        cost_usd: b.cost_usd,
    };
    st.usage
        .report(report)
        .await
        .map_err(|reason| AvError::IllegalState(format!("usage refused: {reason}")))?;
    Ok(Json(json!({ "accepted": true })))
}

#[derive(Deserialize)]
struct PostBacklog {
    repo: String,
    title: String,
    goal: String,
    #[serde(default)]
    needs: Vec<String>,
    prefer: Option<String>,
    #[serde(default)]
    priority: i32,
    reserve_secs: Option<i64>,
    posted_by: Option<String>,
    /// Items this one starts after: a backlog item id or the slug of its title.
    #[serde(default)]
    after: Vec<String>,
    /// The target it counts toward: a target id or the slug of its title.
    target: Option<String>,
    /// Post it as `proposed`: it waits for a human to accept it.
    #[serde(default)]
    propose: bool,
    /// Why the poster is unsure of it (at most 300 characters).
    why: Option<String>,
    /// The poster is an agent, whatever `posted_by` says. The MCP tool `post_backlog` sets it.
    #[serde(default)]
    from_agent: bool,
}

/// An unknown repo is `NotFound`. A blank one passes: the store refuses it as malformed.
async fn named_repo(st: &AppState, repo: &str) -> margincode_core::Result<()> {
    match repo.trim() {
        "" => Ok(()),
        repo => crate::constitution::known_repo(st, repo).await,
    }
}

/// Posts a backlog item, queued or proposed. A post is an agent's when `from_agent` is set (every
/// post through the MCP tool), when `posted_by` names an agent profile (by name or alias), or when
/// the daemon finds its callers (`CallerResolver`) and found none: an agent could leave its
/// credential out. In a repo whose `agent_posts` is `propose`, an agent's post is proposed whatever it asked; anyone's
/// `propose: true` is always honoured. An unknown repo is 404: every `next` would take the item, make no
/// workspace and put it back.
async fn post_backlog(
    State(st): State<AppState>,
    Json(b): Json<PostBacklog>,
) -> ApiResult<routing::BacklogEntry> {
    named_repo(&st, &b.repo).await?;
    let mut posted_by = b
        .posted_by
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "user".into());
    st.author(&mut posted_by).await?;
    let mut propose = b.propose;
    if !propose && st.store.repo_settings(b.repo.trim()).await?.agent_posts == AgentPosts::Propose {
        propose = b.from_agent
            || (st.callers_bound && crate::current_caller().is_none())
            || routing::resolve(&st.store.list_profiles().await?, &posted_by).is_some();
    }
    let entry = st
        .store
        .post_backlog(NewBacklogItem {
            repo: b.repo,
            title: b.title,
            goal: b.goal,
            needs: b.needs,
            prefer: b.prefer,
            priority: b.priority,
            reserve_secs: b.reserve_secs.unwrap_or(routing::DEFAULT_RESERVE_SECS),
            posted_by,
            after: b.after,
            target: b.target,
            propose,
            why: b.why,
        })
        .await?;
    // a proposed item gives no agent work, so no waiting `next` needs to look again
    if entry.state == BacklogState::Queued {
        st.work_changed();
    }
    Ok(Json(entry))
}

#[derive(Deserialize)]
struct AcceptBody {
    /// Who accepts it (a person, in the audit sense).
    by: String,
}

/// Queues a proposed item, after the `MergeGuard` allows it (`Guarded::AcceptBacklog`). An
/// unknown item is 404; one that is not proposed, or that the guard refuses, 422. Adds a
/// `backlog:accepted` event and wakes waiting `next` calls, as a post does.
async fn accept_backlog(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(b): Json<AcceptBody>,
) -> ApiResult<routing::BacklogEntry> {
    let mut by = b.by.trim().to_owned();
    if by.is_empty() {
        return Err(AvError::Invalid("by must not be blank".into()).into());
    }
    st.author(&mut by).await?;
    let by = by.as_str();
    let item = st.store.get_backlog(id).await?;
    if item.state != BacklogState::Proposed {
        return Err(AvError::IllegalState(format!(
            "backlog item {id} is {}: only a proposed item can be accepted",
            item.state.as_str()
        ))
        .into());
    }
    let action = crate::Guarded::AcceptBacklog { item: &item, by };
    if let Err(reason) = st.ask_guard(action).await {
        return Err(AvError::IllegalState(format!("cannot accept: {reason}")).into());
    }
    let entry = st.store.accept_backlog(id, by).await?;
    st.store
        .add_event(
            &entry.item.repo,
            "backlog:accepted",
            None,
            json!({ "backlog_id": id, "title": entry.item.title, "by": by,
                    "posted_by": entry.posted_by }),
        )
        .await?;
    st.work_changed();
    Ok(Json(entry))
}

#[derive(Deserialize)]
struct ListBacklog {
    repo: Option<String>,
    state: Option<String>,
}

async fn list_backlog(
    State(st): State<AppState>,
    Query(q): Query<ListBacklog>,
) -> ApiResult<Value> {
    let state = q
        .state
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::parse::<BacklogState>)
        .transpose()?;
    let items = st.store.list_backlog(q.repo.as_deref(), state).await?;
    // the agent each item is reserved for first, so a client need not know the ranking rules
    let profiles = st.store.list_profiles().await?;
    let task_ids: Vec<Uuid> = items
        .iter()
        .filter_map(|e| e.task_id)
        .map(|t| t.0)
        .collect();
    let statuses = st.pg.task_statuses(&task_ids).await?;
    let overlaps = st.overlapping_backlog();
    let items: Vec<Value> = items
        .iter()
        .map(|e| {
            let mut v = json!(e);
            v["best_agent"] = json!(routing::rank(&e.item, &profiles).first());
            v["task_status"] = json!(e.task_id.and_then(|t| statuses.get(&t.0)));
            if let Some(task) = overlaps.get(&e.item.id)
                && e.state == BacklogState::Queued
            {
                v["overlaps"] = json!(task);
            }
            v
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

async fn drop_backlog(State(st): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Value> {
    st.store.drop_backlog(id).await?;
    st.work_changed();
    Ok(Json(json!({ "id": id, "state": "dropped" })))
}

async fn requeue_backlog(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<routing::BacklogEntry> {
    let (entry, abandoned) = st.pg.requeue_backlog(id).await?;
    st.store
        .add_event(
            &entry.item.repo,
            "backlog:requeued",
            Some(abandoned),
            json!({ "backlog_id": id, "title": entry.item.title, "abandoned_task": abandoned.0 }),
        )
        .await?;
    st.work_changed();
    Ok(Json(entry))
}

#[derive(Deserialize)]
struct BacklogTargetBody {
    /// A target id or the slug of its title; null unlinks the item.
    target: Option<String>,
}

/// Counts a backlog item toward a target of its repo, or toward none.
async fn put_backlog_target(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(b): Json<BacklogTargetBody>,
) -> ApiResult<routing::BacklogEntry> {
    Ok(Json(
        st.store.set_backlog_target(id, b.target.as_deref()).await?,
    ))
}

#[derive(Deserialize)]
struct ListTargets {
    repo: Option<String>,
    status: Option<String>,
}

async fn list_targets(
    State(st): State<AppState>,
    Query(q): Query<ListTargets>,
) -> ApiResult<Value> {
    let status = q
        .status
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::parse::<TargetStatus>)
        .transpose()?;
    let repo = q.repo.as_deref().filter(|r| !r.is_empty());
    Ok(Json(
        json!({ "targets": st.store.list_targets(repo, status).await? }),
    ))
}

#[derive(Deserialize)]
struct PostTarget {
    repo: String,
    title: String,
    #[serde(default)]
    detail: String,
    due: Option<chrono::NaiveDate>,
    created_by: Option<String>,
}

async fn post_target(State(st): State<AppState>, Json(b): Json<PostTarget>) -> ApiResult<Target> {
    named_repo(&st, &b.repo).await?;
    let mut created_by = b.created_by.unwrap_or_else(|| "user".into());
    st.own_name(&mut created_by).await?;
    Ok(Json(
        st.store
            .add_target(NewTarget {
                repo: b.repo,
                title: b.title,
                detail: b.detail,
                due: b.due,
                created_by,
            })
            .await?,
    ))
}

#[derive(Deserialize)]
struct PutTarget {
    status: String,
    /// The repo a slug is looked up in (an id needs none).
    repo: Option<String>,
}

/// Marks a target done, dropped or active again. The path names it by id or by the slug of its
/// title.
async fn put_target(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Json(b): Json<PutTarget>,
) -> ApiResult<Target> {
    let status: TargetStatus = b.status.trim().parse()?;
    let repo = b.repo.as_deref().filter(|r| !r.is_empty());
    let id = st.store.resolve_target(repo, &target).await?;
    Ok(Json(st.store.set_target_status(id, status).await?))
}

#[derive(Deserialize)]
struct NextBody {
    repo: Option<String>,
    agent: String,
    session: String,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    /// Only say what `next` would give: nothing is taken, claimed or reserved.
    #[serde(default)]
    dry_run: bool,
    /// With nothing to give, wait up to this many seconds for something (at most `max_wait`).
    wait_secs: Option<u64>,
    /// What the caller takes; empty takes everything. A review-only agent asks for `review` and
    /// `merge`, a worker that never reviews for `work`, and is then not offered others' reviews.
    #[serde(default)]
    take: Vec<Take>,
    /// Not offered its own tasks that review sent back (`changes_requested`): for a caller that
    /// takes those up itself, such as a runner that counts review rounds and escalates, which
    /// would otherwise be handed back a task it escalated, ahead of its other work.
    #[serde(default)]
    skip_returned: bool,
    /// Tasks this call treats as not there: never offered, claimed, resumed or reserved by it,
    /// nor waited for. For a runner that holds one back (it waits on a person's answer); the
    /// tasks are left as they are for every other call. At most `MAX_SKIP_TASKS`.
    #[serde(default)]
    skip_tasks: Vec<Uuid>,
    /// Hold back a queued item that would change what an unmerged task changes (`overlap.rs`) until
    /// that task is merged, abandoned or quiet, or the item waited this many seconds. Without it
    /// such an item is only offered after the others of its priority.
    #[serde(default)]
    overlap_wait_secs: u64,
    /// Only this one: a backlog item or an existing task, by id. A person picked it for the caller,
    /// which gets it whatever its tags and whoever it is kept for.
    item: Option<Uuid>,
    /// Only work whose orders come from the caller's own person or their agents: what a task says
    /// runs, and with nobody at the keyboard nobody agreed to a stranger's. The answer's `own_only`
    /// says whether the daemon can tell (`CallerResolver::is_own`), `others` how many it held back.
    #[serde(default)]
    own: bool,
    /// The caller works in its own checkout (`av next --checkout`): the pack or bundle names it
    /// instead of the daemon's workspace path.
    #[serde(default)]
    remote_checkout: bool,
}

/// The most task ids one `next` call may skip.
pub const MAX_SKIP_TASKS: usize = 64;

/// The most a dry run lists under `waiting`.
const MAX_WAITING: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Take {
    /// Another agent's task in review, not yet approved at its head.
    Review,
    /// Another agent's task approved at its head, to merge.
    Merge,
    /// A backlog item, a handed-off task, the caller's own task sent back, an abandoned or a
    /// conflicted task.
    Work,
}

impl Choice {
    fn kind(&self) -> Take {
        match self {
            Choice::Review {
                approved: false, ..
            } => Take::Review,
            Choice::Review { approved: true, .. } => Take::Merge,
            Choice::Returned(_)
            | Choice::Conflicted(_)
            | Choice::Handoff(_)
            | Choice::Abandoned(_)
            | Choice::Backlog(_) => Take::Work,
        }
    }

    pub(crate) fn priority(&self) -> i32 {
        match self {
            Choice::Review { .. } => i32::MAX,
            Choice::Returned(i)
            | Choice::Conflicted(i)
            | Choice::Handoff(i)
            | Choice::Abandoned(i)
            | Choice::Backlog(i) => i.priority,
        }
    }

    /// The existing task this choice hands out; a backlog item has none yet.
    fn task_id(&self) -> Option<Uuid> {
        match self {
            Choice::Review { task, .. } => Some(task.id.0),
            Choice::Returned(i)
            | Choice::Conflicted(i)
            | Choice::Handoff(i)
            | Choice::Abandoned(i) => Some(i.id),
            Choice::Backlog(_) => None,
        }
    }

    fn id(&self) -> Uuid {
        match self {
            Choice::Backlog(i) => i.id,
            other => other.task_id().expect("only a backlog item has no task"),
        }
    }
}

/// The longest `next` holds a call open waiting for work. Under the 60 s that many HTTP clients
/// allow a call, and under the 60 s after which Claude Code resets an MCP call's socket.
pub const MAX_WAIT_SECS: u64 = 50;

/// How often a waiting `next` looks again when nothing woke it. Work that arrives by an event or
/// a backlog/profile change wakes it at once (`Wake`); the tick is for what only time releases: a
/// lease running out (an abandoned task), a review reservation ending. It also bounds a missed
/// wake: the event feed reads by id, so an event whose transaction commits after a higher id was
/// read is never broadcast. Keep it short.
pub const WAIT_TICK: Duration = Duration::from_secs(10);

/// Event kinds after which `next` may have something new to give: a review, a merge, a handoff,
/// an abandoned or conflicted task, an item whose `after` is now met. Not `checkpoint` (most
/// events; it creates no work), `started` or `claim` (they take work, never add it).
const WAKING_KINDS: &[&str] = &[
    "submit",
    "approve",
    "request_changes",
    "merged",
    "conflicted",
    "resolve",
    "handoff",
    "abandon",
    "undo",
];

/// What wakes a waiting `next`: an event of `WAKING_KINDS` (of its repo, when it names one) from
/// the one in-process event feed, or a bump of `AppState::work`. Made before the first look, so
/// work that arrives during a look still wakes the wait that follows it. With 1000 waiters one
/// waking event makes 1000 looks; a single look handing out to all waiters is the next step.
struct Wake {
    work: tokio::sync::watch::Receiver<u64>,
    events: tokio::sync::broadcast::Receiver<AvEvent>,
    repo: Option<String>,
}

impl Wake {
    async fn new(st: &AppState, repo: Option<String>) -> Result<Self> {
        Ok(Self {
            work: st.work.subscribe(),
            events: st.subscribe_events().await?,
            repo,
        })
    }

    async fn wait(&mut self, tick: Duration) {
        use tokio::sync::broadcast::error::RecvError;
        let Wake { work, events, repo } = self;
        let event = async {
            loop {
                match events.recv().await {
                    Ok(ev) => {
                        let ours = repo.as_deref().is_none_or(|r| r == ev.repo);
                        if ours && WAKING_KINDS.contains(&ev.kind.as_str()) {
                            return;
                        }
                    }
                    Err(RecvError::Lagged(_)) => return, // missed some: look again
                    Err(RecvError::Closed) => std::future::pending::<()>().await,
                }
            }
        };
        tokio::select! {
            changed = work.changed() => {
                if changed.is_err() {
                    tokio::time::sleep(tick).await; // the state is going away; never spin
                }
            }
            () = event => {}
            () = tokio::time::sleep(tick) => {}
        }
    }
}

pub const REVIEW_RESERVE_SECS: u64 = 600;

/// Reviews offered by `next`: the agent each was offered to, and until when. In memory only: a
/// restart forgets them, which at worst offers a review twice.
pub(crate) type Reviews = Arc<Mutex<HashMap<TaskId, (String, Instant)>>>;

const REVIEW_TODO: &str = "Review it: review_task, run its tests in its workspace and validate, \
                           then post_review. If you approve, merge it.";
const MERGE_TODO: &str = "It is approved: merge it.";
const SYNC_TODO: &str = "Its merge conflicted because main moved: av sync it onto main, resolve \
                         the conflict markers, re-run the check, validate and submit it again.";
const RETURNED_TODO: &str = "A reviewer requested changes: the findings are below. Fix each one, \
                             re-run the check, then av validate and av submit.";

#[derive(Debug)]
pub(crate) enum Choice {
    /// Another agent's task in review; `approved` at its current head (then it only needs a merge).
    Review {
        task: Task,
        approved: bool,
    },
    /// The agent's own open task that a reviewer sent back with requested changes, while its head
    /// is still the one judged: offered to its owner at once (resumed, not claimed). The change
    /// request renewed the owner's lease, so without this the owner would wait out that lease.
    Returned(BacklogItem),
    /// A task whose merge conflicted: its owner syncs it onto main, resolves and resubmits. Offered
    /// to the owner at once, to any other agent once the owner's lease ran out (then claimed).
    Conflicted(BacklogItem),
    /// A handed-off task to claim; the item stands for it (`id` is the task id).
    Handoff(BacklogItem),
    /// An open task whose owner went quiet (its lease ran out): claimed, or resumed by its owner.
    Abandoned(BacklogItem),
    Backlog(BacklogItem),
}

/// What a task offered under its own id is: how `choose` and `act` tell the kinds apart.
#[derive(Clone, Copy)]
enum Kind {
    Handoff,
    Abandoned,
    Conflicted,
}

/// Everything `agent` may be given now, best first (reviews and merges, the agent's own tasks sent
/// back with requested changes and its own conflicted tasks, then handoffs and backlog items in the
/// order of `routing::order_for`), and how many items are queued. `named`: a person picked this one
/// for the agent, so neither its tags nor the time it is kept for another agent hold it back.
async fn choose(
    st: &AppState,
    agent: &str,
    repo: Option<&str>,
    profiles: &[Profile],
    named: Option<Uuid>,
) -> Result<(Vec<Choice>, Vec<BacklogEntry>)> {
    let mut choices = review_choices(st, agent, repo, profiles).await?;

    // The owner's own tasks sent back with requested changes, at once. Only while the head is the
    // one the reviewer judged: once the owner moved it, a session of it is already fixing the task,
    // and a second session under the same name is not handed it too. A session that died mid-fix
    // falls back to the lease (an abandoned task, below).
    let mut returned: HashSet<Uuid> = HashSet::new();
    let mut open = st.pg.list_tasks(repo, Some(TaskStatus::Open), 500).await?;
    open.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then(a.task.id.0.cmp(&b.task.id.0))
    });
    for row in open {
        let task = row.task;
        if task.owner_agent != agent {
            continue;
        }
        if let Some(v) = st.store.latest_verdict_any(task.id).await?
            && v.verdict == Verdict::RequestChanges
            && v.head == task.head_change
        {
            returned.insert(task.id.0);
            let since = v.at.unwrap_or(row.created_at);
            choices.push(Choice::Returned(task_item(
                &task,
                Vec::new(),
                None,
                since,
                0,
            )));
        }
    }

    // Conflicted tasks: the owner keeps its own at once (it has to sync, resolve and resubmit);
    // another agent may take one once the owner's lease ran out, like an abandoned open task.
    let conflicted = st.store.conflicted_tasks(repo, st.lease_secs).await?;
    for c in &conflicted {
        if c.task.owner_agent == agent {
            let needs = task_needs(st, &c.task).await?;
            choices.push(Choice::Conflicted(task_item(
                &c.task, needs, None, c.since, 0,
            )));
        }
    }

    let queued = st
        .store
        .list_backlog(repo, Some(BacklogState::Queued))
        .await?;
    // Tasks waiting for a new agent are candidates under their own ids: every handoff (its
    // window starts at the handoff; the agent that handed it off neither takes nor holds it),
    // and every open task whose owner went quiet (no window: it already waited a whole lease, so
    // whoever fits and asks first gets it, its restarted owner included, but not the reviewer
    // who sent it back with a change request).
    // An item that starts after others is offered once every one of them has merged. An accepted
    // proposal entered the queue when it was accepted: its reserve window starts then, and it
    // ranks as that new among items of its priority.
    let mut items: Vec<BacklogItem> = queued
        .iter()
        .filter(|e| e.waiting_on.is_empty())
        .map(|e| {
            let mut item = e.item.clone();
            if let Some(at) = e.accepted_at {
                item.created_at = at;
            }
            item
        })
        .collect();
    let mut kind: HashMap<Uuid, Kind> = HashMap::new();
    let mut excluded: HashMap<Uuid, String> = HashMap::new();
    for h in st.store.handed_off_tasks(repo).await? {
        // Tags given at the handoff hold. Without them the task keeps its item's tags, unless only
        // the agent that handed it off has those: then any other agent may take it.
        let needs = if h.needs.is_empty() {
            let inherited = task_needs(st, &h.task).await?;
            if others_can(&h.task.owner_agent, &inherited, profiles) {
                inherited
            } else {
                Vec::new()
            }
        } else {
            h.needs.clone()
        };
        kind.insert(h.task.id.0, Kind::Handoff);
        excluded.insert(h.task.id.0, h.task.owner_agent.clone());
        items.push(task_item(
            &h.task,
            needs,
            h.prefer.clone(),
            h.since,
            routing::DEFAULT_RESERVE_SECS,
        ));
    }
    for a in st.store.abandoned_tasks(repo, st.lease_secs).await? {
        if returned.contains(&a.task.id.0) {
            continue; // offered to its owner above, as sent back
        }
        let needs = task_needs(st, &a.task).await?;
        kind.insert(a.task.id.0, Kind::Abandoned);
        // The reviewer whose change request reopened it does not rescue it: the owner's work
        // would then be finished, and reviewed next, by the agent that judged it. Its owner may.
        if let Some(v) = st.store.latest_verdict_any(a.task.id).await?
            && v.verdict == Verdict::RequestChanges
            && v.reviewer != a.task.owner_agent
        {
            excluded.insert(a.task.id.0, v.reviewer);
        }
        items.push(task_item(&a.task, needs, None, a.since, 0));
    }
    // a conflicted task whose owner's lease ran out (the owner's own were offered above)
    let now = Utc::now();
    for c in conflicted {
        if c.task.owner_agent != agent && c.since < now {
            let needs = task_needs(st, &c.task).await?;
            kind.insert(c.task.id.0, Kind::Conflicted);
            items.push(task_item(&c.task, needs, None, c.since, 0));
        }
    }
    if let Some(item) = items.iter_mut().find(|i| Some(i.id) == named) {
        item.needs.clear();
        item.reserve_secs = 0;
    }
    for item in routing::order_for_excluding(agent, &items, profiles, now, &excluded) {
        choices.push(match kind.get(&item.id) {
            Some(Kind::Handoff) => Choice::Handoff(item.clone()),
            Some(Kind::Abandoned) => Choice::Abandoned(item.clone()),
            Some(Kind::Conflicted) => Choice::Conflicted(item.clone()),
            None => Choice::Backlog(item.clone()),
        });
    }
    Ok((choices, queued))
}

/// Tells the orders of the caller's own person from another's; each author is asked about once.
struct Authors<'a> {
    st: &'a AppState,
    own: HashMap<String, Option<bool>>,
}

impl Authors<'_> {
    async fn is_own(&mut self, name: &str) -> Result<Option<bool>> {
        if let Some(own) = self.own.get(name) {
            return Ok(*own);
        }
        let own = self.st.is_own(name).await?;
        self.own.insert(name.to_owned(), own);
        Ok(own)
    }

    /// Whose words `c` gives an agent as its orders, and whether they are all its own person's:
    /// who posted the item, or accepted it, the agent that had the task, and the reviewer who sent
    /// it back. One who is not its person comes first. `None`: the daemon cannot tell.
    async fn of(&mut self, c: &Choice, queued: &[BacklogEntry]) -> Result<Option<(String, bool)>> {
        let posted = |e: &BacklogEntry| e.accepted_by.as_ref().unwrap_or(&e.posted_by).clone();
        let mut names: Vec<String> = Vec::new();
        if let Some(id) = c.task_id().map(TaskId) {
            let st = self.st;
            let task = st.store.get_task(id).await?;
            let taken = Some(BacklogState::Taken);
            let items = st.store.list_backlog(Some(&task.repo), taken).await?;
            names.extend(items.iter().find(|e| e.task_id == Some(id)).map(posted));
            names.push(task.owner_agent);
            if let Some(v) = st.store.latest_verdict_any(id).await?
                && v.verdict == Verdict::RequestChanges
            {
                names.push(v.reviewer);
            }
        } else {
            names.extend(queued.iter().find(|e| e.item.id == c.id()).map(posted));
        }
        for name in &names {
            match self.is_own(name).await? {
                None => return Ok(None),
                Some(false) => return Ok(Some((name.clone(), false))),
                Some(true) => {}
            }
        }
        Ok(names.into_iter().next().map(|name| (name, true)))
    }
}

/// What a dry run would give; a task's title as agents are shown it (`screen::shown_task`).
async fn would(st: &AppState, c: &Choice) -> Result<Value> {
    let (from, item) = match c {
        Choice::Review { task, .. } => {
            let task = margincode_core::screen::shown_task(&*st.store, task.clone()).await?;
            return Ok(
                json!({ "from": "review", "task_id": task.id, "repo": task.repo,
                              "title": task.title }),
            );
        }
        Choice::Returned(i) => ("changes_requested", i),
        Choice::Handoff(i) => ("handoff", i),
        Choice::Abandoned(i) => ("abandoned", i),
        Choice::Conflicted(i) => ("conflicted", i),
        Choice::Backlog(i) => {
            return Ok(
                json!({ "from": "backlog", "backlog_id": i.id, "repo": i.repo,
                              "title": i.title }),
            );
        }
    };
    let task = st.store.get_task(TaskId(item.id)).await?;
    let task = margincode_core::screen::shown_task(&*st.store, task).await?;
    Ok(json!({ "from": from, "task_id": item.id, "repo": item.repo, "title": task.title }))
}

/// An existing task as a candidate for `routing::order_for` (its `id` is the task id).
fn task_item(
    task: &Task,
    needs: Vec<String>,
    prefer: Option<String>,
    since: chrono::DateTime<Utc>,
    reserve_secs: i64,
) -> BacklogItem {
    BacklogItem {
        id: task.id.0,
        repo: task.repo.clone(),
        title: task.title.clone(),
        goal: task.goal.clone(),
        needs,
        prefer,
        priority: 0,
        reserve_secs,
        created_at: since,
        after: Vec::new(),
    }
}

/// The tags a task's agent must have: those of the backlog item it was made from, if any.
async fn task_needs(st: &AppState, task: &Task) -> Result<Vec<String>> {
    Ok(st
        .store
        .list_backlog(Some(&task.repo), Some(BacklogState::Taken))
        .await?
        .into_iter()
        .find(|e| e.task_id == Some(task.id))
        .map(|e| e.item.needs)
        .unwrap_or_default())
}

fn others_can(owner: &str, needs: &[String], profiles: &[Profile]) -> bool {
    profiles
        .iter()
        .any(|p| !p.paused && p.name != owner && p.can_do(needs))
}

/// Whether `agent` can do work that needs `needs`; with no profile, only untagged work.
fn fits(agent: &str, needs: &[String], profiles: &[Profile]) -> bool {
    match profiles.iter().find(|p| p.name == agent) {
        Some(p) => p.can_do(needs),
        None => needs.is_empty(),
    }
}

fn reserved_for_other(st: &AppState, task: TaskId, agent: &str) -> bool {
    let reviews = st.reviews.lock().unwrap_or_else(|e| e.into_inner());
    reviews
        .get(&task)
        .is_some_and(|(who, until)| who != agent && *until > Instant::now())
}

/// Tasks in review that `agent` may review or merge, oldest first: not its own, tags it can do
/// (or tags no other agent can do), not offered to another agent right now.
async fn review_choices(
    st: &AppState,
    agent: &str,
    repo: Option<&str>,
    profiles: &[Profile],
) -> Result<Vec<Choice>> {
    let mut rows = st
        .pg
        .list_tasks(repo, Some(TaskStatus::InReview), 500)
        .await?;
    if routing::is_paused(profiles, agent) {
        rows.clear();
    }
    rows.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then(a.task.id.0.cmp(&b.task.id.0))
    });
    let mut out = Vec::new();
    for row in rows {
        let task = row.task;
        if task.owner_agent == agent || reserved_for_other(st, task.id, agent) {
            continue;
        }
        // An agent reviews work it could have done; but when no agent other than the owner could,
        // any other agent reviews it rather than nobody.
        let needs = task_needs(st, &task).await?;
        if others_can(&task.owner_agent, &needs, profiles) && !fits(agent, &needs, profiles) {
            continue;
        }
        let approved = matches!(
            st.store.latest_verdict(task.id, &task.head_change).await?,
            Some((_, Verdict::Approve))
        );
        // its merge is refused until the task it is built on is merged; when that one is abandoned,
        // the refusal says to send this one back
        if approved
            && let Some(on) = crate::flow::waits_for(st, &task).await?
            && on.status != TaskStatus::Abandoned
        {
            continue;
        }
        out.push(Choice::Review { task, approved });
    }
    Ok(out)
}

/// Offers `task` to `agent` for review: reserves it, unless another agent got it meanwhile.
async fn offer_review(st: &AppState, task: Task, approved: bool, agent: &str) -> Result<Value> {
    {
        let mut reviews = st.reviews.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        reviews.retain(|_, (_, until)| *until > now);
        if reviews.get(&task.id).is_some_and(|(who, _)| who != agent) {
            return Err(AvError::IllegalState("offered to another agent".into()));
        }
        reviews.insert(
            task.id,
            (
                agent.to_owned(),
                now + Duration::from_secs(REVIEW_RESERVE_SECS),
            ),
        );
    }
    let todo = if approved { MERGE_TODO } else { REVIEW_TODO };
    let task = margincode_core::screen::shown_task(&*st.store, task).await?;
    Ok(json!({ "from": "review", "task": task, "approved": approved, "next": todo }))
}

/// The one item that fits the caller, made into its task: a queued backlog item is started (a
/// workspace and a first pack, like `start_task`), a handed-off task that names tags is claimed
/// (the handoff bundle, like `claim_task`). With nothing to give it returns `{"task": null,
/// "queued": N}`: N queued items, none of which the caller may take now. A dry run answers `would`,
/// the one it would give, and `waiting`: that one and those after it, `waiting_total` in all.
async fn next(
    State(st): State<AppState>,
    headers: axum::http::HeaderMap,
    ext: axum::http::Extensions,
    Json(b): Json<NextBody>,
) -> ApiResult<Value> {
    let phase = ext.get::<NextPhase>().cloned();
    let agent = b.agent.trim().to_owned();
    if agent.is_empty() {
        return Err(AvError::Invalid("agent must not be empty".into()).into());
    }
    if b.skip_tasks.len() > MAX_SKIP_TASKS {
        return Err(AvError::Invalid(format!(
            "skip_tasks names {} tasks; at most {MAX_SKIP_TASKS}",
            b.skip_tasks.len()
        ))
        .into());
    }
    let profiles = st.store.list_profiles().await?;
    let mut agent = routing::resolve(&profiles, &agent)
        .map(|p| p.name.clone())
        .unwrap_or(agent);
    st.own_name(&mut agent).await?;
    st.may_act_as(&agent).await?;

    let deadline = Instant::now() + Duration::from_secs(b.wait_secs.unwrap_or(0)).min(st.max_wait);
    let mut wake = if b.dry_run || deadline <= Instant::now() {
        None
    } else {
        Some(Wake::new(&st, b.repo.clone()).await?)
    };
    let own_only = b.own && st.is_own(&agent).await?.is_some();
    let (repo, waits) = (b.repo.as_deref(), wake.is_some());
    let looking = crate::looking::of(&agent, repo, &b.session, waits, own_only);
    loop {
        if let Some(who) = &looking {
            st.saw_looking(who.clone());
        }
        // profiles are read again on each look: one may change while an agent waits
        let profiles = st.store.list_profiles().await?;
        let (mut choices, queued) =
            choose(&st, &agent, b.repo.as_deref(), &profiles, b.item).await?;
        if !b.take.is_empty() {
            choices.retain(|c| b.take.contains(&c.kind()));
        }
        if b.skip_returned {
            choices.retain(|c| !matches!(c, Choice::Returned(_)));
        }
        if !b.skip_tasks.is_empty() {
            choices.retain(|c| c.task_id().is_none_or(|t| !b.skip_tasks.contains(&t)));
        }
        if let Some(item) = b.item {
            choices.retain(|c| c.id() == item);
        }
        let mut authors = Authors {
            st: &st,
            own: HashMap::new(),
        };
        let mut others = 0;
        if own_only {
            let mut own = Vec::new();
            for c in choices {
                match authors.of(&c, &queued).await? {
                    Some((_, true)) => own.push(c),
                    _ => others += 1,
                }
            }
            choices = own;
        }
        let told = |mut v: Value| {
            if b.own {
                v["own_only"] = json!(own_only);
                v["others"] = json!(others);
            }
            v
        };
        let (choices, full) = within_limit(&st, &agent, &profiles, choices).await?;
        let wait = Duration::from_secs(b.overlap_wait_secs);
        let (choices, waits) =
            crate::overlap::order(&st, choices, (!wait.is_zero()).then_some(wait)).await?;
        let nothing = |key: &str| {
            let mut v = told(json!({ key: null, "queued": queued.len() }));
            if let Some((open, max)) = full {
                v["at_capacity"] = json!({ "open": open, "max": max });
            }
            if !waits.is_empty() {
                v["overlapping"] = json!(waits);
            }
            v
        };
        if b.dry_run {
            let mut waiting = Vec::new();
            for c in choices.iter().take(MAX_WAITING) {
                let mut w = would(&st, c).await?;
                if let Some((by, own)) = authors.of(c, &queued).await? {
                    w["by"] = json!(by);
                    w["own"] = json!(own);
                }
                waiting.push(w);
            }
            return Ok(Json(match waiting.first() {
                Some(first) => told(json!({ "would": first, "waiting": waiting,
                                 "waiting_total": choices.len() })),
                None => nothing("would"),
            }));
        }
        let named = crate::task_file::names_owner(&ext, &headers);
        if let Some(v) = act(&st, &agent, &b, choices, named).await? {
            if let Some(who) = &looking {
                st.stopped_looking(who);
            }
            // a claim or a resume named the owner as it handed out the file; a start from the
            // backlog names it now (no previous owner is in a new workspace)
            if named
                && v["from"] == "backlog"
                && let Some(id) = v["task"]["id"]
                    .as_str()
                    .and_then(|t| Uuid::parse_str(t).ok())
            {
                crate::task_file::name_owner(&st, TaskId(id)).await;
            }
            return Ok(Json(v));
        }
        // nothing to give: wait for something, until the deadline, until the call is dropped
        // (an HTTP client that closed the connection) or until its `NextPhase` is stopped
        let now = Instant::now();
        if now >= deadline || phase.as_ref().is_some_and(|p| !p.to(NextPhase::WAITING)) {
            return Ok(Json(nothing("task")));
        }
        let tick = st.wait_tick.min(deadline - now);
        match wake.as_mut() {
            Some(w) => w.wait(tick).await,
            None => tokio::time::sleep(tick).await,
        }
        if phase.as_ref().is_some_and(|p| !p.to(NextPhase::LOOKING)) {
            return Ok(Json(nothing("task")));
        }
    }
}

/// Where a `next` call is, for an in-process caller that may want to stop it (MCP's `start_task`), as a
/// request extension. Only a waiting call can be stopped; one that is looking may be taking work, and goes on.
#[derive(Clone, Default)]
pub(crate) struct NextPhase(std::sync::Arc<std::sync::atomic::AtomicU8>);

impl NextPhase {
    const LOOKING: u8 = 0;
    const WAITING: u8 = 1;
    const STOPPED: u8 = 2;

    /// Looking to waiting or back; false once stopped.
    fn to(&self, phase: u8) -> bool {
        let from = if phase == Self::WAITING {
            Self::LOOKING
        } else {
            Self::WAITING
        };
        self.0.compare_exchange(from, phase, SeqCst, SeqCst).is_ok()
    }

    /// Stops the call: it waits no more, and takes nothing once it waits. True when it was
    /// waiting, so it holds nothing and may be dropped at once; a call that is looking may be
    /// taking work, and goes on with that look.
    pub(crate) fn stop(&self) -> bool {
        self.0.swap(Self::STOPPED, SeqCst) == Self::WAITING
    }
}

use std::sync::atomic::Ordering::SeqCst;

/// An agent CLI that runs subagents is a team and may hold several open tasks, up to its
/// profile's `max_open`. At the limit it gets only what finishes work: reviews and merges of
/// others' tasks, and its own tasks back (sent back, abandoned, conflicted). Returns the choices
/// left and, at the limit, `(open, max)`.
async fn within_limit(
    st: &AppState,
    agent: &str,
    profiles: &[Profile],
    choices: Vec<Choice>,
) -> Result<(Vec<Choice>, Option<(i64, i32)>)> {
    let Some(max) = profiles
        .iter()
        .find(|p| p.name == agent)
        .and_then(|p| p.max_open)
    else {
        return Ok((choices, None));
    };
    let open = st.store.count_open_tasks(agent).await?;
    if open < i64::from(max) {
        return Ok((choices, None));
    }
    let mut kept = Vec::new();
    for c in choices {
        let keep = match &c {
            // only ever the agent's own
            Choice::Review { .. } | Choice::Returned(_) => true,
            Choice::Abandoned(item) | Choice::Conflicted(item) => {
                st.store.get_task(TaskId(item.id)).await?.owner_agent == agent
            }
            Choice::Handoff(_) | Choice::Backlog(_) => false,
        };
        if keep {
            kept.push(c);
        }
    }
    Ok((kept, Some((open, max))))
}

/// Acts on the first choice that works: offers a review, claims or resumes a task, or starts a
/// backlog item. A choice that cannot be acted on is skipped and the next one tried, so one bad
/// item (a repo that is gone) cannot block the rest; the first error is returned only when
/// nothing else worked. `None`: there was nothing to act on.
async fn act(
    st: &AppState,
    agent: &str,
    b: &NextBody,
    choices: Vec<Choice>,
    named: bool,
) -> Result<Option<Value>> {
    let mut first_err: Option<AvError> = None;
    for choice in choices {
        let made = match choice {
            Choice::Review { task, approved } => offer_review(st, task, approved, agent).await,
            Choice::Returned(item) => resume_as(
                st,
                TaskId(item.id),
                agent,
                b.budget,
                b.family,
                named,
                b.remote_checkout,
            )
            .await
            .map(|mut v| {
                v["from"] = json!("changes_requested");
                v["next"] = json!(RETURNED_TODO);
                v
            }),
            Choice::Handoff(item) => claim_as(
                st,
                TaskId(item.id),
                agent,
                b.budget,
                b.family,
                named,
                b.remote_checkout,
            )
            .await
            .map(|mut v| {
                v["from"] = json!("handoff");
                v
            }),
            Choice::Abandoned(item) => {
                let id = TaskId(item.id);
                let own = st.store.get_task(id).await?.owner_agent == agent;
                let taken = if own {
                    resume_as(st, id, agent, b.budget, b.family, named, b.remote_checkout).await
                } else {
                    claim_as(st, id, agent, b.budget, b.family, named, b.remote_checkout).await
                };
                taken.map(|mut v| {
                    v["from"] = json!("abandoned");
                    v
                })
            }
            Choice::Conflicted(item) => {
                let id = TaskId(item.id);
                let own = st.store.get_task(id).await?.owner_agent == agent;
                let taken = if own {
                    resume_as(st, id, agent, b.budget, b.family, named, b.remote_checkout).await
                } else {
                    claim_as(st, id, agent, b.budget, b.family, named, b.remote_checkout).await
                };
                taken.map(|mut v| {
                    v["from"] = json!("conflicted");
                    v["next"] = json!(SYNC_TODO);
                    v
                })
            }
            Choice::Backlog(item) => start_from_backlog(st, &item, agent, b).await,
        };
        match made {
            Ok(v) => return Ok(Some(v)),
            // someone else got there first
            Err(AvError::IllegalState(_)) => {}
            // the disk is below the floor: no other backlog item would start either
            Err(e @ AvError::InsufficientStorage(_)) => return Err(e),
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

/// Takes `item` for `agent` and starts its task. Waits for a start turn first, like `start_task`,
/// and makes the task on a task of its own, so a client that leaves cannot stop it half done.
async fn start_from_backlog(
    st: &AppState,
    item: &BacklogItem,
    agent: &str,
    b: &NextBody,
) -> Result<Value> {
    // an item posted before these checks (a key, a goal all private) would be refused at every
    // start and offered again each time: it is dropped for good, and its text goes nowhere new.
    // Checked as `create_task` will see it: `<private>` spans gone.
    let refused = private::required("this backlog item's goal", &item.goal).and_then(|goal| {
        st.pg.refuse_secret(
            "this backlog item's title or goal",
            margincode_core::secretscan::first_secret([&*private::strip(&item.title), &*goal]),
        )
    });
    if let Err(AvError::Invalid(why)) = refused {
        if let Err(e @ AvError::Store(_)) = st.store.drop_backlog(item.id).await {
            return Err(e);
        }
        st.work_changed();
        tracing::warn!(backlog_id = %item.id, "dropped a backlog item that cannot be started");
        return Err(AvError::Invalid(format!(
            "{why} Backlog item {} was dropped: it cannot be started.",
            item.id
        )));
    }
    let turn = st
        .starts
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| AvError::Store(format!("start queue closed: {e}")))?;
    if !st.store.take_backlog(item.id, agent).await? {
        return Err(AvError::IllegalState("the item was taken".into()));
    }
    let task = {
        let st = st.clone();
        let (item, agent, session) = (item.clone(), agent.to_owned(), b.session.clone());
        tokio::spawn(async move {
            let _turn = turn;
            let made = create_started(
                &st,
                item.repo,
                item.title,
                item.goal,
                agent,
                session,
                PackMode::Full,
            )
            .await;
            match made {
                Ok(task) => {
                    st.store.link_backlog_task(item.id, task.id).await?;
                    Ok(task)
                }
                Err(e) => {
                    // no task exists, so the item can be offered again
                    let _ = st.store.untake_backlog(item.id).await;
                    Err(e)
                }
            }
        })
        .await
        .map_err(|e| AvError::Store(format!("task start stopped: {e}")))??
    };
    crate::api::pause_before_pack(st).await;
    let req = first_pack_request(task.id, b.budget, b.session.clone(), b.remote_checkout);
    let (task, pack) = pack_for_task(st, task.id, req).await?;
    let task = margincode_core::screen::shown_task(&*st.store, task).await?;
    Ok(json!({ "task": task, "pack": pack, "from": "backlog", "backlog_id": item.id }))
}
