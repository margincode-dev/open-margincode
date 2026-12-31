//! Live work: who is changing which function now, told to the agent that is about to change it
//! too, or just did (`docs/superpowers/specs/2026-12-24-live-work-design.md`). Unmerged tasks come
//! from the store. Sessions without a task report their edits (`POST /v1/repos/{name}/edits`),
//! kept in memory for `WINDOW`, or until the session ends or the file has no uncommitted change left
//! in its folder. Nothing is locked and nothing is refused, and all of it is best
//! effort: a failure is logged and the read or checkpoint it rides on answers as if nobody else
//! worked.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::RangeInclusive;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use margincode_core::{
    AvError, ChangeId, Result, Task, TaskId, TaskStatus, definitions, numbered, screen,
};
use margincode_pack::RecordsAt;
use margincode_pack::diff::changed_definitions;
use margincode_vcs::clash::{Side, clashes};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiResult;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/repos/{name}/edits", post(post_edits))
        .route("/v1/repos/{name}/edits/end", post(post_end))
}

/// How long an edit without a task counts as being worked on.
const WINDOW: Duration = Duration::from_secs(30 * 60);
/// How long it is remembered what a session was told.
const SAID_FOR: Duration = Duration::from_secs(12 * 60 * 60);
/// The most of other agents, of files and of functions one answer goes through or names.
const MAX_OTHERS: usize = 5;
const MAX_PATHS: usize = 10;
const MAX_NAMES: usize = 6;
/// The largest file that is compared; a generated one is nobody's function.
const MAX_BYTES: usize = 1 << 20;
/// The most edits kept for all repos together.
const MAX_EDITS: usize = 10_000;
/// A clash as `Finding::what`: the same one wherever its lines move to.
const CLASH: &str = "clash";

#[derive(Default)]
pub(crate) struct Live {
    edits: Vec<Edit>,
    /// What each listener last heard, by subject, so it is said once.
    said: HashMap<String, (Instant, HashMap<String, BTreeSet<String>>)>,
    pub(crate) searched: crate::outdated::Searched,
    /// The tasks whose hand-in was refused for a clash that they could settle.
    refused: HashSet<TaskId>,
}

/// Something to say: `what` is new to its listener, or it is not said again.
struct Finding {
    subject: String,
    what: BTreeSet<String>,
    text: String,
}

struct Edit {
    repo: String,
    path: String,
    by: String,
    checkout: String,
    tool: Option<String>,
    functions: BTreeSet<String>,
    at: Instant,
    /// Its session ended: nobody is changing this now. What it wrote is still there, so a number it
    /// took stays taken.
    ended: bool,
    /// The file had no uncommitted change in `checkout` since: no half-done lines are left there.
    settled: bool,
}

/// Whether the agent `other` is `by`, or one that `by` sent.
fn same_agent(by: &str, other: &str) -> bool {
    other
        .strip_prefix(by)
        .is_some_and(|sent| sent.is_empty() || sent.starts_with('/'))
}

impl Live {
    /// Adds an edit to what its agent did to the file before.
    fn add(&mut self, edit: Edit) {
        let now = edit.at;
        self.edits.retain(|e| now - e.at < WINDOW);
        let same = |e: &&mut Edit| {
            (&e.repo, &e.path, &e.by, &e.checkout)
                == (&edit.repo, &edit.path, &edit.by, &edit.checkout)
        };
        if let Some(e) = self.edits.iter_mut().find(same) {
            e.functions.extend(edit.functions);
            e.at = now;
            (e.ended, e.settled) = (false, false);
        } else if self.edits.len() < MAX_EDITS {
            self.edits.push(edit);
        }
    }

    /// The session `by` ended, and with it the agents it sent.
    fn end(&mut self, repo: &str, by: &str) {
        for e in &mut self.edits {
            e.ended |= e.repo == repo && same_agent(by, &e.by);
        }
    }

    fn settle(&mut self, repo: &str, path: &str, checkout: &str) {
        for e in &mut self.edits {
            e.settled |= (&*e.repo, &*e.path, &*e.checkout) == (repo, path, checkout);
        }
    }

    /// Whether `what` holds something `listener` did not hear about `subject`; it has then.
    fn news(&mut self, listener: &str, subject: &str, what: BTreeSet<String>) -> bool {
        let heard = &mut self.heard(listener).1;
        let new = heard.get(subject).is_none_or(|h| !what.is_subset(h));
        heard.insert(subject.to_owned(), what);
        new
    }

    /// The texts of `found` that `listener` did not hear yet. `found` is all there is to tell it,
    /// so what is not in it is news again when it returns.
    fn told(&mut self, listener: &str, found: Vec<Finding>) -> Vec<String> {
        let before = std::mem::take(&mut self.heard(listener).1);
        let mut texts = vec![];
        for f in found {
            if before.get(&f.subject).is_none_or(|h| !f.what.is_subset(h)) {
                texts.push(f.text);
            }
            self.heard(listener).1.insert(f.subject, f.what);
        }
        texts
    }

    /// What sessions changed in `repo` within `WINDOW`, the file touched first in front.
    fn edits_in<'a>(&'a self, repo: &'a str) -> impl Iterator<Item = &'a Edit> {
        self.edits
            .iter()
            .filter(move |e| e.repo == repo && e.at.elapsed() < WINDOW)
    }

    fn heard(&mut self, listener: &str) -> &mut (Instant, HashMap<String, BTreeSet<String>>) {
        let now = Instant::now();
        self.said.retain(|_, (at, _)| now - *at < SAID_FOR);
        let heard = self
            .said
            .entry(listener.to_owned())
            .or_insert_with(|| (now, HashMap::new()));
        heard.0 = now;
        heard
    }
}

pub(crate) fn live(st: &AppState) -> MutexGuard<'_, Live> {
    st.live.lock().unwrap_or_else(|e| e.into_inner())
}

/// Who asks: a task, or a session without one in its checkout.
#[derive(Clone, Copy)]
pub(crate) enum Reader<'a> {
    Task(&'a Task),
    Session { by: &'a str, checkout: &'a str },
}

/// Another agent changing the file.
struct Other {
    /// Its task's id or its `by`.
    key: String,
    who: String,
    title: Option<String>,
    functions: Vec<String>,
    /// The command that shows its change.
    see: Option<String>,
    /// The command that builds the reader's task on it.
    build_on: Option<String>,
    same_folder: bool,
}

impl Other {
    /// What is said about it, for `Live::news`: a change in no function counts too, and so does
    /// that it can be built on now.
    fn news(&self) -> BTreeSet<String> {
        let whole = self.functions.is_empty().then(String::new);
        let more = whole.into_iter().chain(self.build_on.clone());
        self.functions.iter().cloned().chain(more).collect()
    }
}

/// An open task whose owner's lease ran out: nobody works on it.
pub(crate) fn quiet(task: &Task) -> bool {
    task.status == TaskStatus::Open
        && task
            .lease_expires
            .is_some_and(|until| until < chrono::Utc::now())
}

/// Whether another task can be built on this one now (`av sync --onto`).
pub(crate) fn handed_in(task: &Task) -> bool {
    task.status == TaskStatus::InReview
}

/// The command that puts a task on this one's version; none while its name is held for a person.
fn build_on(task: &Task) -> Option<String> {
    (handed_in(task) && task.slug != screen::HELD_SLUG)
        .then(|| format!("`av sync --onto {}`", task.slug))
}

/// Whether to refuse this hand-in: a notice names a command that settles a clash now, and it was
/// not refused before. Others may hand in on the same lines without end.
pub(crate) fn refuse_once(st: &AppState, task: &Task, notices: &[String]) -> bool {
    notices.iter().any(|n| n.contains("Settle it now: ")) && live(st).refused.insert(task.id)
}

/// The task is handed in: its next hand-in may be refused again.
pub(crate) fn went_in(st: &AppState, task: &Task) {
    live(st).refused.remove(&task.id);
}

/// `slug (owner, in review)`.
fn who(task: &Task) -> String {
    let state = match task.status {
        TaskStatus::Open => String::new(),
        s => format!(", {}", s.as_str().replace('_', " ")),
    };
    format!("task {} ({}{state})", task.slug, task.owner_agent)
}

fn title(task: &Task) -> String {
    margincode_core::hidden::strip(&task.title)
        .replace(['\n', '\r'], " ")
        .chars()
        .take(80)
        .collect()
}

fn see(task: &Task) -> String {
    let at = if task.slug == screen::HELD_SLUG {
        task.head_change.0.clone()
    } else {
        format!("task:{}", task.slug)
    };
    format!("`av diff --from main --to {at}`")
}

/// The file at `change`: empty when it is not there, `None` when it is not text worth comparing.
async fn text(st: &AppState, repo: &str, change: &ChangeId, path: &str) -> Result<Option<String>> {
    let bytes = match st.vcs.read_file(repo, change, path).await {
        Ok(bytes) => bytes,
        Err(AvError::NotFound(_)) => Vec::new(),
        Err(e) => return Err(e),
    };
    Ok((bytes.len() <= MAX_BYTES)
        .then(|| String::from_utf8(bytes).ok())
        .flatten())
}

/// The functions `task` changes in `path`; none when a version is not text.
pub(crate) async fn changes(st: &AppState, task: &Task, path: &str) -> Result<Vec<String>> {
    let (base, head) = futures::try_join!(
        text(st, &task.repo, &task.base_change, path),
        text(st, &task.repo, &task.head_change, path)
    )?;
    Ok(match (base, head) {
        (Some(base), Some(head)) => changed_definitions(path, &base, &head),
        _ => vec![],
    })
}

/// The unmerged tasks other than the reader's that change `path`, then the sessions.
async fn others_at(
    st: &AppState,
    repo: &str,
    path: &str,
    reader: Reader<'_>,
) -> Result<Vec<Other>> {
    let me = match reader {
        Reader::Task(t) => t.id,
        Reader::Session { .. } => TaskId(uuid::Uuid::nil()),
    };
    let mut tasks = st
        .store
        .live_tasks_touching(repo, &[path.to_owned()], me)
        .await?;
    let mine = st.store.builds_on(me).await?;
    tasks.retain(|t| !quiet(t) && mine != Some(t.id));
    tasks.truncate(MAX_OTHERS);
    screen::shown_tasks(&*st.store, tasks.iter_mut()).await?;
    let mut others = vec![];
    for t in &tasks {
        others.push(Other {
            key: t.id.to_string(),
            who: who(t),
            title: Some(title(t)),
            functions: changes(st, t, path).await?,
            see: Some(see(t)),
            build_on: match reader {
                Reader::Task(_) => build_on(t),
                Reader::Session { .. } => None,
            },
            same_folder: false,
        });
    }
    others.extend(sessions_at(st, repo, path, reader));
    others.truncate(MAX_OTHERS);
    Ok(others)
}

impl Reader<'_> {
    /// Whether the edit is the reader's own, or that of an agent it sent.
    fn made(&self, e: &Edit) -> bool {
        match self {
            Reader::Task(_) => false,
            Reader::Session { by, .. } => same_agent(by, &e.by),
        }
    }
}

/// `a session in another checkout (codex, 3 min ago)`, and whether it is in the reader's folder.
fn session(e: &Edit, reader: Reader<'_>) -> (String, bool) {
    let same_folder = matches!(reader, Reader::Session { checkout, .. }
        if !checkout.is_empty() && checkout == e.checkout);
    let place = if same_folder {
        "this same folder"
    } else {
        "another checkout"
    };
    let tool = e.tool.as_deref().unwrap_or("an agent");
    let minutes = e.at.elapsed().as_secs() / 60;
    (
        format!("a session in {place} ({tool}, {minutes} min ago)"),
        same_folder,
    )
}

/// The sessions without a task that are changing `path`: changed it within `WINDOW` and did not end,
/// nor are their lines in the reader's folder committed or gone. The reader's own and those of the
/// agents it sent are left out.
fn sessions_at(st: &AppState, repo: &str, path: &str, reader: Reader<'_>) -> Vec<Other> {
    live(st)
        .edits_in(repo)
        .filter(|e| e.path == path && !e.ended && !reader.made(e))
        .filter_map(|e| {
            let (who, same_folder) = session(e, reader);
            (!same_folder || !e.settled).then(|| Other {
                key: e.by.clone(),
                who,
                title: None,
                functions: e.functions.iter().cloned().collect(),
                see: None,
                build_on: None,
                same_folder,
            })
        })
        .collect()
}

/// `a, b` and how many more there are.
fn list(names: &[String]) -> String {
    let more = names.len().saturating_sub(MAX_NAMES);
    let shown = names[..names.len() - more].join(", ");
    if more == 0 {
        shown
    } else {
        format!("{shown} and {more} more")
    }
}

fn tell(path: &str, others: &[Other]) -> String {
    let mut out = format!("`{path}` is being changed by another agent now, not merged yet:");
    for o in others {
        out.push_str(&format!("\n- {}", o.who));
        if !o.functions.is_empty() {
            out.push_str(&format!(": {}", list(&o.functions)));
        }
        if let Some(title) = &o.title {
            out.push_str(&format!(" (\"{title}\")"));
        }
        if let Some(see) = &o.see {
            out.push_str(&format!(", {see}"));
        }
    }
    if others.iter().any(|o| o.same_folder) {
        out.push_str(
            "\nUnless you were asked to go on with that session's work, its lines in this folder are \
             not yours: do not revert, reformat or commit them. Its tests may fail until it is done.",
        );
    }
    match others.iter().find_map(|o| o.build_on.as_ref()) {
        Some(build_on) => out.push_str(&format!(
            "\nIt is handed in. If your change is in the same function, build on it: {build_on} \
             before you edit, read the file again, and write your change into its version so that \
             both do their job. Yours then merges after it. Else stay out of those functions."
        )),
        None => out.push_str(
            "\nStay out of those functions if you can; else look at its version and keep off its \
             lines.",
        ),
    }
    out
}

/// Puts who else is changing `path` in front of what others recorded about it. `listener` is the
/// session that hears it once.
pub(crate) async fn before_edit(
    st: &AppState,
    repo: &str,
    path: &str,
    reader: Reader<'_>,
    listener: &str,
    answer: &mut RecordsAt,
) {
    let mut others = match others_at(st, repo, path, reader).await {
        Ok(others) => others,
        Err(e) => {
            tracing::warn!(%repo, %path, error = %e, "live work not looked up");
            return;
        }
    };
    others.retain(|o| live(st).news(listener, &format!("{path} {}", o.key), o.news()));
    if others.is_empty() {
        return;
    }
    let told = format!("**av:** {}", tell(path, &others));
    answer.markdown = if answer.markdown.is_empty() {
        told
    } else {
        format!("{told}\n\n{}", answer.markdown)
    };
}

/// An edit a session without a task made, from its host's hook. Names only: no code, no prompt.
#[derive(Deserialize)]
struct EditsBody {
    /// The agent: its host's session, with `/<agent>` behind it for one that session sent.
    by: String,
    /// The session its records are counted for (`records/at?session=`).
    session: String,
    /// Names the folder: equal for two sessions in one checkout.
    #[serde(default)]
    checkout: String,
    tool: Option<String>,
    path: String,
    #[serde(default)]
    functions: Vec<String>,
}

/// `path` has no uncommitted change in the folder `checkout`.
pub(crate) fn settled(st: &AppState, repo: &str, path: &str, checkout: &str) {
    if !checkout.is_empty() {
        live(st).settle(repo, path, checkout);
    }
}

#[derive(Deserialize)]
struct EndBody {
    /// As in `EditsBody`, of the session itself.
    by: String,
}

/// From the host's session-end hook.
async fn post_end(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<EndBody>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    if b.by.trim().is_empty() {
        return Err(AvError::Invalid("the end of a session names it (by)".into()).into());
    }
    live(&st).end(&repo, &b.by);
    Ok(Json(json!({})))
}

/// Another agent will read it, so it holds no sentence: letters, digits and what names are
/// written with.
fn is_name(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '-' | '!'))
}

/// Answers `notices`: other agents in the same file of the same folder, and any that change the
/// same function elsewhere, unless the session heard it as it opened the file; and who has the
/// number of a file it wrote.
async fn post_edits(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<EditsBody>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    let path = b.path.trim().trim_start_matches("./");
    let fits = |s: &str, max: usize| {
        !s.trim().is_empty() && s.len() <= max && !s.contains(char::is_control)
    };
    if !fits(&b.by, 200) || !fits(&b.session, 200) || !fits(path, 1024) || b.checkout.len() > 200 {
        return Err(AvError::Invalid(
            "an edit names its agent (by), its session and a path, each on one line".into(),
        )
        .into());
    }
    let functions: BTreeSet<String> = b
        .functions
        .into_iter()
        .filter(|f| is_name(f))
        .take(50)
        .collect();
    let reader = Reader::Session {
        by: &b.by,
        checkout: &b.checkout,
    };
    live(&st).add(Edit {
        repo: repo.clone(),
        path: path.to_owned(),
        by: b.by.clone(),
        checkout: b.checkout.clone(),
        tool: b.tool.filter(|t| is_name(t)),
        functions: functions.clone(),
        at: Instant::now(),
        ended: false,
        settled: false,
    });
    let mut others = others_at(&st, &repo, path, reader).await?;
    others.retain(|o| {
        (o.same_folder || o.functions.iter().any(|f| functions.contains(f)))
            && live(&st).news(&b.session, &format!("{path} {}", o.key), o.news())
    });
    let mut notices: Vec<String> = (!others.is_empty())
        .then(|| tell(path, &others))
        .into_iter()
        .collect();
    for f in numbers_of_session(&st, &repo, path, reader).await? {
        if live(&st).news(&b.session, &f.subject, f.what) {
            notices.push(f.text);
        }
    }
    Ok(Json(json!({ "notices": notices })))
}

/// The answer of a checkpoint that made `head`: with `notices` when the task's changes meet
/// another agent's or main's, and with what an extension adds.
pub(crate) async fn after_checkpoint(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
    mut answer: Value,
) -> Value {
    let notices = notices(st, task, head, changed).await;
    if !notices.is_empty() {
        answer["notices"] = json!(notices);
    }
    crate::ext::with_hook(st.checkpoint_hook.as_ref(), task, head, changed, answer).await
}

/// What the task's agent did not hear yet about its changes at `head`.
pub(crate) async fn notices(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Vec<String> {
    match met(st, task, head, changed).await {
        Ok(found) => live(st).told(&task.id.to_string(), found),
        Err(e) => {
            tracing::warn!(task = %task.id, error = %e, "live work not compared");
            vec![]
        }
    }
}

/// `lines 5-6 (Greeter.hello)`.
fn place(path: &str, head: &str, lines: &[RangeInclusive<usize>]) -> String {
    let spans: Vec<String> = lines
        .iter()
        .take(MAX_NAMES)
        .map(|r| match r.end() - r.start() {
            0 => r.start().to_string(),
            _ => format!("{}-{}", r.start(), r.end()),
        })
        .collect();
    let functions = definitions::around(path, head, lines);
    let names = if functions.is_empty() {
        String::new()
    } else {
        format!(" ({})", list(&functions))
    };
    format!("`{path}` line {}{names}", spans.join(", "))
}

/// What there is to tell the task: where its version of a file no longer merges with main's or
/// with another unmerged task's, and which function another agent changes too.
async fn met(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Finding>> {
    if changed.is_empty() {
        return Ok(vec![]);
    }
    let mut found = with_main(st, task, head, changed).await?;
    found.extend(with_tasks(st, task, head, changed).await?);
    found.extend(with_sessions(st, task, head, changed).await?);
    found.extend(numbers_of_task(st, task, head, changed).await?);
    found.extend(outdated_notes(st, task, head, changed).await);
    Ok(found)
}

fn one_line(text: &str) -> String {
    let text = margincode_core::hidden::strip(text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Other agents' notes about code this task removed (`outdated.rs`).
async fn outdated_notes(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Vec<Finding> {
    let found = match crate::outdated::outdated(st, task, head, changed).await {
        Ok(found) => found,
        Err(e) => {
            tracing::warn!(task = %task.id, error = %e, "outdated notes not looked for");
            vec![]
        }
    };
    found
        .into_iter()
        .map(|o| {
            let rec = crate::api::rec_handle(o.record.id);
            let names: Vec<String> = o.names.iter().map(|n| format!("`{n}`")).collect();
            Finding {
                text: format!(
                    "your change removed {} from the project, and {rec} still tells other agents: \
                     \"{}\". If your change makes that note out of date, correct it: `av record \
                     --kind {} --supersedes {rec} --summary \"...\"`. If the note still holds, check \
                     that your change does not break what it says.",
                    list(&names),
                    one_line(&o.record.summary),
                    o.record.kind.as_str(),
                ),
                subject: format!("{rec} outdated"),
                what: o.names.into_iter().collect(),
            }
        })
        .collect()
}

async fn with_main(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Finding>> {
    let repo = &task.repo;
    let main = st.vcs.trunk(repo).await?;
    let mut found = vec![];
    // while the task it is built on is not merged, main lacks that one's change by right
    if main == task.base_change || crate::flow::waits_for(st, task).await?.is_some() {
        return Ok(found);
    }
    let moved = st.vcs.changed_paths(repo, &task.base_change, &main).await?;
    for path in moved.iter().filter(|p| changed.contains(p)).take(MAX_PATHS) {
        let (base, ours, theirs) = futures::try_join!(
            text(st, repo, &task.base_change, path),
            text(st, repo, head, path),
            text(st, repo, &main, path)
        )?;
        let (Some(base), Some(ours), Some(theirs)) = (base, ours, theirs) else {
            continue;
        };
        let lines = clash(&base, (&base, &ours), (&base, &theirs));
        if !lines.is_empty() {
            found.push(Finding {
                subject: format!("{path} main"),
                what: BTreeSet::from([CLASH.to_owned()]),
                text: format!(
                    "{} no longer merges with main, which changed it since you started: `av sync` \
                     now, while it is small.",
                    place(path, &ours, &lines)
                ),
            });
        }
    }
    Ok(found)
}

/// Whether `other`, at place `i` among the live tasks, oldest first, goes before the one at `own`.
fn goes_first(other: &Task, i: usize, own: Option<usize>) -> bool {
    other.status != TaskStatus::Open || own.is_none_or(|own| i < own)
}

async fn with_tasks(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Finding>> {
    let repo = &task.repo;
    // oldest first, this task among them: who came first
    let all = st
        .store
        .live_tasks_touching(repo, changed, TaskId(uuid::Uuid::nil()))
        .await?;
    let own_turn = all.iter().position(|t| t.id == task.id);
    let mut others: Vec<(bool, Task)> = all
        .into_iter()
        .enumerate()
        .filter(|(_, t)| t.id != task.id && !quiet(t))
        .map(|(i, t)| (goes_first(&t, i, own_turn), t))
        .take(MAX_OTHERS)
        .collect();
    let mut found = vec![];
    if others.is_empty() {
        return Ok(found);
    }
    screen::shown_tasks(&*st.store, others.iter_mut().map(|(_, t)| t)).await?;
    let main = st.vcs.trunk(repo).await?;
    let mine = st.store.builds_on(task.id).await?;
    for (first, other) in &others {
        if st.store.builds_on(other.id).await? == Some(task.id) {
            continue;
        }
        if mine == Some(other.id) {
            found.extend(moved_on(st, task, other).await?);
            continue;
        }
        let touched = st.store.touched_paths(other.id).await?;
        for path in touched
            .iter()
            .filter(|p| changed.contains(p))
            .take(MAX_PATHS)
        {
            let (on_main, base, ours, their_base, theirs) = futures::try_join!(
                text(st, repo, &main, path),
                text(st, repo, &task.base_change, path),
                text(st, repo, head, path),
                text(st, repo, &other.base_change, path),
                text(st, repo, &other.head_change, path)
            )?;
            let (Some(on_main), Some(base), Some(ours), Some(their_base), Some(theirs)) =
                (on_main, base, ours, their_base, theirs)
            else {
                continue;
            };
            let subject = format!("{path} {}", other.id);
            let name = format!("{}, \"{}\"", who(other), title(other));
            let see = see(other);
            let lines = clash(&on_main, (&base, &ours), (&their_base, &theirs));
            if !lines.is_empty() {
                let build_on = build_on(other);
                let turn = if let Some(build_on) = &build_on {
                    format!(
                        "which was first and is handed in. Settle it now: {build_on} puts your \
                         change on top of its version. Make the marked places do what both tasks \
                         ask, test, `av checkpoint`. Yours then merges after it."
                    )
                } else if *first {
                    format!(
                        "which was first. Look at its version ({see}) and put your change on other \
                         lines, so that both fit and are right together. If that would bend the \
                         code, leave it and say so in a note: you settle it with `av sync` once \
                         the other is merged."
                    )
                } else {
                    "which started after you. Carry on: it is told to fit its change to yours."
                        .to_owned()
                };
                found.push(Finding {
                    subject,
                    // said again once it can be settled
                    what: build_on.into_iter().chain([CLASH.to_owned()]).collect(),
                    text: format!(
                        "{} will not merge with {name}, {turn}",
                        place(path, &ours, &lines)
                    ),
                });
                continue;
            }
            let theirs = changed_definitions(path, &their_base, &theirs);
            let shared: Vec<String> = changed_definitions(path, &base, &ours)
                .into_iter()
                .filter(|f| theirs.contains(f))
                .collect();
            if *first && !shared.is_empty() {
                found.push(Finding {
                    subject,
                    text: format!(
                        "`{path}`: {} is also being changed by {name}, which was first. The two \
                         merge; check that they are right together ({see}).",
                        list(&shared)
                    ),
                    what: shared.into_iter().collect(),
                });
            }
        }
    }
    Ok(found)
}

/// The task this one is built on was handed in again with another version.
async fn moved_on(st: &AppState, task: &Task, other: &Task) -> Result<Option<Finding>> {
    let Some(build_on) = build_on(other) else {
        return Ok(None);
    };
    let (base, now) = (&task.base_change, &other.head_change);
    if st
        .vcs
        .changed_paths(&task.repo, base, now)
        .await?
        .is_empty()
    {
        return Ok(None);
    }
    Ok(Some(Finding {
        subject: format!("{} moved on", other.id),
        what: BTreeSet::from([now.0.clone()]),
        text: format!(
            "{}, which you built on, has changed since: {build_on} again.",
            who(other)
        ),
    }))
}

async fn with_sessions(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Finding>> {
    let mut found = vec![];
    for path in changed {
        let sessions = sessions_at(st, &task.repo, path, Reader::Task(task));
        if sessions.is_empty() {
            continue;
        }
        let now = Task {
            head_change: head.clone(),
            ..task.clone()
        };
        let mine = changes(st, &now, path).await?;
        for s in sessions.into_iter().take(MAX_OTHERS) {
            let shared: Vec<String> = mine
                .iter()
                .filter(|f| s.functions.contains(f))
                .cloned()
                .collect();
            if !shared.is_empty() {
                found.push(Finding {
                    subject: format!("{path} {}", s.key),
                    text: format!(
                        "`{path}`: {} is also being changed by {}.",
                        list(&shared),
                        s.who
                    ),
                    what: shared.into_iter().collect(),
                });
            }
        }
    }
    Ok(found)
}

/// Whose files may have a number another one takes too.
struct Holder {
    key: String,
    /// How it is named to the one that has to move; `None` when it does not go first, and its
    /// numbers are only not free.
    first: Option<String>,
    paths: Vec<String>,
}

/// Paths with a number in them; other agents read them, so each part is a plain name.
fn numbered_paths<'a>(paths: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|p| numbered::is_numbered(p) && p.split('/').all(is_name))
        .cloned()
        .collect()
}

/// What to tell the one that adds `ours` about the numbers main and the holders before it have.
fn same_numbers(main: &[String], ours: &[String], holders: &[Holder]) -> Vec<Finding> {
    let others: Vec<&[String]> = holders.iter().map(|h| h.paths.as_slice()).collect();
    let mut found = vec![];
    for t in numbered::taken(main, ours, &others) {
        let (key, whose) = match t.by.map(|i| &holders[i]) {
            None => ("main", "which is on main".to_owned()),
            Some(Holder {
                key,
                first: Some(who),
                ..
            }) => (key.as_str(), format!("of {who}, which was first")),
            Some(_) => continue,
        };
        let fix = t.free.map_or_else(
            || "Give yours another one".to_owned(),
            |free| format!("Number yours from {free} on, which nobody has"),
        );
        found.push(Finding {
            subject: format!("number {} {key}", t.ours),
            text: format!(
                "`{}` has the same number as `{}`, {whose}. Git merges the two without a \
                 conflict, and what goes by the numbers breaks later. {fix}, and change what \
                 names it.",
                t.ours, t.theirs
            ),
            what: BTreeSet::from([t.theirs]),
        });
    }
    found.truncate(MAX_OTHERS);
    found
}

/// The live tasks but `me`, which every one of them goes before when it is no task.
async fn task_holders(st: &AppState, repo: &str, me: Option<TaskId>) -> Result<Vec<Holder>> {
    let mut tasks = st.store.live_tasks(repo).await?;
    let own_turn = tasks.iter().position(|(t, _)| Some(t.id) == me);
    screen::shown_tasks(&*st.store, tasks.iter_mut().map(|(t, _)| t)).await?;
    let holder = |(i, (t, touched)): (usize, &(Task, Vec<String>))| Holder {
        key: t.id.to_string(),
        first: (!quiet(t) && goes_first(t, i, own_turn))
            .then(|| format!("{}, \"{}\"", who(t), title(t))),
        paths: numbered_paths(touched),
    };
    Ok(tasks
        .iter()
        .enumerate()
        .filter(|(_, (t, _))| Some(t.id) != me)
        .map(holder)
        .collect())
}

async fn numbers_of_task(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Finding>> {
    let mut ours = numbered_paths(changed);
    if ours.is_empty() {
        return Ok(vec![]);
    }
    let repo = &task.repo;
    let trunk = st.vcs.trunk(repo).await?;
    let (mut main, now) = futures::try_join!(
        st.vcs.list_files(repo, &trunk),
        st.vcs.list_files(repo, head)
    )?;
    let now: HashSet<String> = now.into_iter().collect();
    let gone: HashSet<&String> = changed.iter().filter(|p| !now.contains(*p)).collect();
    main.retain(|p| !gone.contains(p));
    ours.retain(|p| !gone.contains(p));
    let holders = task_holders(st, repo, Some(task.id)).await?;
    Ok(same_numbers(&main, &ours, &holders))
}

/// The same for a session without a task. Every live task goes before it, and so do the sessions
/// that wrote their file before it wrote `path`.
async fn numbers_of_session(
    st: &AppState,
    repo: &str,
    path: &str,
    reader: Reader<'_>,
) -> Result<Vec<Finding>> {
    let ours = numbered_paths([&path.to_owned()]);
    if ours.is_empty() {
        return Ok(vec![]);
    }
    let trunk = st.vcs.trunk(repo).await?;
    let main = st.vcs.list_files(repo, &trunk).await?;
    let mut holders = task_holders(st, repo, None).await?;
    let mut before = true;
    for e in live(st).edits_in(repo) {
        if reader.made(e) {
            before &= e.path != path;
        } else {
            holders.push(Holder {
                key: e.by.clone(),
                first: before.then(|| session(e, reader).0),
                paths: numbered_paths([&e.path]),
            });
        }
    }
    Ok(same_numbers(&main, &ours, &holders))
}

fn clash(main: &str, ours: (&str, &str), theirs: (&str, &str)) -> Vec<RangeInclusive<usize>> {
    fn side<'a>((base, head): (&'a str, &'a str)) -> Side<'a> {
        Side {
            base: base.as_bytes(),
            head: head.as_bytes(),
        }
    }
    clashes(main.as_bytes(), side(ours), side(theirs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(by: &str, functions: &[&str], at: Instant) -> Edit {
        Edit {
            repo: "r".into(),
            path: "a.py".into(),
            by: by.into(),
            checkout: "c".into(),
            tool: None,
            functions: functions.iter().map(|f| (*f).to_owned()).collect(),
            at,
            ended: false,
            settled: false,
        }
    }

    #[test]
    fn edits_of_one_agent_add_up_and_old_ones_go() {
        let mut live = Live::default();
        let start = Instant::now();
        live.add(edit("a", &["f"], start));
        live.add(edit("a", &["g"], start));
        live.add(edit("b", &["f"], start + WINDOW / 2));
        assert_eq!(live.edits.len(), 2);
        assert_eq!(live.edits[0].functions.len(), 2);
        live.add(edit("c", &[], start + WINDOW));
        let left: Vec<&str> = live.edits.iter().map(|e| e.by.as_str()).collect();
        assert_eq!(left, ["b", "c"]);
    }

    #[test]
    fn a_thing_is_said_once_and_again_after_it_went_away() {
        let mut live = Live::default();
        let set = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        assert!(live.news("me", "x", set(&["f"])));
        assert!(!live.news("me", "x", set(&["f"])));
        assert!(live.news("me", "x", set(&["f", "g"])));
        assert!(live.news("you", "x", set(&["g"])));

        let clash = || {
            vec![Finding {
                subject: "x".into(),
                what: set(&["f"]),
                text: "clash".into(),
            }]
        };
        assert_eq!(live.told("task", clash()), ["clash"]);
        assert!(live.told("task", clash()).is_empty());
        assert!(live.told("task", vec![]).is_empty());
        assert_eq!(live.told("task", clash()), ["clash"]);
    }
}
