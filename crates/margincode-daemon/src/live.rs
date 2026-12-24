//! Live work: who is changing which function now, told to the agent that is about to change it
//! too, or just did (`docs/superpowers/specs/2026-12-24-live-work-design.md`). Unmerged tasks come
//! from the store. Sessions without a task report their edits (`POST /v1/repos/{name}/edits`),
//! kept in memory for `WINDOW`. Nothing is locked and nothing is refused, and all of it is best
//! effort: a failure is logged and the read or checkpoint it rides on answers as if nobody else
//! worked.

use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Json, Router};
use margincode_core::{AvError, ChangeId, Result, Task, TaskId, TaskStatus, definitions, screen};
use margincode_pack::RecordsAt;
use margincode_pack::diff::changed_definitions;
use margincode_vcs::clash::{Side, clashes};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiResult;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/v1/repos/{name}/edits", post(post_edits))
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
        } else if self.edits.len() < MAX_EDITS {
            self.edits.push(edit);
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

fn live(st: &AppState) -> MutexGuard<'_, Live> {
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
    same_folder: bool,
}

impl Other {
    /// What is said about it, for `Live::news`: a change in no function counts too.
    fn news(&self) -> BTreeSet<String> {
        let whole = self.functions.is_empty().then(String::new);
        self.functions.iter().cloned().chain(whole).collect()
    }
}

/// An open task whose owner's lease ran out: nobody works on it.
pub(crate) fn quiet(task: &Task) -> bool {
    task.status == TaskStatus::Open
        && task
            .lease_expires
            .is_some_and(|until| until < chrono::Utc::now())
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
    tasks.retain(|t| !quiet(t));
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
            same_folder: false,
        });
    }
    others.extend(sessions_at(st, repo, path, reader));
    others.truncate(MAX_OTHERS);
    Ok(others)
}

/// The sessions without a task that changed `path` within `WINDOW`, the reader's own and those
/// of the agents it sent left out.
fn sessions_at(st: &AppState, repo: &str, path: &str, reader: Reader<'_>) -> Vec<Other> {
    let own = |e: &Edit| match reader {
        Reader::Task(_) => false,
        Reader::Session { by, .. } => {
            e.by.strip_prefix(by)
                .is_some_and(|sent| sent.is_empty() || sent.starts_with('/'))
        }
    };
    live(st)
        .edits
        .iter()
        .filter(|e| e.repo == repo && e.path == path && e.at.elapsed() < WINDOW && !own(e))
        .map(|e| {
            let same_folder = matches!(reader, Reader::Session { checkout, .. }
                if !checkout.is_empty() && checkout == e.checkout);
            let place = if same_folder {
                "this same folder"
            } else {
                "another checkout"
            };
            let tool = e.tool.as_deref().unwrap_or("an agent");
            Other {
                key: e.by.clone(),
                who: format!(
                    "a session in {place} ({tool}, {} min ago)",
                    e.at.elapsed().as_secs() / 60
                ),
                title: None,
                functions: e.functions.iter().cloned().collect(),
                see: None,
                same_folder,
            }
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
            "\nIts lines in this folder are not yours: do not revert, reformat or commit them. Its \
             tests may fail until it is done.",
        );
    }
    out.push_str(
        "\nStay out of those functions if you can; else look at its version and keep off its lines.",
    );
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

/// Another agent will read it, so it holds no sentence: letters, digits and what names are
/// written with.
fn is_name(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '-' | '!'))
}

/// Answers `notices`: other agents in the same file of the same folder, and any that change the
/// same function elsewhere, unless the session heard it as it opened the file.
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
    });
    let mut others = others_at(&st, &repo, path, reader).await?;
    others.retain(|o| {
        (o.same_folder || o.functions.iter().any(|f| functions.contains(f)))
            && live(&st).news(&b.session, &format!("{path} {}", o.key), o.news())
    });
    let notices: Vec<String> = (!others.is_empty())
        .then(|| tell(path, &others))
        .into_iter()
        .collect();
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
    Ok(found)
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
    if main == task.base_change {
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
        .map(|(i, t)| {
            let first = t.status != TaskStatus::Open || own_turn.is_none_or(|own| i < own);
            (first, t)
        })
        .take(MAX_OTHERS)
        .collect();
    let mut found = vec![];
    if others.is_empty() {
        return Ok(found);
    }
    screen::shown_tasks(&*st.store, others.iter_mut().map(|(_, t)| t)).await?;
    let main = st.vcs.trunk(repo).await?;
    for (first, other) in &others {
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
                let turn = if *first {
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
                    what: BTreeSet::from([CLASH.to_owned()]),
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
