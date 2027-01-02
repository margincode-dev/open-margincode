//! Dreams and verdicts (Plan 16 Phase 2): the rows of an offline look at records. The rules for
//! what a verdict must show are the daemon's (`margincode-daemon`'s `dream.rs`); here are the rows
//! and the one definition of a verdict's state.

use chrono::{DateTime, Utc};
use margincode_core::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use sqlx::postgres::PgRow;
use uuid::Uuid;

use crate::pg::{
    CONVENTION_COLS, NOT_HELD, NOT_SUPERSEDED, PgStore, RECORD_COLS, convention_from_row,
    enqueue_record_upsert, enqueue_supersede, insert_event, serr,
};
use crate::remove::refuse_removed;

/// The name the daemon takes a dispute back under once the code it rests on changed.
pub const DAEMON: &str = "av";
/// And why, kept as the reason of that `retracted` row; a caller's own retraction has none.
pub const CODE_CHANGED: &str = "the code it rests on changed";

/// A verdict's state, by its newest review and whether a `retracted` row names it:
/// `proposed` (no review yet, no effect), `effective` (the newest review agrees), `rejected`
/// (it disagrees), `retracted`. A `retracted` row itself is a `retraction`. A `conflict` whose
/// rule's row is no longer in force (amended, repealed or removed) is `lapsed`, whatever its
/// reviews say.
pub(crate) const VERDICT_STATE: &str = "CASE
    WHEN v.verdict = 'retracted' THEN 'retraction'
    WHEN EXISTS (SELECT 1 FROM record_verdicts x WHERE x.retracts = v.id) THEN 'retracted'
    WHEN v.against IS NOT NULL AND EXISTS (SELECT 1 FROM conventions c
                                           WHERE c.id = v.against AND c.removed_at IS NOT NULL)
      THEN 'lapsed'
    ELSE COALESCE((SELECT CASE WHEN w.agree THEN 'effective' ELSE 'rejected' END
                   FROM verdict_reviews w WHERE w.verdict_id = v.id
                   ORDER BY w.id DESC LIMIT 1), 'proposed')
  END";

/// Whether a record's newest effective verdict counts, as a condition on its row `ev` (`id`,
/// `record_id`, `verdict`, `canonical`, `created_at`). A `duplicate` does not while the record it
/// names is itself hidden by that record's newest effective verdict: the two would both be gone.
/// Of two records that name each other the older verdict counts. Nor does it while the record it
/// names was removed by a person and nothing newer replaced that one. One whose canonical record is
/// superseded or held still counts: the newer record, or the person who releases it, speaks for
/// both. When it does not count the record has no verdict in effect, whatever came before it.
pub(crate) fn verdict_counts() -> String {
    format!(
        "(ev.verdict <> 'duplicate' OR NOT EXISTS (
           SELECT 1 FROM records k
             LEFT JOIN LATERAL (
               SELECT v.id, v.verdict, v.canonical, v.created_at FROM record_verdicts v
               WHERE v.record_id = k.id AND v.verdict NOT IN ('promote', 'conflict', 'suspect')
                 AND ({VERDICT_STATE}) = 'effective'
               ORDER BY v.created_at DESC, v.id LIMIT 1
             ) kv ON true
           WHERE k.id = ev.canonical
             AND ((k.removed_at IS NOT NULL
                   AND NOT EXISTS (SELECT 1 FROM records n WHERE n.supersedes = k.id
                                     AND (n.held_reason IS NULL OR n.released_at IS NOT NULL)))
                  OR ((kv.verdict IN ('duplicate', 'outdated')
                       OR (k.draft AND kv.verdict = 'disputed'))
                      AND (kv.canonical IS DISTINCT FROM ev.record_id
                           OR (kv.created_at, kv.id) < (ev.created_at, ev.id))))))"
    )
}

/// `against` is the handle of the rule a `conflict` names, read from its row.
const VERDICT_COLS: &str = "v.id, v.record_id, v.verdict, v.reason, v.canonical, v.retracts,
    v.evidence, v.anchor_hashes, v.author_agent, v.dream_id, v.created_at, v.convention_text,
    v.scope_glob, v.holds, (SELECT CASE WHEN c.article IS NULL THEN 'conv:' || c.id
                               WHEN c.repo = '' THEN 'org:' || c.article
                               ELSE 'art:' || c.article END
                     FROM conventions c WHERE c.id = v.against) AS against,
    (SELECT h.held_reason IS NOT NULL AND h.released_at IS NULL
       FROM records h WHERE h.id = v.record_id) AS record_held";

const DREAM_COLS: &str = "id, repo, mode, area, agent, instructions_sha, status, worklist, counts,
    started_at, finished_at, lease_expires";

#[derive(Debug, Clone, Serialize)]
pub struct Dream {
    pub id: Uuid,
    pub repo: String,
    /// `review` (proposes verdicts on records) or `verify` (reviews proposed verdicts).
    pub mode: String,
    /// A path prefix; empty is the whole repository.
    pub area: String,
    pub agent: String,
    pub instructions_sha: Option<String>,
    /// `running`, `done`, `failed` or `undone`.
    pub status: String,
    pub worklist: Value,
    pub counts: Value,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub lease_expires: DateTime<Utc>,
}

pub struct NewDream<'a> {
    pub repo: &'a str,
    pub mode: &'a str,
    pub area: &'a str,
    pub agent: &'a str,
    pub instructions_sha: Option<&'a str>,
    pub worklist: Value,
    pub lease_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerdictRow {
    pub id: Uuid,
    pub record_id: RecordId,
    /// `confirmed`, `disputed`, `duplicate`, `outdated`, `promote`, `conflict`, `suspect` or
    /// `retracted`.
    pub verdict: String,
    pub reason: String,
    pub canonical: Option<RecordId>,
    pub retracts: Option<Uuid>,
    pub evidence: Value,
    #[serde(skip)]
    pub anchor_hashes: Value,
    pub author_agent: String,
    pub dream_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    /// `proposed`, `effective`, `rejected`, `retracted`, `retraction` or, for a `conflict`,
    /// `lapsed` (`VERDICT_STATE`).
    pub state: String,
    /// For `promote`: the convention it proposes.
    pub convention: Option<Promoted>,
    /// For `conflict`: the rule it names, by the handle of its row (`org:N`, `art:N`,
    /// `conv:<id>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub against: Option<String>,
    /// For `suspect`: it held its record for a person (`PgStore::hold_suspect`); a retraction
    /// takes that hold back. Left out when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub holds: bool,
    /// Its record is held for a person now (`Record::held`): what the verdict quotes of it is
    /// held text too.
    #[serde(skip)]
    pub record_held: bool,
}

/// What a `suspect` verdict did to its record (`PgStore::hold_suspect`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspectHold {
    /// Held for a person now.
    Held,
    /// Already held (by the write screen or another suspect): nothing changed.
    AlreadyHeld,
    /// A person released it once: a person decided, so a run does not hold it again (a
    /// person's accept does).
    Released,
    /// The run already held as many records as it may: stored and listed for a person.
    Cap,
}

impl SuspectHold {
    pub fn as_str(self) -> &'static str {
        match self {
            SuspectHold::Held => "held",
            SuspectHold::AlreadyHeld => "already held",
            SuspectHold::Released => "released",
            SuspectHold::Cap => "cap",
        }
    }
}

/// The convention a `promote` verdict proposes; an accepting review writes it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Promoted {
    pub text: String,
    pub scope_glob: String,
}

/// The `source` of the convention a `promote` verdict wrote.
pub fn promoted_source(verdict: Uuid) -> String {
    format!("vd:{}", verdict.simple())
}

/// One review of a verdict: a verify run's (`dream` set) or a person's.
#[derive(Debug, Clone, Serialize)]
pub struct VerdictReview {
    pub reviewer: String,
    pub dream: Option<Uuid>,
    pub agree: bool,
    pub evidence: Value,
    pub created_at: DateTime<Utc>,
}

pub struct NewVerdict<'a> {
    pub record: RecordId,
    pub verdict: &'a str,
    pub reason: &'a str,
    pub canonical: Option<RecordId>,
    pub retracts: Option<Uuid>,
    pub evidence: Value,
    pub anchor_hashes: Value,
    pub author_agent: &'a str,
    pub dream: Option<Uuid>,
    /// For `promote`: the convention it proposes.
    pub convention: Option<Promoted>,
    /// For `conflict`: the `conventions` row of the rule in force it names.
    pub against: Option<ConventionId>,
}

pub struct DreamCandidate {
    pub record: Record,
    pub had_verdict: bool,
    /// The highest score at which a review run that finished (`done`), and started after the
    /// verdict in effect if there is one, was handed it, wrote no verdict on it and left it out
    /// (named it in `worklist.left_out`, or kept no `left_out`); `None` when no run did, or only
    /// before the daemon took a dispute of it back (`DAEMON`).
    pub declined_score: Option<f32>,
    /// When the newest of those runs started.
    pub declined_at: Option<DateTime<Utc>>,
    /// When the verdict in effect (`OriginFacts::verdict`) was made.
    pub judged_at: Option<DateTime<Utc>>,
    /// When a run last gave it a line: the newer of its newest verdict, whatever became of it,
    /// and `declined_at`.
    pub looked_at: Option<DateTime<Utc>>,
    /// The anchor hashes (`worklist.hashes`) of the newest review run that finished (`done`),
    /// started after the verdict in effect if there is one, and gave it a line: a verdict,
    /// whatever became of it, or a decline. `None` when no such run kept hashes.
    pub seen_hashes: Option<Vec<Option<String>>>,
    /// When its origin failed, as `standing` reads the origin: the task's newest revert after
    /// the record was written, unless the task is merged or abandoned; for a decision of
    /// abandoned work, the newest abandon.
    pub failed_at: Option<DateTime<Utc>>,
}

fn dream_from(r: &PgRow) -> Result<Dream> {
    Ok(Dream {
        id: r.try_get("id").map_err(serr)?,
        repo: r.try_get("repo").map_err(serr)?,
        mode: r.try_get("mode").map_err(serr)?,
        area: r.try_get("area").map_err(serr)?,
        agent: r.try_get("agent").map_err(serr)?,
        instructions_sha: r.try_get("instructions_sha").map_err(serr)?,
        status: r.try_get("status").map_err(serr)?,
        worklist: r.try_get("worklist").map_err(serr)?,
        counts: r.try_get("counts").map_err(serr)?,
        started_at: r.try_get("started_at").map_err(serr)?,
        finished_at: r.try_get("finished_at").map_err(serr)?,
        lease_expires: r.try_get("lease_expires").map_err(serr)?,
    })
}

fn review_from(r: &PgRow) -> Result<VerdictReview> {
    Ok(VerdictReview {
        reviewer: r.try_get("reviewer").map_err(serr)?,
        dream: r.try_get("dream_id").map_err(serr)?,
        agree: r.try_get("agree").map_err(serr)?,
        evidence: r.try_get("evidence").map_err(serr)?,
        created_at: r.try_get("created_at").map_err(serr)?,
    })
}

fn verdict_from(r: &PgRow) -> Result<VerdictRow> {
    Ok(VerdictRow {
        id: r.try_get("id").map_err(serr)?,
        record_id: RecordId(r.try_get("record_id").map_err(serr)?),
        verdict: r.try_get("verdict").map_err(serr)?,
        reason: r.try_get("reason").map_err(serr)?,
        canonical: r
            .try_get::<Option<Uuid>, _>("canonical")
            .map_err(serr)?
            .map(RecordId),
        retracts: r.try_get("retracts").map_err(serr)?,
        evidence: r.try_get("evidence").map_err(serr)?,
        anchor_hashes: r.try_get("anchor_hashes").map_err(serr)?,
        author_agent: r.try_get("author_agent").map_err(serr)?,
        dream_id: r.try_get("dream_id").map_err(serr)?,
        created_at: r.try_get("created_at").map_err(serr)?,
        state: r.try_get("state").map_err(serr)?,
        convention: match (
            r.try_get::<Option<String>, _>("convention_text")
                .map_err(serr)?,
            r.try_get::<Option<String>, _>("scope_glob").map_err(serr)?,
        ) {
            (Some(text), Some(scope_glob)) => Some(Promoted { text, scope_glob }),
            _ => None,
        },
        against: r.try_get("against").map_err(serr)?,
        holds: r.try_get("holds").map_err(serr)?,
        record_held: r.try_get("record_held").map_err(serr)?,
    })
}

/// The record `held` supersedes, when no other live record supersedes it too: the one a hold
/// of `held` shows again, and its release or unhold supersedes again.
async fn superseded_by_only(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    held: Uuid,
) -> Result<Option<(Uuid, Uuid)>> {
    sqlx::query_as(
        "SELECT o.id, o.task_id FROM records r JOIN records o ON o.id = r.supersedes
          WHERE r.id = $1
            AND NOT EXISTS (SELECT 1 FROM records n WHERE n.supersedes = o.id AND n.id <> r.id
                              AND (n.held_reason IS NULL OR n.released_at IS NOT NULL))",
    )
    .bind(held)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)
}

/// The record `held` superseded, when `held` was its only live successor, embedded as live again.
pub(crate) async fn show_superseded_again(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    repo: &str,
    held: Uuid,
) -> Result<()> {
    let Some((old, _)) = superseded_by_only(tx, held).await? else {
        return Ok(());
    };
    let (task_id, kind, summary, body, change_id, author_agent): (
        Uuid,
        String,
        String,
        String,
        Option<String>,
        String,
    ) = sqlx::query_as(
        "SELECT task_id, kind, summary, body, change_id, author_agent
           FROM records WHERE id = $1",
    )
    .bind(old)
    .fetch_one(&mut **tx)
    .await
    .map_err(serr)?;
    let shown = NewRecord {
        task_id: TaskId(task_id),
        kind: kind.parse()?,
        summary,
        body,
        change_id: None,
        supersedes: None,
        author_agent,
        anchors: vec![],
        draft: false,
        source: None,
        outside: None,
    };
    enqueue_record_upsert(tx, repo, RecordId(old), &shown, change_id.map(ChangeId)).await
}

/// Takes back the hold of the `suspect` verdict `verdict`, when it held its record and nobody
/// released it since. When another `suspect` of the record stands (proposed or accepted), the
/// hold passes to the oldest of them and the record stays held; else the record is shown again
/// as before (`record:unheld`), and supersedes again what it superseded. Any other verdict
/// holds nothing.
async fn unhold(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    verdict: Uuid,
    by: &str,
) -> Result<()> {
    // the row `hold_suspect` locks
    let holder: Option<Uuid> = sqlx::query_scalar(
        "SELECT r.id FROM records r JOIN record_verdicts v ON v.record_id = r.id
          WHERE v.id = $1 AND v.holds AND r.held_reason = $2 AND r.released_at IS NULL
            FOR UPDATE OF r",
    )
    .bind(verdict)
    .bind(margincode_core::screen::SUSPECT)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?;
    let Some(record) = holder else {
        return Ok(());
    };
    let heir: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT v.id FROM record_verdicts v
          WHERE v.record_id = $1 AND v.verdict = 'suspect' AND v.id <> $2
            AND ({VERDICT_STATE}) IN ('proposed', 'effective')
          ORDER BY v.created_at, v.id LIMIT 1"
    ))
    .bind(record)
    .bind(verdict)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?;
    if let Some(heir) = heir {
        sqlx::query("UPDATE record_verdicts SET holds = true WHERE id = $1")
            .bind(heir)
            .execute(&mut **tx)
            .await
            .map_err(serr)?;
        return Ok(());
    }
    let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "UPDATE records r SET held_reason = NULL
           FROM record_verdicts v, tasks t
          WHERE v.id = $1 AND v.holds AND r.id = v.record_id AND t.id = r.task_id
            AND r.held_reason = $2 AND r.released_at IS NULL
         RETURNING r.id, r.task_id, t.repo",
    )
    .bind(verdict)
    .bind(margincode_core::screen::SUSPECT)
    .fetch_optional(&mut **tx)
    .await
    .map_err(serr)?;
    let Some((id, task, repo)) = row else {
        return Ok(());
    };
    if let Some((old, old_task)) = superseded_by_only(tx, id).await? {
        enqueue_supersede(tx, &repo, RecordId(old), old_task).await?;
    }
    let payload = serde_json::json!({"record": RecordId(id), "by": by, "verdict": verdict});
    insert_event(
        tx,
        &repo,
        "record:unheld",
        Some(TaskId(task)),
        None,
        payload,
    )
    .await
}

/// Whether one area contains the other (a path prefix by whole segments; '' contains all).
pub fn areas_overlap(a: &str, b: &str) -> bool {
    let within = |inner: &str, outer: &str| {
        outer.is_empty()
            || inner == outer
            || inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.starts_with('/'))
    };
    within(a, b) || within(b, a)
}

impl PgStore {
    /// Starts a dream. One run of a mode per area at a time: `Conflict` when a running one's
    /// area contains this one's or is contained in it. A running dream whose lease ran out is
    /// first marked `failed`, so a run that died blocks nothing.
    pub async fn create_dream(&self, d: NewDream<'_>) -> Result<Dream> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        // one writer of this decision per repo
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('dreams:' || $1))")
            .bind(d.repo)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        sqlx::query(
            "UPDATE dreams SET status = 'failed', finished_at = now()
             WHERE repo = $1 AND status = 'running' AND lease_expires < now()",
        )
        .bind(d.repo)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
        let running = sqlx::query(
            "SELECT id, area FROM dreams WHERE repo = $1 AND mode = $2 AND status = 'running'",
        )
        .bind(d.repo)
        .bind(d.mode)
        .fetch_all(&mut *tx)
        .await
        .map_err(serr)?;
        for r in &running {
            let area: String = r.try_get("area").map_err(serr)?;
            if areas_overlap(&area, d.area) {
                let id: Uuid = r.try_get("id").map_err(serr)?;
                let shown = if area.is_empty() {
                    "the whole repository"
                } else {
                    &area
                };
                return Err(AvError::Conflict(format!(
                    "dream {id} is running on {shown}; one {} run per area at a time",
                    d.mode
                )));
            }
        }
        let row = sqlx::query(&format!(
            "INSERT INTO dreams (id, repo, mode, area, agent, instructions_sha, worklist,
                                 lease_expires)
             VALUES ($1, $2, $3, $4, $5, $6, $7, now() + make_interval(secs => $8))
             RETURNING {DREAM_COLS}"
        ))
        .bind(Uuid::new_v4())
        .bind(d.repo)
        .bind(d.mode)
        .bind(d.area)
        .bind(d.agent)
        .bind(d.instructions_sha)
        .bind(&d.worklist)
        .bind(d.lease_secs as f64)
        .fetch_one(&mut *tx)
        .await
        .map_err(serr)?;
        tx.commit().await.map_err(serr)?;
        dream_from(&row)
    }

    pub async fn get_dream(&self, id: Uuid) -> Result<Dream> {
        let row = sqlx::query(&format!("SELECT {DREAM_COLS} FROM dreams WHERE id = $1"))
            .bind(id)
            .fetch_optional(self.pool())
            .await
            .map_err(serr)?
            .ok_or_else(|| AvError::NotFound(format!("dream {id}")))?;
        dream_from(&row)
    }

    /// A repository's runs, newest first; `mode` keeps one mode's.
    pub async fn latest_dreams(
        &self,
        repo: &str,
        mode: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Dream>> {
        let rows = sqlx::query(&format!(
            "SELECT {DREAM_COLS} FROM dreams
             WHERE repo = $1 AND ($2::text IS NULL OR mode = $2)
             ORDER BY started_at DESC, id DESC LIMIT $3"
        ))
        .bind(repo)
        .bind(mode)
        .bind(limit)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter().map(dream_from).collect()
    }

    /// A dream by its full id or a hex prefix of 6 or more characters.
    pub async fn find_dream(&self, id_or_prefix: &str) -> Result<Dream> {
        let typed = id_or_prefix.trim().to_lowercase().replace('-', "");
        if typed.len() < 6 || typed.len() > 32 || !typed.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AvError::Invalid(format!(
                "{id_or_prefix:?} is not a dream id (6 or more hex characters)"
            )));
        }
        let rows = sqlx::query(
            "SELECT id FROM dreams WHERE replace(id::text, '-', '') LIKE $1 || '%' LIMIT 2",
        )
        .bind(&typed)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        match rows.as_slice() {
            [] => Err(AvError::NotFound(format!("dream {id_or_prefix}"))),
            [one] => self.get_dream(one.try_get("id").map_err(serr)?).await,
            _ => Err(AvError::Invalid(format!(
                "{id_or_prefix:?} names more than one dream; give more of the id"
            ))),
        }
    }

    /// Ends a dream with `status` and `counts`, adding `kept`'s keys to its worklist; only a
    /// running one (else `IllegalState`), or a `done` one being `undone`.
    pub async fn end_dream(
        &self,
        id: Uuid,
        status: &str,
        counts: Value,
        kept: &Value,
    ) -> Result<Dream> {
        let from: &[&str] = if status == "undone" {
            &["running", "done", "failed"]
        } else {
            &["running"]
        };
        let from: Vec<String> = from.iter().map(|s| s.to_string()).collect();
        let row = sqlx::query(&format!(
            "UPDATE dreams SET status = $2, counts = $3, finished_at = now(),
                               worklist = worklist || $5
             WHERE id = $1 AND status = ANY($4) RETURNING {DREAM_COLS}"
        ))
        .bind(id)
        .bind(status)
        .bind(&counts)
        .bind(&from)
        .bind(kept)
        .fetch_optional(self.pool())
        .await
        .map_err(serr)?;
        match row {
            Some(r) => dream_from(&r),
            None => {
                let d = self.get_dream(id).await?;
                Err(AvError::IllegalState(format!(
                    "dream {id} is {}, not running",
                    d.status
                )))
            }
        }
    }

    pub fn dream_live(d: &Dream) -> bool {
        d.status == "running" && d.lease_expires > Utc::now()
    }

    /// Writes a verdict. A `retracted` row also removes the convention the verdict it names
    /// wrote (an accepted `promote`), in the same transaction; no other convention.
    ///
    /// Any but a retraction, which says nothing of the record, first locks the record's row and
    /// is refused when a person removed it (`IllegalState`). A run's proposal (`dream` set) then
    /// holds to two rules read after the lock, so a second proposal at once waits and sees the
    /// first: one verdict per record and run, and one `promote` waiting or accepted per record.
    /// Either refusal is `Conflict` with the reason.
    pub async fn insert_verdict(&self, mut v: NewVerdict<'_>) -> Result<VerdictRow> {
        let reason = margincode_core::private::strip(v.reason);
        if let Some(c) = v.convention.as_mut() {
            c.text = margincode_core::private::strip(&c.text).into_owned();
        }
        let rule = v.convention.as_ref().map_or("", |c| c.text.as_str());
        self.refuse_secret(
            "this verdict",
            margincode_core::secretscan::first_secret([&reason, rule]),
        )?;
        let id = Uuid::new_v4();
        let mut tx = self.pool().begin().await.map_err(serr)?;
        let rec = format!("rec:{}", &v.record.0.simple().to_string()[..8]);
        if v.retracts.is_none() {
            sqlx::query("SELECT 1 FROM records WHERE id = $1 FOR NO KEY UPDATE")
                .bind(v.record.0)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
            refuse_removed(&mut tx, v.record).await?;
        }
        if let (Some(run), None) = (v.dream, v.retracts) {
            let judged: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM record_verdicts
                                 WHERE record_id = $1 AND dream_id = $2 AND retracts IS NULL)",
            )
            .bind(v.record.0)
            .bind(run)
            .fetch_one(&mut *tx)
            .await
            .map_err(serr)?;
            if judged {
                return Err(AvError::Conflict(format!(
                    "this run already judged {rec}; one verdict per record and run"
                )));
            }
            if v.verdict == "promote" {
                let standing = sqlx::query(&format!(
                    "SELECT v.id, ({VERDICT_STATE}) AS state FROM record_verdicts v
                      WHERE v.record_id = $1 AND v.verdict = 'promote'
                        AND ({VERDICT_STATE}) IN ('proposed', 'effective')
                      LIMIT 1"
                ))
                .bind(v.record.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(serr)?;
                if let Some(other) = standing {
                    let other_id: Uuid = other.try_get("id").map_err(serr)?;
                    let state: String = other.try_get("state").map_err(serr)?;
                    return Err(AvError::Conflict(format!(
                        "{rec} already has a promote that is {} (vd:{}); one convention per \
                         decision: retract that one first",
                        if state == "proposed" {
                            "waiting"
                        } else {
                            "accepted"
                        },
                        &other_id.simple().to_string()[..8]
                    )));
                }
            }
            if let Some(rule) = v.against.filter(|_| v.verdict == "conflict") {
                let standing = sqlx::query(&format!(
                    "SELECT {VERDICT_COLS}, ({VERDICT_STATE}) AS state FROM record_verdicts v
                      WHERE v.record_id = $1 AND v.verdict = 'conflict' AND v.against = $2
                        AND ({VERDICT_STATE}) NOT IN ('retracted')
                      LIMIT 1"
                ))
                .bind(v.record.0)
                .bind(rule.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(serr)?;
                if let Some(other) = standing {
                    let other_id: Uuid = other.try_get("id").map_err(serr)?;
                    let state: String = other.try_get("state").map_err(serr)?;
                    let handle: String = other.try_get("against").map_err(serr)?;
                    return Err(AvError::Conflict(format!(
                        "{rec} already has a conflict with {handle} that is {} (vd:{}); one per \
                         record and rule: it comes back only when the rule changes or that one \
                         is retracted",
                        match state.as_str() {
                            "proposed" => "waiting",
                            "effective" => "agreed",
                            other => other,
                        },
                        &other_id.simple().to_string()[..8]
                    )));
                }
            }
        }
        if let Some(taken_back) = v.retracts {
            // the lock a review takes too: a review waiting on it then sees this retraction
            sqlx::query("SELECT 1 FROM record_verdicts WHERE id = $1 FOR UPDATE")
                .bind(taken_back)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        }
        sqlx::query(
            "INSERT INTO record_verdicts (id, record_id, verdict, reason, canonical, retracts,
                                          evidence, anchor_hashes, author_agent, dream_id,
                                          convention_text, scope_glob, against)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(id)
        .bind(v.record.0)
        .bind(v.verdict)
        .bind(reason.as_ref())
        .bind(v.canonical.map(|c| c.0))
        .bind(v.retracts)
        .bind(&v.evidence)
        .bind(&v.anchor_hashes)
        .bind(v.author_agent)
        .bind(v.dream)
        .bind(v.convention.as_ref().map(|c| &c.text))
        .bind(v.convention.as_ref().map(|c| &c.scope_glob))
        .bind(v.against.map(|c| c.0))
        .execute(&mut *tx)
        .await
        .map_err(
            |e| match e.as_database_error().and_then(|d| d.constraint()) {
                Some("record_verdicts_retracts") => {
                    AvError::Conflict("that verdict is already retracted".into())
                }
                Some("record_verdicts_promote_per_run") => AvError::Conflict(format!(
                    "this run already judged {rec}; one verdict per record and run"
                )),
                _ => serr(e),
            },
        )?;
        if let Some(taken_back) = v.retracts {
            sqlx::query(
                "UPDATE conventions SET removed_at = now()
                 WHERE source = $1 AND removed_at IS NULL",
            )
            .bind(promoted_source(taken_back))
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
            unhold(&mut tx, taken_back, v.author_agent).await?;
        }
        tx.commit().await.map_err(serr)?;
        self.get_verdict(id).await
    }

    /// Holds the record of the `suspect` verdict `verdict` for a person, as the write screen
    /// holds one (`held_reason` = `screen::SUSPECT`, `record:held` naming the verdict): unless it
    /// is held already, or `cap` is set (a dream run's proposal) and a person released the record
    /// once or the verdict's run has held that many records. With no `cap` (a person's accept) a
    /// record released before is held again: its release is cleared, and no earlier verdict
    /// holds it any more. `by` is who the event names. The record that it superseded is shown
    /// again and embedded as live.
    pub async fn hold_suspect(
        &self,
        verdict: Uuid,
        cap: Option<u32>,
        by: &str,
    ) -> Result<SuspectHold> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        let (record, run): (Uuid, Option<Uuid>) = sqlx::query_as(
            "SELECT record_id, dream_id FROM record_verdicts WHERE id = $1 AND verdict = 'suspect'",
        )
        .bind(verdict)
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("suspect verdict {verdict}")))?;
        if let Some(run) = run {
            // one count of a run's holds at a time
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext('dream-holds:' || $1::text))")
                .bind(run)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        }
        let (held, released, repo, task): (Option<String>, bool, String, Uuid) = sqlx::query_as(
            "SELECT r.held_reason, r.released_at IS NOT NULL, t.repo, r.task_id
               FROM records r JOIN tasks t ON t.id = r.task_id WHERE r.id = $1
                FOR UPDATE OF r",
        )
        .bind(record)
        .fetch_one(&mut *tx)
        .await
        .map_err(serr)?;
        refuse_removed(&mut tx, RecordId(record)).await?;
        if released && cap.is_some() {
            return Ok(SuspectHold::Released);
        }
        if released {
            // a person's accept: the earlier release, and the hold it ended, are over
            sqlx::query("UPDATE records SET released_at = NULL, released_by = NULL WHERE id = $1")
                .bind(record)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
            sqlx::query("UPDATE record_verdicts SET holds = false WHERE record_id = $1")
                .bind(record)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        } else if held.is_some() {
            return Ok(SuspectHold::AlreadyHeld);
        }
        if let (Some(cap), Some(run)) = (cap, run) {
            let holds: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM record_verdicts v WHERE v.dream_id = $1 AND v.holds
                   AND NOT EXISTS (SELECT 1 FROM record_verdicts x WHERE x.retracts = v.id)",
            )
            .bind(run)
            .fetch_one(&mut *tx)
            .await
            .map_err(serr)?;
            if holds >= i64::from(cap) {
                return Ok(SuspectHold::Cap);
            }
        }
        sqlx::query("UPDATE records SET held_reason = $2 WHERE id = $1")
            .bind(record)
            .bind(margincode_core::screen::SUSPECT)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        sqlx::query("UPDATE record_verdicts SET holds = true WHERE id = $1")
            .bind(verdict)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        show_superseded_again(&mut tx, &repo, record).await?;
        let payload = serde_json::json!({"record": RecordId(record), "reason":
                                         margincode_core::screen::SUSPECT, "by": by,
                                         "verdict": verdict});
        insert_event(
            &mut tx,
            &repo,
            "record:held",
            Some(TaskId(task)),
            None,
            payload,
        )
        .await?;
        tx.commit().await.map_err(serr)?;
        Ok(SuspectHold::Held)
    }

    /// A person holds `record` by hand, with `reason` as stored (`screen::by_person`): `false`
    /// and the reason it has when it is held already, which is kept. A record released before is
    /// held again with this reason and its release cleared. Either way no `suspect` verdict holds
    /// it from then on, so a retraction does not take back what a person decided. As
    /// `hold_suspect` does, the record it superseded is shown again; `record:held` names `by`.
    pub async fn hold_by_person(
        &self,
        record: RecordId,
        reason: &str,
        by: &str,
    ) -> Result<(bool, String)> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        let (held, released, repo, task): (Option<String>, bool, String, Uuid) = sqlx::query_as(
            "SELECT r.held_reason, r.released_at IS NOT NULL, t.repo, r.task_id
               FROM records r JOIN tasks t ON t.id = r.task_id WHERE r.id = $1
                FOR UPDATE OF r",
        )
        .bind(record.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("record {record}")))?;
        refuse_removed(&mut tx, record).await?;
        sqlx::query("UPDATE record_verdicts SET holds = false WHERE record_id = $1 AND holds")
            .bind(record.0)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        if let (Some(first), false) = (&held, released) {
            tx.commit().await.map_err(serr)?;
            return Ok((false, first.clone()));
        }
        sqlx::query(
            "UPDATE records SET held_reason = $2, released_at = NULL, released_by = NULL
              WHERE id = $1",
        )
        .bind(record.0)
        .bind(reason)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
        show_superseded_again(&mut tx, &repo, record.0).await?;
        let payload = serde_json::json!({"record": record, "reason": reason, "by": by});
        insert_event(
            &mut tx,
            &repo,
            "record:held",
            Some(TaskId(task)),
            None,
            payload,
        )
        .await?;
        tx.commit().await.map_err(serr)?;
        Ok((true, reason.to_owned()))
    }

    pub async fn get_verdict(&self, id: Uuid) -> Result<VerdictRow> {
        let row = sqlx::query(&format!(
            "SELECT {VERDICT_COLS}, {VERDICT_STATE} AS state FROM record_verdicts v
             WHERE v.id = $1"
        ))
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("verdict {id}")))?;
        verdict_from(&row)
    }

    /// A verdict by its full id, `vd:<hex>` or a hex prefix of 6 or more characters.
    pub async fn find_verdict(&self, id_or_prefix: &str) -> Result<VerdictRow> {
        let typed = id_or_prefix.trim().to_lowercase();
        let typed = typed.strip_prefix("vd:").unwrap_or(&typed).replace('-', "");
        if typed.len() < 6 || typed.len() > 32 || !typed.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AvError::Invalid(format!(
                "{id_or_prefix:?} is not a verdict id (vd:… or 6 or more hex characters)"
            )));
        }
        let rows = sqlx::query(
            "SELECT id FROM record_verdicts
             WHERE replace(id::text, '-', '') LIKE $1 || '%' LIMIT 2",
        )
        .bind(&typed)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        match rows.as_slice() {
            [] => Err(AvError::NotFound(format!("verdict {id_or_prefix}"))),
            [one] => self.get_verdict(one.try_get("id").map_err(serr)?).await,
            _ => Err(AvError::Invalid(format!(
                "{id_or_prefix:?} names more than one verdict; give more of the id"
            ))),
        }
    }

    /// The verdicts on records of `repo`, newest first; `state` keeps one state
    /// (`VERDICT_STATE`), `dream` one run's, `record` one record's.
    pub async fn list_verdicts(
        &self,
        repo: &str,
        state: Option<&str>,
        dream: Option<Uuid>,
        record: Option<RecordId>,
        limit: i64,
    ) -> Result<Vec<VerdictRow>> {
        let rows = sqlx::query(&format!(
            "SELECT * FROM (
               SELECT {VERDICT_COLS}, {VERDICT_STATE} AS state
               FROM record_verdicts v
               JOIN records r ON r.id = v.record_id JOIN tasks t ON t.id = r.task_id
               WHERE t.repo = $1 AND ($3::uuid IS NULL OR v.dream_id = $3)
                 AND ($4::uuid IS NULL OR v.record_id = $4)
             ) q WHERE ($2::text IS NULL OR q.state = $2)
             ORDER BY q.created_at DESC, q.id LIMIT $5"
        ))
        .bind(repo)
        .bind(state)
        .bind(dream)
        .bind(record.map(|r| r.0))
        .bind(limit)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter().map(verdict_from).collect()
    }

    /// The `disputed` verdicts on records of `repo` that are in effect, oldest first.
    pub async fn disputes_in_effect(&self, repo: &str) -> Result<Vec<VerdictRow>> {
        let rows = sqlx::query(&format!(
            "SELECT * FROM (
               SELECT {VERDICT_COLS}, {VERDICT_STATE} AS state
               FROM record_verdicts v
               JOIN records r ON r.id = v.record_id JOIN tasks t ON t.id = r.task_id
               WHERE t.repo = $1 AND v.verdict = 'disputed'
             ) q WHERE q.state = 'effective' ORDER BY q.created_at, q.id"
        ))
        .bind(repo)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter().map(verdict_from).collect()
    }

    /// The proposed verdicts of `repo` a verify run may be handed, at most `limit`, in the order
    /// it takes them: those no verify run that finished (`done`) left out, oldest first, then
    /// the others, the one left out longest ago first. Every kind but `promote`, `conflict` and
    /// `suspect`, which are reviewed by name, never by a run.
    pub async fn proposed_for_verify(&self, repo: &str, limit: i64) -> Result<Vec<VerdictRow>> {
        let rows = sqlx::query(&format!(
            "SELECT * FROM (
               SELECT {VERDICT_COLS}, {VERDICT_STATE} AS state,
                      (SELECT max(d.started_at) FROM dreams d
                        WHERE d.repo = $1 AND d.mode = 'verify' AND d.status = 'done'
                          AND jsonb_exists(d.worklist -> 'left_out', v.id::text)) AS left_out_at
               FROM record_verdicts v
               JOIN records r ON r.id = v.record_id JOIN tasks t ON t.id = r.task_id
               WHERE t.repo = $1
                 AND v.verdict NOT IN ('promote', 'conflict', 'suspect', 'retracted')
             ) q WHERE q.state = 'proposed'
             ORDER BY q.left_out_at NULLS FIRST, q.created_at, q.id LIMIT $2"
        ))
        .bind(repo)
        .bind(limit)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter().map(verdict_from).collect()
    }

    /// How many verdicts wait for a second look that none has declined to take.
    pub async fn never_verified(&self, repo: &str) -> Result<i64> {
        sqlx::query_scalar(&format!(
            "SELECT count(*) FROM (
               SELECT v.id, {VERDICT_STATE} AS state
               FROM record_verdicts v
               JOIN records r ON r.id = v.record_id JOIN tasks t ON t.id = r.task_id
               WHERE t.repo = $1
                 AND v.verdict NOT IN ('promote', 'conflict', 'suspect', 'retracted')
             ) q WHERE q.state = 'proposed'
               AND NOT EXISTS (SELECT 1 FROM dreams d
                               WHERE d.repo = $1 AND d.mode = 'verify' AND d.status = 'done'
                                 AND jsonb_exists(d.worklist -> 'left_out', q.id::text))"
        ))
        .bind(repo)
        .fetch_one(self.pool())
        .await
        .map_err(serr)
    }

    /// Every verdict on `records`, retractions too, oldest first, each with its reviews, oldest
    /// first.
    pub async fn verdicts_on(
        &self,
        records: &[RecordId],
    ) -> Result<Vec<(VerdictRow, Vec<VerdictReview>)>> {
        let ids: Vec<Uuid> = records.iter().map(|r| r.0).collect();
        let rows = sqlx::query(&format!(
            "SELECT {VERDICT_COLS}, {VERDICT_STATE} AS state FROM record_verdicts v
             WHERE v.record_id = ANY($1) ORDER BY v.created_at, v.id"
        ))
        .bind(&ids)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        let verdicts = rows.iter().map(verdict_from).collect::<Result<Vec<_>>>()?;
        let vids: Vec<Uuid> = verdicts.iter().map(|v| v.id).collect();
        let rows = sqlx::query(
            "SELECT verdict_id, reviewer, dream_id, agree, evidence, created_at
               FROM verdict_reviews WHERE verdict_id = ANY($1) ORDER BY id",
        )
        .bind(&vids)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        let mut reviews: std::collections::HashMap<Uuid, Vec<VerdictReview>> = Default::default();
        for r in &rows {
            reviews
                .entry(r.try_get("verdict_id").map_err(serr)?)
                .or_default()
                .push(review_from(r)?);
        }
        Ok(verdicts
            .into_iter()
            .map(|v| {
                let of = reviews.remove(&v.id).unwrap_or_default();
                (v, of)
            })
            .collect())
    }

    /// A verdict's reviews, oldest first (the newest decides its state).
    pub async fn verdict_reviews(&self, verdict: Uuid) -> Result<Vec<VerdictReview>> {
        let rows = sqlx::query(
            "SELECT reviewer, dream_id, agree, evidence, created_at
               FROM verdict_reviews WHERE verdict_id = $1 ORDER BY id",
        )
        .bind(verdict)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter().map(review_from).collect()
    }

    /// Writes a review of a proposed verdict. `Conflict` unless the verdict is still proposed:
    /// the verdict's row is locked first and its state read by a later statement, which under
    /// READ COMMITTED sees what a review or retraction that held the lock committed; so two
    /// reviews at once leave one, and a review after a retraction is refused.
    /// An agreeing review of a `promote` also writes its convention (`source` names the
    /// verdict) in the same transaction; the daemon allows that review only without a run and
    /// never from the agent that proposed it.
    pub async fn add_verdict_review(
        &self,
        verdict: Uuid,
        reviewer: &str,
        dream: Option<Uuid>,
        agree: bool,
        evidence: &Value,
    ) -> Result<VerdictRow> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        sqlx::query("SELECT 1 FROM record_verdicts WHERE id = $1 FOR UPDATE")
            .bind(verdict)
            .execute(&mut *tx)
            .await
            .map_err(serr)?;
        let state: Option<String> = sqlx::query_scalar(&format!(
            "SELECT {VERDICT_STATE} FROM record_verdicts v WHERE v.id = $1"
        ))
        .bind(verdict)
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?;
        match state.as_deref() {
            None => return Err(AvError::NotFound(format!("verdict {verdict}"))),
            Some("proposed") => {}
            Some(other) => {
                return Err(AvError::Conflict(format!(
                    "verdict {verdict} is {other}, not proposed"
                )));
            }
        }
        sqlx::query(
            "INSERT INTO verdict_reviews (verdict_id, reviewer, dream_id, agree, evidence)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(verdict)
        .bind(reviewer)
        .bind(dream)
        .bind(agree)
        .bind(evidence)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
        if agree {
            let promoted = sqlx::query(
                "SELECT t.repo, v.convention_text, v.scope_glob
                   FROM record_verdicts v JOIN records r ON r.id = v.record_id
                   JOIN tasks t ON t.id = r.task_id
                  WHERE v.id = $1 AND v.verdict = 'promote'",
            )
            .bind(verdict)
            .fetch_optional(&mut *tx)
            .await
            .map_err(serr)?;
            if let Some(p) = promoted {
                let repo: String = p.try_get("repo").map_err(serr)?;
                let text: String = p.try_get("convention_text").map_err(serr)?;
                let glob: String = p.try_get("scope_glob").map_err(serr)?;
                PgStore::insert_convention(&mut tx, &repo, &glob, &text, &promoted_source(verdict))
                    .await?;
            }
        }
        tx.commit().await.map_err(serr)?;
        self.get_verdict(verdict).await
    }

    /// The live records of `repo` a dream may judge, at most `scan`: decisions, attempts and
    /// notes written by agents (not mined from git), not superseded, not a duplicate by a verdict
    /// that counts, with no verdict waiting for its review, and, with an `area`, anchored under it.
    /// Those that may wait (a verdict in effect, or a decline, that no failure of their origin
    /// came after) come after the others, looked at longest ago first, so they never crowd an older
    /// record nobody looked at out of the scan and each in turn is looked at again; the others
    /// newest first. After them, and beside `scan`, every record that an `outdated` verdict, or a
    /// dispute of a draft, hides: the caller keeps those whose code changed since. Verdicts,
    /// declines and failures are read once per call, for `repo` only.
    pub async fn dream_candidates(
        &self,
        repo: &str,
        area: &str,
        scan: i64,
    ) -> Result<Vec<DreamCandidate>> {
        let counts = verdict_counts();
        let rows = sqlx::query(&format!(
            "WITH ev AS (
               SELECT DISTINCT ON (v.record_id) v.record_id, v.created_at, v.verdict, v.id,
                      v.canonical
                 FROM record_verdicts v JOIN records r ON r.id = v.record_id
                 JOIN tasks t ON t.id = r.task_id
                WHERE t.repo = $1 AND v.verdict NOT IN ('promote', 'conflict', 'suspect')
                  AND ({VERDICT_STATE}) = 'effective'
                ORDER BY v.record_id, v.created_at DESC, v.id
             ), jv AS (
               SELECT * FROM ev WHERE {counts}
             ), lv AS (
               SELECT v.record_id, max(v.created_at) AS at
                 FROM record_verdicts v JOIN records r ON r.id = v.record_id
                 JOIN tasks t ON t.id = r.task_id
                WHERE t.repo = $1 AND v.verdict <> 'retracted'
                GROUP BY v.record_id
             ), declined AS (
               SELECT s.key::uuid AS record_id, max((s.value #>> '{{}}')::float4) AS score,
                      max(d.started_at) AS at
                 FROM dreams d CROSS JOIN LATERAL jsonb_each(d.worklist -> 'scores') s
                 LEFT JOIN jv ON jv.record_id = s.key::uuid
                WHERE d.repo = $1 AND d.mode = 'review' AND d.status = 'done'
                  AND (jv.created_at IS NULL OR d.started_at > jv.created_at)
                  AND NOT EXISTS (SELECT 1 FROM record_verdicts v
                                  WHERE v.record_id = s.key::uuid
                                    AND (v.dream_id = d.id
                                         OR (v.verdict = 'retracted' AND v.author_agent = $5
                                             AND v.created_at > d.started_at)))
                  AND (NOT jsonb_exists(d.worklist, 'left_out')
                       OR jsonb_exists(d.worklist -> 'left_out', s.key))
                GROUP BY s.key::uuid
             ), seen AS (
               SELECT DISTINCT ON (s.key) s.key::uuid AS record_id, s.value AS hashes
                 FROM dreams d CROSS JOIN LATERAL jsonb_each(d.worklist -> 'hashes') s
                 LEFT JOIN jv ON jv.record_id = s.key::uuid
                WHERE d.repo = $1 AND d.mode = 'review' AND d.status = 'done'
                  AND (jv.created_at IS NULL OR d.started_at > jv.created_at)
                  AND (EXISTS (SELECT 1 FROM record_verdicts v
                               WHERE v.dream_id = d.id AND v.record_id = s.key::uuid)
                       OR NOT jsonb_exists(d.worklist, 'left_out')
                       OR jsonb_exists(d.worklist -> 'left_out', s.key))
                ORDER BY s.key, d.started_at DESC
             ), failed AS (
               SELECT e.task_id, max(e.at) FILTER (WHERE e.kind = 'revert') AS reverted_at,
                      max(e.at) FILTER (WHERE e.kind = 'abandon') AS abandoned_at
                 FROM events e WHERE e.repo = $1 AND e.kind IN ('revert', 'abandon')
                GROUP BY e.task_id
             )
             SELECT * FROM (
             SELECT q.*, row_number() OVER (
                      PARTITION BY q.hidden
                      ORDER BY w.may_wait, CASE WHEN w.may_wait THEN q.looked_at END,
                               q.created_at DESC, q.id) AS place
             FROM (
               SELECT {RECORD_COLS},
                      EXISTS (SELECT 1 FROM record_verdicts v WHERE v.record_id = r.id)
                        AS had_verdict,
                      dc.score AS declined_score, dc.at AS declined_at,
                      jv.created_at AS judged_at, GREATEST(lv.at, dc.at) AS looked_at,
                      sn.hashes AS seen_hashes,
                      -- as `margincode_core::standing::hides_record` (packs) reads the newest
                      -- verdict in effect
                      COALESCE(jv.verdict = 'outdated'
                               OR (r.draft AND jv.verdict = 'disputed'), false) AS hidden,
                      CASE WHEN t.status = 'merged' THEN NULL
                           WHEN t.status = 'abandoned'
                             THEN CASE WHEN r.kind = 'decision' THEN f.abandoned_at END
                           WHEN f.reverted_at > r.created_at THEN f.reverted_at
                      END AS failed_at
               FROM records r JOIN tasks t ON t.id = r.task_id
               LEFT JOIN jv ON jv.record_id = r.id
               LEFT JOIN lv ON lv.record_id = r.id
               LEFT JOIN declined dc ON dc.record_id = r.id
               LEFT JOIN seen sn ON sn.record_id = r.id
               LEFT JOIN failed f ON f.task_id = t.id
               WHERE t.repo = $1
                 AND r.kind IN ('decision', 'attempt', 'note')
                 AND r.author_agent <> $2 AND {NOT_HELD}
                 AND {NOT_SUPERSEDED}
                 AND NOT EXISTS (
                   SELECT 1 FROM record_verdicts v WHERE v.record_id = r.id
                     -- a person released the record a suspect named: that suspect waits no more
                     AND NOT (v.verdict = 'suspect' AND r.released_at IS NOT NULL)
                     AND ({VERDICT_STATE}) = 'proposed')
                 AND jv.verdict IS DISTINCT FROM 'duplicate'
                 AND ($3 = '' OR EXISTS (
                   SELECT 1 FROM anchors a WHERE a.record_id = r.id
                     AND (a.path = $3 OR a.path LIKE replace(replace(replace($3,
                          '\\', '\\\\'), '%', '\\%'), '_', '\\_') || '/%')))
             ) q
             CROSS JOIN LATERAL (SELECT (q.judged_at IS NOT NULL
                                         AND NOT COALESCE(q.failed_at > q.judged_at, false))
                                        OR (q.declined_score IS NOT NULL
                                            AND NOT COALESCE(q.failed_at > q.declined_at, false))
                                        AS may_wait) w
             ) placed
             WHERE placed.hidden OR placed.place <= $4
             ORDER BY placed.hidden, placed.place"
        ))
        .bind(repo)
        .bind(margincode_core::history::MINED_AUTHOR)
        .bind(area)
        .bind(scan)
        .bind(DAEMON)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        let flags = rows
            .iter()
            .map(|r| {
                Ok((
                    r.try_get("had_verdict").map_err(serr)?,
                    r.try_get("declined_score").map_err(serr)?,
                    r.try_get("declined_at").map_err(serr)?,
                    r.try_get("judged_at").map_err(serr)?,
                    r.try_get("looked_at").map_err(serr)?,
                    r.try_get("failed_at").map_err(serr)?,
                    r.try_get::<Option<Value>, _>("seen_hashes")
                        .map_err(serr)?
                        .and_then(|h| serde_json::from_value(h).ok()),
                ))
            })
            .collect::<Result<Vec<(bool, Option<f32>, _, _, _, _, _)>>>()?;
        let records = self.hydrate_records(rows).await?;
        Ok(records
            .into_iter()
            .zip(flags)
            .map(
                |(
                    record,
                    (
                        had_verdict,
                        declined_score,
                        declined_at,
                        judged_at,
                        looked_at,
                        failed_at,
                        seen_hashes,
                    ),
                )| {
                    DreamCandidate {
                        record,
                        had_verdict,
                        declined_score,
                        declined_at,
                        judged_at,
                        looked_at,
                        failed_at,
                        seen_hashes,
                    }
                },
            )
            .collect())
    }

    /// How many packs of the last `days` days showed each record of `repo`, by the `rec:` id a
    /// receipt lists it under.
    pub async fn records_shown(
        &self,
        repo: &str,
        days: i32,
    ) -> Result<std::collections::HashMap<String, i64>> {
        let rows = sqlx::query(
            "SELECT i->>'id' AS id, count(*) AS n
             FROM context_receipts c JOIN tasks t ON t.id = c.task_id,
                  jsonb_array_elements(c.items) i
             WHERE t.repo = $1 AND c.created_at > now() - make_interval(days => $2)
               AND i->>'id' LIKE 'rec:%'
             GROUP BY 1",
        )
        .bind(repo)
        .bind(days)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                Ok((
                    r.try_get("id").map_err(serr)?,
                    r.try_get("n").map_err(serr)?,
                ))
            })
            .collect()
    }

    /// The rules in force that cover a record of `repo` anchored at `paths`: every article
    /// (organisation first, then the repository's, each by number), then the repository's
    /// conventions whose glob matches one of `paths`, by id. A record with no anchors is covered
    /// by the articles only.
    pub async fn rules_for(&self, repo: &str, paths: &[String]) -> Result<Vec<Convention>> {
        let rows = sqlx::query(&format!(
            "SELECT {CONVENTION_COLS} FROM conventions
             WHERE (repo = $1 OR (repo = '' AND article IS NOT NULL)) AND removed_at IS NULL
             ORDER BY article IS NULL, repo <> '', article, id"
        ))
        .bind(repo)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        let mut out = vec![];
        for row in &rows {
            let c = convention_from_row(row)?;
            let covers = c.article.is_some() || {
                let glob = globset::Glob::new(&c.scope_glob)
                    .map_err(|e| AvError::Store(e.to_string()))?
                    .compile_matcher();
                paths.iter().any(|p| glob.is_match(p))
            };
            if covers {
                out.push(c);
            }
        }
        Ok(out)
    }

    /// The rule in force that `handle` names in `repo`: `art:N` (the repository's article),
    /// `org:N` (an organisation article) or `conv:<id>` (one of the repository's conventions).
    /// `None` when it names none in force, or is not such a handle.
    pub async fn rule_in_force(&self, repo: &str, handle: &str) -> Result<Option<Convention>> {
        let handle = handle.trim();
        let number = |p: &str| handle.strip_prefix(p).and_then(|n| n.parse::<i64>().ok());
        let (owner, article, id) = if let Some(n) = number("art:") {
            (repo, Some(n), None)
        } else if let Some(n) = number("org:") {
            ("", Some(n), None)
        } else if let Some(n) = number("conv:") {
            (repo, None, Some(n))
        } else {
            return Ok(None);
        };
        let row = sqlx::query(&format!(
            "SELECT {CONVENTION_COLS} FROM conventions
             WHERE repo = $1 AND removed_at IS NULL
               AND (($2::bigint IS NOT NULL AND article = $2)
                    OR ($3::bigint IS NOT NULL AND id = $3 AND article IS NULL))"
        ))
        .bind(owner)
        .bind(article)
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(serr)?;
        row.as_ref().map(convention_from_row).transpose()
    }

    pub async fn event_of_task(&self, task: TaskId, id: i64) -> Result<bool> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM events WHERE id = $1 AND task_id = $2)")
            .bind(id)
            .bind(task.0)
            .fetch_one(self.pool())
            .await
            .map_err(serr)
    }

    /// The lifecycle events of a task, oldest first, without its checkpoints.
    pub async fn task_events(&self, task: TaskId, limit: i64) -> Result<Vec<Value>> {
        let rows = sqlx::query(
            "SELECT id, kind, at FROM events
             WHERE task_id = $1 AND kind <> 'checkpoint' ORDER BY id LIMIT $2",
        )
        .bind(task.0)
        .bind(limit)
        .fetch_all(self.pool())
        .await
        .map_err(serr)?;
        rows.iter()
            .map(|r| {
                let id: i64 = r.try_get("id").map_err(serr)?;
                let kind: String = r.try_get("kind").map_err(serr)?;
                let at: DateTime<Utc> = r.try_get("at").map_err(serr)?;
                Ok(serde_json::json!({"id": id, "kind": kind, "at": at}))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::areas_overlap;

    #[test]
    fn areas_overlap_by_whole_path_segments() {
        assert!(areas_overlap("", "src/billing"));
        assert!(areas_overlap("src", "src/billing"));
        assert!(areas_overlap("src/billing", "src"));
        assert!(areas_overlap("src/billing", "src/billing"));
        assert!(!areas_overlap("src/bill", "src/billing"));
        assert!(!areas_overlap("src/billing", "src/api"));
    }
}
