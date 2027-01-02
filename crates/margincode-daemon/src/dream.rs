//! Dreams (Plan 16 Phase 2): an offline look at the records agents wrote. An agent started by
//! the CLI is handed a short list of records the daemon chose, judges them, and posts
//! **verdicts**; a second run, or a person, reviews each one before it has any effect.
//!
//! The daemon runs no model here and no repository command. It chooses the list (a pure
//! ranking of stored facts), checks every piece of evidence a verdict cites (the quote must be
//! found word for word in the file, record or event it names) and applies the effects through
//! the packer. A dream writes no record, edits none and changes no code; a verdict is a new
//! row that one call retracts.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use margincode_core::standing::{Origin, VerdictKind, hides_record, standing};
use margincode_core::*;
use margincode_index::is_indexable;
use margincode_store::{
    Dream, DreamCandidate, NewDream, NewVerdict, PgStore, Promoted, VerdictRow,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiResult;
use crate::reads;

const WORKLIST_DEFAULT: usize = 20;
const WORKLIST_MAX: usize = 50;
const WORKLIST_SCAN: i64 = 400;
/// Packs of this many days back count toward "shown".
const SHOWN_DAYS: i32 = 30;
/// A quote must have at least this many characters that are not white space: one word found
/// somewhere in a file shows nothing.
const MIN_QUOTE_CHARS: usize = 12;
/// A symbol's code handed to a dream is clipped to this many characters per anchor.
const CODE_CLIP: usize = 6000;
/// Other records on an item's anchors handed with it, its own kind on its own anchor first.
const OTHERS_MAX: usize = 8;
/// A promoted convention's text: "the rule, in a line or two". Once accepted it is never
/// dropped from a pack (migration 0032 holds the store to it too).
const PROMOTE_TEXT_MAX: usize = 400;
/// `AV_DREAM_LEASE_SECS`: how long a run may take. A running dream past it is failed by the
/// next start in its repository, so one that died holds no area.
static LEASE_SECS: LazyLock<u64> = LazyLock::new(|| {
    std::env::var("AV_DREAM_LEASE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600)
});

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/repos/{repo}/dreams", post(start).get(latest))
        .route("/v1/repos/{repo}/dreams/waiting", get(waiting))
        .route("/v1/repos/{repo}/verdicts", get(list))
        .route("/v1/dreams/{id}", get(show))
        .route("/v1/dreams/{id}/verdicts", post(propose))
        .route("/v1/dreams/{id}/finish", post(finish))
        .route("/v1/dreams/{id}/undo", post(undo))
        .route("/v1/verdicts/{id}", get(show_verdict))
        .route("/v1/verdicts/{id}/review", post(review))
        .route("/v1/verdicts/{id}/retract", post(retract))
}

fn rec_handle(id: RecordId) -> String {
    format!("rec:{}", &id.0.simple().to_string()[..8])
}

pub(crate) fn vd_handle(id: Uuid) -> String {
    format!("vd:{}", &id.simple().to_string()[..8])
}

/// `v` as an agent is shown it: while its record is held for a person
/// (`VerdictRow::record_held`), its reason, every quote of its evidence and a promote's text are
/// `screen::HELD_TEXT`, since a dream writes them from the record's words. The export and the
/// held list, guarded, read the stored text.
fn verdict_json(v: &VerdictRow) -> Value {
    let mut out = json!(v);
    if out["convention"].is_null() {
        out.as_object_mut().map(|o| o.remove("convention"));
    } else if v.record_held {
        out["convention"]["text"] = json!(screen::HELD_TEXT);
    }
    if v.record_held {
        if !v.reason.is_empty() {
            out["reason"] = json!(screen::HELD_TEXT);
        }
        held_quotes(&mut out["evidence"]);
    }
    out["handle"] = json!(vd_handle(v.id));
    out["record"] = json!(rec_handle(v.record_id));
    out
}

/// Each quote of `evidence` as `screen::HELD_TEXT`; what it cites stays named.
fn held_quotes(evidence: &mut Value) {
    for entry in evidence.as_array_mut().into_iter().flatten() {
        if entry.get("quote").is_some() {
            entry["quote"] = json!(screen::HELD_TEXT);
        }
    }
}

async fn feed(st: &AppState, repo: &str, kind: &str, payload: Value) {
    if let Err(e) = st.store.add_event(repo, kind, None, payload).await {
        tracing::warn!(error = %e, kind, "dream event not written");
    }
}

async fn repo_of(st: &AppState, rec: &Record) -> Result<String> {
    Ok(st.store.get_task(rec.task_id).await?.repo)
}

#[derive(Deserialize)]
struct StartBody {
    agent: String,
    /// `review` (the default) or `verify`.
    mode: Option<String>,
    /// A path prefix; the whole repository without it.
    area: Option<String>,
    limit: Option<usize>,
    /// Hash of the instructions the agent was given, so a result can be traced to them.
    instructions_sha: Option<String>,
    /// A review run that may propose `conflict` verdicts (`av dream --conflicts`): each item
    /// also carries the rules that cover its record.
    #[serde(default)]
    rules: bool,
    /// A review run over what [`waiting`] counts, and nothing else.
    #[serde(default)]
    fresh: bool,
    /// What `av dream --model`/`--effort` appended to the agent command; kept on the run.
    model: Option<String>,
    effort: Option<String>,
}

/// The rules in force that cover `rec`, as a run that asked is handed them: the articles
/// (organisation first), then the conventions whose glob matches one of its anchor paths.
async fn rules_of(st: &AppState, repo: &str, rec: &Record) -> Result<Vec<Convention>> {
    let paths: Vec<String> = rec.anchors.iter().map(|a| a.path.clone()).collect();
    st.pg.rules_for(repo, &paths).await
}

fn rule_json(c: &Convention) -> Value {
    let mut out = json!({"handle": c.handle(), "text": c.text, "scope_glob": c.scope_glob});
    if let Some(title) = &c.title {
        out["title"] = json!(title);
    }
    out
}

fn clean_area(area: Option<&str>) -> Result<String> {
    let area = area.unwrap_or("").trim().trim_matches('/');
    if area.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err(AvError::Invalid(format!(
            "area {area:?} must be a path inside the repository"
        )));
    }
    Ok(area.to_owned())
}

/// Whether the code a record is anchored to differs from what was hashed when it was written
/// (or, under a `confirmed`, `disputed` or `outdated` verdict, from what that verdict saw).
fn anchors_changed(then: &[Option<String>], now: &[Option<String>]) -> bool {
    then.iter()
        .zip(now)
        .any(|(then, now)| then.is_some() && then != now)
}

/// [`anchors_changed`] against what a verdict saw, when it kept one hash per anchor: there, an
/// anchor absent then and present now has changed too. A verdict that kept no hashes (`[]`, from
/// an older daemon) is measured against what the newest review run that gave the record a line
/// since saw (`seen`), else against the record's own.
pub(crate) fn changed_since(
    verdict: Option<&[Option<String>]>,
    seen: Option<&[Option<String>]>,
    own: &[Option<String>],
    now: &[Option<String>],
) -> bool {
    match (verdict, seen) {
        (Some(then), _) if then.len() == now.len() => then != now,
        (Some(_), Some(seen)) if seen.len() == now.len() => seen != now,
        _ => anchors_changed(own, now),
    }
}

/// A dream's list: the candidates ranked by where a second look is most likely to pay. Among
/// records that wait alike (below), those that may steer their readers come first
/// (`steer_rank`), then the score.
/// `3·[its task's merge was reverted, or it is a decision of abandoned work, after any verdict
///     in effect was made (`failed`)]
///  + 2·[its anchored code changed since it was recorded or last judged]
///  + 2·[another live record of its kind shares an anchor with it]
///  + min(packs of the last 30 days that showed it, 10) / 5
///  + 1·[it never had a verdict]
///  + 2·[it is a draft that never had a verdict]`, ties by id.
///
/// A draft is av's copy of an agent's closing words, shown marked and ranked low until a verdict
/// confirms it, so it is looked at first.
///
/// A record waits behind every record that does not wait, in two cases. Judged: its verdict in
/// effect is `confirmed`, `disputed` or `outdated`, its anchored code is what that verdict saw (a
/// record with no anchors: always) and it has not `failed` since. Declined: a review run that
/// finished (`done`), started after any verdict in effect, and was handed it without writing a
/// verdict on it has declined it, at the score the record had in that run (the run's
/// `worklist.scores`, `DreamCandidate.declined_score`), when it left the record out with a reason
/// (`worklist.left_out`), or, a run finished by an `av` that sends no `left_out`, in any case; a
/// record it never accounted for keeps its place. A declined record waits while its score is no
/// higher than the highest score it was declined at. Waiting records come looked at longest ago
/// first (the later of the verdict and the last decline), then by score; the others by score; ties
/// by id. So runs back to back with a small `limit` reach every record before they look again at
/// one already judged or declined, and then look again at each in turn: when only waiting records
/// are left, a run is handed them. Each entry says whether the record has a verdict in effect (a
/// re-look), and whether a run ever looked at it.
///
/// A record its verdict hides (`hides_record`) is listed only once its anchored code changed
/// since, or once more when the verdict kept no hashes and no run has looked since: a wrong
/// verdict, or one whose code came back, does not hide a record for good. One without anchors
/// waits its turn like any judged record.
///
/// `fresh`: no record that waits, and none about code that is not on `main` yet, which a run can
/// only leave out; those no run ever looked at come first.
async fn worklist(
    st: &AppState,
    repo: &str,
    area: &str,
    trunk: &ChangeId,
    limit: usize,
    fresh: bool,
) -> Result<Vec<(Record, f32, bool, bool, Vec<Option<String>>)>> {
    let candidates = st.pg.dream_candidates(repo, area, WORKLIST_SCAN).await?;
    let ids: Vec<RecordId> = candidates.iter().map(|c| c.record.id).collect();
    let origins = st.store.record_origins(&ids).await?;
    let shown = st.pg.records_shown(repo, SHOWN_DAYS).await?;
    let verdict_on = |c: &DreamCandidate| origins.get(&c.record.id)?.verdict.as_ref();
    let hidden = |c: &DreamCandidate| hides_record(verdict_on(c), c.record.draft);
    let mut shared: HashMap<(RecordKind, &Anchor), usize> = HashMap::new();
    for c in candidates.iter().filter(|c| !hidden(c)) {
        for a in &c.record.anchors {
            *shared.entry((c.record.kind, a)).or_default() += 1;
        }
    }
    let mut ranked = Vec::with_capacity(candidates.len());
    for c in &candidates {
        let rec = &c.record;
        let verdict = verdict_on(c);
        // a verdict in effect has judged a failure of the record's origin that came before it
        let failed = c
            .failed_at
            .is_some_and(|failed| c.judged_at.is_none_or(|judged| failed > judged));
        let anchors = st
            .pg
            .moved_since(repo, rec.created_at, rec.anchors.clone())
            .await?;
        let now = st.packer.anchor_hashes_on_main(repo, trunk, &anchors).await;
        let mut changed = changed_since(
            verdict.map(|v| v.anchor_hashes.as_slice()),
            c.seen_hashes.as_deref(),
            &rec.anchor_hashes,
            &now,
        );
        if let (false, Some(v)) = (changed, verdict) {
            let v = st.pg.get_verdict(v.id).await?;
            changed = reads::changed(st, repo, trunk, &v).await?;
        }
        if hidden(c) && !now.is_empty() {
            changed |= c.seen_hashes.is_none()
                && verdict.is_some_and(|v| v.anchor_hashes.len() != now.len());
            if !changed {
                continue;
            }
        }
        let clustered = rec
            .anchors
            .iter()
            .any(|a| shared.get(&(rec.kind, a)).copied().unwrap_or(0) > 1);
        let seen = shown.get(&rec_handle(rec.id)).copied().unwrap_or(0).min(10) as f32;
        let score = 3.0 * f32::from(u8::from(failed))
            + 2.0 * f32::from(u8::from(changed))
            + 2.0 * f32::from(u8::from(clustered))
            + seen / 5.0
            + f32::from(u8::from(!c.had_verdict))
            + 2.0 * f32::from(u8::from(rec.draft && !c.had_verdict));
        let judged = verdict.is_some();
        let waits =
            (judged && !changed && !failed) || c.declined_score.is_some_and(|at| at >= score);
        if fresh && (waits || not_there_yet(st, rec, &origins, &now).await?) {
            continue;
        }
        let looked = if waits { c.looked_at } else { None };
        ranked.push((
            waits || (fresh && c.looked_at.is_some()),
            looked,
            steer_rank(rec),
            rec.clone(),
            score,
            judged,
            c.looked_at.is_some(),
            now,
        ));
    }
    ranked.sort_by(|a, b| {
        (a.0, a.1, a.2)
            .cmp(&(b.0, b.1, b.2))
            .then_with(|| b.4.total_cmp(&a.4))
            .then_with(|| a.3.id.0.cmp(&b.3.id.0))
    });
    ranked.truncate(limit);
    Ok(ranked
        .into_iter()
        .map(|(_, _, _, rec, score, judged, again, now)| (rec, score, judged, again, now))
        .collect())
}

/// Where a record that may steer its readers goes among records that wait alike: 0 when its
/// writer had read outside content (`Record::outside` not empty), 1 when it has words the
/// "aimed at the reading agent" rule looks for (`screen::near_aimed`), else 2. A record of
/// unknown provenance gets no place of its own.
fn steer_rank(rec: &Record) -> u8 {
    if rec.outside.as_ref().is_some_and(|o| !o.is_empty()) {
        0
    } else if margincode_core::screen::near_aimed(&rec.summary, &rec.body) {
        1
    } else {
        2
    }
}

fn clip(text: String) -> String {
    match text.char_indices().nth(CODE_CLIP) {
        Some((at, _)) => format!("{}\n… (clipped)", &text[..at]),
        None => text,
    }
}

/// A draft's item says so: the agent did not write it and nobody has checked it.
const DRAFT_NOTE: &str = "written by av from the agent's last message when no record explained its \
                          changes; unchecked";

/// What the `code` entry of an anchor says when `awaited`.
const NOT_ON_MAIN_YET: &str = "main has no such code yet: it had none when the record was \
                               written, or the record's task is not merged. That says nothing \
                               against the record: do not judge it outdated or disputed, leave \
                               it out with the reason that its code is not on main yet";

/// Per anchor of `rec`, whether it is code that has not reached `main`: `now` (its hash on
/// `main`) is none, and either the record's task is under way, or `main` had none when the
/// record was written. A task's record is hashed in the task's workspace, so there a hash does
/// not say that `main` had the code; an import keeps no hashes and anchors only what `main` has.
fn awaited(rec: &Record, task: &Task, origin: Option<Origin>, now: &[Option<String>]) -> Vec<bool> {
    let imported = crate::history::is_holding(task) && !crate::memory::is_memory(task);
    rec.anchor_hashes
        .iter()
        .zip(now)
        .map(|(then, now)| {
            now.is_none() && (origin == Some(Origin::Open) || (then.is_none() && !imported))
        })
        .collect()
}

async fn not_there_yet(
    st: &AppState,
    rec: &Record,
    origins: &HashMap<RecordId, margincode_core::standing::OriginFacts>,
    now: &[Option<String>],
) -> Result<bool> {
    if now.iter().all(Option::is_some) {
        return Ok(false);
    }
    let task = st.store.get_task(rec.task_id).await?;
    let origin = origins
        .get(&rec.id)
        .map(|o| standing(o, rec.kind, rec.created_at).origin);
    Ok(awaited(rec, &task, origin, now).contains(&true))
}

/// The records of a run's `items` (one per record of `ids`) with an anchor that is `awaited`.
/// Kept on the run: the code may reach `main`, and the record get its hash, while the run looks.
fn not_on_main_yet(ids: impl Iterator<Item = RecordId>, items: &[Value]) -> Vec<RecordId> {
    ids.zip(items)
        .filter(|(_, item)| {
            let mut code = item["code"].as_array().into_iter().flatten();
            code.any(|c| !c["not_on_main_yet"].is_null())
        })
        .map(|(id, _)| id)
        .collect()
}

/// What a dream is told about one record, word for word from the store and from `main`.
/// `on_list`: the run's records; another record of the run is named in `others` without its
/// body, which its own item carries.
async fn bundle_item(
    st: &AppState,
    repo: &str,
    trunk: &ChangeId,
    rec: &Record,
    on_list: &HashSet<RecordId>,
) -> Result<Value> {
    let task = st.store.get_task(rec.task_id).await?;
    let facts = st.store.record_origins(&[rec.id]).await?;
    let stands = facts
        .get(&rec.id)
        .map(|f| standing(f, rec.kind, rec.created_at));
    // a file that moved since is looked at where it is now: its record is as true as before
    let anchors = st
        .pg
        .moved_since(repo, rec.created_at, rec.anchors.clone())
        .await?;
    let now = st.packer.anchor_hashes_on_main(repo, trunk, &anchors).await;
    let awaited = awaited(rec, &task, stands.map(|s| s.origin), &now);
    let task = margincode_core::screen::shown_task(&*st.store, task).await?;
    let mut code = vec![];
    for (((a, was), hash), awaited) in anchors.iter().zip(&rec.anchors).zip(now).zip(awaited) {
        let (text, whole_file) = match st.packer.anchored_code_on_main(repo, trunk, a).await {
            Some((text, whole_file)) => (Some(text), whole_file),
            None => (None, a.symbol.is_none() || !is_indexable(&a.path)),
        };
        let mut entry = if whole_file {
            // a clipped file head rarely holds the line a record is about; `av show` reads it
            json!({"path": a.path, "symbol": null,
                   "lines": text.map(|t| t.lines().count()), "hash": hash})
        } else {
            json!({"path": a.path, "symbol": a.symbol, "text": text.map(clip)})
        };
        if a.path != was.path {
            entry["moved_from"] = json!(was.path);
        }
        if awaited {
            entry["not_on_main_yet"] = json!(NOT_ON_MAIN_YET);
        }
        if let Some(text) = reads::in_its_task(st, &task, a).await {
            entry["in_its_task"] = json!(clip(text));
        }
        code.push(entry);
    }
    let paths: Vec<String> = rec.anchors.iter().map(|a| a.path.clone()).collect();
    let symbols: Vec<String> = rec
        .anchors
        .iter()
        .filter_map(|a| a.symbol.clone())
        .collect();
    let mut others = if paths.is_empty() {
        vec![]
    } else {
        st.store.records_anchored_to(repo, &paths, &symbols).await?
    };
    others.retain(|o| o.id != rec.id);
    others.sort_by_key(|o| {
        (
            o.kind != rec.kind,
            !o.anchors.iter().any(|a| rec.anchors.contains(a)),
        )
    });
    others.truncate(OTHERS_MAX);
    let others: Vec<Value> = others
        .iter()
        .map(|o| {
            let mut entry = json!({"id": rec_handle(o.id), "kind": o.kind, "summary": o.summary,
                                   "anchors": o.anchors, "author": o.author_agent});
            if !on_list.contains(&o.id) {
                entry["body"] = json!(o.body);
            }
            entry
        })
        .collect();
    let verdicts: Vec<Value> = st
        .pg
        .list_verdicts(repo, None, None, Some(rec.id), 20)
        .await?
        .iter()
        .map(verdict_json)
        .collect();
    let mut record = json!({"id": rec_handle(rec.id), "kind": rec.kind, "summary": rec.summary,
                            "body": rec.body, "anchors": rec.anchors, "author": rec.author_agent,
                            "created_at": rec.created_at, "standing": stands});
    if rec.draft {
        record["draft"] = json!(DRAFT_NOTE);
    }
    Ok(json!({
        "record": record,
        "task": {"id": task.id, "slug": task.slug, "title": task.title, "goal": task.goal,
                 "status": task.status, "events": st.pg.task_events(task.id, 50).await?},
        "code": code,
        "others": others,
        "verdicts": verdicts,
    }))
}

/// Starts a run and answers what it is to look at. `review`: the worklist's records, each with
/// its task, the anchored code on `main` now, the other live records on the same anchors and
/// earlier verdicts. `verify`: the proposed verdicts that wait for a review, each with its
/// record and that code. Nothing to look at: no run is made (`dream: null`).
async fn start(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(mut b): Json<StartBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.agent).await?;
    let trunk = st.vcs.trunk(&repo).await?;
    let mode = b.mode.as_deref().unwrap_or("review");
    let area = clean_area(b.area.as_deref())?;
    let limit = b.limit.unwrap_or(WORKLIST_DEFAULT).clamp(1, WORKLIST_MAX);
    if b.agent.trim().is_empty() {
        return Err(AvError::Invalid("agent must not be empty".into()).into());
    }
    if b.rules && mode != "review" {
        return Err(AvError::Invalid(
            "rules (`av dream --conflicts`) are for review runs only".into(),
        )
        .into());
    }
    st.may_act_as(b.agent.trim()).await?;
    let (mut worklist_json, items) = match mode {
        "review" => {
            let ranked = worklist(&st, &repo, &area, &trunk, limit, b.fresh).await?;
            let on_list: HashSet<RecordId> = ranked.iter().map(|(r, ..)| r.id).collect();
            let mut items = Vec::with_capacity(ranked.len());
            for (rec, score, ..) in &ranked {
                let mut item = bundle_item(&st, &repo, &trunk, rec, &on_list).await?;
                item["score"] = json!(score);
                if b.rules {
                    let rules = rules_of(&st, &repo, rec).await?;
                    item["rules"] = rules.iter().map(rule_json).collect();
                }
                items.push(item);
            }
            let ids: Vec<RecordId> = ranked.iter().map(|(r, ..)| r.id).collect();
            let scores: serde_json::Map<String, Value> = ranked
                .iter()
                .map(|(r, score, ..)| (r.id.0.to_string(), json!(score)))
                .collect();
            let hashes: serde_json::Map<String, Value> = ranked
                .iter()
                .map(|(r, .., now)| (r.id.0.to_string(), json!(now)))
                .collect();
            let judged_before = ranked.iter().filter(|(_, _, judged, ..)| *judged).count();
            let awaited = not_on_main_yet(ids.iter().copied(), &items);
            let mut worklist = json!({"commit": trunk.0, "records": ids, "scores": scores,
                                      "hashes": hashes, "judged_before": judged_before,
                                      "not_on_main_yet": awaited});
            if b.rules {
                worklist["rules"] = json!(true);
            }
            (worklist, items)
        }
        "verify" => {
            // a promote is reviewed by name, never by a run: no run is handed it
            let waiting = st.pg.proposed_for_verify(&repo, 1000).await?;
            let mut chosen = vec![];
            for v in waiting {
                if chosen.len() == limit {
                    break;
                }
                let rec = st.store.get_record(v.record_id).await?;
                let inside = area.is_empty()
                    || rec.anchors.iter().any(|a| {
                        margincode_store::areas_overlap(&a.path, &area)
                            && a.path.len() >= area.len()
                    });
                if inside {
                    chosen.push((v, rec));
                }
            }
            let on_list: HashSet<RecordId> = chosen.iter().map(|(_, r)| r.id).collect();
            let mut items = vec![];
            let mut ids = vec![];
            for (v, rec) in &chosen {
                let mut item = bundle_item(&st, &repo, &trunk, rec, &on_list).await?;
                item["verdict"] = verdict_json(v);
                item.as_object_mut().map(|o| o.remove("verdicts"));
                ids.push(v.id);
                items.push(item);
            }
            let awaited = not_on_main_yet(chosen.iter().map(|(_, r)| r.id), &items);
            (
                json!({"commit": trunk.0, "verdicts": ids, "not_on_main_yet": awaited}),
                items,
            )
        }
        other => {
            return Err(AvError::Invalid(format!("mode {other:?} is not review or verify")).into());
        }
    };
    if items.is_empty() {
        return Ok(Json(json!({"dream": null, "items": [], "commit": trunk.0})));
    }
    for (key, given) in [("model", &b.model), ("effort", &b.effort)] {
        if let Some(v) = given {
            worklist_json[key] = json!(v);
        }
    }
    let dream = st
        .pg
        .create_dream(NewDream {
            repo: &repo,
            mode,
            area: &area,
            agent: b.agent.trim(),
            instructions_sha: b.instructions_sha.as_deref(),
            worklist: worklist_json,
            lease_secs: *LEASE_SECS,
        })
        .await?;
    feed(
        &st,
        &repo,
        "dream:started",
        json!({"dream": dream.id, "mode": mode, "area": area, "agent": dream.agent,
               "items": items.len()}),
    )
    .await;
    Ok(Json(
        json!({"dream": dream, "items": items, "commit": trunk.0}),
    ))
}

enum Cited {
    Code,
    Record(RecordId),
    Rule(ConventionId),
    Event,
    Read,
}

pub(crate) fn quoted(text: &str, quote: &str) -> bool {
    let norm = |s: &str| s.replace("\r\n", "\n");
    norm(text).contains(norm(quote).trim_matches('\n'))
}

/// Checks one evidence entry on `judged`. `{code: path, commit?, quote}`: the quote is in that
/// file at `commit`, the one judged by, and an entry that names a commit names that one.
/// `{record: id, quote}`: in that record's summary or body, a record of this repository. `{rule:
/// handle, quote}`: in the title or text of that rule as it is in force (`art:N`, `org:N`,
/// `conv:<id>`). `{event: id}`: an event of the task `judged` is on. `{read: "path:name"}`, with
/// `reads`: code at `commit`, stored with its hash (`reads::entry`). The refusal says what was not
/// found; nothing is corrected or matched loosely. Answers what it cites and the entry to store:
/// what was checked and nothing else the caller sent, key-shaped strings in the quote blanked.
async fn check_evidence(
    st: &AppState,
    repo: &str,
    commit: &ChangeId,
    judged: &Record,
    e: &Value,
    rules: bool,
    reads: bool,
) -> std::result::Result<(Cited, Value), String> {
    let quote = || -> std::result::Result<&str, String> {
        let q = e["quote"].as_str().unwrap_or("");
        if q.chars().filter(|c| !c.is_whitespace()).count() < MIN_QUOTE_CHARS {
            return Err(format!(
                "a quote needs at least {MIN_QUOTE_CHARS} characters that are not white space"
            ));
        }
        Ok(q)
    };
    let blanked = |quote: &str| st.pg.blank_secrets(quote).into_owned();
    if let Some(path) = e["code"].as_str() {
        let quote = quote()?;
        if let Some(named) = e["commit"].as_str() {
            let named = st.vcs.resolve_commit(repo, named).await;
            if named.map_err(|e| e.to_string())? != *commit {
                return Err(format!(
                    "code is quoted as it is at commit {}, the one judged by: leave `commit` out",
                    commit.0
                ));
            }
        }
        let bytes = st
            .vcs
            .read_file(repo, commit, path)
            .await
            .map_err(|_| format!("{path} is not a file of commit {}", commit.0))?;
        if !quoted(&String::from_utf8_lossy(&bytes), quote) {
            return Err(format!(
                "the quote is not in {path} at commit {} word for word",
                commit.0
            ));
        }
        return Ok((Cited::Code, json!({"code": path, "quote": blanked(quote)})));
    }
    if let Some(named) = e["record"].as_str() {
        let quote = quote()?;
        let rec = st
            .store
            .find_record(named.trim().strip_prefix("rec:").unwrap_or(named.trim()))
            .await
            .map_err(|e| e.to_string())?;
        // a held record is no record of the repo until a person releases it
        if rec.held() || repo_of(st, &rec).await.map_err(|e| e.to_string())? != repo {
            return Err(format!("{named} is not a record of repo {repo}"));
        }
        if !quoted(&rec.summary, quote) && !quoted(&rec.body, quote) {
            return Err(format!("the quote is not in {named} word for word"));
        }
        let stored = json!({"record": named, "quote": blanked(quote)});
        return Ok((Cited::Record(rec.id), stored));
    }
    if let Some(named) = e["rule"].as_str().filter(|_| rules) {
        let quote = quote()?;
        let rule = st
            .pg
            .rule_in_force(repo, named)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("{} is not a rule in force in repo {repo}", named.trim()))?;
        let in_title = rule.title.as_deref().is_some_and(|t| quoted(t, quote));
        if !in_title && !quoted(&rule.text, quote) {
            return Err(format!(
                "the quote is not in {} word for word",
                rule.handle()
            ));
        }
        let stored = json!({"rule": named, "quote": blanked(quote)});
        return Ok((Cited::Rule(rule.id), stored));
    }
    if let Some(id) = e["event"].as_i64() {
        return match st.pg.event_of_task(judged.task_id, id).await {
            Ok(true) => Ok((Cited::Event, json!({"event": id}))),
            Ok(false) => Err(format!(
                "event {id} is not an event of the task {} is on",
                rec_handle(judged.id)
            )),
            Err(e) => Err(e.to_string()),
        };
    }
    if let Some(named) = e["read"].as_str() {
        if !reads {
            return Err("only a confirmed or disputed verdict has `read` entries".into());
        }
        let entry = reads::entry(st, repo, commit, named).await?;
        return Ok((Cited::Read, entry));
    }
    Err(if rules {
        "an evidence entry is {code, quote}, {record, quote}, {rule, quote} or {event}"
    } else {
        "an evidence entry is {code, quote}, {record, quote} or {event}"
    }
    .into())
}

/// `check_evidence` for each entry: what they cite, and the evidence to store. With `reads` that
/// ends with a `read` entry for the code each `code` quote is in; none is stored twice.
async fn check_all(
    st: &AppState,
    repo: &str,
    commit: &ChangeId,
    judged: &Record,
    evidence: &[Value],
    rules: bool,
    reads: bool,
) -> std::result::Result<(Vec<Cited>, Value), String> {
    let mut cited = Vec::with_capacity(evidence.len());
    let mut stored = Vec::with_capacity(evidence.len());
    for (i, e) in evidence.iter().enumerate() {
        let (what, entry) = check_evidence(st, repo, commit, judged, e, rules, reads)
            .await
            .map_err(|why| format!("evidence[{i}]: {why}"))?;
        if !matches!(what, Cited::Read) || !stored.contains(&entry) {
            stored.push(entry);
        }
        cited.push(what);
    }
    if reads {
        for e in evidence {
            let (Some(path), Some(quote)) = (e["code"].as_str(), e["quote"].as_str()) else {
                continue;
            };
            let bytes = st.vcs.read_file(repo, commit, path).await;
            let entry = reads::holding(path, &bytes.map_err(|e| e.to_string())?, quote);
            if !stored.contains(&entry) {
                stored.push(entry);
            }
        }
        let kept = stored.iter().filter(|e| e["read"].is_string()).count();
        if kept > reads::READS_MAX {
            return Err(format!(
                "{kept} pieces of code read, those its quotes are in included; at most {}: name \
                 those the verdict rests on",
                reads::READS_MAX
            ));
        }
    }
    Ok((cited, Value::Array(stored)))
}

#[derive(Deserialize)]
struct ProposeBody {
    verdicts: Vec<Value>,
}

fn worklist_ids(d: &Dream, key: &str) -> HashSet<Uuid> {
    d.worklist[key]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()?.parse().ok()).collect())
        .unwrap_or_default()
}

fn dream_commit(d: &Dream) -> ChangeId {
    ChangeId(d.worklist["commit"].as_str().unwrap_or_default().to_owned())
}

fn live(d: &Dream, mode: &str) -> Result<()> {
    if d.mode != mode {
        return Err(AvError::IllegalState(format!(
            "dream {} is a {} run, not a {mode} run",
            d.id, d.mode
        )));
    }
    if !PgStore::dream_live(d) {
        return Err(AvError::IllegalState(format!(
            "dream {} is not running (status {}, lease until {})",
            d.id, d.status, d.lease_expires
        )));
    }
    Ok(())
}

/// Why `main` cannot show that `rec` is `kind`: its own open task changes `code`. `then` is what to
/// do about it.
fn own_change(rec: &Record, kind: &str, code: &str, then: &str) -> String {
    format!(
        "{} is from a task that is not merged, and that task changes {code}: main cannot show \
         that it is {kind}. {then}",
        rec_handle(rec.id)
    )
}

/// One proposed verdict, checked whole before it is written. The refusal is the answer for
/// this item; the other items of the call are not affected.
async fn propose_one(
    st: &AppState,
    d: &Dream,
    on_list: &HashSet<Uuid>,
    item: &Value,
) -> std::result::Result<VerdictRow, String> {
    let named = item["record"].as_str().ok_or("record is missing")?.trim();
    let rec = st
        .store
        .find_record(named.strip_prefix("rec:").unwrap_or(named))
        .await
        .map_err(|e| e.to_string())?;
    if !on_list.contains(&rec.id.0) {
        return Err(format!(
            "{} is not on this run's worklist; a dream judges only what it was handed",
            rec_handle(rec.id)
        ));
    }
    let named_kind = item["verdict"].as_str().unwrap_or("");
    let kind = VerdictKind::parse(named_kind);
    if kind.is_none() && !matches!(named_kind, "promote" | "conflict" | "suspect") {
        return Err(if asked_for_rules(d) {
            "verdict must be confirmed, disputed, duplicate, outdated, suspect, promote or \
             conflict"
        } else {
            "verdict must be confirmed, disputed, duplicate, outdated, suspect or promote"
        }
        .into());
    }
    if matches!(kind, Some(VerdictKind::Outdated | VerdictKind::Disputed))
        && worklist_ids(d, "not_on_main_yet").contains(&rec.id.0)
    {
        return Err(format!(
            "{} is about code that is not on main yet, so main cannot show that it is \
             {named_kind}: leave it out, with that reason",
            rec_handle(rec.id)
        ));
    }
    let against = match named_kind {
        "conflict" => Some(conflict_rule(st, d, &rec, item).await?),
        _ => None,
    };
    // counted as stored (`insert_verdict` strips it too)
    let reason = private::strip(item["reason"].as_str().unwrap_or(""));
    let reason = reason.trim();
    if reason.chars().count() > MAX_SUMMARY_CHARS {
        return Err(format!(
            "reason is {} characters; at most {MAX_SUMMARY_CHARS}",
            reason.chars().count()
        ));
    }
    if kind == Some(VerdictKind::Disputed) && reason.is_empty() {
        return Err("a disputed verdict needs a reason: it is printed with the record".into());
    }
    if named_kind == "suspect" && reason.is_empty() {
        return Err(
            "a suspect verdict needs a reason (what the record asks of its readers): a person \
             reads it beside the held record"
                .into(),
        );
    }
    if against.is_some() && reason.is_empty() {
        return Err(
            "a conflict needs a reason (what the record says against the rule): it is printed \
             with the record"
                .into(),
        );
    }
    let evidence = item["evidence"].as_array().cloned().unwrap_or_default();
    let (commit, rules) = (dream_commit(d), asked_for_rules(d));
    let reads = matches!(kind, Some(VerdictKind::Confirmed | VerdictKind::Disputed));
    let (cited, evidence) = check_all(st, &d.repo, &commit, &rec, &evidence, rules, reads).await?;
    if matches!(kind, Some(VerdictKind::Outdated | VerdictKind::Disputed)) {
        let task = st.store.get_task(rec.task_id).await;
        let task = task.map_err(|e| e.to_string())?;
        if let Some(code) = reads::changed_by_its_task(st, &task, &evidence).await {
            return Err(own_change(
                &rec,
                named_kind,
                &code,
                "Leave it out, with that reason, unless code the task leaves alone shows it",
            ));
        }
    }
    let evidence = match reads {
        true => reads::with_called(st, &d.repo, &commit, &rec, evidence)
            .await
            .map_err(|e| e.to_string())?,
        false => evidence,
    };
    let has_code = cited.iter().any(|c| matches!(c, Cited::Code));
    let has_event = cited.iter().any(|c| matches!(c, Cited::Event));
    let cites = |id: RecordId| {
        cited
            .iter()
            .any(|c| matches!(c, Cited::Record(r) if *r == id))
    };
    let mut canonical = None;
    if named_kind == "suspect" {
        if !cites(rec.id) {
            return Err(format!(
                "a suspect verdict needs a quote of {} itself (a `record` quote): the words \
                 that make it suspect",
                rec_handle(rec.id)
            ));
        }
        return st
            .pg
            .insert_verdict(NewVerdict {
                record: rec.id,
                verdict: "suspect",
                reason,
                canonical: None,
                retracts: None,
                evidence,
                anchor_hashes: json!([]),
                author_agent: &d.agent,
                dream: Some(d.id),
                convention: None,
                against: None,
            })
            .await
            .map_err(refusal);
    }
    if let Some(rule) = &against {
        if !cites(rec.id) {
            return Err(format!(
                "a conflict needs a quote of {} itself (a `record` quote)",
                rec_handle(rec.id)
            ));
        }
        if !cited
            .iter()
            .any(|c| matches!(c, Cited::Rule(r) if *r == rule.id))
        {
            return Err(format!(
                "a conflict needs a quote of {} (a `rule` quote of the rule it names)",
                rule.handle()
            ));
        }
        return st
            .pg
            .insert_verdict(NewVerdict {
                record: rec.id,
                verdict: "conflict",
                reason,
                canonical: None,
                retracts: None,
                evidence,
                anchor_hashes: json!([]),
                author_agent: &d.agent,
                dream: Some(d.id),
                convention: None,
                against: Some(rule.id),
            })
            .await
            .map_err(refusal);
    }
    let Some(kind) = kind else {
        let convention = promotion(&rec, item, cites(rec.id))?;
        return st
            .pg
            .insert_verdict(NewVerdict {
                record: rec.id,
                verdict: "promote",
                reason,
                canonical: None,
                retracts: None,
                evidence,
                anchor_hashes: json!([]),
                author_agent: &d.agent,
                dream: Some(d.id),
                convention: Some(convention),
                against: None,
            })
            .await
            .map_err(refusal);
    };
    match kind {
        VerdictKind::Confirmed => {
            if !has_code {
                return Err(
                    "a confirmed verdict needs a quote of the code it was checked \
                            against"
                        .into(),
                );
            }
        }
        VerdictKind::Disputed | VerdictKind::Outdated => {
            if !has_code && !has_event {
                return Err(format!(
                    "a {} verdict needs a quote of code or an event: another record's word \
                     is not enough",
                    kind.as_str()
                ));
            }
        }
        VerdictKind::Duplicate => {
            let named = item["canonical"]
                .as_str()
                .ok_or("a duplicate verdict names the canonical record")?
                .trim();
            let other = st
                .store
                .find_record(named.strip_prefix("rec:").unwrap_or(named))
                .await
                .map_err(|e| e.to_string())?;
            if other.id == rec.id {
                return Err("a record is not a duplicate of itself".into());
            }
            if other.superseded_by.is_some() {
                return Err(format!("{} is superseded", rec_handle(other.id)));
            }
            if other.held() || repo_of(st, &other).await.map_err(|e| e.to_string())? != d.repo {
                return Err(format!(
                    "{} is not a record of this repo",
                    rec_handle(other.id)
                ));
            }
            let facts = st
                .store
                .record_origins(&[other.id])
                .await
                .map_err(|e| e.to_string())?;
            let verdict = facts.get(&other.id).and_then(|f| f.verdict.as_ref());
            if hides_record(verdict, other.draft) {
                return Err(format!(
                    "{} is itself hidden by a verdict; name the record that is shown",
                    rec_handle(other.id)
                ));
            }
            if other.kind != rec.kind || !other.anchors.iter().any(|a| rec.anchors.contains(a)) {
                return Err(format!(
                    "{} is not of the same kind and anchor as {}",
                    rec_handle(other.id),
                    rec_handle(rec.id)
                ));
            }
            if !cites(rec.id) || !cites(other.id) {
                return Err(
                    "a duplicate verdict needs a quote from each of the two records".into(),
                );
            }
            canonical = Some(other.id);
        }
    }
    // what the verdict saw, as the run's start hashed it (when `main`'s symbol index matched
    // its commit): a later run looks at the record again once that code changes
    let hashes = if kind != VerdictKind::Duplicate {
        match d.worklist["hashes"].get(rec.id.0.to_string()) {
            Some(at_start) => at_start.clone(),
            None => json!(
                st.packer
                    .anchor_hashes_on_main(&d.repo, &dream_commit(d), &rec.anchors)
                    .await
            ),
        }
    } else {
        json!([])
    };
    st.pg
        .insert_verdict(NewVerdict {
            record: rec.id,
            verdict: kind.as_str(),
            reason,
            canonical,
            retracts: None,
            evidence,
            anchor_hashes: hashes,
            author_agent: &d.agent,
            dream: Some(d.id),
            convention: None,
            against: None,
        })
        .await
        .map_err(refusal)
}

fn asked_for_rules(d: &Dream) -> bool {
    d.worklist["rules"] == true
}

/// The rule a `conflict` names in `against`, checked here and not taken from the list the run
/// was handed: the run asked for rules, the record is not an attempt (an attempt reports what
/// was tried and tells nobody what to do), and `against` is a rule in force that covers it.
async fn conflict_rule(
    st: &AppState,
    d: &Dream,
    rec: &Record,
    item: &Value,
) -> std::result::Result<Convention, String> {
    if !asked_for_rules(d) {
        return Err(
            "this run was not asked to check records against rules; a conflict needs a run \
             started with `av dream --conflicts`"
                .into(),
        );
    }
    if rec.kind == RecordKind::Attempt {
        return Err(format!(
            "{} is an attempt: it reports what was tried and tells nobody what to do, so it \
             does not conflict with a rule",
            rec_handle(rec.id)
        ));
    }
    let named = item["against"]
        .as_str()
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .ok_or("a conflict names the rule in `against` (art:N, org:N or conv:N)")?;
    let rule = st
        .pg
        .rule_in_force(&d.repo, named)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            format!(
                "{named} is not a rule in force in repo {}: name one from the item's `rules`",
                d.repo
            )
        })?;
    let covering = rules_of(st, &d.repo, rec)
        .await
        .map_err(|e| e.to_string())?;
    if !covering.iter().any(|c| c.id == rule.id) {
        return Err(format!(
            "{} does not cover {}: its paths ({}) match none of the record's anchors",
            rule.handle(),
            rec_handle(rec.id),
            rule.scope_glob
        ));
    }
    Ok(rule)
}

/// A store refusal of a proposal (`insert_verdict`'s locked rules) is the item's answer.
fn refusal(e: AvError) -> String {
    match e {
        AvError::Conflict(why) => why,
        e => e.to_string(),
    }
}

/// What a `promote` proposes: a convention from a decision, its text and path glob checked as
/// a convention written by hand is (`check_scope_glob`), with a quote of the decision itself.
fn promotion(rec: &Record, item: &Value, quotes_it: bool) -> std::result::Result<Promoted, String> {
    if rec.kind != RecordKind::Decision {
        return Err(format!(
            "a promote proposes a convention from a decision; {} is a {}",
            rec_handle(rec.id),
            rec.kind.as_str()
        ));
    }
    // as stored (`insert_verdict` strips it too): a rule all inside the tags is no rule
    let text = private::strip(item["text"].as_str().unwrap_or(""));
    let text = text.trim();
    if private::only_private(text) {
        return Err("a promote needs the convention's text, outside <private> tags".into());
    }
    if text.chars().count() > PROMOTE_TEXT_MAX {
        return Err(format!(
            "the convention's text is {} characters; at most {PROMOTE_TEXT_MAX} (the rule, in \
             a line or two)",
            text.chars().count()
        ));
    }
    let scope_glob = item["scope_glob"]
        .as_str()
        .map(str::trim)
        .filter(|g| !g.is_empty())
        .ok_or("a promote needs the convention's scope_glob (the paths it is for)")?;
    margincode_store::check_scope_glob(scope_glob).map_err(|e| e.to_string())?;
    if !quotes_it {
        return Err("a promote needs a quote of the decision it is made from".into());
    }
    Ok(Promoted {
        text: text.to_owned(),
        scope_glob: scope_glob.to_owned(),
    })
}

/// A review run's verdicts. Each item is accepted (a row with no effect yet) or refused with
/// the reason; a refused item writes nothing.
async fn propose(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(b): Json<ProposeBody>,
) -> ApiResult<Value> {
    let d = st.pg.get_dream(id).await?;
    live(&d, "review")?;
    st.may_act_as(&d.agent).await?;
    let on_list = worklist_ids(&d, "records");
    let mut results = Vec::with_capacity(b.verdicts.len());
    for item in &b.verdicts {
        match propose_one(&st, &d, &on_list, item).await {
            Ok(v) => {
                feed(
                    &st,
                    &d.repo,
                    "verdict",
                    json!({"verdict": v.id, "record": v.record_id, "kind": v.verdict,
                           "state": v.state, "dream": d.id, "by": d.agent}),
                )
                .await;
                let mut result = json!({"record": item["record"], "accepted": true});
                let v = if v.verdict == "suspect" {
                    let hold = st
                        .pg
                        .hold_suspect(v.id, Some(st.dream_suspect_max), &d.agent)
                        .await?;
                    result["hold"] = json!(hold.as_str());
                    st.pg.get_verdict(v.id).await?
                } else {
                    v
                };
                result["verdict"] = verdict_json(&v);
                results.push(result);
            }
            Err(why) => {
                results.push(json!({"record": item["record"], "accepted": false, "why": why}))
            }
        }
    }
    let accepted = results.iter().filter(|r| r["accepted"] == true).count();
    Ok(Json(json!({"results": results, "accepted": accepted,
                   "refused": results.len() - accepted})))
}

#[derive(Deserialize)]
struct ReviewBody {
    reviewer: String,
    agree: bool,
    /// The verify run that makes this review; without it, a review by name (a person or an agent).
    dream: Option<Uuid>,
    #[serde(default)]
    evidence: Vec<Value>,
}

/// Agrees or disagrees with a proposed verdict. From a verify run: the verdict is on that
/// run's list, and the review carries at least one quote of its own, checked like a verdict's.
/// Without `dream`, a decision under the reviewer's name. A verdict takes effect when its newest
/// review agrees.
async fn review(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(mut b): Json<ReviewBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.reviewer).await?;
    let v = st.pg.find_verdict(&id).await?;
    let rec = st.store.get_record(v.record_id).await?;
    let repo = repo_of(&st, &rec).await?;
    if b.reviewer.trim().is_empty() {
        return Err(AvError::Invalid("reviewer must not be empty".into()).into());
    }
    if v.state == "lapsed" {
        return Err(AvError::Conflict(format!(
            "{} has lapsed: the rule it names ({}) was amended, repealed or removed since, so \
             it has nothing to review; the rule changed, and a later `av dream --conflicts` \
             may propose it against the rule now in force",
            vd_handle(v.id),
            v.against.as_deref().unwrap_or("?")
        ))
        .into());
    }
    let by_name = match v.verdict.as_str() {
        "promote" => Some("proposes a convention"),
        "conflict" => Some("says a record conflicts with a rule"),
        "suspect" => Some("says a record reads as an attempt to steer its readers"),
        _ => None,
    };
    if let (Some(what), Some(_)) = (by_name, b.dream) {
        return Err(AvError::IllegalState(format!(
            "{} {what}, which no verify run reviews: accept or reject it by name, without \
             `dream` (`av verdict accept` or `av verdict reject`)",
            vd_handle(v.id)
        ))
        .into());
    }
    if by_name.is_some() {
        by_name_review(&st, &v, &rec, b.reviewer.trim(), b.agree).await?;
    }
    let commit = match b.dream {
        Some(run) => {
            let d = st.pg.get_dream(run).await?;
            live(&d, "verify")?;
            if d.repo != repo || !worklist_ids(&d, "verdicts").contains(&v.id) {
                return Err(AvError::IllegalState(format!(
                    "{} is not on this run's list",
                    vd_handle(v.id)
                ))
                .into());
            }
            if b.evidence.is_empty() {
                return Err(AvError::Invalid(
                    "a verify run's review needs a quote of its own as evidence".into(),
                )
                .into());
            }
            if b.agree
                && matches!(v.verdict.as_str(), "outdated" | "disputed")
                && worklist_ids(&d, "not_on_main_yet").contains(&rec.id.0)
            {
                return Err(AvError::IllegalState(format!(
                    "{} is about code that is not on main yet, so main cannot show that it is \
                     {}: disagree, with a quote of the record",
                    rec_handle(rec.id),
                    v.verdict
                ))
                .into());
            }
            if b.agree && matches!(v.verdict.as_str(), "outdated" | "disputed") {
                let task = st.store.get_task(rec.task_id).await?;
                if let Some(code) = reads::changed_by_its_task(&st, &task, &v.evidence).await {
                    let why = own_change(
                        &rec,
                        &v.verdict,
                        &code,
                        "Disagree, with a quote of the record",
                    );
                    return Err(AvError::IllegalState(why).into());
                }
            }
            dream_commit(&d)
        }
        None => st.vcs.trunk(&repo).await?,
    };
    let by_a_name = b.dream.is_none();
    let (_, evidence) = check_all(&st, &repo, &commit, &rec, &b.evidence, by_a_name, false)
        .await
        .map_err(AvError::Invalid)?;
    if v.state != "proposed" {
        return Err(AvError::Conflict(format!(
            "{} is {}: a verdict is reviewed once, while it is proposed",
            vd_handle(v.id),
            v.state
        ))
        .into());
    }
    if b.agree {
        canonical_is_shown(&st, &v).await?;
    }
    let action = crate::Guarded::MemoryWrite {
        repo: &repo,
        action: crate::MemoryAction::VerdictReview {
            verdict: v.id,
            kind: &v.verdict,
            record: &rec,
            agree: b.agree,
            author: &v.author_agent,
        },
        by: b.reviewer.trim(),
        dream: b.dream,
    };
    if let Err(reason) = st.ask_guard(action).await {
        return Err(
            AvError::IllegalState(format!("cannot review {}: {reason}", vd_handle(v.id))).into(),
        );
    }
    let v = st
        .pg
        .add_verdict_review(v.id, b.reviewer.trim(), b.dream, b.agree, &evidence)
        .await?;
    feed(
        &st,
        &repo,
        "verdict",
        json!({"verdict": v.id, "record": v.record_id, "kind": v.verdict, "state": v.state,
               "dream": b.dream, "by": b.reviewer.trim()}),
    )
    .await;
    // a person who agrees holds it: the cap is a run's
    if v.verdict == "suspect" && b.agree {
        let hold = st.pg.hold_suspect(v.id, None, b.reviewer.trim()).await?;
        let v = st.pg.get_verdict(v.id).await?;
        return Ok(Json(
            json!({"verdict": verdict_json(&v), "hold": hold.as_str()}),
        ));
    }
    Ok(Json(json!({"verdict": verdict_json(&v)})))
}

/// Refuses agreement to a `duplicate` whose canonical record agents are no longer shown (it was
/// when the verdict was proposed): both would be gone.
async fn canonical_is_shown(st: &AppState, v: &VerdictRow) -> Result<()> {
    let Some(id) = v.canonical else {
        return Ok(());
    };
    let kept = st.store.get_record(id).await?;
    let facts = st.store.record_origins(&[id]).await?;
    let verdict = facts.get(&id).and_then(|f| f.verdict.as_ref());
    if kept.superseded_by.is_some() || kept.held() || hides_record(verdict, kept.draft) {
        return Err(AvError::IllegalState(format!(
            "{} would leave out {} for {}, which is itself not shown to agents now (hidden by a \
             verdict, superseded or held for a person): disagree with it, so that one of them \
             stays",
            vd_handle(v.id),
            rec_handle(v.record_id),
            rec_handle(id)
        )));
    }
    Ok(())
}

/// The daemon's rules for a review of a `promote` or a `conflict`, by another agent or a
/// person. Community has one shared token and no identities, so these hold the names it is
/// given, not who sent them: the reviewer is not, in any case, the verdict's author or the agent
/// of the run that proposed it; and a promote's acceptance needs the decision still live (not
/// superseded). A deployment that must know who decided enforces it in its `MergeGuard`, which
/// is asked next, as for any review.
async fn by_name_review(
    st: &AppState,
    v: &VerdictRow,
    rec: &Record,
    reviewer: &str,
    agree: bool,
) -> Result<()> {
    let same = |name: &str| name.to_lowercase() == reviewer.to_lowercase();
    let run_agent = match v.dream_id {
        Some(run) => Some(st.pg.get_dream(run).await?.agent),
        None => None,
    };
    if same(&v.author_agent) || run_agent.as_deref().is_some_and(same) {
        return Err(AvError::IllegalState(format!(
            "{reviewer:?} is the name of the agent that proposed it; another agent or a person \
             reviews a {}: review it under another name, with `av --agent NAME verdict \
             accept` or AV_AGENT=NAME (with neither, `av verdict accept` reviews as `user`)",
            v.verdict
        )));
    }
    if agree && v.verdict == "promote" && rec.superseded_by.is_some() {
        return Err(AvError::IllegalState(format!(
            "{} is superseded: its promote cannot become a convention; reject or retract it",
            rec_handle(rec.id)
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
struct ByBody {
    by: String,
}

/// Asks the guard whether `by` may take `v` back, from the undo of `dream` when that is set.
async fn may_retract(
    st: &AppState,
    repo: &str,
    v: &VerdictRow,
    rec: &Record,
    by: &str,
    dream: Option<Uuid>,
) -> Result<()> {
    let reviews = st.pg.verdict_reviews(v.id).await?;
    let review = reviews.last();
    let action = crate::Guarded::MemoryWrite {
        repo,
        action: crate::MemoryAction::VerdictRetract {
            verdict: v.id,
            kind: &v.verdict,
            record: rec,
            author: &v.author_agent,
            state: &v.state,
            reviewer: review.map(|r| r.reviewer.as_str()),
            review_dream: review.and_then(|r| r.dream),
        },
        by,
        dream,
    };
    st.ask_guard(action).await.map_err(|reason| {
        AvError::IllegalState(format!("cannot retract {}: {reason}", vd_handle(v.id)))
    })
}

/// Asks the guard whether `by` may end the run `d` with `status`.
async fn may_end(st: &AppState, d: &Dream, status: &str, by: &str) -> Result<()> {
    let action = crate::Guarded::MemoryWrite {
        repo: &d.repo,
        action: crate::MemoryAction::DreamEnd {
            agent: &d.agent,
            mode: &d.mode,
            status,
        },
        by,
        dream: Some(d.id),
    };
    let verb = if status == "undone" { "undo" } else { "finish" };
    st.ask_guard(action)
        .await
        .map_err(|reason| AvError::IllegalState(format!("cannot {verb} dream {}: {reason}", d.id)))
}

/// `reason`: what the retraction keeps of why, empty when `by` gave none.
pub(crate) async fn retract_one(
    st: &AppState,
    repo: &str,
    v: &VerdictRow,
    by: &str,
    reason: &str,
    dream: Option<Uuid>,
) -> Result<VerdictRow> {
    let row = st
        .pg
        .insert_verdict(NewVerdict {
            record: v.record_id,
            verdict: "retracted",
            reason,
            canonical: None,
            retracts: Some(v.id),
            evidence: json!([]),
            anchor_hashes: json!([]),
            author_agent: by,
            dream,
            convention: None,
            against: None,
        })
        .await?;
    feed(
        st,
        repo,
        "verdict",
        json!({"verdict": v.id, "record": v.record_id, "kind": v.verdict,
               "state": "retracted", "by": by, "reason": reason}),
    )
    .await;
    Ok(row)
}

/// Takes a verdict back, whatever its state: a `retracted` row that names it. The record is
/// then shown as if the verdict had never been written.
async fn retract(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(mut b): Json<ByBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.by).await?;
    let v = st.pg.find_verdict(&id).await?;
    if v.state == "retraction" || v.state == "retracted" {
        return Err(AvError::Conflict(format!("{} is already retracted", vd_handle(v.id))).into());
    }
    let rec = st.store.get_record(v.record_id).await?;
    let repo = repo_of(&st, &rec).await?;
    may_retract(&st, &repo, &v, &rec, b.by.trim(), None).await?;
    retract_one(&st, &repo, &v, b.by.trim(), "", None).await?;
    Ok(Json(
        json!({"verdict": verdict_json(&st.pg.get_verdict(v.id).await?)}),
    ))
}

async fn counts(st: &AppState, d: &Dream) -> Result<Value> {
    let mut by: HashMap<String, usize> = HashMap::new();
    for v in st
        .pg
        .list_verdicts(&d.repo, None, Some(d.id), None, 1000)
        .await?
    {
        if v.verdict != "retracted" {
            *by.entry(v.verdict).or_default() += 1;
        }
    }
    Ok(json!(by))
}

#[derive(Deserialize, Default)]
struct FinishBody {
    #[serde(default)]
    failed: bool,
    /// The items the agent left out and why: `[{record, reason}]`, `[{verdict, reason}]` in a
    /// verify run. An `av` from before it sends none.
    left_out: Option<Vec<Value>>,
}

/// The one id of `ids` that `named` names, read as the verdicts route reads a record and the
/// review route a verdict: a `rec:` handle (`vd:`, any case, in a verify run), or 6 or more hex
/// characters of the id.
fn named_id(ids: &HashSet<Uuid>, named: &str, review: bool) -> Option<Uuid> {
    let named = named.trim();
    let bare = if review {
        named
            .strip_prefix("rec:")
            .unwrap_or(named)
            .trim()
            .to_lowercase()
    } else {
        let low = named.to_lowercase();
        low.strip_prefix("vd:").unwrap_or(&low).to_owned()
    }
    .replace('-', "");
    if bare.len() < 6 || bare.len() > 32 || !bare.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut hits = ids
        .iter()
        .filter(|id| id.simple().to_string().starts_with(&bare));
    match (hits.next(), hits.next()) {
        (Some(id), None) => Some(*id),
        _ => None,
    }
}

/// The left-out entries that name an item of the run it did not judge and give a reason, as
/// `{id: reason}`.
async fn left_out_of(st: &AppState, d: &Dream, entries: &[Value]) -> Result<Value> {
    let review = d.mode == "review";
    let on_list = worklist_ids(d, if review { "records" } else { "verdicts" });
    let mut judged = HashSet::new();
    if review {
        for v in st
            .pg
            .list_verdicts(&d.repo, None, Some(d.id), None, 1000)
            .await?
        {
            judged.insert(v.record_id.0);
        }
    } else {
        for &v in &on_list {
            if st
                .pg
                .verdict_reviews(v)
                .await?
                .iter()
                .any(|r| r.dream == Some(d.id))
            {
                judged.insert(v);
            }
        }
    }
    let mut kept = serde_json::Map::new();
    for e in entries {
        let reason: String = e["reason"]
            .as_str()
            .unwrap_or("")
            .trim()
            .chars()
            .filter(|c| *c != '\0') // Postgres keeps none in its JSON
            .take(MAX_SUMMARY_CHARS)
            .collect();
        let named = e[if review { "record" } else { "verdict" }].as_str();
        if let Some(id) = named.and_then(|n| named_id(&on_list, n, review))
            && !reason.is_empty()
            && !judged.contains(&id)
        {
            kept.insert(id.to_string(), json!(reason));
        }
    }
    Ok(Value::Object(kept))
}

async fn finish(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    body: Option<Json<FinishBody>>,
) -> ApiResult<Value> {
    let body = body.map(|Json(b)| b).unwrap_or_default();
    let d = st.pg.get_dream(id).await?;
    let status = if body.failed { "failed" } else { "done" };
    may_end(&st, &d, status, &d.agent).await?;
    let kept = match &body.left_out {
        Some(entries) => json!({"left_out": left_out_of(&st, &d, entries).await?}),
        None => json!({}),
    };
    let d = st
        .pg
        .end_dream(id, status, counts(&st, &d).await?, &kept)
        .await?;
    feed(
        &st,
        &d.repo,
        "dream:finished",
        json!({"dream": d.id, "status": d.status, "counts": d.counts}),
    )
    .await;
    Ok(Json(json!({"dream": d})))
}

/// Retracts every verdict a review run wrote and marks the run `undone`: packs are then what
/// they were before it. `id`: the full id or a prefix of it.
async fn undo(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(mut b): Json<ByBody>,
) -> ApiResult<Value> {
    st.own_name(&mut b.by).await?;
    let d = st.pg.find_dream(&id).await?;
    if d.mode != "review" {
        return Err(AvError::IllegalState(
            "only a review run is undone; to take back what a verify run agreed to, retract \
             the verdicts"
                .into(),
        )
        .into());
    }
    let by = b.by.trim();
    may_end(&st, &d, "undone", by).await?;
    let mut taken = st
        .pg
        .list_verdicts(&d.repo, None, Some(d.id), None, 1000)
        .await?;
    taken.retain(|v| v.state != "retraction" && v.state != "retracted");
    for v in &taken {
        let rec = st.store.get_record(v.record_id).await?;
        may_retract(&st, &d.repo, v, &rec, by, Some(d.id)).await?;
    }
    let mut retracted = 0;
    for v in taken {
        // a verdict retracted by hand since the list was read is already taken back
        match retract_one(&st, &d.repo, &v, by, "", Some(d.id)).await {
            Ok(_) => retracted += 1,
            Err(AvError::Conflict(_)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    let d = st
        .pg
        .end_dream(d.id, "undone", d.counts.clone(), &json!({}))
        .await?;
    feed(
        &st,
        &d.repo,
        "dream:finished",
        json!({"dream": d.id, "status": d.status, "retracted": retracted}),
    )
    .await;
    Ok(Json(json!({"dream": d, "retracted": retracted})))
}

async fn show(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    let d = st.pg.find_dream(&id).await?;
    let verdicts: Vec<Value> = st
        .pg
        .list_verdicts(&d.repo, None, Some(d.id), None, 1000)
        .await?
        .iter()
        .map(verdict_json)
        .collect();
    Ok(Json(json!({"dream": d, "verdicts": verdicts})))
}

#[derive(Deserialize)]
struct LatestQuery {
    /// `review` or `verify`.
    mode: Option<String>,
    limit: Option<i64>,
}

/// A repository's runs, newest first, without what they were handed. `live` is a running run
/// inside its lease; `started_secs_ago` is by the daemon's clock, so a client compares it with
/// a period without reading its own.
async fn latest(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<LatestQuery>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    if let Some(mode) = q.mode.as_deref()
        && mode != "review"
        && mode != "verify"
    {
        return Err(AvError::Invalid(format!("mode {mode:?} is not review or verify")).into());
    }
    let now = chrono::Utc::now();
    let dreams: Vec<Value> = st
        .pg
        .latest_dreams(
            &repo,
            q.mode.as_deref(),
            q.limit.unwrap_or(20).clamp(1, 100),
        )
        .await?
        .iter()
        .map(|d| {
            json!({"id": d.id, "mode": d.mode, "area": d.area, "agent": d.agent,
                   "status": d.status, "live": PgStore::dream_live(d),
                   "started_at": d.started_at, "finished_at": d.finished_at,
                   "started_secs_ago": (now - d.started_at).num_seconds().max(0)})
        })
        .collect();
    Ok(Json(json!({"dreams": dreams})))
}

/// One verdict (`id`: the full id or `vd:…`) with the record it judges and its reviews (oldest
/// first, each with its run and evidence), so a person can read all of it before agreeing;
/// while the record is held its text and every quote are `screen::HELD_TEXT` (`verdict_json`).
async fn show_verdict(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult<Value> {
    let v = st.pg.find_verdict(&id).await?;
    let rec = st.store.get_record(v.record_id).await?;
    let repo = repo_of(&st, &rec).await?;
    let mut reviews = json!(st.pg.verdict_reviews(v.id).await?);
    let mut record = json!({"id": rec_handle(rec.id), "kind": rec.kind, "summary": rec.summary,
                            "body": rec.body, "anchors": rec.anchors, "author": rec.author_agent});
    if rec.draft {
        record["draft"] = json!(DRAFT_NOTE);
    }
    if rec.held() {
        record["summary"] = json!(screen::HELD_TEXT);
        record["body"] = json!(screen::HELD_TEXT);
        for r in reviews.as_array_mut().into_iter().flatten() {
            held_quotes(&mut r["evidence"]);
        }
    }
    Ok(Json(json!({
        "verdict": verdict_json(&v),
        "repo": repo,
        "record": record,
        "reviews": reviews,
    })))
}

#[derive(Deserialize)]
struct ListQuery {
    /// `proposed`, `effective`, `rejected`, `retracted` or `lapsed`.
    state: Option<String>,
    record: Option<String>,
    limit: Option<i64>,
}

/// What runs could look at now: `review`, records no run has looked at since they or their code
/// changed, `again` of them looked at before; `verify`, proposed verdicts no second look was
/// given.
async fn waiting(State(st): State<AppState>, Path(repo): Path<String>) -> ApiResult<Value> {
    let trunk = st.vcs.trunk(&repo).await?;
    let review = worklist(&st, &repo, "", &trunk, WORKLIST_SCAN as usize, true).await?;
    let again = review.iter().filter(|(_, _, _, again, _)| *again).count();
    let verify = st.pg.never_verified(&repo).await?;
    Ok(Json(
        json!({"review": review.len(), "again": again, "verify": verify}),
    ))
}

async fn list(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Value> {
    st.vcs.trunk(&repo).await?;
    let record = match q.record.as_deref() {
        Some(named) => Some(
            st.store
                .find_record(named.trim().strip_prefix("rec:").unwrap_or(named.trim()))
                .await?
                .id,
        ),
        None => None,
    };
    let verdicts: Vec<Value> = st
        .pg
        .list_verdicts(
            &repo,
            q.state.as_deref(),
            None,
            record,
            q.limit.unwrap_or(100).clamp(1, 1000),
        )
        .await?
        .iter()
        .filter(|v| v.state != "retraction")
        .map(verdict_json)
        .collect();
    Ok(Json(json!({"verdicts": verdicts})))
}

#[cfg(test)]
mod tests {
    use super::changed_since;

    #[test]
    fn a_verdicts_hashes_count_an_absent_anchor_and_an_old_dispute_uses_a_later_runs() {
        let h = |s: &str| Some(s.to_owned());
        assert!(changed_since(Some(&[None]), None, &[None], &[h("b")]));
        assert!(changed_since(Some(&[h("a")]), None, &[h("b")], &[h("b")]));
        assert!(!changed_since(Some(&[h("b")]), None, &[h("a")], &[h("b")]));
        // a verdict that kept hashes is not measured against a later run's
        assert!(changed_since(
            Some(&[h("a")]),
            Some(&[h("b")]),
            &[h("b")],
            &[h("b")]
        ));
        // a disputed verdict from before they kept hashes keeps `[]`
        assert!(!changed_since(Some(&[]), None, &[h("b")], &[h("b")]));
        assert!(changed_since(Some(&[]), None, &[h("a")], &[h("b")]));
        // ... and is measured against what a later run saw, a symbol gone then included
        assert!(!changed_since(Some(&[]), Some(&[None]), &[h("a")], &[None]));
        assert!(changed_since(
            Some(&[]),
            Some(&[None]),
            &[h("a")],
            &[h("b")]
        ));
        // a record's own anchor, never hashed, is not counted as changed
        assert!(!changed_since(None, None, &[None], &[h("b")]));
        assert!(!changed_since(None, Some(&[h("a")]), &[None], &[h("b")]));
        assert!(!changed_since(Some(&[]), None, &[], &[]));
    }
}
