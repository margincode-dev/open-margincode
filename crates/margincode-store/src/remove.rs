//! A person removes a record for good (`PgStore::remove_record`). The row stays, with
//! `screen::REMOVED_TEXT` as its summary: a DELETE would show the record it replaced again, and
//! let the next import or a restored export bring its words back.

use margincode_core::screen::REMOVED_TEXT;
use margincode_core::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::dreams::VERDICT_STATE;
use crate::pg::{CONVENTION_COLS, PgStore, convention_from_row, insert_event, serr};

/// What a removal did, or would do, and what may still hold the same words.
#[derive(Debug, Clone)]
pub struct Removal {
    /// It was removed before: nothing was written.
    pub already: bool,
    pub related: Vec<Related>,
    /// The rules in force made from it (an accepted `promote`): they stay. Empty when `already`.
    pub rules: Vec<Convention>,
}

/// A record that may hold the same words as a removed one.
#[derive(Debug, Clone)]
pub struct Related {
    pub id: RecordId,
    pub kind: RecordKind,
    pub summary: String,
    /// `an earlier version`, `a later version` or `says the same` (the same summary or body, or
    /// a verdict that one duplicates the other).
    pub why: String,
}

/// The most related records a removal names.
const MAX_RELATED: i64 = 50;

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

/// `IllegalState` when a person removed `id`. Its row is locked by the caller.
pub(crate) async fn refuse_removed(tx: &mut Tx<'_>, id: RecordId) -> Result<()> {
    let removed: bool =
        sqlx::query_scalar("SELECT removed_at IS NOT NULL FROM records WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&mut **tx)
            .await
            .map_err(serr)?
            .unwrap_or(false);
    if removed {
        return Err(AvError::IllegalState(format!(
            "record {id} was removed by a person"
        )));
    }
    Ok(())
}

impl PgStore {
    /// Takes the words of record `id` out of every table, for good: its summary, body and
    /// anchors, the reason it was held for, the verdicts on it, what other verdicts, a run's
    /// left-out list, receipts and events quote of it, and its vector (through the outbox).
    /// `origin` is what its body keeps: where an import read it, so that the next one skips it.
    /// A held record replaces nothing from then on; any other goes on replacing what it did.
    /// `record:removed` names it and `by`. With `dry_run` it all happens but for the commit.
    ///
    /// `IllegalState` for a task's intent (its title and commits carry it too), a validation (a
    /// merge may rest on it) and a question that waits for an answer.
    pub async fn remove_record(
        &self,
        id: RecordId,
        origin: &str,
        by: &str,
        dry_run: bool,
    ) -> Result<Removal> {
        let mut tx = self.pool().begin().await.map_err(serr)?;
        // not FOR UPDATE: a retraction holds its verdict and then needs the record's key
        let (repo, task, kind, already): (String, Uuid, String, bool) = sqlx::query_as(
            "SELECT t.repo, r.task_id, r.kind, r.removed_at IS NOT NULL
               FROM records r JOIN tasks t ON t.id = r.task_id WHERE r.id = $1
                FOR NO KEY UPDATE OF r",
        )
        .bind(id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(serr)?
        .ok_or_else(|| AvError::NotFound(format!("record {id}")))?;
        let related = related(&mut tx, &repo, id).await?;
        if already {
            return Ok(Removal {
                already,
                related,
                rules: vec![],
            });
        }
        refuse_kind(&mut tx, id, kind.parse()?).await?;
        let rules = rules_from(&mut tx, id).await?;

        blank_quotes_of(&mut tx, &repo, id).await?;
        for sql in [
            "DELETE FROM record_verdicts WHERE record_id = $1",
            "DELETE FROM anchors WHERE record_id = $1",
            "DELETE FROM outbox WHERE kind = 'record' AND record_id = $1",
        ] {
            sqlx::query(sql)
                .bind(id.0)
                .execute(&mut *tx)
                .await
                .map_err(serr)?;
        }
        sqlx::query(
            "UPDATE records SET summary = $2, body = $3, removed_at = now(), removed_by = $4,
                    supersedes = CASE WHEN held_reason IS NULL OR released_at IS NOT NULL
                                      THEN supersedes END,
                    held_reason = NULL, released_at = NULL, released_by = NULL,
                    said = NULL
              WHERE id = $1",
        )
        .bind(id.0)
        .bind(REMOVED_TEXT)
        .bind(origin)
        .bind(by)
        .execute(&mut *tx)
        .await
        .map_err(serr)?;
        PgStore::enqueue(
            &mut *tx,
            &NewOutbox {
                kind: SemanticKind::Record,
                op: OutboxOp::Delete,
                entity_id: id.to_string(),
                repo: repo.clone(),
                task_id: Some(TaskId(task)),
                record_id: Some(id),
                symbol_id: None,
                convention_id: None,
                path: None,
                change_id: None,
                superseded: false,
                text: None,
            },
        )
        .await?;
        let payload = json!({"record": id, "by": by});
        let task = Some(TaskId(task));
        insert_event(&mut tx, &repo, "record:removed", task, None, payload).await?;
        if dry_run {
            tx.rollback().await.map_err(serr)?;
        } else {
            tx.commit().await.map_err(serr)?;
        }
        Ok(Removal {
            already,
            related,
            rules,
        })
    }
}

async fn refuse_kind(tx: &mut Tx<'_>, id: RecordId, kind: RecordKind) -> Result<()> {
    let why = match kind {
        RecordKind::Intent => {
            "it is the task's own words, which its title and its commits carry too"
        }
        RecordKind::Validation => "it is the result of a check, and a merge may rest on it",
        RecordKind::Question => {
            let answered: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM records n WHERE n.supersedes = $1
                                   AND (n.held_reason IS NULL OR n.released_at IS NOT NULL))",
            )
            .bind(id.0)
            .fetch_one(&mut **tx)
            .await
            .map_err(serr)?;
            if answered {
                return Ok(());
            }
            "it is a question that waits for an answer: answer it first"
        }
        _ => return Ok(()),
    };
    Err(AvError::IllegalState(format!(
        "record {id} cannot be removed: {why}"
    )))
}

async fn related(tx: &mut Tx<'_>, repo: &str, id: RecordId) -> Result<Vec<Related>> {
    let rows = sqlx::query(&format!(
        "SELECT r.id, r.kind, r.summary,
                CASE WHEN r.id = me.supersedes THEN 'an earlier version'
                     WHEN r.supersedes = me.id THEN 'a later version'
                     ELSE 'says the same' END AS why
           FROM records me, records r JOIN tasks t ON t.id = r.task_id
          WHERE me.id = $1 AND t.repo = $2 AND r.id <> me.id AND r.removed_at IS NULL
            AND r.kind NOT IN ('intent', 'validation')
            AND (r.id = me.supersedes OR r.supersedes = me.id
                 OR (me.removed_at IS NULL
                     AND (lower(btrim(r.summary)) = lower(btrim(me.summary))
                          OR (me.body <> '' AND r.body = me.body)))
                 OR EXISTS (SELECT 1 FROM record_verdicts v
                             WHERE v.verdict = 'duplicate'
                               AND ((v.record_id = r.id AND v.canonical = me.id)
                                    OR (v.record_id = me.id AND v.canonical = r.id))
                               AND ({VERDICT_STATE}) NOT IN ('rejected', 'retracted')))
          ORDER BY r.created_at, r.id LIMIT {MAX_RELATED}"
    ))
    .bind(id.0)
    .bind(repo)
    .fetch_all(&mut **tx)
    .await
    .map_err(serr)?;
    rows.iter()
        .map(|r| {
            Ok(Related {
                id: RecordId(r.try_get("id").map_err(serr)?),
                kind: r.try_get::<String, _>("kind").map_err(serr)?.parse()?,
                summary: r.try_get("summary").map_err(serr)?,
                why: r.try_get("why").map_err(serr)?,
            })
        })
        .collect()
}

async fn rules_from(tx: &mut Tx<'_>, id: RecordId) -> Result<Vec<Convention>> {
    let rows = sqlx::query(&format!(
        "SELECT {CONVENTION_COLS} FROM conventions
          WHERE removed_at IS NULL
            AND source IN (SELECT 'vd:' || replace(v.id::text, '-', '')
                             FROM record_verdicts v WHERE v.record_id = $1)
          ORDER BY id"
    ))
    .bind(id.0)
    .fetch_all(&mut **tx)
    .await
    .map_err(serr)?;
    rows.iter().map(convention_from_row).collect()
}

/// What other rows quote of `id`, or say of it in words made from its own, as `REMOVED_TEXT`.
async fn blank_quotes_of(tx: &mut Tx<'_>, repo: &str, id: RecordId) -> Result<()> {
    let hex = id.0.simple().to_string();
    // 6 digits are the fewest that name a record (`find_record`)
    let named = &hex[..6];
    let rows = sqlx::query(
        "SELECT v.id, v.evidence, v.canonical = $1 AS by_it FROM record_verdicts v
          WHERE v.record_id <> $1
            AND (v.canonical = $1 OR strpos(lower(v.evidence::text), $2) > 0)",
    )
    .bind(id.0)
    .bind(named)
    .fetch_all(&mut **tx)
    .await
    .map_err(serr)?;
    for r in rows {
        let mut evidence: Value = r.try_get("evidence").map_err(serr)?;
        let by_it: Option<bool> = r.try_get("by_it").map_err(serr)?;
        if blank(&mut evidence, &hex) || by_it == Some(true) {
            sqlx::query("UPDATE record_verdicts SET evidence = $2, reason = $3 WHERE id = $1")
                .bind(r.try_get::<Uuid, _>("id").map_err(serr)?)
                .bind(evidence)
                .bind(REMOVED_TEXT)
                .execute(&mut **tx)
                .await
                .map_err(serr)?;
        }
    }
    let rows = sqlx::query(
        "SELECT id, evidence FROM verdict_reviews WHERE strpos(lower(evidence::text), $1) > 0",
    )
    .bind(named)
    .fetch_all(&mut **tx)
    .await
    .map_err(serr)?;
    for r in rows {
        let mut evidence: Value = r.try_get("evidence").map_err(serr)?;
        if blank(&mut evidence, &hex) {
            sqlx::query("UPDATE verdict_reviews SET evidence = $2 WHERE id = $1")
                .bind(r.try_get::<i64, _>("id").map_err(serr)?)
                .bind(evidence)
                .execute(&mut **tx)
                .await
                .map_err(serr)?;
        }
    }
    // a run's reasons for what it left undecided, by the id of the record or of a verdict on it
    sqlx::query(
        "WITH named AS (SELECT $2::uuid::text AS id
                        UNION ALL SELECT id::text FROM record_verdicts WHERE record_id = $2)
         UPDATE dreams d SET worklist = jsonb_set(d.worklist, '{left_out}',
             (SELECT jsonb_object_agg(k, CASE WHEN k IN (SELECT id FROM named)
                                              THEN to_jsonb($3::text) ELSE v END)
                FROM jsonb_each(d.worklist->'left_out') l (k, v)))
          WHERE d.repo = $1
            AND EXISTS (SELECT 1 FROM named WHERE d.worklist->'left_out' ? named.id)",
    )
    .bind(repo)
    .bind(id.0)
    .bind(REMOVED_TEXT)
    .execute(&mut **tx)
    .await
    .map_err(serr)?;
    // the lines a pack lists for what it had no room for start with the record's summary
    let handle = format!("rec:{}", &hex[..8]);
    sqlx::query(
        "UPDATE context_receipts c SET omitted =
             (SELECT jsonb_agg(CASE WHEN strpos(line, $2) > 0 THEN $3 ELSE line END ORDER BY n)
                FROM jsonb_array_elements_text(c.omitted) WITH ORDINALITY o (line, n))
           FROM tasks t
          WHERE t.id = c.task_id AND t.repo = $1 AND strpos(c.omitted::text, $2) > 0",
    )
    .bind(repo)
    .bind(&handle)
    .bind(format!("{handle} {REMOVED_TEXT}"))
    .execute(&mut **tx)
    .await
    .map_err(serr)?;
    // a person's reason for a hold, and the option an answer chose
    sqlx::query(
        "UPDATE events SET payload = payload - 'reason' - 'option'
          WHERE repo = $1
            AND $2 IN (payload->>'record', payload->>'question', payload->>'decision')",
    )
    .bind(repo)
    .bind(id.0.to_string())
    .execute(&mut **tx)
    .await
    .map_err(serr)?;
    Ok(())
}

/// The quotes `evidence` takes from the record of `hex` as `REMOVED_TEXT`; whether there was one.
pub(crate) fn blank(evidence: &mut Value, hex: &str) -> bool {
    let mut any = false;
    for entry in evidence.as_array_mut().into_iter().flatten() {
        let named = entry["record"].as_str().unwrap_or_default().trim();
        let named = named.strip_prefix("rec:").unwrap_or(named);
        let named = named.to_lowercase().replace('-', "");
        if named.len() >= 6 && hex.starts_with(&named) {
            entry["quote"] = json!(REMOVED_TEXT);
            any = true;
        }
    }
    any
}
