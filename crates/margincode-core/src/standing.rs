//! Where a record comes from, as the store knows it without a model: what became of the task that
//! wrote it. A decision from work that was reverted or abandoned is served, but ranked lower and
//! marked, so the next agent knows the claim's origin failed. Pure: `margincode-store` answers the
//! facts for a set of records in one query (`IntentStore::record_origins`) and `margincode-pack`
//! applies the factor and prints the label.
//!
//! Outcomes judge code, not notes. A merge shows that code passed review, not that a note about
//! it is true, so no origin raises a record: the best factor is 1.0.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{RecordKind, TaskStatus};

/// What became of the task a record belongs to, at the time of asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Merged,
    /// Its task is still under way: open, handed off, in review or conflicted.
    Open,
    Abandoned,
    /// Its task's merge was reverted after the record was written, and it has not merged again.
    Reverted,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Merged => "merged",
            Origin::Open => "open",
            Origin::Abandoned => "abandoned",
            Origin::Reverted => "reverted",
        }
    }

    /// What a record's line says of its origin; nothing for merged work, so it costs no tokens.
    pub fn label(self) -> Option<&'static str> {
        match self {
            Origin::Merged => None,
            other => Some(other.as_str()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginFacts {
    pub status: TaskStatus,
    pub reverted_at: Option<DateTime<Utc>>,
    /// The newest verdict on the record that a second look confirmed and nothing retracted. A
    /// `duplicate` only while the record it names is not hidden itself; else none.
    pub verdict: Option<EffectiveVerdict>,
    /// The agreed `conflict` verdicts whose rule is still in force, read beside `verdict` and
    /// never in its place: organisation articles first, then the repository's, then conventions.
    pub overruled: Vec<Overruling>,
    /// The dispute av took back when the code it rested on changed (`was_disputed_mark`), while
    /// nothing newer is in effect. It changes no rank: nobody has looked at the record since.
    pub was_disputed: Option<uuid::Uuid>,
}

/// An agreed `conflict` verdict: the record tells agents the opposite of the rule `rule`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overruling {
    pub id: uuid::Uuid,
    /// `org:N`, `art:N` or `conv:<id>`.
    pub rule: String,
    pub reason: String,
}

impl Overruling {
    /// `vd:<8 hex>`, as a record's line names it.
    pub fn handle(&self) -> String {
        verdict_handle(self.id)
    }
}

fn verdict_handle(id: uuid::Uuid) -> String {
    format!("vd:{}", &id.simple().to_string()[..8])
}

/// A later look at a record (`av dream`) that a second run or a person agreed on; it never edits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictKind {
    /// Checked against the code as it is now; still true.
    Confirmed,
    /// The code or a later outcome contradicts it. Shown, marked and ranked low: a disputed
    /// decision is a dead end worth a warning.
    Disputed,
    Duplicate,
    /// Was true; the code it describes is gone or replaced.
    Outdated,
}

impl VerdictKind {
    pub fn as_str(self) -> &'static str {
        match self {
            VerdictKind::Confirmed => "confirmed",
            VerdictKind::Disputed => "disputed",
            VerdictKind::Duplicate => "duplicate",
            VerdictKind::Outdated => "outdated",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "confirmed" => VerdictKind::Confirmed,
            "disputed" => VerdictKind::Disputed,
            "duplicate" => VerdictKind::Duplicate,
            "outdated" => VerdictKind::Outdated,
            _ => return None,
        })
    }

    /// Whether packs and the pre-read hook leave the record out (search still finds it).
    pub fn hides(self) -> bool {
        matches!(self, VerdictKind::Duplicate | VerdictKind::Outdated)
    }
}

/// `VerdictKind::hides` for a record, `draft` or not (`Record::draft`): a draft is av's copy of
/// an agent's closing words that nobody stood behind, so a dispute hides it too.
/// `PgStore::dream_candidates` counts the same records apart in SQL.
pub fn hides_record(verdict: Option<&EffectiveVerdict>, draft: bool) -> bool {
    verdict.is_some_and(|v| v.kind.hides() || (draft && v.kind == VerdictKind::Disputed))
}

/// A draft no `confirmed` verdict has checked: ranked lower, never leading, and marked.
pub fn unchecked_draft(verdict: Option<&EffectiveVerdict>, draft: bool) -> bool {
    draft && !verdict.is_some_and(|v| v.kind == VerdictKind::Confirmed)
}

/// What an unchecked draft's line says after its summary.
pub const DRAFT_MARK: &str = " (draft, unchecked)";

/// What another task's record says after its summary when its writer had read outside content
/// first (`Record::outside`, `margincode_core::provenance`).
pub const OUTSIDE_MARK: &str = " (after outside content)";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveVerdict {
    pub id: uuid::Uuid,
    pub kind: VerdictKind,
    /// Why, in at most 200 characters (always set for `disputed`).
    pub reason: String,
    /// For `confirmed` (and, from dreams that store them, `disputed` and `outdated`): per anchor
    /// of the record, the hash of the anchored code the verdict saw. A confirmed record's
    /// "changed since recorded", and whether a dream looks at a judged record again, are reckoned
    /// from these.
    #[serde(skip)]
    pub anchor_hashes: Vec<Option<String>>,
}

impl EffectiveVerdict {
    /// `vd:<8 hex>`, as a record's line names it.
    pub fn handle(&self) -> String {
        format!("vd:{}", &self.id.simple().to_string()[..8])
    }
}

const OVERRULINGS_SHOWN: usize = 2;

/// Verdict suffixes for a record's printed line: `(short, long)`, where `short` is for a pack
/// handle and `long` carries each verdict's reason and `vd:` handle. Only `disputed` and
/// `overruled` mark a record; any other verdict kind produces nothing.
pub fn verdict_marks(
    verdict: Option<&EffectiveVerdict>,
    overruled: &[Overruling],
) -> (String, String) {
    let disputed = verdict.filter(|v| v.kind == VerdictKind::Disputed);
    let (short, long) = match disputed {
        Some(v) if v.reason.is_empty() => (
            " (disputed)".to_owned(),
            format!(" (disputed, {})", v.handle()),
        ),
        Some(v) => (
            " (disputed)".to_owned(),
            format!(" (disputed: {}, {})", v.reason, v.handle()),
        ),
        None => (String::new(), String::new()),
    };
    match overruled {
        [] => (short, long),
        all => {
            let shown = &all[..all.len().min(OVERRULINGS_SHOWN)];
            let more = match all.len() - shown.len() {
                0 => String::new(),
                n => format!(", +{n} more"),
            };
            let rules: Vec<&str> = shown.iter().map(|o| o.rule.as_str()).collect();
            let why: Vec<String> = shown
                .iter()
                .map(|o| match o.reason.as_str() {
                    "" => format!("{}, {}", o.rule, o.handle()),
                    r => format!("{}: {r}, {}", o.rule, o.handle()),
                })
                .collect();
            let more_long = more.replacen(',', ";", 1);
            (
                format!("{short} (overruled by {}{more})", rules.join(", ")),
                format!("{long} (overruled by {}{more_long})", why.join("; ")),
            )
        }
    }
}

/// What a record says after its summary once av took a dispute of it back because the code that
/// showed it wrong has changed: short and long, without the old reason, which may not hold now.
pub fn was_disputed_mark(dispute: Option<uuid::Uuid>) -> (String, String) {
    const WAS: &str = "was disputed, its code changed since";
    match dispute {
        Some(id) => (
            format!(" ({WAS})"),
            format!(" ({WAS}, {})", verdict_handle(id)),
        ),
        None => Default::default(),
    }
}

/// Long verdict mark parsed from a record JSON object's `verdict`, `overruled` and
/// `was_disputed` fields.
pub fn verdict_mark_from_json(rec: &serde_json::Value) -> String {
    let verdict: Option<EffectiveVerdict> = serde_json::from_value(rec["verdict"].clone()).ok();
    let overruled: Vec<Overruling> =
        serde_json::from_value(rec["overruled"].clone()).unwrap_or_default();
    let was = serde_json::from_value(rec["was_disputed"].clone()).unwrap_or_default();
    was_disputed_mark(was).1 + &verdict_marks(verdict.as_ref(), &overruled).1
}

/// `OUTSIDE_MARK` for a record JSON object whose `outside` names a kind; else nothing (unknown
/// and none seen look alike on a line).
pub fn outside_mark_from_json(rec: &serde_json::Value) -> &'static str {
    match rec["outside"].as_array() {
        Some(kinds) if !kinds.is_empty() => OUTSIDE_MARK,
        _ => "",
    }
}

/// A record JSON object's `kind` as a line prints it: `note (draft)` for a draft.
pub fn kind_from_json(rec: &serde_json::Value) -> String {
    let kind = rec["kind"].as_str().unwrap_or_default();
    match rec["draft"] == true {
        true => format!("{kind} (draft)"),
        false => kind.to_owned(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Standing {
    pub origin: Origin,
    pub factor: f32,
}

pub const REVERTED_FACTOR: f32 = 0.4;
pub const ABANDONED_FACTOR: f32 = 0.6;
pub const DISPUTED_FACTOR: f32 = 0.3;

/// The standing of a record of kind `kind`, written at `written`, whose task is as `facts` say.
///
/// - merged: 1.0.
/// - reverted (a revert after the record was written, and the task is not merged now): 0.4. A
///   record written after the revert belongs to the work that follows it and is `open`.
/// - abandoned: 0.6.
/// - open: 1.0. Work under way is marked and not ranked lower: a factor on open decisions
///   (0.8 was tried) took the lead from records that match the reader's goal, which is measured
///   behaviour, and nothing measured speaks for it.
///
/// An `attempt` keeps 1.0 whatever became of its task: a dead end is still one when the work
/// around it failed, and is often why it failed.
pub fn standing(facts: &OriginFacts, kind: RecordKind, written: DateTime<Utc>) -> Standing {
    let origin = match facts.status {
        TaskStatus::Merged => Origin::Merged,
        TaskStatus::Abandoned => Origin::Abandoned,
        _ if facts.reverted_at.is_some_and(|at| at > written) => Origin::Reverted,
        _ => Origin::Open,
    };
    let mut factor = match (origin, kind) {
        (Origin::Merged | Origin::Open, _) | (_, RecordKind::Attempt) => 1.0,
        (Origin::Reverted, _) => REVERTED_FACTOR,
        (Origin::Abandoned, _) => ABANDONED_FACTOR,
    };
    // a disputed record of any kind: an attempt someone showed to be wrong is not a dead end;
    // overruled by a rule ranks the same, and both together no lower
    if !facts.overruled.is_empty()
        || facts
            .verdict
            .as_ref()
            .is_some_and(|v| v.kind == VerdictKind::Disputed)
    {
        factor *= DISPUTED_FACTOR;
    }
    Standing { origin, factor }
}

/// `standing` as if every task had merged, so only a verdict counts (a daemon with
/// `AV_PLAIN_RECORDS` on); the origin is then `Merged`, which carries no label.
pub fn without_origin(facts: &OriginFacts, kind: RecordKind, written: DateTime<Utc>) -> Standing {
    let merged = OriginFacts {
        status: TaskStatus::Merged,
        reverted_at: None,
        verdict: facts.verdict.clone(),
        overruled: facts.overruled.clone(),
        was_disputed: facts.was_disputed,
    };
    standing(&merged, kind, written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    const KINDS: [RecordKind; 7] = [
        RecordKind::Intent,
        RecordKind::Decision,
        RecordKind::Attempt,
        RecordKind::Note,
        RecordKind::Handoff,
        RecordKind::Review,
        RecordKind::Validation,
    ];
    const STATUSES: [TaskStatus; 6] = [
        TaskStatus::Open,
        TaskStatus::HandedOff,
        TaskStatus::InReview,
        TaskStatus::Conflicted,
        TaskStatus::Merged,
        TaskStatus::Abandoned,
    ];

    fn at(status: TaskStatus, reverted_after: Option<i64>, kind: RecordKind) -> Standing {
        let written = Utc::now();
        let facts = OriginFacts {
            status,
            reverted_at: reverted_after.map(|s| written + Duration::seconds(s)),
            verdict: None,
            overruled: vec![],
            was_disputed: None,
        };
        standing(&facts, kind, written)
    }

    #[test]
    fn merged_work_is_the_baseline_and_nothing_ranks_above_it() {
        for kind in KINDS {
            let s = at(TaskStatus::Merged, None, kind);
            assert_eq!((s.origin, s.factor), (Origin::Merged, 1.0), "{kind:?}");
            let s = at(TaskStatus::Merged, Some(60), kind);
            assert_eq!((s.origin, s.factor), (Origin::Merged, 1.0), "{kind:?}");
        }
        for status in STATUSES {
            for kind in KINDS {
                for rev in [None, Some(-60), Some(60)] {
                    assert!(at(status, rev, kind).factor <= 1.0, "{status:?} {kind:?}");
                }
            }
        }
    }

    #[test]
    fn a_record_written_before_its_tasks_revert_is_reverted() {
        let s = at(TaskStatus::Open, Some(60), RecordKind::Decision);
        assert_eq!((s.origin, s.factor), (Origin::Reverted, REVERTED_FACTOR));
        let s = at(TaskStatus::InReview, Some(60), RecordKind::Note);
        assert_eq!((s.origin, s.factor), (Origin::Reverted, REVERTED_FACTOR));
    }

    #[test]
    fn a_record_written_after_the_revert_is_open() {
        let s = at(TaskStatus::Open, Some(-60), RecordKind::Decision);
        assert_eq!((s.origin, s.factor), (Origin::Open, 1.0));
    }

    #[test]
    fn abandoned_work_ranks_its_claims_lower() {
        for kind in [RecordKind::Decision, RecordKind::Note, RecordKind::Intent] {
            let s = at(TaskStatus::Abandoned, None, kind);
            assert_eq!((s.origin, s.factor), (Origin::Abandoned, ABANDONED_FACTOR));
        }
        // abandoned wins over an earlier revert: it is the task's last word
        assert_eq!(
            at(TaskStatus::Abandoned, Some(60), RecordKind::Decision).origin,
            Origin::Abandoned
        );
    }

    #[test]
    fn a_dead_end_keeps_its_rank_whatever_became_of_its_task() {
        for (status, rev) in [
            (TaskStatus::Abandoned, None),
            (TaskStatus::Open, Some(60)),
            (TaskStatus::Open, None),
            (TaskStatus::HandedOff, None),
        ] {
            assert_eq!(
                at(status, rev, RecordKind::Attempt).factor,
                1.0,
                "{status:?}"
            );
        }
    }

    #[test]
    fn work_under_way_is_open_and_keeps_its_rank() {
        for status in [
            TaskStatus::Open,
            TaskStatus::HandedOff,
            TaskStatus::InReview,
            TaskStatus::Conflicted,
        ] {
            let s = at(status, None, RecordKind::Decision);
            assert_eq!((s.origin, s.factor), (Origin::Open, 1.0));
        }
    }

    #[test]
    fn a_disputed_record_ranks_low_whatever_its_origin_and_kind() {
        let written = Utc::now();
        let verdict = |kind| EffectiveVerdict {
            id: uuid::Uuid::nil(),
            kind,
            reason: String::new(),
            anchor_hashes: vec![],
        };
        let with = |status, kind, record| {
            let facts = OriginFacts {
                status,
                reverted_at: None,
                verdict: Some(verdict(kind)),
                overruled: vec![],
                was_disputed: None,
            };
            standing(&facts, record, written).factor
        };
        assert_eq!(
            with(
                TaskStatus::Merged,
                VerdictKind::Disputed,
                RecordKind::Decision
            ),
            DISPUTED_FACTOR
        );
        assert_eq!(
            with(
                TaskStatus::Merged,
                VerdictKind::Disputed,
                RecordKind::Attempt
            ),
            DISPUTED_FACTOR
        );
        assert_eq!(
            with(
                TaskStatus::Abandoned,
                VerdictKind::Disputed,
                RecordKind::Note
            ),
            ABANDONED_FACTOR * DISPUTED_FACTOR
        );
        for kind in [
            VerdictKind::Confirmed,
            VerdictKind::Duplicate,
            VerdictKind::Outdated,
        ] {
            assert_eq!(with(TaskStatus::Merged, kind, RecordKind::Decision), 1.0);
        }
        assert!(VerdictKind::Duplicate.hides() && VerdictKind::Outdated.hides());
        assert!(!VerdictKind::Disputed.hides() && !VerdictKind::Confirmed.hides());
    }

    #[test]
    fn a_draft_says_so_where_its_kind_is_printed() {
        let draft = serde_json::json!({"kind": "note", "draft": true});
        assert_eq!(kind_from_json(&draft), "note (draft)");
        assert_eq!(kind_from_json(&serde_json::json!({"kind": "note"})), "note");
    }

    #[test]
    fn a_dispute_hides_a_draft_and_a_confirmation_checks_it() {
        let verdict = |kind| EffectiveVerdict {
            id: uuid::Uuid::nil(),
            kind,
            reason: String::new(),
            anchor_hashes: vec![],
        };
        let (confirmed, disputed) = (
            verdict(VerdictKind::Confirmed),
            verdict(VerdictKind::Disputed),
        );
        assert!(hides_record(Some(&disputed), true));
        assert!(!hides_record(Some(&disputed), false));
        assert!(hides_record(Some(&verdict(VerdictKind::Outdated)), false));
        assert!(!hides_record(None, true) && !hides_record(Some(&confirmed), true));
        assert!(unchecked_draft(None, true) && unchecked_draft(Some(&disputed), true));
        assert!(!unchecked_draft(Some(&confirmed), true) && !unchecked_draft(None, false));
    }

    #[test]
    fn without_origins_only_a_disputed_verdict_lowers_a_record() {
        let written = Utc::now();
        let disputed = EffectiveVerdict {
            id: uuid::Uuid::nil(),
            kind: VerdictKind::Disputed,
            reason: String::new(),
            anchor_hashes: vec![],
        };
        for status in STATUSES {
            for kind in KINDS {
                for reverted_at in [None, Some(written + Duration::seconds(60))] {
                    let facts = OriginFacts {
                        status,
                        reverted_at,
                        verdict: None,
                        overruled: vec![],
                        was_disputed: None,
                    };
                    let s = without_origin(&facts, kind, written);
                    assert_eq!((s.origin, s.factor), (Origin::Merged, 1.0), "{status:?}");
                    let facts = OriginFacts {
                        verdict: Some(disputed.clone()),
                        ..facts
                    };
                    let s = without_origin(&facts, kind, written);
                    assert_eq!(
                        (s.origin, s.factor),
                        (Origin::Merged, DISPUTED_FACTOR),
                        "{status:?} {kind:?} {reverted_at:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_overruled_record_ranks_as_a_disputed_one_and_both_together_no_lower() {
        let written = Utc::now();
        let overruled = vec![Overruling {
            id: uuid::Uuid::nil(),
            rule: "art:2".into(),
            reason: "logs bodies".into(),
        }];
        let disputed = EffectiveVerdict {
            id: uuid::Uuid::nil(),
            kind: VerdictKind::Disputed,
            reason: "no".into(),
            anchor_hashes: vec![],
        };
        let facts = |verdict: Option<EffectiveVerdict>, overruled: Vec<Overruling>| OriginFacts {
            status: TaskStatus::Merged,
            reverted_at: None,
            verdict,
            overruled,
            was_disputed: None,
        };
        let factor = |f: &OriginFacts| standing(f, RecordKind::Decision, written).factor;
        assert_eq!(factor(&facts(None, overruled.clone())), DISPUTED_FACTOR);
        assert_eq!(
            factor(&facts(Some(disputed.clone()), overruled.clone())),
            DISPUTED_FACTOR
        );
        assert_eq!(
            without_origin(&facts(None, overruled), RecordKind::Note, written).factor,
            DISPUTED_FACTOR
        );
        assert_eq!(factor(&facts(None, vec![])), 1.0);
    }

    #[test]
    fn the_outside_mark_is_for_kinds_only() {
        let mark = |outside: serde_json::Value| {
            outside_mark_from_json(&serde_json::json!({"outside": outside}))
        };
        assert_eq!(mark(serde_json::json!(["web"])), OUTSIDE_MARK);
        assert_eq!(mark(serde_json::json!([])), "");
        assert_eq!(mark(serde_json::Value::Null), "");
        assert_eq!(outside_mark_from_json(&serde_json::json!({})), "");
    }

    #[test]
    fn only_merged_work_goes_unlabelled() {
        assert_eq!(Origin::Merged.label(), None);
        assert_eq!(Origin::Open.label(), Some("open"));
        assert_eq!(Origin::Abandoned.label(), Some("abandoned"));
        assert_eq!(Origin::Reverted.label(), Some("reverted"));
    }
}
