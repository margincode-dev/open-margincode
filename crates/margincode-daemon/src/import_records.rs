//! `POST /v1/repos/{name}/import/records` (`av import FILE`): an export (`export.rs`,
//! `docs/record-format.md`) read back in, on another computer, from a daemon to Margincode Cloud
//! or the other way.
//!
//! The file is a client's text like any other: every record passes what a new one passes
//! (`NewRecord::as_stored`, the secret check, `screen`), whatever the file says of itself. What
//! it says a person released is therefore held again when the screen holds it, and nothing in
//! it releases a record that is held here. A record that is refused is named in the answer and
//! the rest come in. The store (`PgStore::import_records`) writes them, once each.
//!
//! Its tasks come in closed (merged, or abandoned when their work was dropped or reverted): they
//! have no workspace here, so no agent is offered one. The four tasks av keeps for notes that
//! belong to none are this repository's own.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use margincode_core::{
    Anchor, AvError, ChangeId, NewRecord, RecordId, RecordKind, Result, TaskId, TaskStatus, hidden,
    history::{MINED_AUTHOR, clip_chars},
    private, provenance, screen,
};
use margincode_store::{
    ImportCounts, ImportFile, ImportRecord, ImportReview, ImportTask, ImportVerdict, Promoted,
    check_scope_glob,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::export::{FORMAT, VERSION};
use crate::held::origin;
use crate::history::{HISTORY_GOAL, HISTORY_SLUG, HISTORY_TITLE, MINING, holding_task};
use crate::import_notes::{IMPORTING, one_line};
use crate::memory::MAKING;
use crate::seed::SEEDING;
use crate::{AppState, import_notes, memory, seed};

/// The route's body limit; the CLI says so before it sends (`import_file::MAX_BYTES`).
pub const MAX_REQUEST_BYTES: usize = 64 << 20;
const MAX_NAME: usize = 100;
/// A verdict's reason, as the store takes it.
const MAX_REASON: usize = 200;
/// A proposed rule's text, as the store takes it.
const MAX_RULE: usize = 400;

#[derive(Deserialize)]
pub(crate) struct ImportQuery {
    #[serde(default)]
    by: String,
    /// Count what would come in and write nothing.
    #[serde(default)]
    dry_run: bool,
    /// Take the notes of what looks like another project.
    #[serde(default)]
    anyway: bool,
}

#[derive(Serialize)]
pub(crate) struct Answer {
    #[serde(flatten)]
    counts: ImportCounts,
    refused: Vec<Refused>,
    dry_run: bool,
}

#[derive(Serialize)]
struct Refused {
    id: RecordId,
    reason: String,
}

#[derive(Deserialize)]
struct Line {
    id: Uuid,
    kind: String,
    summary: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    anchors: Vec<Anchor>,
    #[serde(default)]
    anchor_hashes: Vec<Option<String>>,
    #[serde(default)]
    author_agent: String,
    created_at: DateTime<Utc>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    held: bool,
    held_reason: Option<String>,
    outside: Option<Vec<String>>,
    change_id: Option<String>,
    supersedes: Option<Uuid>,
    superseded_by: Option<Uuid>,
    task: TaskLine,
    #[serde(default)]
    verdicts: Vec<VerdictLine>,
}

#[derive(Deserialize)]
struct TaskLine {
    id: Uuid,
    title: String,
    #[serde(default)]
    goal: String,
    status: String,
    #[serde(default)]
    owner_agent: String,
    reverted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct VerdictLine {
    id: Uuid,
    verdict: String,
    #[serde(default)]
    reason: String,
    canonical: Option<Uuid>,
    retracts: Option<Uuid>,
    convention: Option<Promoted>,
    #[serde(default)]
    evidence: Vec<Value>,
    #[serde(default)]
    anchor_hashes: Vec<Option<String>>,
    #[serde(default)]
    author_agent: String,
    created_at: DateTime<Utc>,
    #[serde(default)]
    holds: bool,
    #[serde(default)]
    reviews: Vec<ReviewLine>,
}

#[derive(Deserialize)]
struct ReviewLine {
    #[serde(default)]
    reviewer: String,
    agree: bool,
    #[serde(default)]
    evidence: Vec<Value>,
    created_at: DateTime<Utc>,
}

/// The record lines of a whole export, or `Invalid`: nothing of a file cut short is taken.
fn lines(text: &str) -> Result<Vec<Line>> {
    let bad = |why: String| Err(AvError::Invalid(why));
    let mut all: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .trim_end()
        .lines()
        .collect();
    let head: Value = match all.first().map(|l| serde_json::from_str(l)) {
        Some(Ok(head)) => head,
        _ => Value::Null,
    };
    if head["format"] != FORMAT {
        return bad(format!(
            "this is not a file `av export` wrote: its first line does not say {FORMAT}"
        ));
    }
    if head["version"] != VERSION {
        return bad(format!(
            "the file is of version {} and this av reads version {VERSION}: update av",
            head["version"]
        ));
    }
    let end = all.pop().map(serde_json::from_str::<Value>);
    let whole = matches!(&end, Some(Ok(end)) if end["end"] == true
        && end["records"].as_u64() == Some(all.len().saturating_sub(1) as u64));
    if !whole {
        return bad("the file was cut short: write it again with `av export -o FILE`".into());
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(all.len());
    for (i, line) in all.iter().enumerate().skip(1) {
        match serde_json::from_str::<Line>(line) {
            Ok(l) if seen.insert(l.id) => out.push(l),
            Ok(_) => return bad(format!("line {} holds a note a second time", i + 1)),
            // the error's own words may quote the line
            Err(e) => {
                return bad(format!(
                    "line {} does not read as a note (at column {})",
                    i + 1,
                    e.column()
                ));
            }
        }
    }
    out.sort_by_key(|l| (l.created_at, l.id));
    Ok(out)
}

/// The tasks av keeps for notes that belong to none, as an export names them: slug, owner,
/// title, and the goal each has here.
const HOMES: [(&str, &str, &str, &str); 4] = [
    (memory::SLUG, memory::OWNER, memory::TITLE, memory::GOAL),
    (HISTORY_SLUG, MINED_AUTHOR, HISTORY_TITLE, HISTORY_GOAL),
    (seed::SLUG, seed::AUTHOR, seed::TITLE, seed::GOAL),
    (
        import_notes::SLUG,
        import_notes::AUTHOR,
        import_notes::TITLE,
        import_notes::GOAL,
    ),
];

fn home(t: &TaskLine) -> Option<(&str, &str, &str, &str)> {
    HOMES
        .into_iter()
        .find(|(_, owner, title, _)| t.owner_agent == *owner && t.title == *title)
}

/// No earlier than the store can hold and no later than now: a clock ahead of this one.
fn time(at: DateTime<Utc>, now: DateTime<Utc>) -> DateTime<Utc> {
    at.clamp(DateTime::UNIX_EPOCH, now)
}

fn name(text: &str) -> String {
    match one_line(&hidden::strip(text), MAX_NAME) {
        n if n.is_empty() => "unknown".into(),
        n => n,
    }
}

/// Only hashes as av writes them, one per anchor or none.
fn hashes(of: &[Option<String>]) -> Vec<Option<String>> {
    of.iter()
        .map(|h| h.clone().filter(|h| h.len() == 64 && hex(h)))
        .collect()
}

fn hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Text that stands beside a record (a task's title, a verdict's reason, a quote): never
/// refused, but stripped as a record's is, its keys blanked, and `HELD_TEXT` when the screen
/// would hold it.
fn beside(st: &AppState, text: &str) -> String {
    let seen = hidden::strip(text);
    let text = st.pg.blank_secrets(&private::strip(&seen)).into_owned();
    if screen::screen(&text, "").is_some() {
        screen::HELD_TEXT.into()
    } else {
        text
    }
}

fn evidence(st: &AppState, of: &[Value]) -> Value {
    fn clean(st: &AppState, v: &Value) -> Value {
        match v {
            Value::String(s) => json!(beside(st, s)),
            Value::Array(a) => a.iter().map(|v| clean(st, v)).collect(),
            Value::Object(m) => m
                .iter()
                .map(|(k, v)| (beside(st, k), clean(st, v)))
                .collect(),
            other => other.clone(),
        }
    }
    of.iter().map(|v| clean(st, v)).collect()
}

fn task(st: &AppState, t: &TaskLine, here: Option<TaskId>) -> ImportTask {
    if let Some((_, owner, title, goal)) = home(t) {
        return ImportTask {
            here,
            title: title.into(),
            goal: goal.into(),
            owner_agent: owner.into(),
            status: TaskStatus::Merged,
        };
    }
    let (mut title, mut goal) = (beside(st, &t.title), beside(st, &t.goal));
    // as a new task's: held together, since an agent reads them together
    if title == screen::HELD_TEXT
        || goal == screen::HELD_TEXT
        || screen::screen(&title, &goal).is_some()
    {
        title = screen::HELD_TEXT.into();
        goal = screen::HELD_TEXT.into();
    }
    let merged = t.status == TaskStatus::Merged.as_str();
    let dropped = t.status == TaskStatus::Abandoned.as_str() || t.reverted_at.is_some();
    ImportTask {
        here: None,
        title,
        goal,
        owner_agent: name(&t.owner_agent),
        status: if dropped && !merged {
            TaskStatus::Abandoned
        } else {
            TaskStatus::Merged
        },
    }
}

fn verdict(st: &AppState, v: &VerdictLine, now: DateTime<Utc>) -> ImportVerdict {
    let rule = v.convention.as_ref().and_then(|c| {
        let text = beside(st, &c.text);
        let fits = text.chars().count() <= MAX_RULE && text != screen::HELD_TEXT;
        (fits
            && check_scope_glob(&c.scope_glob).is_ok()
            && beside(st, &c.scope_glob) == c.scope_glob)
            .then(|| Promoted {
                text,
                scope_glob: c.scope_glob.clone(),
            })
    });
    ImportVerdict {
        id: v.id,
        verdict: v.verdict.clone(),
        reason: clip_chars(&beside(st, &v.reason), MAX_REASON),
        canonical: v.canonical,
        retracts: v.retracts,
        convention: rule,
        evidence: evidence(st, &v.evidence),
        anchor_hashes: json!(hashes(&v.anchor_hashes)),
        author_agent: name(&v.author_agent),
        created_at: time(v.created_at, now),
        holds: v.holds,
        reviews: v
            .reviews
            .iter()
            .map(|r| ImportReview {
                reviewer: name(&r.reviewer),
                agree: r.agree,
                evidence: evidence(st, &r.evidence),
                created_at: time(r.created_at, now),
            })
            .collect(),
    }
}

/// `l` as this daemon stores it, or why it is refused.
fn record(st: &AppState, l: &Line, now: DateTime<Utc>) -> Result<ImportRecord> {
    let kind: RecordKind = l.kind.parse()?;
    let plain = |s: &str| !s.is_empty() && !s.chars().any(char::is_control);
    if !l
        .anchors
        .iter()
        .all(|a| plain(&a.path) && a.symbol.as_deref().is_none_or(plain))
    {
        return Err(AvError::Invalid(
            "the code it is about is not named as av names it".into(),
        ));
    }
    let mut kinds = l.outside.clone().unwrap_or_default();
    kinds.retain(|k| provenance::OUTSIDE_KINDS.contains(&k.as_str()));
    let rec = NewRecord {
        task_id: TaskId(l.task.id),
        kind,
        summary: l.summary.clone(),
        body: l.body.clone(),
        change_id: l
            .change_id
            .clone()
            .filter(|c| c.len() <= 64 && hex(c))
            .map(ChangeId),
        supersedes: l.supersedes.map(RecordId),
        author_agent: name(&l.author_agent),
        anchors: l.anchors.clone(),
        draft: l.draft,
        source: crate::provenance::imported("records").source,
        // a file can say that outside content was read, not vouch that none was
        outside: Some(kinds).filter(|k| !k.is_empty()),
    }
    .as_stored()?;
    rec.validate()?;
    st.pg.check_record(&rec)?;
    let held = if l.held {
        let why = l.held_reason.as_deref().unwrap_or_default();
        match one_line(&beside(st, why), MAX_REASON) {
            w if w.is_empty() => Some("held where it was exported".into()),
            w => Some(w),
        }
    } else {
        rec.held().map(|h| h.as_str().to_owned())
    };
    let mined = home(&l.task).is_some_and(|(slug, ..)| slug != memory::SLUG);
    let sources = if mined {
        let line = rec.body.lines().last().map(str::to_owned);
        let removed = origin(&rec.author_agent, &rec.body);
        line.into_iter().chain(removed).collect()
    } else {
        vec![]
    };
    let mut anchor_hashes = hashes(&l.anchor_hashes);
    anchor_hashes.resize(l.anchors.len(), None);
    Ok(ImportRecord {
        id: l.id,
        created_at: time(l.created_at, now),
        sources,
        record: rec,
        anchor_hashes,
        held,
        held_there: l.held,
        replaced: l.superseded_by.is_some(),
        verdicts: l.verdicts.iter().map(|v| verdict(st, v, now)).collect(),
    })
}

/// How many of the files that `records` are about there are, and how many `main` has.
async fn files(st: &AppState, repo: &str, records: &[ImportRecord]) -> Result<(usize, usize)> {
    let trunk = st.vcs.trunk(repo).await?;
    let main: HashSet<String> = st.vcs.list_files(repo, &trunk).await?.into_iter().collect();
    let about: HashSet<&str> = records
        .iter()
        .flat_map(|r| r.record.anchors.iter().map(|a| a.path.as_str()))
        .collect();
    let found = about.iter().filter(|p| main.contains(**p)).count();
    // a project with no code yet has nothing to compare
    Ok(if main.is_empty() {
        (0, 0)
    } else {
        (about.len(), found)
    })
}

pub(crate) async fn post_import(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ImportQuery>,
    body: Bytes,
) -> ApiResult<Answer> {
    st.vcs.trunk(&repo).await?;
    let by = &one_line(&hidden::strip(&q.by), MAX_NAME);
    if by.is_empty() {
        return Err(
            AvError::Invalid("an import names who brings the notes in (`by`)".into()).into(),
        );
    }
    let Ok(text) = std::str::from_utf8(&body) else {
        return Err(AvError::Invalid(
            "the file is not UTF-8 text: write it with `av export -o FILE`".into(),
        )
        .into());
    };
    let lines = lines(text)?;
    let asked = crate::Guarded::ImportRecords {
        repo: &repo,
        by,
        records: lines.len(),
    };
    st.ask_guard(asked).await.map_err(|reason| {
        AvError::IllegalState(format!("cannot import notes to {repo}: {reason}"))
    })?;

    // none of what else makes these tasks, or reads the same commits and files, runs beside it
    let _seeding = SEEDING.lock().await;
    let _mining = MINING.lock().await;
    let _notes = IMPORTING.lock().await;
    let _memory = MAKING.lock().await;

    let now = Utc::now();
    let mut file = ImportFile {
        tasks: HashMap::new(),
        records: Vec::with_capacity(lines.len()),
    };
    let mut refused = vec![];
    for l in &lines {
        match record(&st, l, now) {
            Ok(r) => file.records.push(r),
            Err(e) => {
                refused.push(Refused {
                    id: RecordId(l.id),
                    reason: e.to_string(),
                });
                continue;
            }
        }
        if let Entry::Vacant(t) = file.tasks.entry(TaskId(l.task.id)) {
            let here = match home(&l.task) {
                Some((slug, owner, title, _)) => holding_task(&st, &repo, slug, owner, title)
                    .await?
                    .map(|t| t.id),
                None => None,
            };
            t.insert(task(&st, &l.task, here));
        }
    }
    if !q.anyway {
        let (about, found) = files(&st, &repo, &file.records).await?;
        // notes of this project are about files it has, but for what was deleted or renamed
        // since, or they are here already
        let known = |c: ImportCounts| c.already + c.removed > 0;
        if found * 10 < about && !known(st.pg.import_records(&repo, &file, by, true).await?) {
            return Err(AvError::IllegalState(format!(
                "these look like the notes of another project: {repo} has {found} of the {about} \
                 files they are about. Nothing was added; `av import FILE --anyway` adds them"
            ))
            .into());
        }
    }
    let counts = st.pg.import_records(&repo, &file, by, q.dry_run).await?;
    refused.extend(counts.replaced.iter().map(|&id| Refused {
        id,
        reason: "a newer note replaced it, and that one does not come in".into(),
    }));
    Ok(Json(Answer {
        counts,
        refused,
        dry_run: q.dry_run,
    }))
}
