//! Extension points for code built on the daemon, which starts through `run_with` (`serve.rs`): its `customize`
//! step gets the built `AppState`, adds the points below and returns it with its extra routes. The daemon alone uses
//! none of them (`AllowAll`, `NoCaller`, `NoCheckpointHook`, `NoMemoryHook`, `NoUsage`, no extensions).
//!
//! Points: `router_with` (routes), `with_extension` (typed services), `subscribe_events` (with
//! `events_after` and `last_event_id` to catch up after a lag or a restart), `MergeGuard`,
//! `CallerResolver` (who sent a request, told to the guard's `check_as`, the name its agent goes by, and which names are people's),
//! `with_mcp_tools`, `UsageSink`, `CheckpointHook`, `MemoryHook`, `put_profile`, `put_back` (a person takes a task from its agent), the constitution's reads (`constitution`,
//! `constitution_history`) and the unguarded rule writes (`amend_constitution`, `amend_shared_constitution`,
//! `add_convention`, `remove_convention`), and `migrate_extension` then `pool` for the
//! extension's own tables. `AppState::shutdown` turns `true` when the daemon stops, for `customize`'s background tasks.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use margincode_core::routing::{BacklogEntry, Profile};
use margincode_core::{AvEvent, Convention, IntentStore, Record, RepoSettings, Task, Verdict};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Clone, Default)]
pub(crate) struct Extensions(Arc<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>);

impl Extensions {
    pub(crate) fn insert<T: Send + Sync + 'static>(&mut self, value: Arc<T>) {
        Arc::make_mut(&mut self.0).insert(TypeId::of::<T>(), value);
    }

    pub(crate) fn get<T: Send + Sync + 'static>(&self) -> Option<Arc<T>> {
        self.0.get(&TypeId::of::<T>())?.clone().downcast().ok()
    }
}

/// What a `MergeGuard` is asked about. The lifecycle rules (tests at head, a reviewer other than
/// the owner, an approval at head) were already checked when it is asked, except as `Review`
/// says.
#[derive(Debug, Clone, Copy)]
pub enum Guarded<'a> {
    /// `reviewer` approves `task` at its head.
    Approve { task: &'a Task, reviewer: &'a str },
    /// `reviewer` gives `task` a `verdict` (an approval or a change request). Asked for every
    /// verdict once the task is known to be in review and the reviewer is not its owner, before an
    /// approval's own checks (tests at head, the repo's checks) and before anything is written, so
    /// a refusal leaves the task in review with no verdict and no `review` records. An approval
    /// that passes is then asked as `Approve` too, so a guard that knows only `Approve` keeps
    /// working.
    Review {
        task: &'a Task,
        reviewer: &'a str,
        verdict: Verdict,
    },
    /// `agent` merges the approved `task` into main, or takes its merge out again (`undo`,
    /// `revert`; `task` is then `merged`). Asked before main moves, so a refusal leaves it as it
    /// was.
    Merge { task: &'a Task, agent: &'a str },
    /// The owner submits `task` for review; `changed_paths` are the files its workspace changes
    /// against its base. Asked after the "nothing to submit" and conflict-marker checks and before
    /// anything is written, so a refusal leaves the task open and adds no records. Asked the same
    /// way, with the head's changed paths, before a reviewer's approval of a head that moved
    /// since the latest submit; a refusal then refuses that approval. Not asked for an approval
    /// `av` carries: a carry keeps the approved set of changed files.
    Submit {
        task: &'a Task,
        changed_paths: &'a [String],
    },
    /// `by` accepts the proposed backlog `item` (`POST /v1/backlog/{id}/accept`): it would become
    /// queued, and `next` may then offer it. `item.posted_by` is who proposed it. Asked once the
    /// item is known to be proposed and before anything is written, so a refusal leaves it
    /// proposed.
    AcceptBacklog { item: &'a BacklogEntry, by: &'a str },
    /// `by` would change what other tasks' agents are shown of `repo`'s records
    /// (`MemoryAction`). `dream` is the run the write comes from, when it comes from one. Asked
    /// once the daemon's own rules allow the write and before anything is written, so a refusal
    /// leaves the records and verdicts as they were.
    MemoryWrite {
        repo: &'a str,
        action: MemoryAction<'a>,
        by: &'a str,
        dream: Option<Uuid>,
    },
    /// A caller would change `repo`'s backup or move its trunk from a remote (`BackupAction`).
    /// The routes carry no actor, so a guard that wants one refuses them and offers its own. Asked
    /// after the daemon's own checks (a remote that runs a program, a bad branch) and before
    /// anything is written or any git runs, so a refusal leaves the backup and trunk as they were.
    /// Not asked for the daemon's own pushes (after a merge, an undo, a revert or an advance; a
    /// retry; `AV_BACKUP_REMOTES` at start-up) nor for the advance a target with `advance` set
    /// makes before each of those.
    Backup {
        repo: &'a str,
        action: BackupAction<'a>,
    },
    /// A caller would act as `agent`: start a task under that name (`POST /v1/tasks`), claim a
    /// task (`POST /v1/tasks/{id}/claim`), take work with `next` (`POST /v1/backlog/next`, dry
    /// runs too, after alias resolution), open an MCP session (`initialize`: `X-Av-Agent`, else
    /// `clientInfo.name`, after alias resolution), write under that name on a task (a record, an
    /// inline one of a submit too, a validation, a question, a handoff, an abandon), send a
    /// checkout's changes to a task of that name (`POST /v1/tasks/{id}/checkpoint?base=`), write in a
    /// repository's memory (`POST /v1/repos/{name}/records`), start a dream under it
    /// (`POST /v1/repos/{repo}/dreams`) or propose verdicts in a run that name started
    /// (`POST /v1/dreams/{id}/verdicts`). `agent` is the name the caller's agent was given
    /// (`CallerResolver::agent_name`). Asked before anything is written; a refusal
    /// is HTTP 422, and an MCP session is then not opened.
    ActAs { agent: &'a str },
    /// A caller would write the routing profile of `agent` (`ProfileAction`), the name in the
    /// path, trimmed. A profile decides which work `next` offers that name and which other
    /// names it answers to. Asked after the daemon's own checks (a managed profile is `409`, a
    /// profile to remove that is not there `404`) and before anything is written, so a refusal
    /// leaves the profile and its ask level as they were. `AppState::put_profile` and
    /// `set_ask_level` do not ask.
    ProfileWrite {
        agent: &'a str,
        action: ProfileAction<'a>,
    },
    /// A caller would change `repo`'s settings (`PUT /v1/repos/{name}/settings`): `current` is
    /// what is stored and `proposed` what the request would store, so the fields that differ
    /// are the change (none may). The route carries no actor. Asked before anything is written.
    SettingsWrite {
        repo: &'a str,
        current: &'a RepoSettings,
        proposed: &'a RepoSettings,
    },
    /// `by` (as the request names them) would release `record`, which the write screen held
    /// (`POST /v1/records/{id}/release`): other agents would then be shown it. Asked once the
    /// record is known to be held and before anything is written, so a refusal leaves it held.
    ReleaseHeld { record: &'a Record, by: &'a str },
    /// A caller would read `repo`'s records the write screen or a dream's `suspect` verdict held,
    /// or that a `suspect` names (`HeldRead`): the routes are for a person, and carry no actor.
    /// Asked once the repository is known to exist and before any record is read, whether or not
    /// it holds any; the export is asked before its first line is sent, so a refusal is an
    /// ordinary answer, never a stream cut short. A refusal reads nothing.
    ReadHeld { repo: &'a str, what: HeldRead },
    /// `by` (as the request names them) would hold `record` for a person by hand
    /// (`POST /v1/records/{id}/hold`): no other agent would be shown it until it is released.
    /// Asked once the record is known and before anything is written, so a refusal leaves it as
    /// it was.
    HoldRecord { record: &'a Record, by: &'a str },
    /// `by` (as the request names them) would remove `record` for good
    /// (`POST /v1/records/{id}/remove`): its text goes from every table and nothing brings it
    /// back. Asked once the record is known and before anything is read out or written, for a
    /// dry run too, whose answer shows the record's text, held or not.
    RemoveRecord { record: &'a Record, by: &'a str },
    /// A caller would list `repo`'s agent sessions (`GET /v1/repos/{name}/sessions`): which
    /// agent tool and model ran each, what outside content its hooks reported and how many
    /// records the pre-read hook showed it. The route carries no actor. Asked once the
    /// repository is known to exist and before any row is read; a refusal reads nothing.
    ReadSessions { repo: &'a str },
    /// `by` (as the request names them) would read an export's `records` records back into
    /// `repo` (`POST /v1/repos/{name}/import/records`): their text, who wrote them, what
    /// supersedes what and which verdicts are in effect are then the file's word, held records
    /// among them. Asked once the file is known to be a whole export and the repository to exist,
    /// for a dry run too, and before anything is written.
    ImportRecords {
        repo: &'a str,
        by: &'a str,
        records: usize,
    },
}

/// What `Guarded::ReadHeld` would read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldRead {
    /// `GET /v1/repos/{name}/export`: every record of the repository, held ones marked `held`.
    Export,
    /// `GET /v1/repos/{name}/export?held=false`: the records not held now, with a held task's
    /// title and goal as `screen::HELD_TEXT`; held records' words are not in it (but for a
    /// verdict's evidence quoting one, `docs/record-format.md`).
    ExportWithoutHeld,
    /// `GET /v1/repos/{name}/held`: the held records alone, with why each is held, and the
    /// `suspect` verdicts that hold nothing, with their records' summaries (`suspected`).
    List,
}

/// What `Guarded::ProfileWrite` would do.
#[derive(Debug, Clone, Copy)]
pub enum ProfileAction<'a> {
    /// `PUT /v1/agents/{name}`: `profile` as it would be stored, in place of `current`
    /// (`None`: there is no such profile yet). The request's `ask_level` is not shown.
    Put {
        profile: &'a Profile,
        current: Option<&'a Profile>,
    },
    /// `DELETE /v1/agents/{name}`: `current` removed; with `force`, also when that name still
    /// owns unfinished tasks.
    Delete { current: &'a Profile, force: bool },
}

/// What `Guarded::Backup` would do. A `remote` is shown without the user and password a URL may
/// carry.
#[derive(Debug, Clone, Copy)]
pub enum BackupAction<'a> {
    /// `POST /v1/repos/{name}/backup`: the target set, then pushed to; `remote` `None` removes
    /// the backup. `branch` `None` is the trunk's own name; with `advance`, every push first
    /// advances trunk from the remote's `main`.
    SetTarget {
        remote: Option<&'a str>,
        branch: Option<&'a str>,
        advance: bool,
    },
    /// `POST /v1/repos/{name}/backup/push`: a push now, after an advance when the target has
    /// `advance` set.
    Push,
    /// `POST /v1/repos/{name}/trunk/advance`: trunk fast-forwarded to `branch` of `remote` when
    /// that descends from it.
    Advance { remote: &'a str, branch: &'a str },
    /// `POST /v1/repos/{name}/trunk/bundle`: trunk fast-forwarded to the commits a checkout on
    /// another machine sent, when they descend from it. Only a repository that was itself sent.
    Sent { branch: &'a str },
}

/// A write to a repository's shared memory, as `Guarded::MemoryWrite` names it.
#[derive(Debug, Clone, Copy)]
pub enum MemoryAction<'a> {
    /// A new record would supersede `record`, which packs then no longer show. `by` is the new
    /// record's author. `answer`: the new record is a person's answer, written by
    /// `POST /v1/questions/{id}/answer`, to the question `record` or, correcting it, in place of
    /// the earlier answer `record`. An agent withdrawing its own question is `answer: false`
    /// with `record` the question.
    Supersede { record: &'a Record, answer: bool },
    /// The one review of a proposed verdict (`verdict` is its id, `kind` what it says of
    /// `record`: `confirmed`, `disputed`, `duplicate`, `outdated`, `promote`, `conflict` or
    /// `suspect`; the last three are reviewed by name only, never with `dream`; an agreeing
    /// review of a `suspect` holds its record for a person). With `agree` it takes effect in
    /// packs; without, it never does. `by` is the reviewer, `author` the agent name the verdict
    /// was proposed under (its run's agent), so a guard that knows whose each name is can tell a
    /// second look from the proposer's own.
    VerdictReview {
        verdict: Uuid,
        kind: &'a str,
        record: &'a Record,
        agree: bool,
        author: &'a str,
    },
    /// `by` would take back `verdict` (`kind` as for `VerdictReview`), which packs then show
    /// `record` without: `POST /v1/verdicts/{id}/retract`, or, with `dream` the run being
    /// undone, one of the verdicts `POST /v1/dreams/{id}/undo` takes back (asked for each, after
    /// that run's `DreamEnd`, before any is written). `author` is the name it was proposed
    /// under and `state` what it is now: `proposed`, `effective`, `rejected` or `lapsed`.
    /// `reviewer` is who gave its review, if it has one, and `review_dream` the verify run that
    /// review came from (`None` with a `reviewer`: a review by name, a person's or an agent's).
    /// Not asked when the daemon takes a dispute back because the code it rests on changed.
    VerdictRetract {
        verdict: Uuid,
        kind: &'a str,
        record: &'a Record,
        author: &'a str,
        state: &'a str,
        reviewer: Option<&'a str>,
        review_dream: Option<Uuid>,
    },
    /// The run `dream` (always set), started under `agent` in `mode` (`review` or `verify`),
    /// would end with `status`: `done` or `failed` (`POST /v1/dreams/{id}/finish`, which carries
    /// no name, so `by` is `agent`), or `undone` (`POST /v1/dreams/{id}/undo`, `by` the name
    /// the request gave). Asked before anything is written.
    DreamEnd {
        agent: &'a str,
        mode: &'a str,
        status: &'a str,
    },
    /// A rule agents are held to would change: an article of `repo`'s own constitution (`POST`,
    /// `PUT`, `DELETE /v1/repos/{name}/constitution/articles…`), or a required convention
    /// (`POST /v1/repos/{name}/conventions` with `required`, `DELETE` of a required one).
    /// Ordinary conventions are not asked about. `by` is the name the request gave (for a
    /// convention, empty when it gave none: `by` in the body, `?by=` on the `DELETE`). Asked after
    /// the daemon's own checks and before anything is written. The `AppState` methods that write
    /// rules for an extension do not ask.
    Rule {
        kind: RuleKind,
        change: RuleChange<'a>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// An article of the repository's own constitution (`art:N`).
    Article,
    /// A required convention.
    RequiredConvention,
}

/// What `MemoryAction::Rule` would do.
#[derive(Debug, Clone, Copy)]
pub enum RuleChange<'a> {
    /// A new rule as it would read. For an article, `number` is the one it would get (unless
    /// another amendment comes first), `title` is set and `scope_glob` is `**`; for a required
    /// convention `number` and `title` are `None`.
    Add {
        number: Option<i32>,
        title: Option<&'a str>,
        text: &'a str,
        scope_glob: &'a str,
        check: Option<&'a str>,
    },
    /// Article `number` as it would read after the amendment (articles only).
    Amend {
        number: i32,
        title: &'a str,
        text: &'a str,
        check: Option<&'a str>,
    },
    /// Article `number` repealed, or a required convention (`number` is `None`) removed;
    /// `convention` is the row in force now.
    Remove {
        number: Option<i32>,
        convention: &'a Convention,
    },
}

/// Asked before a submit, a review verdict, an approval, a merge, the acceptance of a proposed
/// backlog item, a write to shared memory (a supersede, a verdict's review or retraction, the
/// end of a dream, a change to an article or a required convention), a caller's change to the
/// backup or advance of trunk (`Guarded::Backup`), an agent name a caller takes
/// (`Guarded::ActAs`), a write to an agent's profile (`Guarded::ProfileWrite`), a change to a
/// repository's settings (`Guarded::SettingsWrite`), the release of a held record
/// (`Guarded::ReleaseHeld`), a hold by hand (`Guarded::HoldRecord`), a removal for good
/// (`Guarded::RemoveRecord`) and a read that shows held records (`Guarded::ReadHeld`). The daemon
/// asks `check_as`, which is told the request's caller and by default asks `check`. `Err(reason)`
/// refuses the request with HTTP 422 and the reason; the task (or item, record or verdict) stays
/// as it was. A review verdict asks `Review` first and, for an approval, `Approve`
/// after it.
#[async_trait]
pub trait MergeGuard: Send + Sync {
    async fn check(&self, action: Guarded<'_>) -> Result<(), String>;

    /// What the daemon asks: `check` plus the request's caller, as the `CallerResolver` found it
    /// (`None`: none was found, or the action comes from no request). The default asks `check`.
    async fn check_as(&self, action: Guarded<'_>, caller: Option<&Caller>) -> Result<(), String> {
        let _ = caller;
        self.check(action).await
    }
}

/// Who sent a request, beyond the shared `AV_TOKEN`, as an extension's `CallerResolver` names
/// it. The daemon only hands it on: to `MergeGuard::check_as`, and to `current_caller`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Caller {
    /// The extension's own namespace for `id` (a persona, a member, a runner).
    pub kind: String,
    pub id: String,
}

impl Caller {
    pub fn new(kind: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
        }
    }
}

/// Finds the caller of every request behind the token (`/v1`, `/mcp` and an extension's routes)
/// from its headers, once the token check passed. `Ok(None)`: no caller beyond the token.
/// `Err(reason)` refuses the request with HTTP 401 and the reason, before its handler runs.
#[async_trait]
pub trait CallerResolver: Send + Sync {
    async fn resolve(&self, headers: &axum::http::HeaderMap) -> Result<Option<Caller>, String>;

    /// The name an agent of `caller` goes by here when its request calls it `name`: the same, or
    /// another when two callers' agents would otherwise share one (every `av` that is given no name
    /// calls itself `agent`). Asked, for a request with a caller, wherever the request names
    /// its own agent, before the guard is (`Guarded::ActAs`) and before anything is written; the
    /// answer is the name that is stored. Asked again with a name it gave, it must answer the
    /// same one: an MCP tool's call passes here a second time. `GET /v1/agents` lists `name` to
    /// `caller` as an alias of the one it was given. `Err(reason)` is HTTP 422.
    async fn agent_name(&self, caller: &Caller, name: &str) -> Result<String, String> {
        let _ = caller;
        Ok(name.to_owned())
    }

    /// Who is stored as the author of an instruction (a posted or accepted backlog item, a review)
    /// that a request of `caller` (`None`: none was found) says is `name`'s, after `agent_name`: the
    /// same, or the person behind the request when the name could be another's. What `is_own` answers
    /// rests on it. `Err(reason)` is HTTP 422.
    async fn author(&self, caller: Option<&Caller>, name: &str) -> Result<String, String> {
        let _ = caller;
        Ok(name.to_owned())
    }

    /// Whether `name`, a stored author, is the person behind `caller` or an agent of theirs: an
    /// agent that works with nobody at the keyboard asks for its own person's work only (`own` of
    /// `POST /v1/backlog/next`). `None`, the default: it is not known who the people are.
    async fn is_own(&self, caller: &Caller, name: &str) -> Result<Option<bool>, String> {
        let _ = (caller, name);
        Ok(None)
    }

    /// Whether `name`, who answered an agent's question, is a person: `Some(false)` never gets the
    /// mark `a person's answer`; `Some(true)` keeps it though records or tasks carry the name, which
    /// otherwise tell an agent's. The name of a profile stays an agent's, and so does an answer over
    /// MCP or from an import. `None`, the default: not known, so what the store has seen decides. Say
    /// `Some(false)` when you can not look: a mark too few is safe, one too many is not.
    async fn is_person(&self, name: &str) -> Option<bool> {
        let _ = name;
        None
    }

    /// Whether `caller`'s agent works on another computer than the daemon's, where the path of a
    /// task's workspace means nothing. The MCP tools then name the agent's own checkout as with
    /// `checkout: true`, and say how to make it (`av remote clone`). The default is `false`.
    fn works_elsewhere(&self, caller: &Caller) -> bool {
        let _ = caller;
        false
    }
}

/// What the store asks about a name, answered by the extension.
pub(crate) struct PeopleOf(pub(crate) Arc<dyn CallerResolver>);

#[async_trait]
impl margincode_core::People for PeopleOf {
    async fn is_person(&self, name: &str) -> Option<bool> {
        self.0.is_person(name).await
    }
}

pub struct NoCaller;

#[async_trait]
impl CallerResolver for NoCaller {
    async fn resolve(&self, _: &axum::http::HeaderMap) -> Result<Option<Caller>, String> {
        Ok(None)
    }
}

tokio::task_local! {
    // A task-local rather than a parameter: the guard is asked deep in helpers, and an MCP tool
    // is an in-process request that carries no headers of its own.
    pub(crate) static CALLER: Option<Caller>;
}

/// The caller of the request being served, for an extension's routes and MCP tools; `None`
/// outside a request, or with no caller beyond the token.
pub fn current_caller() -> Option<Caller> {
    CALLER.try_with(Clone::clone).ok().flatten()
}

pub struct AllowAll;

#[async_trait]
impl MergeGuard for AllowAll {
    async fn check(&self, _: Guarded<'_>) -> Result<(), String> {
        Ok(())
    }
}

/// Asked after a checkpoint snapshotted and indexed a task's workspace (`POST
/// /v1/tasks/{id}/checkpoint`, a remote checkout's patch too; not the snapshots `validate`,
/// `submit` and `merge` take, whose answers are their own). What it returns is added to the
/// answer beside `head_change`, `changed` and `warnings`: an object whose keys are added where the
/// daemon's are not (the daemon's win). A `notices` field, a list of strings, is for the agent and
/// follows the daemon's own notices (`live.rs`: another task changing the same function):
/// the MCP `checkpoint` tool answers with the whole object, and the Claude Code `post-edit` hook
/// prints `notices` as `additionalContext`, so an extension can warn an agent right after an
/// edit. `Err(reason)` is logged and the answer is
/// as it was; the checkpoint itself is done by then and never fails on the hook.
#[async_trait]
pub trait CheckpointHook: Send + Sync {
    /// `task` as it was before the checkpoint (its `head_change` is the old head), `head` the
    /// new head, `changed` the paths the workspace changes against the task's base, sorted.
    async fn after_checkpoint(
        &self,
        task: &Task,
        head: &margincode_core::ChangeId,
        changed: &[String],
    ) -> Result<Value, String>;
}

pub struct NoCheckpointHook;

#[async_trait]
impl CheckpointHook for NoCheckpointHook {
    async fn after_checkpoint(
        &self,
        _: &Task,
        _: &margincode_core::ChangeId,
        _: &[String],
    ) -> Result<Value, String> {
        Ok(Value::Object(Default::default()))
    }
}

/// Asked when an agent's session that works on no task reads `repo`'s memory (`GET
/// /v1/repos/{name}/context` with a `session`: the session-start hook, the MCP tool
/// `get_context`). What it answers is put below the pack, over its budget, and the agent reads it as
/// av's own words, not as a note: so it is the extension's fixed text, with at most counts and
/// names it has screened itself, never words that an agent, a record or a repository wrote.
///
/// One paragraph of at most `BESIDE_MEMORY_MAX` characters; a longer answer, or one that takes over
/// `BESIDE_MEMORY_WAIT`, is left out.
#[async_trait]
pub trait MemoryHook: Send + Sync {
    async fn beside_memory(&self, repo: &str) -> Option<String>;
}

pub const BESIDE_MEMORY_MAX: usize = 800;
pub const BESIDE_MEMORY_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

pub(crate) async fn beside_memory(hook: &dyn MemoryHook, repo: &str) -> Option<String> {
    let Ok(more) = tokio::time::timeout(BESIDE_MEMORY_WAIT, hook.beside_memory(repo)).await else {
        tracing::warn!(%repo, "the memory hook took too long; its line is left out");
        return None;
    };
    let more = more?.split_whitespace().collect::<Vec<_>>().join(" ");
    if more.chars().count() > BESIDE_MEMORY_MAX {
        tracing::warn!(%repo, "the memory hook's line is too long; it is left out");
        return None;
    }
    (!more.is_empty()).then_some(more)
}

pub struct NoMemoryHook;

#[async_trait]
impl MemoryHook for NoMemoryHook {
    async fn beside_memory(&self, _: &str) -> Option<String> {
        None
    }
}

/// `answer` plus the hook's keys that it lacks, and the hook's `notices` after its own; a hook
/// that fails or answers a non-object adds nothing.
pub(crate) async fn with_hook(
    hook: &dyn CheckpointHook,
    task: &Task,
    head: &margincode_core::ChangeId,
    changed: &[String],
    mut answer: Value,
) -> Value {
    match hook.after_checkpoint(task, head, changed).await {
        Ok(Value::Object(extra)) => {
            if let Some(a) = answer.as_object_mut() {
                for (k, v) in extra {
                    match (a.get_mut(&k), v) {
                        (Some(Value::Array(ours)), Value::Array(more)) if k == "notices" => {
                            ours.extend(more);
                        }
                        (Some(_), _) => {}
                        (None, v) => {
                            a.insert(k, v);
                        }
                    }
                }
            }
        }
        Ok(other) => tracing::warn!(
            task = %task.id,
            kind = other.to_string().chars().take(40).collect::<String>(),
            "checkpoint hook answered something other than an object; ignored"
        ),
        Err(e) => tracing::warn!(task = %task.id, error = %e, "checkpoint hook failed; ignored"),
    }
    answer
}

#[async_trait]
pub trait ToolHandler: Send + Sync {
    /// `agent` is the calling session's agent name, `args` the arguments, already checked against
    /// the tool's `input_schema`. `Err(text)` is a tool error (`isError`), as for Community tools.
    async fn call(&self, agent: &str, args: Value) -> Result<String, String>;
}

/// The MCP tool annotations `tools/list` gives a tool, for clients and directories (a model is
/// not sent them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolAnnotations {
    /// It changes nothing in the daemon's state.
    pub read_only: bool,
    /// It may delete or overwrite something that cannot be got back. Not listed for a read-only
    /// tool, where MCP gives it no meaning.
    pub destructive: bool,
    /// A second call with the same arguments has no further effect. Not listed for a read-only
    /// tool either.
    pub idempotent: bool,
    /// It may reach something outside the daemon.
    pub open_world: bool,
}

impl ToolAnnotations {
    pub const READ_ONLY: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: false,
        open_world: false,
    };

    pub(crate) fn json(&self, title: &str) -> Value {
        let mut hints = serde_json::json!({"title": title, "readOnlyHint": self.read_only,
                                           "openWorldHint": self.open_world});
        if !self.read_only {
            hints["destructiveHint"] = Value::Bool(self.destructive);
            hints["idempotentHint"] = Value::Bool(self.idempotent);
        }
        hints
    }
}

/// An MCP tool an extension adds (`AppState::with_mcp_tools`). It is listed by `tools/list` after
/// the Community tools. A name a Community tool, or an earlier extension tool, already has is
/// refused when the tool is registered, so `tools/call` can search either list first.
#[derive(Clone)]
pub struct ExtTool {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) input_schema: Value,
    pub(crate) handler: Arc<dyn ToolHandler>,
    title: Option<String>,
    annotations: Option<ToolAnnotations>,
}

impl ExtTool {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: Value,
        handler: Arc<dyn ToolHandler>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema,
            handler,
            title: None,
            annotations: None,
        }
    }

    /// The name a client shows; without one it shows the tool's name.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Without them the tool is listed as not read-only, the other hints left to the MCP defaults.
    pub fn with_annotations(mut self, annotations: ToolAnnotations) -> Self {
        self.annotations = Some(annotations);
        self
    }

    pub(crate) fn definition(&self) -> Value {
        let title = self.title.as_deref().unwrap_or(&self.name);
        let annotations = match &self.annotations {
            Some(a) => a.json(title),
            None => serde_json::json!({"title": title, "readOnlyHint": false}),
        };
        serde_json::json!({"name": self.name, "title": title, "description": self.description,
                           "inputSchema": self.input_schema, "annotations": annotations})
    }
}

/// What an agent reports with `POST /v1/agents/{name}/usage`: one call's usage. Every field but
/// `agent` is optional in the body (a missing count is 0).
#[derive(Debug, Clone, Serialize)]
pub struct UsageReport {
    pub agent: String,
    pub task_id: Option<String>,
    pub session: Option<String>,
    pub model: Option<String>,
    /// The provider's id of the call (`message.id`), so a sink can tell a retried report from a
    /// second call. `None` when the client has none.
    pub call_id: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    /// Tokens written to the prompt cache (Anthropic's `cache_creation_input_tokens`).
    pub cache_write_tokens: u64,
    /// What the agent's CLI says the call cost, if it does.
    pub cost_usd: Option<f64>,
}

/// Told about every usage report. `Err(reason)` refuses it with HTTP 422 and the reason.
#[async_trait]
pub trait UsageSink: Send + Sync {
    async fn report(&self, report: UsageReport) -> Result<(), String>;
}

pub struct NoUsage;

#[async_trait]
impl UsageSink for NoUsage {
    async fn report(&self, _: UsageReport) -> Result<(), String> {
        Ok(())
    }
}

/// How many events a slow subscriber may fall behind before it misses some
/// (`RecvError::Lagged`).
const FEED_CAPACITY: usize = 1024;
/// How often the feed reads new events. Same as the `/v1/events` long poll.
const FEED_POLL: std::time::Duration = std::time::Duration::from_millis(200);
const FEED_BATCH: usize = 500;

/// The event feed in process: one reader of the events table for all subscribers, started by
/// the first subscriber and stopped when the last one is gone.
#[derive(Clone, Default)]
pub(crate) struct EventFeed(Arc<Mutex<Option<broadcast::Sender<AvEvent>>>>);

impl EventFeed {
    /// Every event committed after this call, of every repo, oldest first.
    pub(crate) async fn subscribe(
        &self,
        store: Arc<dyn IntentStore>,
    ) -> margincode_core::Result<broadcast::Receiver<AvEvent>> {
        // read before taking the lock: a feed started now begins after this id
        let since = store.last_event_id(None).await?;
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = slot.as_ref() {
            return Ok(tx.subscribe());
        }
        let (tx, rx) = broadcast::channel(FEED_CAPACITY);
        *slot = Some(tx.clone());
        tokio::spawn(feed(self.0.clone(), tx, store, since));
        Ok(rx)
    }
}

async fn feed(
    slot: Arc<Mutex<Option<broadcast::Sender<AvEvent>>>>,
    tx: broadcast::Sender<AvEvent>,
    store: Arc<dyn IntentStore>,
    mut since: i64,
) {
    loop {
        {
            // checked under the lock `subscribe` takes, so no subscriber joins a stopping feed
            let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
            if tx.receiver_count() == 0 {
                *slot = None;
                return;
            }
        }
        match store.events_since(None, since, FEED_BATCH).await {
            Ok(events) => {
                let full = events.len() == FEED_BATCH;
                for ev in events {
                    since = ev.id;
                    let _ = tx.send(ev);
                }
                if full {
                    continue; // more are waiting
                }
            }
            Err(e) => tracing::warn!(error = %e, "event feed read failed"),
        }
        tokio::time::sleep(FEED_POLL).await;
    }
}
