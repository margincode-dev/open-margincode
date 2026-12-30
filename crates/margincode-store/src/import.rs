//! An export's records written back (`PgStore::import_records`): each under its own id and time,
//! with what replaced it and its verdicts, in one transaction. What the file says was read,
//! cleaned and screened by the daemon (`import_records.rs`) before it comes here.
//!
//! A record that is here already only gets the verdicts it lacks, and the hold the file has on it
//! unless a person here released it, so the same file twice adds nothing. One that a person removed
//! here stays removed, and nothing in the file brings its words back. An id that another repository
//! of this database holds is not taken: the record, task or verdict gets a new one here.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use margincode_core::screen::REMOVED_TEXT;
use margincode_core::*;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::dreams::{Promoted, VERDICT_STATE, promoted_source, show_superseded_again};
use crate::pg::{
    PgStore, RecordRow, enqueue_record_upsert, enqueue_supersede, insert_event, insert_record_row,
    insert_task, serr, superseded_task, task_slug,
};
use crate::remove::blank;

/// Every id in it is the file's.
pub struct ImportFile {
    pub tasks: HashMap<TaskId, ImportTask>,
    /// Oldest first.
    pub records: Vec<ImportRecord>,
}

pub struct ImportTask {
    /// The task of this repository that takes its records (its memory, its mined history, ...).
    pub here: Option<TaskId>,
    pub title: String,
    pub goal: String,
    pub owner_agent: String,
    /// `Merged` or `Abandoned`: no agent is offered a task without a workspace.
    pub status: TaskStatus,
}

pub struct ImportRecord {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    /// As it is stored (`NewRecord::as_stored`), checked and screened.
    pub record: NewRecord,
    pub anchor_hashes: Vec<Option<String>>,
    pub held: Option<String>,
    /// The file says so, not only the screen here: a record that was here is held then too.
    pub held_there: bool,
    /// The file says that something replaced it, which the file need not hold.
    pub replaced: bool,
    /// For a note read from a source (a commit, a rule file) that this repository may have read
    /// too, the last lines its body would have here, whole and once removed: the two are one note.
    pub sources: Vec<String>,
    pub verdicts: Vec<ImportVerdict>,
}

pub struct ImportVerdict {
    pub id: Uuid,
    pub verdict: String,
    pub reason: String,
    pub canonical: Option<Uuid>,
    pub retracts: Option<Uuid>,
    pub convention: Option<Promoted>,
    pub evidence: Value,
    pub anchor_hashes: Value,
    pub author_agent: String,
    pub created_at: DateTime<Utc>,
    /// For `suspect`: its record is held on its account.
    pub holds: bool,
    /// Oldest first.
    pub reviews: Vec<ImportReview>,
}

pub struct ImportReview {
    pub reviewer: String,
    pub agree: bool,
    pub evidence: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct ImportCounts {
    pub added: usize,
    /// Of the file's records, those that were here.
    pub already: usize,
    /// Of the file's records, those a person removed here for good: nothing of them came in.
    pub removed: usize,
    /// Records of the file that this import holds for a person.
    pub held: usize,
    pub tasks: usize,
    /// Of `added`, those that replaced a record which something else replaced here: both stand.
    pub both_stand: usize,
    /// Verdicts added, or decided by the file's reviews.
    pub verdicts: usize,
    /// Verdicts that need something the file does not carry or this repository decides (a rule
    /// in force, a record that is not here), or that this version does not know.
    pub verdicts_left_out: usize,
    /// Of `verdicts`, the proposed rules that wait for a person here.
    pub rules_waiting: usize,
    /// Records that were replaced where the file was written, by one that does not come in: they
    /// are left out, for here they would say what no longer holds.
    #[serde(skip)]
    pub replaced: Vec<RecordId>,
}

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

/// What of the repository a file's records may meet.
#[derive(Default)]
struct Here {
    /// Every record of the repository, with its task.
    task_of: HashMap<Uuid, Uuid>,
    /// Ids of the file that another repository holds.
    elsewhere: HashSet<Uuid>,
    /// By time, kind, author and summary: a copy that was given a new id.
    copies: HashMap<(DateTime<Utc>, String, String, String), Uuid>,
    /// By task and last line of the body.
    sources: HashMap<(Uuid, String), Uuid>,
    /// Those a person removed.
    removed: HashSet<Uuid>,
    /// Of those, by time, kind and author, since the summary is gone.
    removed_copies: HashMap<(DateTime<Utc>, String, String), Uuid>,
}

impl Here {
    async fn read(tx: &mut Tx<'_>, repo: &str, file: &ImportFile) -> Result<Self> {
        let ids: Vec<Uuid> = file.records.iter().map(|r| r.id).collect();
        let homes: Vec<Uuid> = file
            .tasks
            .values()
            .filter_map(|t| Some(t.here?.0))
            .collect();
        let rows = sqlx::query(
            "SELECT r.id, r.task_id, t.repo = $1 AS ours, r.created_at, r.kind, r.author_agent,
                    r.summary, r.removed_at IS NOT NULL AS removed,
                    CASE WHEN t.id = ANY($3) THEN r.body ELSE '' END AS body
             FROM records r JOIN tasks t ON t.id = r.task_id
             WHERE t.repo = $1 OR r.id = ANY($2)",
        )
        .bind(repo)
        .bind(&ids)
        .bind(&homes)
        .fetch_all(&mut **tx)
        .await
        .map_err(serr)?;
        let mut here = Here::default();
        for r in rows {
            let id: Uuid = r.try_get("id").map_err(serr)?;
            if !r.try_get::<bool, _>("ours").map_err(serr)? {
                here.elsewhere.insert(id);
                continue;
            }
            let task: Uuid = r.try_get("task_id").map_err(serr)?;
            let body: String = r.try_get("body").map_err(serr)?;
            let at = r.try_get("created_at").map_err(serr)?;
            let kind = r.try_get("kind").map_err(serr)?;
            let author = r.try_get("author_agent").map_err(serr)?;
            if r.try_get("removed").map_err(serr)? {
                here.removed.insert(id);
                here.removed_copies.insert((at, kind, author), id);
            } else {
                let summary = r.try_get("summary").map_err(serr)?;
                here.copies.insert((at, kind, author, summary), id);
            }
            if let Some(last) = body.lines().last() {
                here.sources.insert((task, last.to_owned()), id);
            }
            here.task_of.insert(id, task);
        }
        Ok(here)
    }

    fn find(&self, r: &ImportRecord, home: Option<TaskId>) -> Option<Uuid> {
        if self.task_of.contains_key(&r.id) {
            return Some(r.id);
        }
        let n = &r.record;
        let facts = (
            r.created_at,
            n.kind.as_str().to_owned(),
            n.author_agent.clone(),
            n.summary.clone(),
        );
        let found = self.copies.get(&facts).copied().or_else(|| {
            let home = home?.0;
            let known = |line: &String| self.sources.get(&(home, line.clone())).copied();
            r.sources.iter().find_map(known)
        });
        let (at, kind, author, _) = facts;
        found.or_else(|| self.removed_copies.get(&(at, kind, author)).copied())
    }
}

impl PgStore {
    /// Writes what `repo` does not have of `file`, on `by`'s word. With `dry_run` it all happens
    /// but for the commit, so the counts are those of the import itself.
    pub async fn import_records(
        &self,
        repo: &str,
        file: &ImportFile,
        by: &str,
        dry_run: bool,
    ) -> Result<ImportCounts> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        let here = Here::read(&mut tx, repo, file).await?;
        let mut out = ImportCounts::default();

        // the file's ids to the ones here
        let mut ids: HashMap<Uuid, Uuid> = HashMap::new();
        let mut tasks: HashMap<TaskId, Uuid> = file
            .tasks
            .iter()
            .filter_map(|(id, t)| Some((*id, t.here?.0)))
            .collect();
        for r in &file.records {
            let task = r.record.task_id;
            if let Some(id) = here.find(r, file.tasks.get(&task).and_then(|t| t.here)) {
                ids.insert(r.id, id);
                tasks.entry(task).or_insert(here.task_of[&id]);
                if here.removed.contains(&id) {
                    out.removed += 1;
                } else {
                    out.already += 1;
                }
            }
        }

        // newest first: what replaced a record is newer than it, and may be left out itself
        let mut replacing: HashSet<Uuid> = HashSet::new();
        for r in file.records.iter().rev() {
            if r.replaced && !replacing.contains(&r.id) && !ids.contains_key(&r.id) {
                out.replaced.push(RecordId(r.id));
            } else {
                replacing.extend(r.record.supersedes.map(|old| old.0));
            }
        }
        let left: HashSet<Uuid> = out.replaced.iter().map(|id| id.0).collect();
        let records: Vec<&ImportRecord> = file
            .records
            .iter()
            .filter(|r| !left.contains(&r.id))
            .collect();

        let mut added: Vec<(&ImportRecord, NewRecord)> = vec![];
        for r in records.iter().copied() {
            if ids.contains_key(&r.id) {
                continue;
            }
            let id = if here.elsewhere.contains(&r.id) {
                Uuid::new_v4()
            } else {
                r.id
            };
            let task = match tasks.get(&r.record.task_id) {
                Some(t) => *t,
                None => {
                    let t = add_task(&mut tx, repo, file, r, &mut out).await?;
                    tasks.insert(r.record.task_id, t);
                    t
                }
            };
            let record = NewRecord {
                task_id: TaskId(task),
                supersedes: None,
                ..r.record.clone()
            };
            let row = RecordRow {
                id,
                created_at: Some(r.created_at),
                held: r.held.as_deref(),
                receipt_hex: None,
            };
            insert_record_row(&mut tx, &record, row, &r.anchor_hashes).await?;
            if r.held.is_none() {
                let change = record.change_id.clone();
                enqueue_record_upsert(&mut tx, repo, RecordId(id), &record, change).await?;
            }
            ids.insert(r.id, id);
            added.push((r, record));
        }

        // once every record is in: one may name a record that comes after it
        for (r, record) in &added {
            let Some(old) = r.record.supersedes.and_then(|old| ids.get(&old.0)) else {
                continue;
            };
            match superseded_task(&mut tx, repo, record, RecordId(*old)).await {
                Ok(old_task) => {
                    sqlx::query("UPDATE records SET supersedes = $2 WHERE id = $1")
                        .bind(ids[&r.id])
                        .bind(old)
                        .execute(&mut *tx)
                        .await
                        .map_err(serr)?;
                    if r.held.is_none() {
                        enqueue_supersede(&mut tx, repo, RecordId(*old), old_task).await?;
                    }
                }
                Err(AvError::Conflict(_) | AvError::IllegalState(_)) => out.both_stand += 1,
                Err(e) => return Err(e),
            }
        }
        out.added = added.len();

        let new: HashSet<Uuid> = added.iter().map(|(r, _)| ids[&r.id]).collect();
        let mut held: HashMap<Uuid, &str> = HashMap::new();
        for r in records.iter().copied() {
            let (id, Some(reason)) = (ids[&r.id], r.held.as_deref()) else {
                continue;
            };
            if here.removed.contains(&id) {
                continue;
            }
            if new.contains(&id) || (r.held_there && hold(&mut tx, repo, id, reason).await?) {
                held.insert(id, reason);
            }
        }
        out.held = held.len();

        import_verdicts(&mut tx, &records, &ids, &here.removed, &held, &mut out).await?;

        // last: from its first event on, this keeps every other writer of one waiting
        for (id, reason) in held {
            let task: Uuid = sqlx::query_scalar("SELECT task_id FROM records WHERE id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(serr)?;
            let task = Some(TaskId(task));
            let payload = json!({"record": RecordId(id), "reason": reason, "by": by});
            insert_event(&mut tx, repo, "record:held", task, None, payload).await?;
        }
        if out.added + out.held + out.verdicts > 0 {
            let payload = json!({"by": by, "records": out.added, "verdicts": out.verdicts});
            insert_event(&mut tx, repo, "records:imported", None, None, payload).await?;
        }
        if dry_run {
            tx.rollback().await.map_err(serr)?;
        } else {
            tx.commit().await.map_err(serr)?;
        }
        Ok(out)
    }
}

/// The task of `r`, made when this repository has none of its id.
async fn add_task(
    tx: &mut Tx<'_>,
    repo: &str,
    file: &ImportFile,
    r: &ImportRecord,
    out: &mut ImportCounts,
) -> Result<Uuid> {
    let id = r.record.task_id;
    let holder: Option<String> = sqlx::query_scalar("SELECT repo FROM tasks WHERE id = $1")
        .bind(id.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(serr)?;
    let id = match holder {
        Some(holder) if holder == repo => return Ok(id.0),
        Some(_) => Uuid::new_v4(),
        None => id.0,
    };
    let t = &file.tasks[&r.record.task_id];
    let base = if t.title == screen::HELD_TEXT {
        screen::HELD_SLUG.to_owned()
    } else {
        task_slug(&t.title)
    };
    let new = NewTask {
        repo: repo.to_owned(),
        title: t.title.clone(),
        goal: t.goal.clone(),
        owner_agent: t.owner_agent.clone(),
    };
    insert_task(tx, id, &new, &base, t.status, Some(r.created_at)).await?;
    out.tasks += 1;
    Ok(id)
}

/// Holds a record that was here, unless a person here held or released it before.
async fn hold(tx: &mut Tx<'_>, repo: &str, record: Uuid, reason: &str) -> Result<bool> {
    let done =
        sqlx::query("UPDATE records SET held_reason = $2 WHERE id = $1 AND held_reason IS NULL")
            .bind(record)
            .bind(reason)
            .execute(&mut **tx)
            .await
            .map_err(serr)?;
    if done.rows_affected() == 0 {
        return Ok(false);
    }
    show_superseded_again(tx, repo, record).await?;
    Ok(true)
}

/// The verdicts of the file on `records`, which are here now. `ids`: the file's ids to ours;
/// `removed`: the records a person removed, which get none and whose words the others lose;
/// `held`: the records this import holds.
async fn import_verdicts(
    tx: &mut Tx<'_>,
    records: &[&ImportRecord],
    ids: &HashMap<Uuid, Uuid>,
    removed: &HashSet<Uuid>,
    held: &HashMap<Uuid, &str>,
    out: &mut ImportCounts,
) -> Result<()> {
    let all: Vec<(Uuid, &ImportVerdict)> = records
        .iter()
        .filter(|r| !removed.contains(&ids[&r.id]))
        .flat_map(|r| r.verdicts.iter().map(|v| (ids[&r.id], v)))
        .collect();
    // evidence names a record as its file does
    let theirs = ids.iter().filter(|(_, id)| removed.contains(id));
    let gone: HashSet<String> = removed
        .iter()
        .chain(theirs.map(|(id, _)| id))
        .map(|id| id.simple().to_string())
        .collect();
    let on: Vec<Uuid> = ids.values().copied().collect();
    let named: Vec<Uuid> = all.iter().map(|(_, v)| v.id).collect();
    let rows: Vec<(Uuid, Uuid, DateTime<Utc>, String, String, bool)> = sqlx::query_as(&format!(
        "SELECT v.id, v.record_id, v.created_at, v.verdict, v.author_agent,
                {VERDICT_STATE} = 'proposed'
         FROM record_verdicts v WHERE v.record_id = ANY($1) OR v.id = ANY($2)"
    ))
    .bind(&on)
    .bind(&named)
    .fetch_all(&mut **tx)
    .await
    .map_err(serr)?;
    let mut on_record: HashMap<Uuid, Uuid> = HashMap::new();
    let mut copies = HashMap::new();
    let mut open: HashSet<Uuid> = HashSet::new();
    for (id, record, at, kind, author, proposed) in rows {
        on_record.insert(id, record);
        copies.insert((record, at, kind, author), id);
        if proposed {
            open.insert(id);
        }
    }

    // a retraction names a verdict: after the others
    let (back, first): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|(_, v)| v.verdict == "retracted");
    let mut vids: HashMap<Uuid, Uuid> = HashMap::new();
    let mut rules: Vec<Uuid> = vec![];
    for (record, v) in first.into_iter().chain(back) {
        if vids.contains_key(&v.id) {
            continue;
        }
        let facts = (
            record,
            v.created_at,
            v.verdict.clone(),
            v.author_agent.clone(),
        );
        let found = if on_record.get(&v.id) == Some(&record) {
            Some(v.id)
        } else {
            copies.get(&facts).copied()
        };
        // an agreed rule is a rule of the repository that agreed on it: a person here decides
        let reviews = || {
            v.reviews
                .iter()
                .filter(|w| v.verdict != "promote" || !w.agree)
        };
        if let Some(id) = found {
            vids.insert(v.id, id);
            if open.contains(&id) && reviews().next().is_some() {
                add_reviews(tx, id, reviews(), &gone).await?;
                out.verdicts += 1;
            }
            continue;
        }
        let (mut canonical, mut retracts, mut convention) = (None, None, None);
        let complete = match v.verdict.as_str() {
            "confirmed" | "disputed" | "outdated" | "suspect" => true,
            "duplicate" => {
                canonical = v.canonical.and_then(|c| ids.get(&c)).copied();
                canonical.is_some_and(|c| c != record)
            }
            "promote" => {
                convention = v.convention.as_ref();
                convention.is_some()
            }
            "retracted" => {
                retracts = v.retracts.and_then(|t| vids.get(&t)).copied();
                match retracts {
                    Some(t) if taken_back(tx, t).await? => continue,
                    Some(t) => !in_force(tx, t).await?,
                    None => false,
                }
            }
            // a `conflict` names a rule by a number of the repository it was written in
            _ => false,
        };
        if !complete {
            out.verdicts_left_out += 1;
            continue;
        }
        let id = if on_record.contains_key(&v.id) {
            Uuid::new_v4()
        } else {
            v.id
        };
        let (evidence, quoted) = unquoted(&v.evidence, &gone);
        let reason = if quoted || canonical.is_some_and(|c| removed.contains(&c)) {
            REMOVED_TEXT
        } else {
            &v.reason
        };
        let holds = v.holds && v.verdict == "suspect" && held.contains_key(&record);
        sqlx::query(
            "INSERT INTO record_verdicts (id, record_id, verdict, reason, canonical, retracts,
                                          evidence, anchor_hashes, author_agent, convention_text,
                                          scope_glob, holds, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(id)
        .bind(record)
        .bind(&v.verdict)
        .bind(reason)
        .bind(canonical)
        .bind(retracts)
        .bind(evidence)
        .bind(&v.anchor_hashes)
        .bind(&v.author_agent)
        .bind(convention.map(|c| &c.text))
        .bind(convention.map(|c| &c.scope_glob))
        .bind(holds)
        .bind(v.created_at)
        .execute(&mut **tx)
        .await
        .map_err(serr)?;
        add_reviews(tx, id, reviews(), &gone).await?;
        vids.insert(v.id, id);
        out.verdicts += 1;
        if v.verdict == "promote" {
            rules.push(id);
        }
    }
    let waiting: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM record_verdicts v
         WHERE v.id = ANY($1) AND {VERDICT_STATE} = 'proposed'"
    ))
    .bind(&rules)
    .fetch_one(&mut **tx)
    .await
    .map_err(serr)?;
    out.rules_waiting = waiting as usize;
    Ok(())
}

/// `evidence` without the words of the records `gone` (their ids in hex), and whether it had any.
fn unquoted(evidence: &Value, gone: &HashSet<String>) -> (Value, bool) {
    let mut evidence = evidence.clone();
    let mut any = false;
    for hex in gone {
        any |= blank(&mut evidence, hex);
    }
    (evidence, any)
}

async fn add_reviews(
    tx: &mut Tx<'_>,
    verdict: Uuid,
    reviews: impl Iterator<Item = &ImportReview>,
    gone: &HashSet<String>,
) -> Result<()> {
    for w in reviews {
        sqlx::query(
            "INSERT INTO verdict_reviews (verdict_id, reviewer, agree, evidence, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(verdict)
        .bind(&w.reviewer)
        .bind(w.agree)
        .bind(unquoted(&w.evidence, gone).0)
        .bind(w.created_at)
        .execute(&mut **tx)
        .await
        .map_err(serr)?;
    }
    Ok(())
}

async fn taken_back(tx: &mut Tx<'_>, verdict: Uuid) -> Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM record_verdicts WHERE retracts = $1)")
        .bind(verdict)
        .fetch_one(&mut **tx)
        .await
        .map_err(serr)
}

/// Whether `verdict` promoted a convention that is in force: taking it back would remove a rule.
async fn in_force(tx: &mut Tx<'_>, verdict: Uuid) -> Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM conventions WHERE source = $1 AND removed_at IS NULL)",
    )
    .bind(promoted_source(verdict))
    .fetch_one(&mut **tx)
    .await
    .map_err(serr)
}
