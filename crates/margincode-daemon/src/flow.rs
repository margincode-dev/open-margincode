//! Task lifecycle operations (Plan 3). Kept in the daemon rather than a separate crate: every
//! operation first runs the daemon's checkpoint + re-index.

use std::collections::{BTreeSet, HashMap};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use margincode_core::lifecycle::{Event, next};
use margincode_core::{
    AgentFamily, Anchor, AvError, ChangeId, Convention, HandoffState, MergeOutcome, MergeState,
    NewRecord, RecordId, RecordKind, Result, Task, TaskId, TaskStatus, Verdict,
};
use margincode_core::{hidden, private};
use margincode_pack::BundleRequest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::AppState;
use crate::api::{BUNDLE_BUDGET, RecordBody, check_record, snapshot_and_index, write_record};
use crate::error::ApiResult;
use crate::indexing::{
    rebuild_task_overlay, reconcile_task_overlay, reindex_changed, replace_task_overlay,
};

/// Serializes merge and undo (and `backup::advance_trunk`) so a status check and the trunk move it
/// guards cannot interleave with another merge of the same task.
pub(crate) static MERGE_LOCK: Mutex<()> = Mutex::const_new(());

pub(crate) const GENERATION_HEADER: &str = "x-av-generation";

/// Refuses a write under an older claim of the task; one under the current claim renews its lease. No header, no fence.
/// Call with `AppState::lock_task` held, so no claim lands between this check and the write.
pub(crate) async fn fence(st: &AppState, task: &Task, headers: &HeaderMap) -> Result<()> {
    let Some(value) = headers.get(GENERATION_HEADER) else {
        return Ok(());
    };
    let generation: i64 = value
        .to_str()
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| AvError::Invalid(format!("{GENERATION_HEADER} must be a number")))?;
    if generation != task.generation
        || !st
            .store
            .renew_lease(task.id, generation, st.lease_secs)
            .await?
    {
        return Err(AvError::IllegalState(format!(
            "claim lost: {} claimed task {} (generation {}, this write was made under {generation}); \
             stop writing to its workspace",
            task.owner_agent, task.slug, task.generation
        )));
    }
    Ok(())
}

/// Whether the task explains itself (besides its intent, at least one decision, attempt, note or
/// handoff record with a summary), and its changed symbols that no record of the task anchors to
/// (by symbol or by file), as anchors sorted by symbol, then path. A draft explains nothing and
/// covers nothing: it is av's copy of what the agent said, not a record the agent wrote.
pub(crate) async fn coverage(st: &AppState, task: &Task) -> Result<(bool, Vec<Anchor>)> {
    let mut records = st.store.task_records(task.id).await?;
    records.retain(|r| !r.draft);
    let explained = records.iter().any(|r| {
        matches!(
            r.kind,
            RecordKind::Decision | RecordKind::Attempt | RecordKind::Note | RecordKind::Handoff
        ) && !r.summary.trim().is_empty()
    });
    let (anchored_syms, anchored_paths): (BTreeSet<String>, BTreeSet<String>) = (
        records
            .iter()
            .flat_map(|r| r.anchors.iter().filter_map(|a| a.symbol.clone()))
            .collect(),
        records
            .iter()
            .flat_map(|r| r.anchors.iter().filter(|a| a.symbol.is_none()))
            .map(|a| a.path.clone())
            .collect(),
    );
    // Test code never needs a record. Only Rust keeps tests inside source files, so only a `.rs`
    // file that the path and name don't already mark as a test is read (once) at the task's head.
    let mut rust_src: HashMap<String, Option<String>> = HashMap::new();
    let mut changed = vec![];
    for s in st.packer.changed_symbols(task.id).await? {
        let sym = &s.symbol;
        let maybe_inline = sym.path.ends_with(".rs")
            && !margincode_pack::is_test_code(&sym.path, &sym.qname, 0, None);
        if maybe_inline && !rust_src.contains_key(&sym.path) {
            let text = st
                .vcs
                .read_file(&task.repo, &task.head_change, &sym.path)
                .await
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned());
            rust_src.insert(sym.path.clone(), text);
        }
        let src = rust_src.get(&sym.path).and_then(|t| t.as_deref());
        if !margincode_pack::is_test_code(&sym.path, &sym.qname, sym.start_line, src) {
            changed.push(s);
        }
    }
    let unrecorded: Vec<Anchor> = changed
        .into_iter()
        .filter(|s| {
            !anchored_syms.contains(&s.symbol.qname) && !anchored_paths.contains(&s.symbol.path)
        })
        .map(|s| (s.symbol.qname, s.symbol.path))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|(qname, path)| Anchor {
            path,
            symbol: Some(qname),
        })
        .collect();
    Ok((explained, unrecorded))
}

/// The symbols of `anchors` (as `coverage` answers them), each once, in order.
fn names(anchors: &[Anchor]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for name in anchors.iter().filter_map(|a| a.symbol.clone()) {
        if out.last() != Some(&name) {
            out.push(name);
        }
    }
    out
}

/// The submit and handoff gate: the task must explain itself (`coverage`). Returns the changed
/// symbols that no record of the task anchors to; the refusal lists them too.
async fn gate(st: &AppState, task: &Task, action: &str) -> Result<Vec<String>> {
    let (explained, unrecorded) = coverage(st, task).await?;
    let unrecorded = names(&unrecorded);
    if !explained {
        let how = if action == "submitting" {
            "av record ..., or in one call av submit --record \"decision: ... @ path:Symbol\""
        } else {
            "av record ..."
        };
        return Err(AvError::IllegalState(format!(
            "record a decision, attempt or note before {action} ({how}); \
             changed symbols with no record: {}",
            if unrecorded.is_empty() {
                "none".to_owned()
            } else {
                unrecorded.join(", ")
            }
        )));
    }
    Ok(unrecorded)
}

/// What the submit gate would say now, without submitting: for a hook that asks the agent to record
/// its decisions and dead ends before a session ends. Reads the last checkpoint.
pub(crate) async fn unrecorded(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    reconcile_task_overlay(&st, &task).await?;
    let (explained, unrecorded) = coverage(&st, &task).await?;
    Ok(Json(serde_json::json!({
        "status": task.status.as_str(),
        "explained": explained,
        "unrecorded_symbols": names(&unrecorded),
        "unrecorded_anchors": unrecorded,
    })))
}

#[derive(Deserialize)]
pub(crate) struct SubmitBody {
    agent: String,
    /// Records to write before the gate (`POST .../records` bodies, without `agent`: they take
    /// this one). All are checked before any is written.
    #[serde(default)]
    records: Vec<Value>,
}

/// Fixed copy: agents read this verbatim.
const NEXT_IN_REVIEW: &str =
    "in review: a reviewer approves it or asks for changes; nothing else to do";

/// Turns a submit's inline records into `RecordBody`s authored by `agent`; errors name the index.
fn inline_records(agent: &str, raw: Vec<Value>) -> Result<Vec<RecordBody>> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut v)| {
            let obj = v
                .as_object_mut()
                .ok_or_else(|| AvError::Invalid(format!("records[{i}] must be an object")))?;
            obj.insert("agent".into(), Value::String(agent.to_owned()));
            serde_json::from_value(v).map_err(|e| AvError::Invalid(format!("records[{i}]: {e}")))
        })
        .collect()
}

#[derive(Serialize)]
pub(crate) struct SubmitReport {
    status: String,
    head: String,
    changed: Vec<String>,
    /// Changed symbols that no record of this task anchors to. Advisory.
    unrecorded_symbols: Vec<String>,
    /// Ids of the inline records this call wrote, in order.
    recorded: Vec<RecordId>,
    /// What their anchors did not match (`api::write_record`).
    warnings: Vec<String>,
    /// One line for each that is held for a person (`held_lines`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    held: Vec<String>,
    /// What no checkpoint told its agent yet about other work on the same code (`live.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<String>,
    next: &'static str,
}

/// `rec:<hex>: held for a person (...)` for each held record, for the agent that wrote them.
fn held_lines<'a>(records: impl IntoIterator<Item = &'a margincode_core::Record>) -> Vec<String> {
    records
        .into_iter()
        .filter(|r| r.held())
        .filter_map(|r| {
            let reason = r.held_reason.as_deref()?;
            Some(format!(
                "{}: {}",
                crate::api::rec_handle(r.id),
                margincode_core::screen::told(reason)
            ))
        })
        .collect()
}

/// Snapshot, then refuse unless there is something to review and the task explains it: besides
/// its intent, at least one decision, attempt, note or handoff record.
pub(crate) async fn submit(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    Json(mut body): Json<SubmitBody>,
) -> ApiResult<SubmitReport> {
    st.own_name(&mut body.agent).await?;
    if !body.records.is_empty() {
        st.may_act_as(&body.agent).await?;
    }
    // held until the transition, so no checkpoint moves the head between the gate and the status
    let _guard = st.lock_task(margincode_core::TaskId(id)).await;
    let mut task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    if task.status == TaskStatus::Conflicted {
        // Bring main in first; the owner must clear any conflict markers before review.
        let conflicts = sync_workspace(&st, &task, None).await?;
        if !conflicts.is_empty() {
            return Err(AvError::IllegalState(format!(
                "rebased onto main; resolve the conflict markers in {} and submit again",
                conflicts.join(", ")
            ))
            .into());
        }
        st.store.transition(task.id, Event::Resolve).await?;
        task = st.store.get_task(task.id).await?;
    }
    if task.status == TaskStatus::InReview {
        return Err(AvError::IllegalState(format!(
            "task {} is already in review, so there is nothing to submit: a review judges its \
             head as it is now ({}); after a change, run `av validate`, and the approval of that \
             head first checks it as a submit would",
            task.slug,
            short(&task.head_change.0)
        ))
        .into());
    }
    next(task.status, Event::Submit)?; // fail fast, before touching the workspace
    // Check every inline record before anything is written, so a bad one fails the whole submit.
    let inline = inline_records(&body.agent, body.records)?;
    // Two that supersede one record would each pass alone, and the store would then write the
    // first and refuse the second.
    let mut corrected: Vec<(RecordId, usize)> = vec![];
    for (i, r) in inline.iter().enumerate() {
        let Some(old) = check_record(&st, &task, r).await? else {
            continue;
        };
        if let Some((_, first)) = corrected.iter().find(|(id, _)| *id == old) {
            return Err(AvError::Conflict(format!(
                "records[{first}] and records[{i}] both supersede {}; a record has one \
                 successor",
                crate::api::rec_handle(old)
            ))
            .into());
        }
        corrected.push((old, i));
    }
    let (head, changed, _) = snapshot_and_index(&st, &task).await?;
    // the gate reads source at the task's head, which the snapshot just moved
    let task = st.store.get_task(task.id).await?;
    if head == task.base_change || changed.is_empty() {
        return Err(AvError::IllegalState(
            "nothing to submit: no changes since the task started".into(),
        )
        .into());
    }
    refuse_conflict_markers(&st, &task.repo, &head, &changed).await?;
    let action = crate::Guarded::Submit {
        task: &task,
        changed_paths: &changed,
    };
    if let Err(reason) = st.ask_guard(action).await {
        return Err(AvError::IllegalState(format!("cannot submit: {reason}")).into());
    }
    // the last moment to settle it: a task in review cannot sync
    let notices = crate::live::notices(&st, &task, &head, &changed).await;
    if crate::live::refuse_once(&st, &task, &notices) {
        return Err(AvError::IllegalState(format!(
            "not handed in yet. {} To leave the clash for later, submit again as it is",
            notices.join("\n")
        ))
        .into());
    }
    // written before the gate, so they count toward it
    let mut recorded = Vec::with_capacity(inline.len());
    let mut warnings = vec![];
    let mut written = Vec::with_capacity(inline.len());
    for r in inline {
        let writer = crate::provenance::Writer::of(&ext, &headers);
        let (rec, said) = write_record(&st, &task, r, writer).await?;
        recorded.push(rec.id);
        warnings.extend(said);
        written.push(rec);
    }
    let unrecorded = gate(&st, &task, "submitting").await.map_err(|e| match e {
        // each notice is given out once
        AvError::IllegalState(why) if !notices.is_empty() => {
            AvError::IllegalState(format!("{why}\n{}", notices.join("\n")))
        }
        e => e,
    })?;
    let status = st.store.transition(task.id, Event::Submit).await?;
    crate::live::went_in(&st, &task);
    carry_approval(&st, &st.store.get_task(task.id).await?).await?;
    Ok(Json(SubmitReport {
        status: status.as_str().to_owned(),
        head: head.0,
        changed,
        unrecorded_symbols: unrecorded,
        recorded,
        warnings,
        held: held_lines(&written),
        notices,
        next: NEXT_IN_REVIEW,
    }))
}

/// Onto main, or onto the version of `on`, a task that is handed in.
async fn sync_workspace(st: &AppState, task: &Task, on: Option<&Task>) -> Result<Vec<String>> {
    let (repo, slug) = (&task.repo, &task.slug);
    let rebased = match on {
        None => st.vcs.rebase_workspace(repo, slug).await?,
        Some(on) => {
            st.vcs
                .rebase_workspace_onto(repo, slug, &on.head_change)
                .await?
        }
    };
    st.store.set_builds_on(task.id, on.map(|t| t.id)).await?;
    st.store
        .set_workspace(task.id, &task.workspace_path, &rebased.base)
        .await?;
    let task = st.store.get_task(task.id).await?;
    // O is the diff against trunk: the task's remaining one, with that of the task it is built on.
    let head = st.vcs.snapshot(&task.repo, &task.slug).await?;
    let changed = st
        .vcs
        .changed_paths(&task.repo, &rebased.base, &head)
        .await?;
    replace_task_overlay(st, &task.repo, &task.slug, &head).await?;
    st.store.set_head(task.id, &head, &changed).await?;
    let mut state = st.store.merge_state(task.id).await?;
    state.conflicts = rebased.conflicts.clone();
    st.store.set_merge_state(task.id, &state).await?;
    Ok(rebased.conflicts)
}

#[derive(Deserialize)]
pub(crate) struct AgentBody {
    agent: String,
}

#[derive(Deserialize)]
pub(crate) struct SyncBody {
    /// A task handed in and not merged, by slug or `task:<slug>`: its version instead of main's.
    /// `main` leaves the task it was put on.
    #[serde(default)]
    onto: Option<String>,
}

/// The task that `task`'s version was put on and that is not merged yet.
pub(crate) async fn waits_for(st: &AppState, task: &Task) -> Result<Option<Task>> {
    let Some(on) = st.store.builds_on(task.id).await? else {
        return Ok(None);
    };
    let on = st.store.get_task(on).await?;
    Ok((on.status != TaskStatus::Merged).then_some(on))
}

/// What a sync that names nothing keeps the task on: main again only when nothing else is meant,
/// or a clash settled on another task's version would be back.
async fn still_on(st: &AppState, task: &Task) -> Result<Option<Task>> {
    match waits_for(st, task).await? {
        Some(on) if on.status == TaskStatus::Abandoned => Ok(None),
        Some(on) if !crate::live::handed_in(&on) => Err(AvError::IllegalState(format!(
            "this task is built on task {}, which is being changed again ({}): sync once it is \
             handed in, or leave it with `av sync --onto main`",
            on.slug,
            on.status.as_str().replace('_', " ")
        ))),
        on => Ok(on),
    }
}

async fn task_to_build_on(st: &AppState, task: &Task, name: &str) -> Result<Task> {
    let slug = name.trim().trim_start_matches("task:");
    let on = st.store.task_by_slug(&task.repo, slug).await?;
    if !crate::live::handed_in(&on) {
        return Err(AvError::IllegalState(format!(
            "task {} is {}: only one that is handed in and not merged can be built on; `av sync` \
             alone brings in what is merged",
            on.slug,
            on.status.as_str().replace('_', " ")
        )));
    }
    let mut below = Some(on.clone());
    while let Some(t) = below {
        if t.id == task.id {
            return Err(AvError::IllegalState(format!(
                "task {} is itself built on this one",
                on.slug
            )));
        }
        below = waits_for(st, &t).await?;
    }
    Ok(on)
}

/// Rebases onto the current main, or onto the task it is built on; conflicts stay in the workspace as
/// markers and are listed.
pub(crate) async fn sync(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<SyncBody>,
) -> ApiResult<Value> {
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    if !matches!(task.status, TaskStatus::Open | TaskStatus::Conflicted) {
        return Err(AvError::IllegalState(format!(
            "a task that is {} cannot sync; only open or conflicted tasks can",
            task.status.as_str()
        ))
        .into());
    }
    let on = match body.onto.as_deref().map(str::trim) {
        Some("main") => None,
        Some(name) => Some(task_to_build_on(&st, &task, name).await?),
        None => still_on(&st, &task).await?,
    };
    let conflicts = sync_workspace(&st, &task, on.as_ref()).await?;
    let task = st.store.get_task(task.id).await?;
    Ok(Json(json!({
        "status": task.status.as_str(),
        "onto": on.map(|t| format!("task:{}", t.slug)),
        "base": task.base_change,
        "head": task.head_change,
        "conflicts": conflicts,
    })))
}

#[derive(Deserialize)]
pub(crate) struct WidenBody {
    paths: Vec<String>,
}

/// Writes paths the workspace leaves out (`.av/sparse`) to its disk; returns the files written
/// and the listed prefixes still off disk.
pub(crate) async fn widen(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<WidenBody>,
) -> ApiResult<Value> {
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    if !matches!(task.status, TaskStatus::Open | TaskStatus::Conflicted) {
        return Err(AvError::IllegalState(format!(
            "a task that is {} cannot widen its workspace; only open or conflicted tasks can",
            task.status.as_str()
        ))
        .into());
    }
    if body.paths.is_empty() {
        return Err(AvError::Invalid("name at least one path to widen".into()).into());
    }
    let written = st
        .vcs
        .widen_workspace(&task.repo, &task.slug, &body.paths)
        .await?;
    let off_disk = st.vcs.off_disk(&task.repo, &task.slug).await?;
    Ok(Json(json!({ "written": written, "off_disk": off_disk })))
}

#[derive(Deserialize)]
pub(crate) struct ValidateBody {
    agent: String,
    command: String,
    exit_code: i32,
    #[serde(default)]
    output_tail: String,
    /// Results of the task's convention checks (`GET /v1/tasks/{id}/checks`), run alongside.
    #[serde(default)]
    checks: Vec<CheckResult>,
    /// An attestation by a non-owner (`av validate` by a named agent): it sends no generation, so it must not
    /// move the head. Recorded at the head as it is; refused when the workspace holds files that head does not.
    #[serde(default)]
    at_head: bool,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct CheckResult {
    convention_id: i64,
    exit_code: i32,
    #[serde(default)]
    output_tail: String,
    /// The command as it ran, after `av validate` expanded `{crates}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<String>,
}

/// Records that `command` ran in the workspace with `exit_code`, bound to the head it ran at.
/// Approval requires a passing validation at the head being approved.
pub(crate) async fn validate(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(mut b): Json<ValidateBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    st.may_act_as(&b.agent).await?;
    // the command's output is the program's, not the agent's: blanked, not refused; the
    // command itself (in the summary) stays under the store's refusal
    b.output_tail = st.pg.blank_secrets(&b.output_tail).into_owned();
    // the commands are the agent's: their `<private>` spans go before the summary is cut
    b.command = private::strip(&b.command).into_owned();
    for c in &mut b.checks {
        c.output_tail = st.pg.blank_secrets(&c.output_tail).into_owned();
        c.command = c.command.as_deref().map(|s| private::strip(s).into_owned());
    }
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    let head = if b.at_head {
        head_as_found(&st, &task).await?
    } else {
        snapshot_and_index(&st, &task).await?.0
    };
    let summary: String = format!("`{}` exit {}", b.command, b.exit_code)
        .chars()
        .take(200)
        .collect();
    let body = json!({
        "command": b.command,
        "exit_code": b.exit_code,
        "head_change": head.0,
        "output_tail": b.output_tail,
        "checks": b.checks,
    });
    let record = st
        .store
        .add_record(NewRecord {
            task_id: task.id,
            kind: RecordKind::Validation,
            summary,
            body: body.to_string(),
            change_id: Some(head.clone()),
            supersedes: None,
            author_agent: b.agent,
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        })
        .await?;
    let task = st.store.get_task(task.id).await?;
    if task.status == TaskStatus::InReview {
        carry_approval(&st, &task).await?;
    }
    Ok(Json(json!({
        "record": record.id,
        "head": head,
        "passed": b.exit_code == 0,
    })))
}

/// Line starts that only conflict markers have: jj's (`<<<<<<< Conflict 1 of 1`, `%%%%%%% Changes
/// from base to side #1`, `+++++++ Contents of side #2`, `>>>>>>> Conflict 1 of 1 ends`) and
/// git's. A bare `=======` is left alone: it underlines Markdown and reStructuredText headings.
const MARKERS: [&str; 4] = ["<<<<<<< ", ">>>>>>> ", "%%%%%%% ", "+++++++ "];

/// Refuses a submit while a changed text file still holds conflict markers. jj counts a file as
/// resolved once it is rewritten, and no test reads a stylesheet; in the stress runs two agents
/// submitted leftover markers that only a reviewer caught.
async fn refuse_conflict_markers(
    st: &AppState,
    repo: &str,
    head: &ChangeId,
    changed: &[String],
) -> Result<()> {
    let found = first_markers(st, repo, head, changed).await?;
    if found.is_empty() {
        return Ok(());
    }
    Err(AvError::IllegalState(format!(
        "conflict markers are still in {}: resolve every conflict marker, then checkpoint and submit again",
        found.join(", ")
    )))
}

/// `path:line` of the first conflict marker in each of `paths` at `head` that has one.
async fn first_markers(
    st: &AppState,
    repo: &str,
    head: &ChangeId,
    paths: &[String],
) -> Result<Vec<String>> {
    let mut found = vec![];
    for (path, bytes) in st.vcs.read_files(repo, head, paths).await? {
        if let Some(line) = bytes.ok().as_deref().and_then(marker_line) {
            found.push(format!("{path}:{line}"));
        }
    }
    Ok(found)
}

/// The 1-based line of the first conflict marker in a UTF-8 text file's `bytes`.
fn marker_line(bytes: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(bytes).ok()?;
    text.lines()
        .position(|line| MARKERS.iter().any(|m| line.starts_with(m)))
        .map(|i| i + 1)
}

/// Why the task's head may not be approved yet (`None`: it may): it moved since the latest submit,
/// and a submit of it now would be refused (nothing changed, conflict markers, or the guard's
/// `Submit` with its changed paths). The record gate is left out: records are append-only, so a
/// task that passed it once always does. Callers hold the task's lock.
async fn moved_head_problem(st: &AppState, task: &Task) -> Result<Option<String>> {
    let head = &task.head_change;
    let submitted = st.store.submitted_head(task.id).await?;
    if submitted.as_ref() == Some(head) {
        return Ok(None);
    }
    let since = submitted.map_or_else(
        || "the submit".to_owned(),
        |s| format!("the submit at {}", short(&s.0)),
    );
    let moved = format!("head {} moved since {since}", short(&head.0));
    let changed = st
        .vcs
        .changed_paths(&task.repo, &task.base_change, head)
        .await?;
    if *head == task.base_change || changed.is_empty() {
        return Ok(Some(format!(
            "{moved}, and it has no changes since the task started"
        )));
    }
    let found = first_markers(st, &task.repo, head, &changed).await?;
    if !found.is_empty() {
        return Ok(Some(format!(
            "{moved}, and conflict markers are still in {}: the owner resolves them, then \
             `av checkpoint` and `av validate`",
            found.join(", ")
        )));
    }
    let action = crate::Guarded::Submit {
        task,
        changed_paths: &changed,
    };
    if let Err(reason) = st.ask_guard(action).await {
        return Ok(Some(format!(
            "{moved}, and its submit is refused: {reason}"
        )));
    }
    Ok(None)
}

/// What is left for the owner of a conflicted task, in one line. The task stays conflicted
/// until `av submit` (the only place `Resolve` fires), whatever its checkpoints fixed.
pub(crate) async fn conflicted_next(
    st: &AppState,
    task: &Task,
    changed: &[String],
    conflicts: &[String],
) -> Result<String> {
    let (repo, head) = (&task.repo, &task.head_change);
    let mut found = vec![];
    if !head.0.is_empty() {
        found = first_markers(st, repo, head, changed).await?;
        // a conflict jj has not seen rewritten stays a conflict in the tree, markers or not
        // (a binary file, a file against a directory)
        if st.vcs.tree_id(repo, head).await?.contains('+') {
            for path in conflicts {
                if !found.iter().any(|f| {
                    f.strip_prefix(path.as_str())
                        .is_some_and(|l| l.starts_with(':'))
                }) {
                    found.push(path.clone());
                }
            }
        }
    }
    if !found.is_empty() {
        return Ok(format!(
            "resolve the conflict markers in {}, `av checkpoint`, then `av submit`, which sends \
             the task back to review; it stays conflicted until then",
            found.join(", ")
        ));
    }
    let behind = st
        .vcs
        .trunk(&task.repo)
        .await
        .is_ok_and(|trunk| trunk != task.base_change);
    Ok(if behind {
        "its merge conflicted: `av sync` brings main in; resolve any conflict markers it leaves, \
         `av checkpoint`, then `av submit`, which sends the task back to review"
            .to_owned()
    } else {
        "no conflict markers are left: `av submit` sends the task back to review; it stays \
         conflicted until then"
            .to_owned()
    })
}

const CARRIER: &str = "av";

/// The reviewer of the human approval `av` carried to the task's head.
async fn carried_approver(st: &AppState, task: &Task) -> Result<Option<String>> {
    let Some(last) = st.store.latest_verdict_any(task.id).await? else {
        return Ok(None);
    };
    let Some(h0) = &last.carried_from else {
        return Ok(None);
    };
    Ok(st
        .store
        .human_verdict_at(task.id, h0)
        .await?
        .map(|v| v.reviewer))
}

/// An agent name kept on its trailer line: a line break in it could forge an `av task` marker.
fn one_line(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Carries the task's last human approval to its current head when the head only moved by a
/// rebase that kept the approved change: reviewers judge the change, not every commit id it is
/// rebased to. It carries only when
/// - the task's newest verdict is an approval at an earlier head H0 (carried ones chain back to
///   the human approval at H0), with no request for changes after it;
/// - a passing validation exists at the current head;
/// - the changed files are the same set, and per file the edits are identical
///   (`patch_signature`, line numbers aside), or the file was changed by main too
///   (`changed(base0, H0) ∩ changed(base0, base)`) and matches the repo's `carry_globs`;
/// - no changed file holds a conflict marker at the current head, as a submit refuses: a
///   `carry_globs` file may differ from the approved one.
///
/// It asks no guard: the set of changed files is the approved one, so what the guard judged at
/// the approved head's submit or approval still holds. Anything missing fails closed. A carry is an `approve` verdict by `av` plus a `review` record.
/// Idempotent; takes no lock (callers hold the task's).
pub(crate) async fn carry_approval(st: &AppState, task: &Task) -> Result<Option<ChangeId>> {
    let head = &task.head_change;
    if head.0.is_empty() || st.store.latest_verdict(task.id, head).await?.is_some() {
        return Ok(None);
    }
    let Some(last) = st.store.latest_verdict_any(task.id).await? else {
        return Ok(None);
    };
    if last.verdict != Verdict::Approve {
        return Ok(None);
    }
    let approved = match &last.carried_from {
        None => last,
        Some(h0) => match st.store.human_verdict_at(task.id, h0).await? {
            Some(v) if v.verdict == Verdict::Approve => v,
            _ => return Ok(None),
        },
    };
    let Some(base0) = approved.base.clone() else {
        return Ok(None);
    };
    let h0 = approved.head.clone();
    if !matches!(validation_at(st, task.id, head).await?, Some((_, true)))
        || check_problem(st, task, head).await?.is_some()
    {
        return Ok(None);
    }
    let repo = &task.repo;
    let base = &task.base_change;
    let mut before = st.vcs.changed_paths(repo, &base0, &h0).await?;
    let mut after = st.vcs.changed_paths(repo, base, head).await?;
    before.sort();
    after.sort();
    if before != after {
        return Ok(None);
    }
    let main_moved: BTreeSet<String> = st
        .vcs
        .changed_paths(repo, &base0, base)
        .await?
        .into_iter()
        .collect();
    let globs = {
        let mut b = globset::GlobSetBuilder::new();
        for g in st.store.repo_settings(repo).await?.carry_globs {
            if let Ok(g) = globset::Glob::new(&g) {
                b.add(g);
            }
        }
        b.build().map_err(|e| AvError::Invalid(e.to_string()))?
    };
    let (old_base, old_head, new_base, new_head) = futures::try_join!(
        st.vcs.read_files(repo, &base0, &after),
        st.vcs.read_files(repo, &h0, &after),
        st.vcs.read_files(repo, base, &after),
        st.vcs.read_files(repo, head, &after),
    )?;
    let mut resolved = vec![];
    for (i, path) in after.iter().enumerate() {
        let file = |files: &Vec<(String, Result<Vec<u8>>)>| -> Result<Option<Vec<u8>>> {
            match &files[i].1 {
                Ok(bytes) => Ok(Some(bytes.clone())),
                Err(AvError::NotFound(_)) => Ok(None),
                Err(e) => Err(AvError::Vcs(e.to_string())),
            }
        };
        let (ob, oh, nb, nh) = (
            file(&old_base)?,
            file(&old_head)?,
            file(&new_base)?,
            file(&new_head)?,
        );
        if nh.as_deref().and_then(marker_line).is_some() {
            return Ok(None);
        }
        if same_edit(&ob, &oh, &nb, &nh) {
            continue;
        }
        if main_moved.contains(path) && globs.is_match(path) {
            resolved.push(path.clone());
            continue;
        }
        return Ok(None);
    }
    st.store
        .add_verdict(
            task.id,
            CARRIER,
            Verdict::Approve,
            head,
            Some(base),
            Some(&h0),
        )
        .await?;
    let how = if resolved.is_empty() {
        "the rebase kept every approved edit".to_owned()
    } else {
        format!("resolution differs only in {}", resolved.join(", "))
    };
    let summary: String = format!(
        "approval by {} at {} carried to {}: {how}",
        approved.reviewer,
        short(&h0.0),
        short(&head.0)
    )
    .chars()
    .take(200)
    .collect();
    st.store
        .transition_with_record(
            task.id,
            Event::Approve,
            NewRecord {
                task_id: task.id,
                kind: RecordKind::Review,
                summary,
                body: String::new(),
                change_id: Some(head.clone()),
                supersedes: None,
                author_agent: CARRIER.into(),
                anchors: vec![],
                draft: false,
                source: None,
                outside: None,
            },
        )
        .await?;
    Ok(Some(h0))
}

/// Whether the two base-to-head pairs make the same edit to one file: the same creation/deletion and
/// the same text changes wherever they sit; non-UTF-8 content must match byte for byte.
fn same_edit(
    old_base: &Option<Vec<u8>>,
    old_head: &Option<Vec<u8>>,
    new_base: &Option<Vec<u8>>,
    new_head: &Option<Vec<u8>>,
) -> bool {
    if old_base.is_some() != new_base.is_some() || old_head.is_some() != new_head.is_some() {
        return false;
    }
    let text = |b: &Option<Vec<u8>>| match b {
        None => Some(String::new()),
        Some(bytes) => String::from_utf8(bytes.clone()).ok(),
    };
    match (
        text(old_base),
        text(old_head),
        text(new_base),
        text(new_head),
    ) {
        (Some(ob), Some(oh), Some(nb), Some(nh)) => {
            margincode_pack::diff::patch_signature(&ob, &oh)
                == margincode_pack::diff::patch_signature(&nb, &nh)
        }
        _ => old_base == new_base && old_head == new_head,
    }
}

/// Articles with a check, and required conventions with a check command whose glob matches a
/// path the task changed (an article matches every path).
pub(crate) async fn applicable_checks(st: &AppState, task: &Task) -> Result<Vec<Convention>> {
    Ok(changed_and_checks(st, task).await?.1)
}

pub(crate) async fn changed_and_checks(
    st: &AppState,
    task: &Task,
) -> Result<(Vec<String>, Vec<Convention>)> {
    if task.head_change.0.is_empty() {
        return Ok((vec![], vec![]));
    }
    let mut changed = st
        .vcs
        .changed_paths(&task.repo, &task.base_change, &task.head_change)
        .await?;
    changed.sort();
    let checks = st
        .store
        .conventions_for(&task.repo, &changed)
        .await?
        .into_iter()
        .filter(|c| c.required && c.check_command.is_some())
        .collect();
    Ok((changed, checks))
}

/// The placeholder `av validate` expands in a check command to the packages a change affects.
const CRATES: &str = "{crates}";

/// Why the task's convention checks do not allow approval at `head` (`None`: they do). The newest
/// result per convention at `head` counts; a check with no result counts as not run.
async fn check_problem(st: &AppState, task: &Task, head: &ChangeId) -> Result<Option<String>> {
    let wanted = applicable_checks(st, task).await?;
    if wanted.is_empty() {
        return Ok(None);
    }
    let mut records: Vec<_> = st
        .store
        .task_records(task.id)
        .await?
        .into_iter()
        .filter(|r| r.kind == RecordKind::Validation && r.change_id.as_ref() == Some(head))
        .collect();
    records.sort_by_key(|r| r.created_at);
    // A check that says `{crates}` counts only as run by a client that expanded it: run as
    // written, `cargo test {crates}` filters every test out and exits 0.
    let expands: std::collections::HashSet<i64> = wanted
        .iter()
        .filter(|c| {
            c.check_command
                .as_deref()
                .is_some_and(|k| k.contains(CRATES))
        })
        .map(|c| c.id.0)
        .collect();
    let mut latest = std::collections::HashMap::new();
    for r in &records {
        let body: Value = serde_json::from_str(&r.body).unwrap_or_default();
        for c in body["checks"].as_array().into_iter().flatten() {
            if let (Some(id), Some(code)) = (c["convention_id"].as_i64(), c["exit_code"].as_i64()) {
                let expanded = c["command"].as_str().is_some_and(|k| !k.contains(CRATES));
                if expands.contains(&id) && !expanded {
                    continue;
                }
                latest.insert(id, code);
            }
        }
    }
    let mut problems = vec![];
    for c in wanted {
        let handle = c.handle();
        let cmd = c.check_command.unwrap_or_default();
        match latest.get(&c.id.0) {
            Some(0) => {}
            Some(code) => problems.push(format!(
                "{handle} check `{cmd}` failed (exit {code}): {}",
                c.text
            )),
            None if cmd.contains(CRATES) => problems.push(format!(
                "{handle} check `{cmd}` not run at head {} (`av validate` runs it and replaces \
                 {CRATES} with -p for each changed crate and its dependants, or --workspace; a \
                 result counts only with that expanded `command`): {}",
                short(&head.0),
                c.text
            )),
            None => problems.push(format!(
                "{handle} check `{cmd}` not run at head {} (`av validate` runs it): {}",
                short(&head.0),
                c.text
            )),
        }
    }
    Ok((!problems.is_empty()).then(|| problems.join("; ")))
}

async fn validation_at(
    st: &AppState,
    task: TaskId,
    head: &ChangeId,
) -> Result<Option<(String, bool)>> {
    let records = st.store.task_records(task).await?;
    Ok(records
        .iter()
        .filter(|r| r.kind == RecordKind::Validation && r.change_id.as_ref() == Some(head))
        .max_by_key(|r| r.created_at)
        .map(|r| {
            let body: Value = serde_json::from_str(&r.body).unwrap_or_default();
            (
                body["command"].as_str().unwrap_or_default().to_owned(),
                body["exit_code"].as_i64() == Some(0),
            )
        }))
}

#[derive(Deserialize)]
pub(crate) struct Finding {
    summary: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    anchors: Vec<Anchor>,
}

/// The findings as the store will keep them (`NewRecord::as_stored`): hidden characters and
/// `<private>` spans gone, so the checks and the retry's comparison with stored findings see what
/// is stored.
fn as_stored(findings: Vec<Finding>) -> Result<Vec<Finding>> {
    findings
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let summary = hidden::strip(&f.summary);
            let summary = private::required(&format!("findings[{i}]'s summary"), &summary)?;
            Ok(Finding {
                summary: summary.into_owned(),
                body: private::strip_body(&hidden::strip(&f.body)).into_owned(),
                anchors: f.anchors,
            })
        })
        .collect()
}

/// What the store would refuse in a finding, checked for all of them before any is written: the
/// store checks each summary only as it writes it. Errors name the finding's index.
fn check_findings(st: &AppState, findings: &[Finding]) -> Result<()> {
    for (i, f) in findings.iter().enumerate() {
        st.pg.refuse_secret(
            &format!("findings[{i}]"),
            margincode_core::secretscan::in_record(&f.summary, &f.body, &f.anchors),
        )?;
        let n = f.summary.chars().count();
        if f.summary.trim().is_empty() {
            return Err(AvError::Invalid(format!(
                "findings[{i}]: the summary is empty; nothing was written"
            )));
        }
        if n > margincode_core::MAX_SUMMARY_CHARS {
            return Err(AvError::Invalid(format!(
                "findings[{i}]: the summary has {n} characters; at most {}; nothing was written",
                margincode_core::MAX_SUMMARY_CHARS
            )));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct ReviewBody {
    reviewer: String,
    verdict: Verdict,
    #[serde(default)]
    findings: Vec<Finding>,
}

/// Appends a verdict bound to the task's current head. `approve` needs a passing validation at that
/// head and is refused when the head is already approved in this review round (since the latest
/// submit); `request_changes` sends the task back to its owner with the findings as `review`
/// records. A finding the reviewer already stored at this head (a retried review) is not stored
/// again. Every finding is checked before anything is written, and the verdict after them, so a
/// refused review leaves neither.
pub(crate) async fn review(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    Json(mut b): Json<ReviewBody>,
) -> ApiResult<Value> {
    st.author(&mut b.reviewer).await?;
    b.findings = as_stored(b.findings)?;
    // two reviews of one task never interleave: the second sees the first one's verdict
    let _task_guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    if task.status != TaskStatus::InReview {
        return Err(AvError::IllegalState(format!(
            "only a task in review can be reviewed; this one is {}",
            task.status.as_str()
        ))
        .into());
    }
    if b.reviewer.trim().is_empty() || b.reviewer == task.owner_agent {
        return Err(AvError::IllegalState(format!(
            "the reviewer must be another agent than the owner ({})",
            task.owner_agent
        ))
        .into());
    }
    // before anything is written: a refusal leaves no verdict and no review records
    check_findings(&st, &b.findings)?;
    let action = crate::Guarded::Review {
        task: &task,
        reviewer: &b.reviewer,
        verdict: b.verdict,
    };
    if let Err(reason) = st.ask_guard(action).await {
        return Err(AvError::IllegalState(format!("cannot review: {reason}")).into());
    }
    let head = task.head_change.clone();
    if b.verdict == Verdict::Approve {
        if let Some(v) = st.store.round_verdict_at(task.id, &head).await?
            && v.verdict == Verdict::Approve
        {
            let when = v.at.map_or_else(
                || "an unknown time".to_owned(),
                |at| at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            );
            return Err(AvError::IllegalState(format!(
                "cannot approve: head {} is already approved by {} at {when}; \
                 another approval needs a new submit",
                short(&head.0),
                v.reviewer
            ))
            .into());
        }
        match validation_at(&st, task.id, &head).await? {
            Some((_, true)) => {}
            Some((command, false)) => {
                return Err(AvError::IllegalState(format!(
                    "cannot approve: `{command}` failed at head {}",
                    short(&head.0)
                ))
                .into());
            }
            None => {
                return Err(AvError::IllegalState(format!(
                    "cannot approve: tests not run at head {} (run them in the workspace, then `av validate -- <cmd>`)",
                    short(&head.0)
                ))
                .into());
            }
        }
        if let Some(problem) = check_problem(&st, &task, &head).await? {
            return Err(AvError::IllegalState(format!("cannot approve: {problem}")).into());
        }
        if let Some(problem) = moved_head_problem(&st, &task).await? {
            return Err(AvError::IllegalState(format!("cannot approve: {problem}")).into());
        }
        let action = crate::Guarded::Approve {
            task: &task,
            reviewer: &b.reviewer,
        };
        if let Err(reason) = st.ask_guard(action).await {
            return Err(AvError::IllegalState(format!("cannot approve: {reason}")).into());
        }
    }
    // (summary, body, anchors) of the findings this reviewer already has at this head; anchors in
    // `sorted_anchors` order on both sides, since the store reads them back in its own order
    let mut stored: Vec<(String, String, Vec<Anchor>)> = if b.findings.is_empty() {
        Vec::new()
    } else {
        st.store
            .task_records(task.id)
            .await?
            .into_iter()
            .filter(|r| {
                r.kind == RecordKind::Review
                    && r.author_agent == b.reviewer
                    && r.change_id.as_ref() == Some(&head)
            })
            .map(|r| (r.summary, r.body, sorted_anchors(r.anchors)))
            .collect()
    };
    let stamp = crate::provenance::Writer::of(&ext, &headers)
        .stamp_foreign(&st, &task)
        .await?;
    let mut findings = vec![];
    for mut f in b.findings {
        crate::api::own_paths(&st, &task, &mut f.anchors).await?;
        let key = (f.summary, f.body, sorted_anchors(f.anchors));
        if stored.contains(&key) {
            continue;
        }
        stored.push(key.clone());
        let (summary, body, anchors) = key;
        let finding = st
            .store
            .add_record(NewRecord {
                task_id: task.id,
                kind: RecordKind::Review,
                summary,
                body,
                change_id: Some(head.clone()),
                supersedes: None,
                author_agent: b.reviewer.clone(),
                anchors,
                draft: false,
                source: stamp.source.clone(),
                outside: stamp.outside.clone(),
            })
            .await?;
        findings.push(finding);
    }
    // after the findings: a write that fails among them leaves no verdict either
    st.store
        .add_verdict(
            task.id,
            &b.reviewer,
            b.verdict,
            &head,
            Some(&task.base_change),
            None,
        )
        .await?;
    let status = if b.verdict == Verdict::RequestChanges {
        // The owner's lease may have run out while the task waited in review. Renewed before the
        // task reopens, so no `next` finds it open and abandoned in between and the owner has a
        // whole lease to act on the findings.
        st.store
            .renew_lease(task.id, task.generation, st.lease_secs)
            .await?;
        st.store.transition(task.id, Event::RequestChanges).await?
    } else {
        st.store.transition(task.id, Event::Approve).await?
    };
    let mut out = json!({
        "status": status.as_str(),
        "verdict": b.verdict.as_str(),
        "head": head,
    });
    let held = held_lines(&findings);
    if !held.is_empty() {
        out["held"] = json!(held);
    }
    Ok(Json(out))
}

/// A finding's anchors in one order (by path, then symbol, a path-only anchor first), so the same
/// anchors sent in another order compare equal. Duplicates are kept: the store keeps them too.
fn sorted_anchors(mut anchors: Vec<Anchor>) -> Vec<Anchor> {
    anchors.sort_by(|a, b| (&a.path, &a.symbol).cmp(&(&b.path, &b.symbol)));
    anchors
}

/// Written into every merge commit's message; finds a merge on trunk after a crash.
fn merge_marker(task: &Task) -> String {
    format!("av task {}", task.id)
}

/// The merged head as a trailer of the merge commit's message.
fn head_trailer(head: &ChangeId) -> String {
    format!("Av-Head: {}", head.0)
}

/// Written into a revert commit's message. It must not contain `merge_marker`.
fn revert_marker(task: &Task) -> String {
    format!("av revert {}", task.id)
}

/// A merge commit of `task` on trunk's recent history, as (pre-merge parent, merge commit). Found
/// when an earlier `merge` moved main but died before recording it. An undone merge is no longer
/// on trunk, so it is never found. A merge of another head is none, when the task went on after it
/// and what it did since is not in main.
async fn merged_already(st: &AppState, task: &Task) -> Result<Option<(ChangeId, ChangeId)>> {
    let (marker, reverted) = (merge_marker(task), revert_marker(task));
    // newest first: a revert of this task above its old merge means that merge no longer counts
    for c in st.vcs.trunk_log(&task.repo, RECOVERY_DEPTH).await? {
        if c.description.contains(&reverted) {
            return Ok(None);
        }
        if c.description.contains(&marker) {
            let Some(pre) = c.parents.first().cloned() else {
                return Ok(None);
            };
            let whole = c.description.contains(&head_trailer(&task.head_change))
                || holds_the_head(st, task, &pre, &c.change).await?;
            return Ok(whole.then_some((pre, c.change)));
        }
    }
    Ok(None)
}

/// Whether every file that the task or its merge commit `main` on `pre` changed is in `main` as
/// the task's head has it. Asked where the message does not say it: a merge of av 0.0.17 names no
/// head, and a head can move and hold the same.
async fn holds_the_head(
    st: &AppState,
    task: &Task,
    pre: &ChangeId,
    main: &ChangeId,
) -> Result<bool> {
    let (repo, head) = (&task.repo, &task.head_change);
    let mut ours = st.vcs.changed_paths(repo, pre, main).await?;
    ours.extend(st.vcs.changed_paths(repo, &task.base_change, head).await?);
    let apart = st.vcs.changed_paths(repo, main, head).await?;
    Ok(!apart.iter().any(|path| ours.contains(path)))
}

/// What the task says it does now: once the intent made from its goal was superseded, its newest
/// live intent that is not held (`Record::held`); until then the goal. `None` when that is the
/// goal and the goal is held for a person (`screen::task_text_held`).
fn stated_intent(task: &Task, records: &[margincode_core::Record]) -> Option<String> {
    let intents: Vec<_> = records
        .iter()
        .filter(|r| r.kind == RecordKind::Intent)
        .collect();
    let restated = intents.first().is_some_and(|r| r.superseded_by.is_some());
    let live = intents
        .iter()
        .rev()
        .find(|r| r.superseded_by.is_none() && !r.held());
    match live {
        Some(live) if restated && live.body.trim().is_empty() => Some(live.summary.clone()),
        Some(live) if restated => Some(format!("{}\n\n{}", live.summary, live.body.trim())),
        _ if margincode_core::screen::task_text_held(records) => None,
        _ => Some(task.goal.clone()),
    }
}

/// The task's title in a commit message: `task <slug>` while it is held for a person.
fn commit_title(task: &Task, records: &[margincode_core::Record]) -> String {
    if margincode_core::screen::task_text_held(records) {
        format!("task {}", task.slug)
    } else {
        task.title.clone()
    }
}

/// How far back on trunk `merge` looks for its own earlier, unrecorded merge.
const RECOVERY_DEPTH: usize = 50;

/// Asks the guard whether `agent` may move main with `task`: `what` is merge, revert or undo.
async fn guard_main(st: &AppState, task: &Task, agent: &str, what: &str) -> Result<()> {
    st.ask_guard(crate::Guarded::Merge { task, agent })
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot {what}: {reason}")))
}

/// Merges an approved task into main. A conflict leaves main untouched, marks the task
/// `conflicted` and names the paths; the owner then runs `av sync`, fixes the markers and submits.
/// If an earlier attempt moved main but died before recording it, this one records that merge
/// instead of merging again.
pub(crate) async fn merge(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(mut b): Json<AgentBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    let _guard = MERGE_LOCK.lock().await;
    // merge snapshots the workspace: no checkpoint of the owner may run alongside
    let _task_guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    next(task.status, Event::MergeOk)?;
    let head = task.head_change.clone();
    carry_approval(&st, &task).await?;
    let reviewer = match st.store.latest_verdict(task.id, &head).await? {
        Some((reviewer, Verdict::Approve)) => reviewer,
        Some((reviewer, Verdict::RequestChanges)) => {
            return Err(AvError::IllegalState(format!(
                "{reviewer} requested changes at head {}",
                short(&head.0)
            ))
            .into());
        }
        None => {
            return Err(AvError::IllegalState(format!(
                "no approval at head {}; another agent must `av review --verdict approve` first",
                short(&head.0)
            ))
            .into());
        }
    };
    if let Some((pre_merge, main)) = merged_already(&st, &task).await? {
        let answer = record_merge(&st, &task, pre_merge, main, b.agent, true).await?;
        drop((_task_guard, _guard));
        crate::outcomes::after_merge(&st, task.id).await;
        return Ok(Json(answer));
    }
    if let Some(on) = waits_for(&st, &task).await? {
        if on.status == TaskStatus::Abandoned {
            return Err(AvError::IllegalState(format!(
                "task {} is built on task {}, which is abandoned: send this one back (`av review \
                 --verdict request_changes`); `av sync` then puts it on main",
                task.slug, on.slug
            ))
            .into());
        }
        return Err(AvError::IllegalState(format!(
            "task {} is built on task {}, which is {}: merge that one first. If it will not be \
             merged, send this one back (`av review --verdict request_changes`): `av sync --onto \
             main` then puts it on main",
            task.slug,
            on.slug,
            on.status.as_str().replace('_', " ")
        ))
        .into());
    }
    guard_main(&st, &task, &b.agent, "merge").await?;
    let reviewer = match reviewer.as_str() {
        CARRIER => carried_approver(&st, &task).await?.unwrap_or(reviewer),
        _ => reviewer,
    };
    let records = st.store.task_records(task.id).await?;
    // git trailers: the last paragraph, after the marker `merged_already` looks for
    let stated = stated_intent(&task, &records)
        .map(|s| format!("{s}\n\n"))
        .unwrap_or_default();
    let message = format!(
        "{}\n\n{stated}{} ({})\n\nAv-Owner: {}\nAv-Reviewer: {}\nAv-Merged-By: {}\n{}",
        commit_title(&task, &records),
        merge_marker(&task),
        task.slug,
        one_line(&task.owner_agent),
        one_line(&reviewer),
        one_line(&b.agent),
        head_trailer(&head)
    );
    match st
        .vcs
        .merge_task(&task.repo, &task.slug, &head, &message)
        .await?
    {
        MergeOutcome::Merged { pre_merge, main } => {
            let answer = record_merge(&st, &task, pre_merge, main, b.agent, false).await?;
            drop((_task_guard, _guard));
            crate::outcomes::after_merge(&st, task.id).await;
            Ok(Json(answer))
        }
        MergeOutcome::Conflicted { paths } => {
            let mut state = st.store.merge_state(task.id).await?;
            state.conflicts = paths.clone();
            st.store.set_merge_state(task.id, &state).await?;
            let status = st.store.transition(task.id, Event::MergeConflict).await?;
            Ok(Json(json!({
                "status": status.as_str(),
                "main": Value::Null,
                "changed": [],
                "conflicts": paths,
            })))
        }
    }
}

/// Stores the merge, marks the task merged and re-indexes `main` for the merged paths.
async fn record_merge(
    st: &AppState,
    task: &Task,
    pre_merge: ChangeId,
    main: ChangeId,
    agent: String,
    recovered: bool,
) -> Result<Value> {
    st.store
        .set_merge_state(
            task.id,
            &MergeState {
                pre_merge: Some(pre_merge.clone()),
                merge_commit: Some(main.clone()),
                merged_by: Some(agent),
                conflicts: vec![],
            },
        )
        .await?;
    let status = st.store.transition(task.id, Event::MergeOk).await?;
    crate::backup::spawn_backup(st, &task.repo);
    drop_task_scope(st, task).await;
    let changed = st.vcs.changed_paths(&task.repo, &pre_merge, &main).await?;
    crate::backup::finish_index(st, &task.repo, &pre_merge).await?;
    let warnings = reindex_changed(st, &task.repo, "main", &main, &changed).await?;
    crate::backup::main_moved(st, &task.repo, Some(&pre_merge), &main, &changed).await;
    let (workspace, build) = crate::disk::reclaim_task(st, task).await;
    Ok(json!({
        "status": status.as_str(),
        "main": main,
        "changed": changed,
        "conflicts": [],
        "warnings": warnings,
        "recovered": recovered,
        "workspace": workspace,
        "build": build,
    }))
}

/// Moves main back to where it was before this task's merge (only while main is still that merge,
/// and only by the agent that merged), returns the task to review and records a note.
#[derive(Deserialize)]
pub(crate) struct RevertBody {
    agent: String,
    #[serde(default)]
    reason: String,
}

/// Reverts a merged task on main with a new commit that inverts its merge, whatever merged
/// since (Scion's revert pipeline, in small; `undo` only works while the merge is newest). The
/// task goes back to `open` for its owner to fix, keeping its workspace. A revert that conflicts
/// with later work writes nothing.
pub(crate) async fn revert(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(mut b): Json<RevertBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    let _guard = MERGE_LOCK.lock().await;
    // the workspace may come back: no reclaim of it may run alongside
    let _task_guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    next(task.status, Event::Revert)?;
    guard_main(&st, &task, &b.agent, "revert").await?;
    // the reason goes into main's commit message too, which the store never sees
    let reason = private::strip(&b.reason).into_owned();
    // the note is written after main is reverted: refuse its text before anything moves
    st.pg.refuse_secret(
        "this revert's reason",
        margincode_core::secretscan::secret_like(&reason),
    )?;
    let state = st.store.merge_state(task.id).await?;
    let Some(merged) = state.merge_commit.clone() else {
        return Err(AvError::IllegalState("this task has no merge to revert".into()).into());
    };
    let records = st.store.task_records(task.id).await?;
    let message = format!(
        "Revert {}\n\n{}{}\n{} ({})",
        commit_title(&task, &records),
        if reason.is_empty() { "" } else { &reason },
        if reason.is_empty() { "" } else { "\n" },
        revert_marker(&task),
        task.slug
    );
    let (pre, main) = match st.vcs.revert_merge(&task.repo, &merged, &message).await? {
        MergeOutcome::Merged { pre_merge, main } => (pre_merge, main),
        MergeOutcome::Conflicted { paths } => {
            return Err(AvError::IllegalState(format!(
                "reverting {} conflicts with later work in {}; main is unchanged",
                short(&merged.0),
                paths.join(", ")
            ))
            .into());
        }
    };
    let workspace = restore_workspace(&st, &task).await;
    st.store
        .set_merge_state(task.id, &MergeState::default())
        .await?;
    let summary: String = format!(
        "merge {} reverted by {} in {}{}",
        short(&merged.0),
        b.agent,
        short(&main.0),
        if reason.is_empty() {
            String::new()
        } else {
            format!(": {reason}")
        }
    )
    .chars()
    .take(200)
    .collect();
    let (status, _) = st
        .store
        .transition_with_record(
            task.id,
            Event::Revert,
            NewRecord {
                task_id: task.id,
                kind: RecordKind::Note,
                summary,
                body: String::new(),
                change_id: Some(main.clone()),
                supersedes: None,
                author_agent: b.agent,
                anchors: vec![],
                draft: false,
                source: None,
                outside: None,
            },
        )
        .await?;
    crate::backup::spawn_backup(&st, &task.repo);
    // Restore main's index first so the task overlay diffs against the post-revert tip.
    let changed = st.vcs.changed_paths(&task.repo, &pre, &main).await?;
    crate::backup::finish_index(&st, &task.repo, &pre).await?;
    reindex_changed(&st, &task.repo, "main", &main, &changed).await?;
    crate::backup::main_moved(&st, &task.repo, Some(&pre), &main, &changed).await;
    if let Err(e) = rebuild_task_overlay(&st, &task).await {
        tracing::warn!(task = %task.slug, error = %e, "rebuilding the reverted task overlay failed");
    }
    Ok(Json(
        json!({ "status": status.as_str(), "main": main, "reverted": merged, "workspace": workspace }),
    ))
}

pub(crate) async fn undo(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(mut b): Json<AgentBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    let _guard = MERGE_LOCK.lock().await;
    // the workspace may come back: no reclaim of it may run alongside
    let _task_guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    next(task.status, Event::Undo)?;
    guard_main(&st, &task, &b.agent, "undo").await?;
    let state = st.store.merge_state(task.id).await?;
    let (Some(pre), Some(merged)) = (state.pre_merge.clone(), state.merge_commit.clone()) else {
        return Err(AvError::IllegalState("this task has no merge to undo".into()).into());
    };
    if state.merged_by.as_deref() != Some(b.agent.as_str()) {
        return Err(AvError::IllegalState(format!(
            "only the agent that merged ({}) can undo it",
            state.merged_by.unwrap_or_default()
        ))
        .into());
    }
    st.vcs.undo_merge(&task.repo, &pre, &merged).await?;
    let workspace = restore_workspace(&st, &task).await;
    st.store
        .set_merge_state(task.id, &MergeState::default())
        .await?;
    let status = st.store.transition(task.id, Event::Undo).await?;
    crate::backup::spawn_backup(&st, &task.repo);
    // Restore main's index first so the task overlay diffs against the undone tip.
    let changed = st.vcs.changed_paths(&task.repo, &pre, &merged).await?;
    crate::backup::finish_index(&st, &task.repo, &merged).await?;
    reindex_changed(&st, &task.repo, "main", &pre, &changed).await?;
    crate::backup::main_moved(&st, &task.repo, Some(&merged), &pre, &changed).await;
    if let Err(e) = rebuild_task_overlay(&st, &task).await {
        tracing::warn!(task = %task.slug, error = %e, "rebuilding the undone task overlay failed");
    }
    st.store
        .add_record(NewRecord {
            task_id: task.id,
            kind: RecordKind::Note,
            summary: format!("undo of merge {}", short(&merged.0)),
            body: String::new(),
            change_id: Some(pre.clone()),
            supersedes: None,
            author_agent: b.agent,
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        })
        .await?;
    Ok(Json(
        json!({ "status": status.as_str(), "main": pre, "workspace": workspace }),
    ))
}

/// Ends a task for good (any status but merged). Only its owner may; the records stay.
pub(crate) async fn abandon(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(mut b): Json<AgentBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    st.may_act_as(&b.agent).await?;
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    next(task.status, Event::Abandon)?;
    if b.agent != task.owner_agent {
        return Err(AvError::IllegalState(format!(
            "only the owner ({}) can abandon task {}",
            task.owner_agent, task.slug
        ))
        .into());
    }
    let status = st.store.transition(task.id, Event::Abandon).await?;
    drop_task_scope(&st, &task).await;
    let (workspace, build) = crate::disk::reclaim_task(&st, &task).await;
    Ok(Json(
        json!({ "status": status.as_str(), "workspace": workspace, "build": build }),
    ))
}

/// Brings back a reclaimed workspace when main no longer holds the task's merge (undo, revert).
/// Main has already moved, so a failure is logged and reported (`missing`), never returned.
async fn restore_workspace(st: &AppState, task: &Task) -> &'static str {
    match crate::disk::ensure_workspace(st, task).await {
        Ok(what) => {
            // snapshots leave `.av-task` out, so a re-created workspace comes back without one; written
            // with no name, as on every hand-out: the caller is the merger, not the owner
            if what == "restored" {
                hand_out(st, task, None);
            }
            what
        }
        Err(e) => {
            tracing::warn!(task = %task.slug, error = %e, "restoring the task's workspace failed");
            "missing"
        }
    }
}

/// A merged or abandoned task's index scope is no longer needed. A failure only leaves rows
/// behind, so it is logged, never returned.
async fn drop_task_scope(st: &AppState, task: &Task) {
    if let Err(e) = st.index.drop_scope(&task.repo, &task.slug).await {
        tracing::warn!(task = %task.slug, error = %e, "dropping the task's index scope failed");
    }
}

#[derive(Deserialize)]
pub(crate) struct HandoffBody {
    agent: String,
    #[serde(flatten)]
    state: HandoffState,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    /// Tags the next agent must have (`next` offers the task only to agents that can do them).
    #[serde(default)]
    needs: Vec<String>,
    /// An agent pinned to the task for its reserve window.
    prefer: Option<String>,
    /// The caller works in its own checkout (`av handoff` there): the bundle names it.
    #[serde(default)]
    remote_checkout: bool,
    /// The writing agent's session and a lost report, as on a record (`RecordBody`).
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    outside_lost: bool,
}

/// Snapshots, checks the record gate on the records that already exist, then stores the state as a
/// `handoff` record and moves the task to `handed_off` in one transaction. Returns the bundle the
/// next agent starts from.
pub(crate) async fn handoff(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    Json(mut b): Json<HandoffBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    st.may_act_as(&b.agent).await?;
    // as stored, before the summary is picked and cut
    for text in [
        &mut b.state.done,
        &mut b.state.remaining,
        &mut b.state.broken,
        &mut b.state.questions,
    ] {
        *text = private::strip(text).into_owned();
    }
    // bad tags are refused before anything changes
    let needs: Vec<String> = b
        .needs
        .iter()
        .map(|t| margincode_core::routing::clean_tag(t))
        .collect::<Result<_>>()?;
    let prefer = b
        .prefer
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    let _guard = st.lock_task(TaskId(id)).await;
    let task = st.store.get_task(TaskId(id)).await?;
    fence(&st, &task, &headers).await?;
    next(task.status, Event::Handoff)?;
    if b.agent != task.owner_agent {
        return Err(AvError::IllegalState(format!(
            "only the owner ({}) can hand off task {}; another agent can claim it after a \
             handoff or once its lease expires",
            task.owner_agent, task.slug
        ))
        .into());
    }
    if !st.to_local_path(&task.workspace_path).is_dir() {
        return Err(AvError::IllegalState(format!(
            "the workspace of task {} is missing ({}); restore it before handing off. The \
             task stays {} and its records are unchanged",
            task.slug,
            task.workspace_path.display(),
            task.status.as_str()
        ))
        .into());
    }
    let (head, _, _) = snapshot_and_index(&st, &task).await?;
    let task = st.store.get_task(task.id).await?;
    // before the handoff record exists, so it cannot satisfy its own gate
    gate(&st, &task, "handing off").await?;
    let summary = [&b.state.remaining, &b.state.done]
        .into_iter()
        .map(|s| s.trim())
        .find(|s| !private::only_private(s))
        .unwrap_or("handoff")
        .chars()
        .take(200)
        .collect();
    let stamp = crate::provenance::Writer::of(&ext, &headers)
        .stamp(&st, &task, b.session.as_deref(), false, b.outside_lost)
        .await?;
    let (status, record) = st
        .store
        .transition_with_record(
            task.id,
            Event::Handoff,
            NewRecord {
                task_id: task.id,
                kind: RecordKind::Handoff,
                summary,
                body: serde_json::to_string(&b.state).map_err(|e| AvError::Store(e.to_string()))?,
                change_id: Some(head.clone()),
                supersedes: None,
                author_agent: b.agent,
                anchors: vec![],
                draft: false,
                source: stamp.source,
                outside: stamp.outside,
            },
        )
        .await?;
    // always, so the handoff's time is known (the start of its reserve window in `next`)
    st.store
        .set_handoff_needs(task.id, &needs, prefer.as_deref())
        .await?;
    // snapshot_and_index already reconciled; re-check in case main moved during the handoff write.
    let task = st.store.get_task(task.id).await?;
    reconcile_task_overlay(&st, &task).await?;
    let bundle = st
        .packer
        .handoff_bundle(BundleRequest {
            task_id: task.id,
            budget_tokens: b.budget.unwrap_or(BUNDLE_BUDGET),
            family: b.family.unwrap_or_default(),
            remote_checkout: b.remote_checkout,
        })
        .await?;
    let mut out = json!({
        "status": status.as_str(),
        "head": head,
        "record": record.id,
        "bundle": bundle,
    });
    crate::api::tell_held(&mut out, &record);
    Ok(Json(out))
}

/// `AppState::put_back`.
pub(crate) async fn put_back(st: &AppState, id: TaskId, by: &str) -> Result<Task> {
    let _guard = st.lock_task(id).await;
    let task = st.store.get_task(id).await?;
    let state = HandoffState {
        remaining: format!(
            "Go on from the code and the notes {} left.",
            task.owner_agent
        ),
        broken: match task.status {
            TaskStatus::Conflicted => "It clashes with changes merged since: sync it first.".into(),
            _ => String::new(),
        },
        ..Default::default()
    };
    let summary = format!(
        "{by} took {} off this task: any agent may take it",
        task.owner_agent
    );
    st.pg
        .put_back(NewRecord {
            task_id: id,
            kind: RecordKind::Handoff,
            summary: summary.chars().take(200).collect(),
            body: serde_json::to_string(&state).map_err(|e| AvError::Store(e.to_string()))?,
            change_id: Some(task.head_change),
            supersedes: None,
            author_agent: by.to_owned(),
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        })
        .await
}

#[derive(Deserialize)]
pub(crate) struct ClaimBody {
    agent: String,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    /// As `HandoffBody`'s (the MCP `claim_task`'s `checkout`).
    #[serde(default)]
    remote_checkout: bool,
}

/// Takes over a handed-off task, or an open one whose lease expired: the claimant becomes the owner
/// under a new generation (older writers are fenced off) and gets a fresh session, so its first
/// context pack is sent in full, plus the handoff bundle.
pub(crate) async fn claim(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    ext: axum::http::Extensions,
    Json(mut b): Json<ClaimBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    st.may_act_as(&b.agent).await?;
    let named = crate::task_file::names_owner(&ext, &headers);
    let claimed = claim_as(
        &st,
        TaskId(id),
        &b.agent,
        b.budget,
        b.family,
        named,
        b.remote_checkout,
    )
    .await?;
    Ok(Json(claimed))
}

/// The head a non-owner's validation is recorded at: the task's, unmoved. Refused when the
/// workspace's files differ from it, such as a previous owner's edits the fence kept out of the
/// head: the command ran on files the head does not hold, and only the owner may make them one.
/// The comparison needs a snapshot, so the workspace's jj commit then holds those files, as the
/// owner's next snapshot would take them; the task's head and its index do not move.
async fn head_as_found(st: &AppState, task: &Task) -> Result<ChangeId> {
    let now = st.vcs.snapshot(&task.repo, &task.slug).await?;
    let found = st.vcs.tree_id(&task.repo, &now).await?;
    if found != st.vcs.tree_id(&task.repo, &task.head_change).await? {
        return Err(AvError::IllegalState(format!(
            "task {}'s workspace holds edits its head does not: only its owner can validate \
             them, after a checkpoint",
            task.slug
        )));
    }
    Ok(task.head_change.clone())
}

/// `claim` without the HTTP wrapper, for `next`. `named`: the agent named itself, so the workspace's file names it.
pub(crate) async fn claim_as(
    st: &AppState,
    id: TaskId,
    agent: &str,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    named: bool,
    remote_checkout: bool,
) -> Result<Value> {
    if agent.trim().is_empty() {
        return Err(AvError::Invalid("agent must not be empty".into()));
    }
    // no fenced write of the previous owner can run between its check and this claim
    let _guard = st.lock_task(id).await;
    let task = st.store.claim_task(id, agent, st.lease_secs).await?;
    reconcile_task_overlay(st, &task).await?;
    let session = hand_out(st, &task, owner(st, &task, named).await.as_ref());
    let bundle = st
        .packer
        .handoff_bundle(BundleRequest {
            task_id: task.id,
            budget_tokens: budget.unwrap_or(BUNDLE_BUDGET),
            family: family.unwrap_or_default(),
            remote_checkout,
        })
        .await?;
    Ok(json!({
        "generation": task.generation,
        "session": session,
        "task": margincode_core::screen::shown_task(&*st.store, task).await?,
        "bundle": bundle,
    }))
}

/// The owner of an open task whose lease ran out takes it back (after a restart, say), or of a
/// conflicted task `next` offers it again: the lease is renewed under the same generation and the
/// answer looks like `claim_as`'s.
pub(crate) async fn resume_as(
    st: &AppState,
    id: TaskId,
    agent: &str,
    budget: Option<u32>,
    family: Option<AgentFamily>,
    named: bool,
    remote_checkout: bool,
) -> Result<Value> {
    let _guard = st.lock_task(id).await;
    let task = st.store.get_task(id).await?;
    if task.owner_agent != agent
        || !matches!(task.status, TaskStatus::Open | TaskStatus::Conflicted)
    {
        return Err(AvError::IllegalState(format!(
            "task {} is not an open or conflicted task of {agent}",
            task.slug
        )));
    }
    if !st
        .store
        .renew_lease(task.id, task.generation, st.lease_secs)
        .await?
    {
        return Err(AvError::IllegalState(format!(
            "task {} was claimed meanwhile",
            task.slug
        )));
    }
    let task = st.store.get_task(id).await?;
    reconcile_task_overlay(st, &task).await?;
    let session = hand_out(st, &task, owner(st, &task, named).await.as_ref());
    let bundle = st
        .packer
        .handoff_bundle(BundleRequest {
            task_id: task.id,
            budget_tokens: budget.unwrap_or(BUNDLE_BUDGET),
            family: family.unwrap_or_default(),
            remote_checkout,
        })
        .await?;
    Ok(json!({
        "generation": task.generation,
        "session": session,
        "task": margincode_core::screen::shown_task(&*st.store, task).await?,
        "bundle": bundle,
    }))
}

/// A claimed or resumed task's new session, written with its generation into the workspace's `.av-task`,
/// naming `owner` when the agent named itself. Also writes the file of a workspace an undo or revert re-created.
fn hand_out(st: &AppState, task: &Task, owner: Option<&crate::task_file::Owner>) -> String {
    let session = Uuid::new_v4().to_string();
    crate::task_file::write(
        st,
        &st.to_local_path(&task.workspace_path),
        &task.id.to_string(),
        session.clone(),
        task.generation,
        owner,
    );
    session
}

/// The owner a hand-out's file names: only for an agent that named itself.
async fn owner(st: &AppState, task: &Task, named: bool) -> Option<crate::task_file::Owner> {
    if named {
        crate::task_file::owner_of(st, task).await
    } else {
        None
    }
}

fn short(hex: &str) -> &str {
    &hex[..hex.len().min(12)]
}
