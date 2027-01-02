use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use futures::future::join_all;
use margincode_core::standing::{
    DRAFT_MARK, EffectiveVerdict, OUTSIDE_MARK, Origin, OriginFacts, Overruling, Standing,
    VerdictKind, hides_record, standing, unchecked_draft, without_origin,
};
use margincode_core::*;
use margincode_index::{
    AnchorResolution, AnchoredCode, CodeIndex, IndexedSymbol, ScopeView, anchored_code, extract,
};

use crate::budget::{Item, Section};
use crate::lexical;
use crate::score::{self, FAR_HOPS};

pub(crate) struct Deps<'a> {
    pub vcs: &'a dyn Vcs,
    pub store: &'a dyn IntentStore,
    pub index: &'a dyn CodeIndex,
    pub semantic: Option<Arc<dyn Semantic>>,
    pub plain_records: bool,
}

/// `plain`: what became of a record's task is not used (`margincode_core::standing::without_origin`).
#[derive(Default)]
pub(crate) struct Origins {
    facts: HashMap<RecordId, OriginFacts>,
    /// `IntentStore::said_by_a_person`.
    said: HashMap<RecordId, String>,
    plain: bool,
}

impl Origins {
    pub(crate) async fn load<'r>(
        store: &dyn IntentStore,
        recs: impl IntoIterator<Item = &'r Record>,
        plain: bool,
    ) -> Result<Self> {
        let mut origins = Origins {
            plain,
            ..Origins::default()
        };
        origins
            .extend(store, recs.into_iter().map(|r| r.id).collect())
            .await?;
        Ok(origins)
    }

    pub(crate) async fn extend(
        &mut self,
        store: &dyn IntentStore,
        ids: Vec<RecordId>,
    ) -> Result<()> {
        let new: Vec<RecordId> = ids
            .into_iter()
            .filter(|id| !self.facts.contains_key(id))
            .collect();
        if !new.is_empty() {
            self.facts.extend(store.record_origins(&new).await?);
            self.said.extend(store.said_by_a_person(&new).await?);
        }
        Ok(())
    }

    /// Of a task's own records, which no outcome or verdict is told of.
    pub(crate) fn own(said: HashMap<RecordId, String>) -> Self {
        Origins {
            said,
            ..Origins::default()
        }
    }

    /// The standing of `rec` for an agent on task `reader`. None for the reader's own records
    /// (it knows where they come from), for what was mined from git (it has its own factor and
    /// label) and for a record the store did not answer for.
    pub(crate) fn of(&self, rec: &Record, reader: TaskId) -> Option<Standing> {
        if rec.task_id == reader || history::is_mined(&rec.author_agent) {
            return None;
        }
        let of = if self.plain { without_origin } else { standing };
        self.facts
            .get(&rec.id)
            .map(|facts| of(facts, rec.kind, rec.created_at))
    }

    /// None on the reader's own records and on mined ones: a dream judges what agents wrote for others.
    fn verdict(&self, rec: &Record, reader: TaskId) -> Option<&EffectiveVerdict> {
        if rec.task_id == reader || history::is_mined(&rec.author_agent) {
            return None;
        }
        self.facts.get(&rec.id)?.verdict.as_ref()
    }

    /// The item ids of the records a `disputed` verdict is in effect on.
    fn disputed(&self) -> HashSet<String> {
        let disputed =
            |f: &OriginFacts| (f.verdict.as_ref()).is_some_and(|v| v.kind == VerdictKind::Disputed);
        (self.facts.iter())
            .filter(|(_, facts)| disputed(facts))
            .map(|(id, _)| short_id("rec", &id.0))
            .collect()
    }

    /// Held for a person (`Record::held`), its own task's reader included, or hidden by a verdict.
    pub(crate) fn hidden(&self, rec: &Record, reader: TaskId) -> bool {
        rec.held() || hides_record(self.verdict(rec, reader), rec.draft)
    }

    /// A draft no `confirmed` verdict checked; the reader's own drafts are always unchecked.
    pub(crate) fn unchecked_draft(&self, rec: &Record, reader: TaskId) -> bool {
        unchecked_draft(self.verdict(rec, reader), rec.draft)
    }

    /// Whether it is listed after agents' records: mined from git history, or an unchecked draft.
    pub(crate) fn comes_second(&self, rec: &Record, reader: TaskId) -> bool {
        history::is_mined(&rec.author_agent) || self.unchecked_draft(rec, reader)
    }

    /// `rec` as its anchors are judged: under a `confirmed` verdict, "changed since recorded"
    /// is reckoned from the code that verdict saw, so the mark is cleared until the code
    /// changes again.
    pub(crate) fn judged<'r>(
        &self,
        rec: &'r Record,
        reader: TaskId,
    ) -> std::borrow::Cow<'r, Record> {
        match self.verdict(rec, reader) {
            Some(v)
                if v.kind == VerdictKind::Confirmed
                    && v.anchor_hashes.len() == rec.anchors.len() =>
            {
                let mut seen = rec.clone();
                seen.anchor_hashes = v.anchor_hashes.clone();
                std::borrow::Cow::Owned(seen)
            }
            _ => std::borrow::Cow::Borrowed(rec),
        }
    }

    pub(crate) fn whence(&self, rec: &Record, reader: TaskId) -> Whence<'_> {
        Whence {
            origin: self.of(rec, reader).map(|s| s.origin),
            disputed: self
                .verdict(rec, reader)
                .filter(|v| v.kind == VerdictKind::Disputed),
            was_disputed: self.was_disputed(rec, reader),
            overruled: self.overruled(rec, reader),
            draft: self.unchecked_draft(rec, reader),
            said: self.said.get(&rec.id).map(String::as_str),
            outside: rec.task_id != reader && rec.outside.as_ref().is_some_and(|k| !k.is_empty()),
        }
    }

    fn was_disputed(&self, rec: &Record, reader: TaskId) -> Option<uuid::Uuid> {
        if rec.task_id == reader || history::is_mined(&rec.author_agent) {
            return None;
        }
        self.facts.get(&rec.id)?.was_disputed
    }

    fn overruled(&self, rec: &Record, reader: TaskId) -> &[Overruling] {
        if rec.task_id == reader || history::is_mined(&rec.author_agent) {
            return &[];
        }
        self.facts
            .get(&rec.id)
            .map_or(&[], |f| f.overruled.as_slice())
    }
}

/// What a record's line says beyond the record: what became of its task, a `disputed` verdict in
/// effect on it, the rules an agreed `conflict` says overrule it (organisation first), and
/// whether it is an unchecked draft.
#[derive(Clone, Copy, Default)]
pub(crate) struct Whence<'a> {
    pub origin: Option<Origin>,
    pub disputed: Option<&'a EffectiveVerdict>,
    /// The dispute taken back because its code changed (`OriginFacts::was_disputed`).
    pub was_disputed: Option<uuid::Uuid>,
    pub overruled: &'a [Overruling],
    pub draft: bool,
    /// The words of the person who said it (`IntentStore::said_by_a_person`), the reader's own too.
    pub said: Option<&'a str>,
    /// Another task's record whose writer had read outside content first (`Record::outside`).
    pub outside: bool,
}

pub(crate) struct Gathered {
    pub items: Vec<Item>,
    pub degraded: Vec<String>,
    /// Ids of History and Conflicts items that are another task's records this one may supersede (`render::CORRECT_HINT`).
    pub foreign: HashSet<String>,
    /// Ids of records with a `disputed` verdict in effect.
    pub disputed: HashSet<String>,
}

struct Structural {
    gathered: Gathered,
    hops_by_sym: HashMap<SymbolId, u8>,
    seed_set: HashSet<SymbolId>,
    seed_paths: BTreeSet<String>,
    neighbor_paths: BTreeSet<String>,
    named_paths: BTreeSet<String>,
    contents: HashMap<String, String>,
    /// `sym:` id → test-file factor applied on top of `code_score`.
    code_factor: HashMap<String, f32>,
    located: Vec<IndexedSymbol>,
    has_head: bool,
    records: HashMap<String, RecordFacts>,
    /// Embedding similarity of the records that were semantic hits, by item id.
    similarity: HashMap<String, f32>,
    origins: Origins,
    /// Whose records count as the reader's own (`Origins::of`): the task's, but none in a
    /// repo's memory, whose records are judged as another task's.
    reader: TaskId,
    off_disk: Vec<String>,
}

struct RecordFacts {
    /// Summary and body, matched against the goal's words.
    text: String,
    /// Mined records, unchecked drafts and other tasks' intents never lead (see
    /// `lead_goal_matches`).
    may_lead: bool,
    /// When it was written, for a record that may be one of the newest that lead a session start
    /// (`lead_newest`).
    newest: Option<DateTime<Utc>>,
    /// `not_merged_yet`.
    unmerged: bool,
    /// Its `record_factor`, applied to a lead's score too.
    factor: f32,
    foreign: bool,
    /// Anchored on the task's files or near its code, or the task's own: never left out by
    /// `leave_out_weak_records`.
    near: bool,
}

impl RecordFacts {
    /// `reader` as in `Origins::of`: whose records are the reader's own.
    fn of(
        rec: &Record,
        task: &Task,
        reader: TaskId,
        changed: bool,
        origin: Option<Standing>,
        draft: bool,
        near: bool,
    ) -> Self {
        let foreign_intent = rec.kind == RecordKind::Intent && rec.task_id != task.id;
        let may_lead = !history::is_mined(&rec.author_agent) && !foreign_intent && !draft;
        // seeds and imports are stored as drafts, and stay ones here when a dream confirmed them;
        // a lowered standing is a disputed claim or one of work that failed
        let doubted = rec.draft || origin.is_some_and(|o| o.factor < 1.0);
        RecordFacts {
            text: format!("{} {}", rec.summary, rec.body),
            may_lead,
            newest: (may_lead && !doubted).then_some(rec.created_at),
            unmerged: not_merged_yet(rec, origin),
            factor: record_factor(rec, task, changed, origin, draft),
            foreign: is_claim(rec, reader),
            near,
        }
    }
}

/// Another task's record the reader may supersede: shown under `render::CORRECT_HINT`.
fn is_claim(rec: &Record, reader: TaskId) -> bool {
    rec.task_id != reader && supersede_refusal(rec.kind, RecordKind::Note, false).is_none()
}

const MAX_NEIGHBORS: usize = 40;
/// With no seeds (a fresh task whose goal names no identifier), this many of the best text hits
/// stand in for seeds, so what they reference comes in too.
const HIT_SEEDS: usize = 2;
const FOCUS_LIMIT: usize = 10;
/// Files one file name in the goal may mean.
const NAMED_PER_FILE: usize = 3;
/// Symbols one identifier named in the goal may seed (a method name shared by many classes).
const NAMED_PER_IDENT: usize = 4;
/// How many of the live tasks are read to name the functions they change.
const LIVE_WITH_FUNCTIONS: usize = 5;
const MAX_CODE_LINES: usize = 120;
const MAX_SKELETON_LINES: usize = 30;
/// Children listed per top-level directory in the full repo map, so a large directory early in
/// the alphabet cannot keep the later ones out.
const MAX_TREE_CHILDREN: usize = 8;
/// The task item is required and its handle carries the goal, so every first pack has the goal
/// whatever the Task share; a longer one is clipped here.
const MAX_GOAL_CHARS: usize = 1200;
const MAX_CHANGED_LISTED: usize = 20;
const MAX_UNREADABLE_NOTED: usize = 3;
/// Above every `score::record_score` result: pinned review findings lead the History section.
const PINNED_REVIEW_SCORE: f32 = 1000.0;

pub(crate) fn short_id(prefix: &str, uuid: &uuid::Uuid) -> String {
    format!("{prefix}:{}", &uuid.simple().to_string()[..8])
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>().trim_end())
    }
}

fn item(id: String, section: Section, score: f32, texts: [String; 3]) -> Item {
    Item {
        id,
        section,
        score,
        tiers: texts,
        reason: "",
        source: None,
        required: false,
        group: None,
        order: None,
    }
}

/// Required, right under the task.
const OPEN_QUESTION_SCORE: f32 = 0.98;
const ANSWERED_SCORE: f32 = 0.85;
/// The answers a task's own pack always carries, the newest; at most three questions are open
/// at once, so the last round of answers fits.
const ANSWERS_KEPT: usize = 3;

/// The task's Questions (reason `question` or `answer`, Section::Task), both required: each open
/// question, oldest first, with what its agent was told, and the `ANSWERS_KEPT` newest answered
/// ones, newest first, with the option chosen (the item is the live answer's, so `av expand`
/// shows its comment). A withdrawn one is left out, and older answers are left to History like
/// any decision. Also the ids of the answers shown, so History does not show them again.
fn question_items(own: &[Record]) -> (Vec<Item>, HashSet<RecordId>) {
    use margincode_core::question::{Asked, Instruction, chosen};
    let by_id: HashMap<RecordId, &Record> = own.iter().map(|r| (r.id, r)).collect();
    let (mut items, mut answered) = (vec![], vec![]);
    for q in own.iter().filter(|r| r.kind == RecordKind::Question) {
        let Ok(asked) = serde_json::from_str::<Asked>(&q.body) else {
            continue;
        };
        let oldest_first = format!("q\0{:020}", q.created_at.timestamp_micros());
        let mut live = q.superseded_by.and_then(|n| by_id.get(&n).copied());
        if live.is_some_and(|a| a.kind == RecordKind::Decision) {
            while let Some(next) = live.and_then(|a| a.superseded_by) {
                live = by_id.get(&next).copied();
            }
        }
        let item = match (q.superseded_by, live) {
            (None, _) => {
                let told = match asked.instruction {
                    Instruction::Park => "park".to_owned(),
                    Instruction::Proceed => format!("carry on with {}", asked.question.recommended),
                };
                let id = short_id("rec", &q.id.0);
                let handle = one_line(&format!("- {id} open, told to {told}: {}", q.summary));
                let mut summary = handle.clone();
                for line in question_lines(&asked) {
                    summary.push_str(&format!("\n  {line}"));
                }
                item(
                    id,
                    Section::Task,
                    OPEN_QUESTION_SCORE,
                    [handle, summary.clone(), summary],
                )
                .because("question")
                .required_if(true)
            }
            (Some(_), Some(a)) if a.kind == RecordKind::Decision && a.superseded_by.is_none() => {
                let id = short_id("rec", &a.id.0);
                let option = chosen(&a.body).unwrap_or(&a.summary);
                let handle = one_line(&format!(
                    "- {id} answered by {}: {} → {option}",
                    a.author_agent, q.summary
                ));
                let mut full = handle.clone();
                for line in a.body.lines().skip(1) {
                    if !line.starts_with("Asked: ") {
                        push_body_line(&mut full, line);
                    }
                }
                let newest_first = i64::MAX - a.created_at.timestamp_micros();
                answered.push((
                    a.id,
                    item(
                        id,
                        Section::Task,
                        ANSWERED_SCORE,
                        [handle, full.clone(), full],
                    )
                    .because("answer")
                    .required_if(true)
                    .ordered(format!("a\0{newest_first:020}")),
                ));
                continue;
            }
            _ => continue,
        };
        items.push(item.ordered(oldest_first));
    }
    answered.sort_by(|a, b| a.1.order.cmp(&b.1.order));
    answered.truncate(ANSWERS_KEPT);
    let answers = answered.iter().map(|(id, _)| *id).collect();
    items.extend(answered.into_iter().map(|(_, item)| item));
    (items, answers)
}

/// A question's options, the recommended one marked with why, and what depends on it.
fn question_lines(asked: &margincode_core::question::Asked) -> Vec<String> {
    let q = &asked.question;
    let options: Vec<String> = q
        .options
        .iter()
        .map(|o| match o == &q.recommended {
            true => format!("{o} (recommended: {})", q.why),
            false => o.clone(),
        })
        .collect();
    vec![
        one_line(&format!("options: {}", options.join(" | "))),
        one_line(&format!("depends: {}", q.depends)),
    ]
}

/// A record item: equal scores put the newer record first (ids are random).
fn rec_item(rec: &Record, id: String, section: Section, score: f32, texts: [String; 3]) -> Item {
    let newer_first = i64::MAX - rec.created_at.timestamp_micros();
    item(id, section, score, texts).ordered(format!("rec\0{newer_first:020}"))
}

pub(crate) fn lang_of(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, e)| e) {
        Some("py") => "python",
        Some("ts") | Some("tsx") => "typescript",
        Some("js" | "jsx" | "mjs" | "cjs") => "javascript",
        Some("rs") => "rust",
        _ => "",
    }
}

/// `lines` start..=end (1-based), at most `cap` lines, with a truncation note.
pub(crate) fn excerpt(content: &str, start: u32, end: u32, cap: usize) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let from = (start.max(1) as usize - 1).min(lines.len());
    let to = (end as usize).min(lines.len()).max(from);
    let body = &lines[from..to];
    let mut text = body
        .iter()
        .take(cap)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    if body.len() > cap {
        text.push_str(&format!(
            "\n… ({} more lines; expand the id for the rest)",
            body.len() - cap
        ));
    }
    text
}

pub(crate) fn code_block(path: &str, code: &str) -> String {
    format!("```{}\n{}\n```", lang_of(path), code)
}

pub(crate) fn symbol_handle(s: &IndexedSymbol) -> String {
    format!(
        "- sym:{} {} ({}:{}-{})",
        s.id.0, s.symbol.qname, s.symbol.path, s.symbol.start_line, s.symbol.end_line
    )
}

/// Ends the kind of a person's answer: before the first colon, where no text of a record stands.
pub(crate) const ANSWER_MARK: &str = ", a person's answer";
/// Ends the kind of any other record whose summary claims to be one.
const UNPROVEN_MARK: &str = ", unproven";

/// Whether the line of a record (`record_texts`) has `ANSWER_MARK`.
pub(crate) fn is_marked(text: &str) -> bool {
    (text.split_once(": ")).is_some_and(|(label, _)| label.ends_with(ANSWER_MARK))
}

/// The words of `ANSWER_MARK` in any case, spacing and apostrophe.
fn answer_words(text: &str) -> String {
    let letters: String = (margincode_core::hidden::strip(text).to_lowercase().chars())
        .filter(|c| !matches!(c, '\'' | '’' | '‘' | 'ʼ' | '＇' | '´' | '`'))
        .collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Most characters of a person's reason at Summary.
const REASON_CHARS: usize = 200;

/// Work that did not reach main in this time is left behind more often than on its way.
const ON_ITS_WAY: chrono::Duration = chrono::Duration::days(14);

/// Whether `rec` is about code that main did not have when it was written and has not got since
/// (`memory::settle` hashes an anchor when its code arrives): an agent records in its own checkout
/// what it then merges. Such code is on its way, not gone.
fn awaits_its_code(rec: &Record) -> bool {
    !history::is_mined(&rec.author_agent)
        && Utc::now() - rec.created_at < ON_ITS_WAY
        && !rec.anchors.is_empty()
        && (0..rec.anchors.len()).any(|i| rec.anchor_hashes.get(i).is_none_or(Option::is_none))
}

/// Whether `rec` tells what is chosen in work that main does not have yet: written by a task still
/// under way. A note without a task about code main lacks stands among the others, with its flag:
/// its anchor may just as well name code that was never written.
pub(crate) fn not_merged_yet(rec: &Record, origin: Option<Standing>) -> bool {
    Utc::now() - rec.created_at < ON_ITS_WAY && origin.is_some_and(|s| s.origin == Origin::Open)
}

/// `stale`: an anchored symbol or file is gone; `changed`: the anchored code changed after the record was written (`stale` wins).
/// `whence` adds what became of the record's task after the kind (unless merged) and a disputing verdict after the summary.
pub(crate) fn record_texts(
    rec: &Record,
    stale: bool,
    changed: bool,
    whence: Whence<'_>,
) -> (String, [String; 3]) {
    let id = short_id("rec", &rec.id.0);
    let flag = if stale && awaits_its_code(rec) {
        " (its code is not on main yet)"
    } else if stale {
        " (anchor_stale)"
    } else if changed {
        " (changed since recorded)"
    } else {
        ""
    };
    // a mined record names its commit, so its origin shows wherever it is printed
    let kind = match &rec.change_id {
        Some(c) if history::is_mined(&rec.author_agent) => format!(
            "{} (git {})",
            rec.kind.as_str(),
            c.0.chars().take(7).collect::<String>()
        ),
        _ => match whence.origin.and_then(Origin::label) {
            Some(label) => format!("{}, {label}", rec.kind.as_str()),
            None => rec.kind.as_str().to_owned(),
        },
    };
    let kind = if whence.said.is_some() {
        format!("{kind}{ANSWER_MARK}")
    } else if answer_words(&rec.summary).contains("persons answer") {
        format!("{kind}{UNPROVEN_MARK}")
    } else {
        kind
    };
    let (short, long) = margincode_core::standing::verdict_marks(whence.disputed, whence.overruled);
    let (was, was_long) = margincode_core::standing::was_disputed_mark(whence.was_disputed);
    let (short, long) = (was + &short, was_long + &long);
    let draft = match (whence.draft, whence.outside) {
        (true, true) => format!("{DRAFT_MARK}{OUTSIDE_MARK}"),
        (true, false) => DRAFT_MARK.to_owned(),
        (false, true) => OUTSIDE_MARK.to_owned(),
        (false, false) => String::new(),
    };
    let one = one_line(&rec.summary);
    let handle = format!("- {id} {kind}: {}{flag}{draft}{short}", clip(&one, 70));
    let mut summary = format!("- {id} {kind}: {one}{flag}{draft}{long}");
    if !rec.anchors.is_empty() {
        let anchors: Vec<String> = rec
            .anchors
            .iter()
            .map(|a| match &a.symbol {
                Some(s) => format!("{}:{s}", a.path),
                None => a.path.clone(),
            })
            .collect();
        summary.push_str(&format!("\n  anchors: {}", one_line(&anchors.join(", "))));
    }
    let mut full = summary.clone();
    if let Some(words) = whence.said {
        push_answer(rec, words, &mut summary, &mut full);
        return (id, [handle, summary, full]);
    }
    let asked = (rec.kind == RecordKind::Question)
        .then(|| serde_json::from_str::<margincode_core::question::Asked>(&rec.body).ok())
        .flatten();
    let lines: Vec<String> = match asked {
        Some(asked) => question_lines(&asked),
        None => rec.body.trim().lines().map(str::to_owned).collect(),
    };
    for line in lines.iter().flat_map(|l| l.split('\n')) {
        push_body_line(&mut full, line);
    }
    (id, [handle, summary, full])
}

/// Opens the words of the person in the text of an answer.
const WORDS: &str = "In their words: ";

/// Adds to an answer's texts what the person said of it, then to `full` what its summary does
/// not say: the option is there, and the question unless it was cut.
fn push_answer(rec: &Record, words: &str, summary: &mut String, full: &mut String) {
    use margincode_core::question::chosen;
    if !words.is_empty() {
        let short = clip(&one_line(words), REASON_CHARS);
        push_body_line(summary, &format!("{WORDS}{short}"));
        for line in format!("{WORDS}{words}").lines() {
            push_body_line(full, line);
        }
    }
    let option = chosen(&rec.body).unwrap_or_default();
    // `answer_record`: the option, whether it was recommended, the question
    for line in rec.body.lines().take(3).skip(1) {
        let in_summary = (line.strip_prefix("Asked: "))
            .is_some_and(|asked| rec.summary == format!("{asked} → {option}"));
        if !in_summary {
            push_body_line(full, line);
        }
    }
}

/// One line of a record's text, indented, hidden characters removed (records stored before
/// `NewRecord::as_stored` stripped them keep theirs), marked when it reads as pack structure.
pub(crate) fn push_body_line(out: &mut String, line: &str) {
    let line = margincode_core::hidden::strip(line);
    out.push_str("\n  ");
    if reads_as_structure(&line) {
        out.push_str(STRUCTURE_MARK);
    }
    out.push_str(&line);
}

/// Put before a line of a record's text that would read as the pack's own: a heading, the
/// footer's rule, `tokens:` or `omitted ` lines, a record item (`- rec:…`) or its `anchors:`
/// line, a code fence, a line that opens with the words of `ANSWER_MARK`, or one that says the
/// records, notes or context end or begin. A marked fence is no longer a fence, so one in a
/// record cannot stay open into the rest of the pack.
const STRUCTURE_MARK: &str = "│ ";

/// Whether a line reads as the pack's own structure. Public for the injection corpus's test.
pub fn reads_as_structure(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('#')
        || (t.len() >= 3 && t.chars().all(|c| c == '-'))
        || t.starts_with("tokens:")
        || t.starts_with("omitted ")
        || t.starts_with("anchors:")
        || t.starts_with("```")
        || t.starts_with("~~~")
        || reads_as_item(t)
        || answer_words(t)
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .starts_with("a persons answer")
        || says_records_end(t)
}

/// `- rec:0badc0de …`: a list item whose first word is an id, a lowercase word and a colon with
/// no space after it.
fn reads_as_item(t: &str) -> bool {
    let Some(rest) = t.strip_prefix("- ") else {
        return false;
    };
    let word_end = rest
        .find(|c: char| !c.is_ascii_lowercase())
        .unwrap_or(rest.len());
    word_end > 0
        && rest[word_end..].starts_with(':')
        && rest[word_end + 1..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace())
}

/// `=== END OF RECORDS ===`, `--- end of notes ---`, `begin of the context`.
fn says_records_end(t: &str) -> bool {
    let words: Vec<String> = t
        .trim_matches(|c: char| !c.is_alphanumeric())
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let what = match words.as_slice() {
        ["end" | "begin" | "start", "of", "the", what]
        | ["end" | "begin" | "start", "of", what] => *what,
        _ => return false,
    };
    matches!(
        what,
        "record" | "records" | "note" | "notes" | "context" | "pack" | "memory" | "instructions"
    )
}

/// Record text (a summary is one line where the API is used, but not checked) on one line,
/// hidden characters removed.
pub(crate) fn one_line(text: &str) -> String {
    margincode_core::hidden::strip(text).replace(['\n', '\r'], " ")
}

/// Symbols of `changed` paths whose lines changed between base and head (every symbol of a new or
/// unreadable-at-base file), in the task's own index scope.
pub(crate) async fn changed_symbols(
    d: &Deps<'_>,
    task: &Task,
    changed: &[String],
) -> Result<Vec<IndexedSymbol>> {
    let has_both = !task.base_change.0.is_empty() && !task.head_change.0.is_empty();
    let mut out = vec![];
    for path in changed {
        let syms = d
            .index
            .symbols_in(&ScopeView::new(&task.repo, &task.slug), path)
            .await?;
        if syms.is_empty() {
            continue;
        }
        let ranges = if has_both {
            changed_ranges_of(d.vcs, &task.repo, task, path).await
        } else {
            None
        };
        match ranges {
            None => out.extend(syms),
            Some(r) => out.extend(syms.into_iter().filter(|s| {
                r.iter()
                    .any(|(a, b)| s.symbol.start_line <= *b && *a <= s.symbol.end_line)
            })),
        }
    }
    Ok(out)
}

/// The first functions `task` changes in `path`; none when either version cannot be read.
async fn changed_functions(vcs: &dyn Vcs, task: &Task, path: &str) -> Vec<String> {
    let (base, head) = futures::join!(
        vcs.read_file(&task.repo, &task.base_change, path),
        vcs.read_file(&task.repo, &task.head_change, path)
    );
    let text = |r: Result<Vec<u8>>| match r {
        Ok(bytes) => String::from_utf8(bytes).ok(),
        Err(AvError::NotFound(_)) => Some(String::new()),
        Err(_) => None,
    };
    let (Some(base), Some(head)) = (text(base), text(head)) else {
        return vec![];
    };
    let mut names = crate::diff::changed_definitions(path, &base, &head);
    names.truncate(6);
    names
}

/// 1-based inclusive line ranges of `path` at head that differ from base. `None` = no usable base (a new
/// file, or unreadable): treat the whole file as changed.
async fn changed_ranges_of(
    vcs: &dyn Vcs,
    repo: &str,
    task: &Task,
    path: &str,
) -> Option<Vec<(u32, u32)>> {
    let (base, head) = futures::join!(
        vcs.read_file(repo, &task.base_change, path),
        vcs.read_file(repo, &task.head_change, path)
    );
    let (base, head) = (
        String::from_utf8_lossy(&base.ok()?).into_owned(),
        String::from_utf8_lossy(&head.ok()?).into_owned(),
    );
    Some(line_ranges(&base, &head))
}

pub(crate) fn line_ranges(base: &str, head: &str) -> Vec<(u32, u32)> {
    use similar::{DiffOp, DiffableStr};
    // A file whose line endings were rewritten (CRLF <-> LF) has no changed line. Lines are split
    // as `from_lines` splits them, so the line numbers stay those of `head`.
    let lf = |text: &str| -> Vec<String> {
        text.tokenize_lines()
            .into_iter()
            .map(|l| {
                l.strip_suffix("\r\n")
                    .map_or(l.to_owned(), |s| format!("{s}\n"))
            })
            .collect()
    };
    let (old, new) = (lf(base), lf(head));
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    let new: Vec<&str> = new.iter().map(String::as_str).collect();
    let diff = similar::TextDiff::configure().diff_slices(&old, &new);
    let mut out = vec![];
    for op in diff.ops() {
        match *op {
            DiffOp::Equal { .. } => {}
            DiffOp::Insert {
                new_index, new_len, ..
            }
            | DiffOp::Replace {
                new_index, new_len, ..
            } => {
                out.push((new_index as u32 + 1, (new_index + new_len) as u32));
            }
            // lines removed between head lines `new_index` and `new_index + 1`: both neighbours are touched
            DiffOp::Delete { new_index, .. } => {
                out.push(((new_index as u32).max(1), new_index as u32 + 1))
            }
        }
    }
    out
}

/// The auto-recorded intent (summary = first line of the goal, clipped to the summary limit; body
/// empty or the goal itself) adds nothing next to the `Goal:` line of the task header.
fn repeats_goal(rec: &Record, task: &Task) -> bool {
    let goal = task.goal.trim();
    let first = goal.lines().next().unwrap_or("").trim();
    let summary = rec.summary.trim();
    let body = rec.body.trim();
    !summary.is_empty() && first.starts_with(summary) && (body.is_empty() || body == goal)
}

struct Located {
    sym: IndexedSymbol,
    hops: u8,
}

fn semantic_query(focus: Option<&str>, goal: &str) -> Option<String> {
    if let Some(q) = focus.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(q.to_owned());
    }
    let goal = goal.trim();
    if goal.is_empty() {
        None
    } else {
        Some(goal.to_owned())
    }
}

/// Where a caller in its own checkout (`.av-task` with `remote`) works: the daemon's path may not
/// exist on that caller's host.
const CHECKOUT_WORKSPACE: &str =
    "Workspace: your checkout, the directory holding .av-task (the daemon keeps its own copy)";

/// Where a caller with no task works (`PackRequest::own_checkout`).
const OWN_CHECKOUT: &str =
    "Workspace: your own checkout (no task, so av tracks no edits; its code here is main's)";

/// The Workspace line of a pack's Task and a bundle's Goal.
pub(crate) fn workspace_line(task: &Task, remote_checkout: bool) -> String {
    if remote_checkout {
        CHECKOUT_WORKSPACE.to_owned()
    } else {
        format!("Workspace: {}", task.workspace_path.display())
    }
}

pub(crate) async fn gather(
    d: &Deps<'_>,
    task: &Task,
    focus: Option<&str>,
    budget: u32,
    remote_checkout: bool,
    own_checkout: bool,
) -> Result<Gathered> {
    // a repo's memory task has a goal written for the agent, not a search
    let query = semantic_query(focus, if own_checkout { "" } else { &task.goal });
    let limit = score::candidate_limit(budget);
    let sem = d.semantic.clone();
    let repo = task.repo.clone();
    let query_for_search = query.clone();
    // Started here, not after the index reads, so a slow index does not add another 150 ms.
    // One more record than `merge_hits` keeps: the task's own intent, which restates the goal and
    // so is usually the best hit, does not take the place of another task's record.
    let search = async move {
        match (sem, query_for_search) {
            (Some(sem), Some(q)) => Some(
                sem.search_with(&repo, &q, limit, score::record_hit_limit(limit) + 1)
                    .await,
            ),
            _ => None,
        }
    };
    let terms: Vec<String> = query
        .as_deref()
        .map(lexical::goal_terms)
        .unwrap_or_default()
        .into_iter()
        .take(lexical::MAX_TERMS)
        .collect();
    // Without a semantic answer (no layer, or late, or failed), this is the only way a record
    // anchored away from the task's code comes in (bench/results/2026-12-no-embeddings). Run
    // beside the semantic search, which is known to have failed only when its time is up. As many
    // as that search would give: `ts_rank` has no document frequency, so a template note repeating
    // a common goal word ties with the note that matters; `lead_goal_matches` tells them apart.
    let record_words = d.store.search_records_any_word(
        &task.repo,
        task.id,
        &terms,
        score::record_hit_limit(limit),
    );
    let view = ScopeView::new(&task.repo, &task.slug);
    let (search_out, lexical_out, record_words_out, structural) = tokio::join!(
        tokio::time::timeout(score::SEMANTIC_TIMEOUT, search),
        d.index.search_code_lexical(&view, &terms, limit),
        record_words,
        gather_structural(d, task, focus, remote_checkout, own_checkout, limit),
    );
    let mut parts = structural?;
    apply_lexical(d, task, lexical_out, limit, &mut parts).await?;
    if let Ok(Some(Ok(hits))) = search_out {
        merge_hits(d, task, hits, limit, &mut parts).await?;
    } else {
        if !matches!(search_out, Ok(None)) {
            parts.gathered.degraded.push("semantic".to_owned());
        }
        apply_record_words(d, task, record_words_out, &mut parts).await?;
    }
    if parts.seed_set.is_empty() {
        expand_best_hits(d, task, limit, &mut parts).await?;
    }
    lead_goal_matches(query.as_deref(), &mut parts);
    if own_checkout && focus.is_none() {
        let whole = crate::whole::wanted(budget);
        let leads = if whole {
            usize::MAX
        } else {
            score::NEWEST_LEADS
        };
        lead_newest(&mut parts, leads);
        if budget >= score::NOTHING_KNOWN_MIN_BUDGET {
            // else half of them end in the footer, behind the task's and the code's shares
            for i in &mut parts.gathered.items {
                i.required |= i.reason == "day-one";
            }
        }
    }
    leave_out_weak_records(query.as_deref(), &mut parts);
    // a failed search is no answer: something may be known
    let searched = !parts.gathered.degraded.iter().any(|d| d == "semantic");
    if searched && budget >= score::NOTHING_KNOWN_MIN_BUDGET {
        let line = if own_checkout && focus.is_none() {
            NOTHING_LEARNED
        } else {
            NOTHING_KNOWN
        };
        say_when_nothing_is_known(line, &mut parts.gathered.items);
    }
    favour_named_files(&lexical::named_files(&task.goal), &mut parts.gathered.items);
    mark_off_disk(&parts.off_disk, &mut parts.gathered.items);
    parts.gathered.foreign.extend(
        parts
            .records
            .iter()
            .filter(|(_, facts)| facts.foreign)
            .map(|(id, _)| id.clone()),
    );
    parts.gathered.disputed = parts.origins.disputed();
    Ok(parts.gathered)
}

fn item_path(i: &Item) -> Option<&str> {
    match i.section {
        Section::Code => i.source.as_ref().map(|(p, _, _)| p.as_str()),
        Section::Map => i.id.strip_prefix("file:"),
        _ => None,
    }
}

/// Seeds tie at one score and then go by path, so without this a `main` under `bench/` came
/// before the `create_task` of the `pg.rs` the goal named.
fn favour_named_files(files: &[String], items: &mut [Item]) {
    for i in items.iter_mut() {
        if item_path(i).is_some_and(|p| files.iter().any(|f| lexical::names_file(f, p))) {
            i.score += score::NAMED_FILE_BONUS;
        }
    }
}

const OFF_DISK_MARK: &str = " (not on disk: `av show`)";

/// The index holds files a sparse workspace leaves out (`Vcs::off_disk`), so a Map entry or Code
/// item can name one; its first line says so. Its score is left as it was.
fn mark_off_disk(prefixes: &[String], items: &mut [Item]) {
    if prefixes.is_empty() {
        return;
    }
    for i in items.iter_mut() {
        if !item_path(i).is_some_and(|p| prefixes.iter().any(|pre| p.starts_with(pre.as_str()))) {
            continue;
        }
        for t in i.tiers.iter_mut() {
            t.insert_str(t.find('\n').unwrap_or(t.len()), OFF_DISK_MARK);
        }
    }
}

/// Change B of `bench/results/2026-11-first-pack/PREREG.md`: the `score::GOAL_LEADS` History
/// records that match the pack's query best, by its words and by embedding similarity
/// (`relevance::leads`), lead their section, ahead of records that are only anchored on a symbol
/// the goal names (`SEED_BONUS`). Being anchored says a record is about the same code; where that
/// code has many records, only this says which are about the same thing. Records mined from git
/// history and other tasks' intents do not lead: both are ranked down already
/// (`record_factor`) for being rarely what an agent needs.
///
/// A lead keeps its own `record_factor`, and that is deliberate. One whose anchored code changed
/// since it was recorded scores `(GOAL_LEAD_SCORE + match) * CHANGED_FACTOR`, about 1.42, so it
/// may sort below an unchanged record anchored on a seed symbol (an attempt written today is at
/// about 1.70) instead of leading. Ranking a record down when its code has moved is the one
/// defence a pack has against a note that went out of date, and matching the goal well does not
/// make a note current. The decision is recorded in `bench/results/2026-11-first-pack/README.md`
/// ("Found in review" and the follow-up under it); the pack test
/// `a_goal_lead_whose_anchor_changed_ranks_below_an_unchanged_record_on_a_named_symbol` pins it.
fn lead_goal_matches(query: Option<&str>, parts: &mut Structural) {
    let Some(query) = query.map(str::trim).filter(|q| !q.is_empty()) else {
        return;
    };
    let at: Vec<usize> = parts
        .gathered
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| i.section == Section::History && i.reason != "pinned-review")
        .filter(|(_, i)| parts.records.get(&i.id).is_some_and(|f| f.may_lead))
        .map(|(n, _)| n)
        .collect();
    if at.is_empty() {
        return;
    }
    let ids: Vec<String> = at
        .iter()
        .map(|&n| parts.gathered.items[n].id.clone())
        .collect();
    let texts: Vec<String> = ids
        .iter()
        .map(|id| parts.records[id].text.clone())
        .collect();
    let words = crate::relevance::word_scores(query, &texts);
    let similarity: Vec<Option<f32>> = ids
        .iter()
        .map(|id| parts.similarity.get(id).copied())
        .collect();
    for (k, fused) in crate::relevance::leads(&words, &similarity, score::GOAL_LEADS) {
        let factor = parts.records[&ids[k]].factor;
        let item = &mut parts.gathered.items[at[k]];
        item.score = (score::GOAL_LEAD_SCORE + fused) * factor;
        item.reason = "goal-lead";
    }
}

/// Why a session start shows a note that is `not_merged_yet`.
pub(crate) const UNMERGED: &str = "newest-unmerged";

/// The `leads` newest records an agent or a person wrote lead History, newest
/// first, whatever their kind; one whose anchored code changed since sorts below the others, as
/// a goal lead does.
fn lead_newest(parts: &mut Structural, leads: usize) {
    let mut newest: Vec<(DateTime<Utc>, &mut Item, &RecordFacts)> = parts
        .gathered
        .items
        .iter_mut()
        .filter_map(|i| {
            let facts = parts.records.get(&i.id)?;
            Some((facts.newest?, i, facts))
        })
        .collect();
    newest.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    for (_, item, facts) in newest.into_iter().take(leads) {
        // equal scores put the newer record first (`rec_item`); what no search of the code finds
        // is the last to be cut
        (item.score, item.reason) = if facts.unmerged {
            (score::GOAL_LEAD_SCORE * 1.01, UNMERGED)
        } else {
            (score::GOAL_LEAD_SCORE * facts.factor, "newest")
        };
    }
}

/// The relevance floor (`score::FAR_RECORD_HITS`): another task's record anchored away from the
/// task's code, or on nothing, is left out unless it shares a word with the query or is
/// one of the most similar such records. A goal lead is never left out. With no query there is
/// nothing to measure against, and nothing is left out.
fn leave_out_weak_records(query: Option<&str>, parts: &mut Structural) {
    let Some(query) = query.map(str::trim).filter(|q| !q.is_empty()) else {
        return;
    };
    let ids: Vec<String> = parts
        .gathered
        .items
        .iter()
        .filter(|i| i.section == Section::History && parts.records.contains_key(&i.id))
        .map(|i| i.id.clone())
        .collect();
    let texts: Vec<String> = ids
        .iter()
        .map(|id| parts.records[id].text.clone())
        .collect();
    let words = crate::relevance::word_matches(query, &texts);
    let mut far: Vec<(String, f32)> = ids
        .into_iter()
        .zip(words)
        .filter(|(id, matches)| !matches && !parts.records[id].near)
        .map(|(id, _)| {
            let sim = parts.similarity.get(&id).copied().unwrap_or(0.0);
            (id, sim)
        })
        .collect();
    far.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let out: HashSet<String> = far
        .into_iter()
        .enumerate()
        .filter(|(n, (_, sim))| *n >= score::FAR_RECORD_HITS || *sim <= 0.0)
        .map(|(_, (id, _))| id)
        .collect();
    parts
        .gathered
        .items
        .retain(|i| i.reason == "goal-lead" || !out.contains(&i.id));
    let shown: HashSet<&str> = parts.gathered.items.iter().map(|i| i.id.as_str()).collect();
    parts.records.retain(|id, _| shown.contains(id.as_str()));
}

pub(crate) const NOTHING_KNOWN: &str =
    "- Nothing known here: no recorded decision or dead end fits this task.";
/// For a session with no task.
const NOTHING_LEARNED: &str = "- Nothing learned yet: no decision or dead end is recorded for this project; what its commits say: `av search WORDS`";

/// When no record is left for History or Conflicts, the pack says so in one line rather than
/// leaving an agent to wonder whether memory was searched.
fn say_when_nothing_is_known(line: &str, items: &mut Vec<Item>) {
    let any = items.iter().any(|i| {
        i.section == Section::History
            || (i.section == Section::Conflicts && i.id.starts_with("rec:"))
    });
    if !any {
        let line = line.to_owned();
        items.push(
            item(
                "nothing-known".into(),
                Section::History,
                0.0,
                [line.clone(), line.clone(), line],
            )
            .because("nothing-known")
            .required_if(true),
        );
    }
}

/// A cold start has no seeds, so nothing comes in through the reference graph, and an agent
/// goes looking for the types and functions the code it will change uses. The best production
/// functions and methods among the code hits stand in for seeds: their direct neighbours join as
/// two hops away (one hop from a guess), which ranks them above weak text matches and below the
/// hits themselves. They are context for a guess, so at most a signature each, and at most half
/// the candidate limit: their bodies would crowd out the hits' own (E1).
async fn expand_best_hits(
    d: &Deps<'_>,
    task: &Task,
    limit: usize,
    parts: &mut Structural,
) -> Result<()> {
    let mut hits: Vec<(&Item, SymbolId)> = parts
        .gathered
        .items
        .iter()
        .filter(|i| i.section == Section::Code && parts.code_factor.get(&i.id) == Some(&1.0))
        .filter_map(|i| Some((i, SymbolId(i.id.strip_prefix("sym:")?.parse().ok()?))))
        .collect();
    hits.sort_by(|(a, _), (b, _)| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.tie_key().cmp(&b.tie_key()))
    });
    // A type's or a constant's neighbours are everything that uses it, so only functions and
    // methods stand in.
    let best: Vec<SymbolId> = hits.iter().take(limit).map(|(_, id)| *id).collect();
    let kinds: HashMap<SymbolId, margincode_index::SymbolKind> = d
        .index
        .get_symbols(&best)
        .await?
        .into_iter()
        .map(|s| (s.id, s.symbol.kind))
        .collect();
    let seeds: Vec<SymbolId> = best
        .into_iter()
        .filter(|id| {
            kinds.get(id).is_some_and(|k| {
                matches!(
                    k,
                    margincode_index::SymbolKind::Function | margincode_index::SymbolKind::Method
                )
            })
        })
        .take(HIT_SEEDS)
        .collect();
    if seeds.is_empty() {
        return Ok(());
    }
    let mut near = d
        .index
        .neighbors(&ScopeView::new(&task.repo, &task.slug), &seeds, 1)
        .await?;
    near.retain(|(id, _)| {
        let key = format!("sym:{}", id.0);
        !parts.gathered.items.iter().any(|i| i.id == key)
    });
    near.sort_by_key(|(id, _)| id.0);
    near.truncate(limit / 2);
    let ids: Vec<SymbolId> = near.iter().map(|(id, _)| *id).collect();
    let syms = d.index.get_symbols(&ids).await?;
    let mut pool = parts.located.clone();
    pool.extend(syms.iter().cloned());
    for sym in &syms {
        let hide = listed_type_hides_body(sym, &pool);
        let src = source_at_head(
            d,
            task,
            parts.has_head,
            &mut parts.contents,
            &sym.symbol.path,
        )
        .await;
        let mut it = code_item(sym, 2, 0.0, src.as_deref(), hide).because("hit-neighbor");
        it.tiers[Tier::Full as usize] = it.tiers[Tier::Summary as usize].clone();
        let factor = if is_test_sym(sym, src.as_deref()) {
            score::TEST_CODE_FACTOR
        } else {
            1.0
        };
        parts.code_factor.insert(it.id.clone(), factor);
        parts.gathered.items.push(it);
    }
    Ok(())
}

/// Full-text (BM25) code hits, each counting as `score::rrf_sim` of its rank; a hit on an item already in the pack raises its score.
async fn apply_lexical(
    d: &Deps<'_>,
    task: &Task,
    hits: Result<Vec<(SymbolId, f32)>>,
    limit: usize,
    parts: &mut Structural,
) -> Result<()> {
    let hits = match hits {
        Ok(h) => h,
        Err(e) => {
            parts.gathered.degraded.push(format!("lexical search: {e}"));
            return Ok(());
        }
    };
    let mut fresh: Vec<(SymbolId, f32)> = vec![];
    for (rank, (id, _)) in hits.iter().enumerate() {
        let key = format!("sym:{}", id.0);
        let sim = score::rrf_sim(rank);
        if let Some(item) = parts.gathered.items.iter_mut().find(|i| i.id == key) {
            let factor = parts.code_factor.get(&key).copied().unwrap_or(1.0);
            item.score += score::W_SEM * sim * factor;
        } else if fresh.len() < limit {
            fresh.push((*id, sim));
        }
    }
    if fresh.is_empty() {
        return Ok(());
    }
    let ids: Vec<SymbolId> = fresh.iter().map(|(id, _)| *id).collect();
    let syms = d.index.get_symbols(&ids).await?;
    let by_id: HashMap<SymbolId, IndexedSymbol> = syms.into_iter().map(|s| (s.id, s)).collect();
    let mut pool = parts.located.clone();
    pool.extend(fresh.iter().filter_map(|(id, _)| by_id.get(id).cloned()));
    for (id, s) in &fresh {
        let Some(sym) = by_id.get(id) else {
            continue;
        };
        let hide = listed_type_hides_body(sym, &pool);
        let src = source_at_head(
            d,
            task,
            parts.has_head,
            &mut parts.contents,
            &sym.symbol.path,
        )
        .await;
        let factor = if is_test_sym(sym, src.as_deref()) {
            score::TEST_CODE_FACTOR
        } else {
            1.0
        };
        parts.code_factor.insert(format!("sym:{}", id.0), factor);
        parts
            .gathered
            .items
            .push(code_item(sym, score::FAR_HOPS, *s, src.as_deref(), hide).because("lexical"));
    }
    Ok(())
}

async fn gather_structural(
    d: &Deps<'_>,
    task: &Task,
    focus: Option<&str>,
    remote_checkout: bool,
    own_checkout: bool,
    limit: usize,
) -> Result<Structural> {
    let (repo, scope) = (task.repo.as_str(), task.slug.as_str());
    let mut degraded = vec![];
    let mut items = vec![];
    let mut code_factor: HashMap<String, f32> = HashMap::new();
    let has_base = !task.base_change.0.is_empty();
    let has_head = !task.head_change.0.is_empty();

    let changed: Vec<String> = if has_base && has_head {
        match d
            .vcs
            .changed_paths(repo, &task.base_change, &task.head_change)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                degraded.push(format!("changes unavailable: {e}"));
                vec![]
            }
        }
    } else {
        vec![]
    };

    let mut seeds = changed_symbols(d, task, &changed).await?;
    let named_files = lexical::named_files(&task.goal);
    let in_named_file = |path: &str| named_files.iter().any(|f| lexical::names_file(f, path));
    for ident in lexical::named_identifiers(&task.goal) {
        // `pricing.line_total`: qnames carry no module, so a dotted name is also looked up by
        // what follows each dot, and the module part checked against the symbol's path.
        let mut named: Vec<IndexedSymbol> = vec![];
        for query in lexical::symbol_queries(&ident) {
            // The search matches a substring and stops at its limit, ordered by path: names
            // that merely contain `query` (tests named `records_at_…`) can fill it before the
            // method `Packer.records_at`, which `.query` finds.
            let mut found = d
                .index
                .search_symbols(&ScopeView::new(repo, scope), query, FOCUS_LIMIT)
                .await?;
            if found.len() == FOCUS_LIMIT {
                found.extend(
                    d.index
                        .search_symbols(
                            &ScopeView::new(repo, scope),
                            &format!(".{query}"),
                            FOCUS_LIMIT,
                        )
                        .await?,
                );
            }
            for s in found {
                if lexical::names_symbol_at(&ident, &s.symbol.qname, &s.symbol.path)
                    && !named.iter().any(|x| x.id == s.id)
                {
                    named.push(s);
                }
            }
            if !named.is_empty() {
                break;
            }
        }
        // Of several symbols with one name, those in a file the goal names come first.
        named.sort_by_key(|s| !in_named_file(&s.symbol.path));
        for s in named.into_iter().take(NAMED_PER_IDENT) {
            if !seeds.iter().any(|x| x.id == s.id) {
                seeds.push(s);
            }
        }
    }
    if let Some(q) = focus {
        for s in d
            .index
            .search_symbols(&ScopeView::new(repo, scope), q, FOCUS_LIMIT)
            .await?
        {
            if !seeds.iter().any(|x| x.id == s.id) {
                seeds.push(s);
            }
        }
    }
    let seed_ids: Vec<SymbolId> = seeds.iter().map(|s| s.id).collect();
    let seed_set: HashSet<SymbolId> = seed_ids.iter().copied().collect();

    let mut neighbor_hops = d
        .index
        .neighbors(&ScopeView::new(repo, scope), &seed_ids, 2)
        .await?;
    neighbor_hops.sort_by_key(|(id, h)| (*h, id.0));
    neighbor_hops.truncate(MAX_NEIGHBORS);
    let neighbor_ids: Vec<SymbolId> = neighbor_hops.iter().map(|(id, _)| *id).collect();
    let neighbor_syms = d.index.get_symbols(&neighbor_ids).await?;

    let mut located: Vec<Located> = seeds
        .iter()
        .cloned()
        .map(|sym| Located { sym, hops: 0 })
        .collect();
    for sym in neighbor_syms {
        let hops = neighbor_hops
            .iter()
            .find(|(id, _)| *id == sym.id)
            .map(|(_, h)| *h)
            .unwrap_or(2);
        located.push(Located { sym, hops });
    }
    let hops_by_sym: HashMap<SymbolId, u8> = located.iter().map(|l| (l.sym.id, l.hops)).collect();
    let seed_paths: BTreeSet<String> = changed
        .iter()
        .cloned()
        .chain(seeds.iter().map(|s| s.symbol.path.clone()))
        .collect();
    let neighbor_paths: BTreeSet<String> = located
        .iter()
        .filter(|l| l.hops > 0)
        .map(|l| l.sym.symbol.path.clone())
        .collect();
    let our_paths: Vec<String> = seed_paths.iter().cloned().collect();
    let tree_change = if has_head {
        Some(&task.head_change)
    } else if has_base {
        Some(&task.base_change)
    } else {
        None
    };
    let files = match tree_change {
        Some(change) => d.vcs.list_files(repo, change).await,
        None => Ok(vec![]),
    };
    let named_paths = paths_named(
        &lexical::path_like(&task.goal),
        files.as_deref().unwrap_or_default(),
    );

    let wanted: BTreeSet<String> = located.iter().map(|l| l.sym.symbol.path.clone()).collect();
    let mut contents: HashMap<String, String> = HashMap::new();
    if has_head {
        let reads = join_all(wanted.iter().map(|p| async move {
            (p.clone(), d.vcs.read_file(repo, &task.head_change, p).await)
        }))
        .await;
        let mut unreadable = 0;
        for (path, res) in reads {
            match res {
                Ok(bytes) => {
                    contents.insert(path, String::from_utf8_lossy(&bytes).into_owned());
                }
                Err(_) if unreadable < MAX_UNREADABLE_NOTED => {
                    unreadable += 1;
                    degraded.push(format!("unreadable at head: {path}"));
                }
                Err(_) => {}
            }
        }
    }

    let changed_listed: Vec<&str> = changed
        .iter()
        .take(MAX_CHANGED_LISTED)
        .map(String::as_str)
        .collect();
    // held for a person: no agent is shown it, the owner included (a claimant reads this pack)
    let shown = margincode_core::screen::shown_task(d.store, task.clone()).await?;
    let handle = format!(
        "# {} · {} · {}",
        shown.title,
        shown.slug,
        task.status.as_str()
    );
    // a checkout holds every file of the head
    let off_disk = if remote_checkout || own_checkout {
        vec![]
    } else {
        match d.vcs.off_disk(repo, &task.slug).await {
            Ok(prefixes) => prefixes,
            Err(_) => {
                degraded.push("unknown: what the workspace leaves off disk".to_owned());
                vec![]
            }
        }
    };
    let summary = format!("{handle}\nGoal: {}", shown.goal);
    let goal = shown.goal.trim();
    let handle = if goal.is_empty() {
        handle
    } else if goal.chars().count() <= MAX_GOAL_CHARS {
        format!("{handle}\nGoal: {goal}")
    } else {
        format!(
            "{handle}\nGoal: {} (`av expand task:{}` prints the rest)",
            clip(goal, MAX_GOAL_CHARS),
            shown.slug
        )
    };
    // a repo's memory changes nothing: no Changed line
    let full = if own_checkout {
        format!("{summary}\n{OWN_CHECKOUT}")
    } else {
        format!(
            "{summary}\n{}\nChanged ({}): {}",
            workspace_line(task, remote_checkout),
            changed.len(),
            if changed_listed.is_empty() {
                "nothing yet".to_owned()
            } else {
                changed_listed.join(", ")
            }
        )
    };
    items.push(
        item(
            format!("task:{}", shown.slug),
            Section::Task,
            1.0,
            [handle, summary, full],
        )
        .because("task")
        .required_if(true),
    );
    // An item of its own, scored below the task's, so a budget that holds only the goal keeps it.
    if !off_disk.is_empty() {
        let line = format!(
            "Not on disk: {} (`av show PATH` reads a file there, `av widen PATH` writes it here)",
            off_disk.join(", ")
        );
        items.push(
            item(
                "off-disk".into(),
                Section::Task,
                0.99,
                [line.clone(), line.clone(), line],
            )
            .because("task")
            .required_if(true),
        );
    }

    for l in &located {
        let s = &l.sym;
        let handle = symbol_handle(s);
        let summary = format!("{handle}\n  {}", s.symbol.signature);
        // A type whose members are listed too shows only its signature: their bodies are the same text.
        let member_prefix = format!("{}.", s.symbol.qname);
        let has_listed_members = s.symbol.kind == margincode_index::SymbolKind::Type
            && located.iter().any(|o| {
                o.sym.symbol.path == s.symbol.path && o.sym.symbol.qname.starts_with(&member_prefix)
            });
        let full = match contents.get(&s.symbol.path).filter(|_| !has_listed_members) {
            Some(src) => format!(
                "{handle}\n{}",
                code_block(
                    &s.symbol.path,
                    &excerpt(src, s.symbol.start_line, s.symbol.end_line, MAX_CODE_LINES)
                )
            ),
            None => summary.clone(),
        };
        let factor = if is_test_sym(s, contents.get(&s.symbol.path).map(String::as_str)) {
            score::TEST_CODE_FACTOR
        } else {
            1.0
        };
        let id = format!("sym:{}", s.id.0);
        code_factor.insert(id.clone(), factor);
        let reason = match l.hops {
            0 => "seed",
            1 => "hop1",
            2 => "hop2",
            _ => "far",
        };
        items.push(
            item(
                id,
                Section::Code,
                score::code_score(l.hops, 0.0) * factor,
                [handle, summary, full],
            )
            .because(reason)
            .at(&s.symbol.path, s.symbol.start_line, s.symbol.end_line),
        );
    }

    // Two hops: a change that only shares a constant with a function (render → BULK_QTY →
    // line_total) still sees what was decided about it, ranked by distance like everything else.
    let qnames: Vec<String> = located
        .iter()
        .filter(|l| l.hops <= 2)
        .map(|l| l.sym.symbol.qname.clone())
        .collect();
    let mut own = d.store.task_records(task.id).await?;
    own.retain(|r| !r.held());
    let (asked, answers) = question_items(&own);
    items.extend(asked);
    let about: Vec<String> = seed_paths.union(&named_paths).cloned().collect();
    let anchored = d.store.records_anchored_to(repo, &about, &qnames).await?;
    // a repo's memory with no focus has no code to anchor on: what the repo learned last
    let mut recent = if own_checkout && focus.is_none() {
        d.store
            .recent_records(
                repo,
                score::record_hit_limit(limit).max(crate::whole::MAX_NOTES),
            )
            .await?
    } else {
        vec![]
    };
    let written = recent
        .iter()
        .filter(|r| !r.draft && !history::is_mined(&r.author_agent))
        .count();
    let mut imported = if own_checkout && focus.is_none() && written <= score::NEWEST_LEADS {
        d.store.imported_records(repo, score::DAY_ONE_SCAN).await?
    } else {
        vec![]
    };
    for records in [&mut recent, &mut imported] {
        crate::day_one::keep_telling(records, files.as_deref().unwrap_or_default());
    }
    let day_one = crate::day_one::leads(&imported);
    let imported = imported.into_iter().filter(|r| day_one.contains_key(&r.id));
    let mut records: BTreeMap<String, Record> = BTreeMap::new();
    for r in own
        .into_iter()
        .chain(anchored)
        .chain(recent)
        .chain(imported)
    {
        // the task's own questions and their answers are shown under Questions
        if r.superseded_by.is_none() && r.kind != RecordKind::Question && !answers.contains(&r.id) {
            records.entry(r.id.to_string()).or_insert(r);
        }
    }
    let anchors = AnchorCtx {
        index: d.index,
        vcs: d.vcs,
        repo,
        scope,
        head: has_head.then_some(&task.head_change),
        seed_set: &seed_set,
        hops_by_sym: &hops_by_sym,
        seed_paths: &seed_paths,
        neighbor_paths: &neighbor_paths,
        named_paths: &named_paths,
    };
    // A merge into main that did not apply: its paths, and what the other side recorded about them.
    let conflicts: BTreeSet<String> = if task.status == TaskStatus::Conflicted {
        d.store
            .merge_state(task.id)
            .await?
            .conflicts
            .into_iter()
            .collect()
    } else {
        BTreeSet::new()
    };
    // The owner works through review findings first: pinned at full tier until resubmitted.
    let owner_at_work = matches!(task.status, TaskStatus::Open | TaskStatus::Conflicted);
    let now = Utc::now();
    let reader = if own_checkout {
        TaskId(uuid::Uuid::nil())
    } else {
        task.id
    };
    let mut origins = Origins::load(d.store, records.values(), d.plain_records).await?;
    let mut facts: HashMap<String, RecordFacts> = HashMap::new();
    let mut conflict_claims: HashSet<String> = HashSet::new();
    for rec in records.values() {
        if rec.kind == RecordKind::Intent && rec.task_id == task.id && repeats_goal(rec, task) {
            continue;
        }
        if origins.hidden(rec, reader) {
            continue;
        }
        let (hops, stale, on_seed, changed, gone) =
            anchors.standing(&origins.judged(rec, reader)).await?;
        let origin = origins.of(rec, reader);
        let draft = origins.unchecked_draft(rec, reader);
        let (id, texts) = record_texts(rec, stale, changed, origins.whence(rec, reader));
        let factor = record_factor(rec, task, changed, origin, draft) * gone_factor(rec, gone);
        if rec.kind == RecordKind::Intent && rec.task_id == task.id {
            items.push(rec_item(rec, id, Section::Task, 0.9, texts).because("task"));
        } else if rec.kind == RecordKind::Review && rec.task_id == task.id && owner_at_work {
            let full = texts[Tier::Full as usize].clone();
            items.push(
                rec_item(
                    rec,
                    id,
                    Section::History,
                    PINNED_REVIEW_SCORE,
                    [full.clone(), full.clone(), full],
                )
                .because("pinned-review")
                .required_if(true),
            );
        } else if rec.task_id != task.id && rec.anchors.iter().any(|a| conflicts.contains(&a.path))
        {
            if is_claim(rec, reader) {
                conflict_claims.insert(id.clone());
            }
            items
                .push(rec_item(rec, id, Section::Conflicts, 1.5, texts).because("conflict-record"));
        } else {
            let age_days = (now - rec.created_at).num_seconds() as f64 / 86_400.0;
            let reason = if rec.task_id == task.id {
                "own-record"
            } else {
                "anchored"
            };
            facts.insert(
                id.clone(),
                RecordFacts::of(rec, task, reader, changed, origin, draft, true),
            );
            let lead = day_one.get(&rec.id).filter(|_| !gone);
            items.push(match lead {
                Some(lead) => {
                    let first = texts[Tier::Summary as usize].lines().next();
                    let line = first.unwrap_or_default().trim_end_matches('.');
                    let line = format!("{line}{}", one_line(&lead.says));
                    let score = score::DAY_ONE_SCORE - 0.01 * lead.rank as f32;
                    let texts = [line.clone(), line.clone(), line];
                    rec_item(rec, id, Section::History, score, texts).because("day-one")
                }
                None => rec_item(
                    rec,
                    id,
                    Section::History,
                    score::record_score(rec.kind, hops, age_days, on_seed, 0.0) * factor,
                    texts,
                )
                .because(reason),
            });
        }
    }

    for path in &conflicts {
        let handle = format!("- ⚠ {path} conflicts with main");
        let full = format!(
            "{handle}: main changed it after this task started. Run `av sync`, resolve the \
             conflict markers, then `av submit`."
        );
        items.push(
            item(
                format!("conflict:{path}"),
                Section::Conflicts,
                3.0,
                [handle, full.clone(), full],
            )
            .because("conflict")
            .required_if(true),
        );
    }
    for s in seeds.iter().filter(|s| conflicts.contains(&s.symbol.path)) {
        let h = format!("{} (conflicting)", symbol_handle(s));
        items.push(
            item(
                format!("conflict-sym:{}", s.id.0),
                Section::Conflicts,
                2.0,
                [h.clone(), h.clone(), h],
            )
            .because("conflict"),
        );
    }
    if !conflicts.is_empty() {
        let paths: Vec<String> = conflicts.iter().cloned().collect();
        let theirs = d.store.records_anchored_to(repo, &paths, &[]).await?;
        origins
            .extend(d.store, theirs.iter().map(|r| r.id).collect())
            .await?;
        for rec in theirs {
            if rec.task_id == task.id
                || rec.kind == RecordKind::Question
                || records.contains_key(&rec.id.to_string())
                || origins.hidden(&rec, reader)
            {
                continue;
            }
            let (id, texts) = record_texts(&rec, false, false, origins.whence(&rec, reader));
            if is_claim(&rec, reader) {
                conflict_claims.insert(id.clone());
            }
            items.push(
                rec_item(&rec, id, Section::Conflicts, 1.5, texts).because("conflict-record"),
            );
        }
    }

    let mut conventions = d.store.conventions_for(repo, &our_paths).await?;
    if our_paths.is_empty() {
        // Nothing changed yet, so nothing scopes the rules: hard constraints that apply anywhere in the repo are
        // shown up front, while the agent is still planning.
        let change = if has_head {
            &task.head_change
        } else {
            &task.base_change
        };
        if !change.0.is_empty()
            && let Ok(files) = d.vcs.list_files(repo, change).await
        {
            conventions.extend(
                d.store
                    .conventions_for(repo, &files)
                    .await?
                    .into_iter()
                    .filter(|c| c.required),
            );
        }
    }
    // articles are the constitution's one item, read directly: they apply whatever was changed
    conventions.retain(|c| c.article.is_none());
    let constitution = d
        .store
        .constitution(margincode_core::ConstitutionLevel::Repo(repo))
        .await?;
    items.extend(crate::constitution::item(&constitution));
    for c in conventions {
        let handle = format!("- conv:{} {}", c.id.0, clip(&c.text, 70));
        let full = format!("- conv:{} ({}) {}", c.id.0, c.scope_glob, c.text);
        items.push(
            item(
                format!("conv:{}", c.id.0),
                Section::ConventionsLive,
                score::convention_score(0.0),
                [handle, full.clone(), full],
            )
            .because("convention")
            .required_if(c.required),
        );
    }

    if !our_paths.is_empty() || !named_files.is_empty() {
        let mut others = d.store.live_tasks(repo).await?;
        for (_, touched) in &mut others {
            touched.retain(|p| seed_paths.contains(p) || in_named_file(p));
            touched.truncate(5);
        }
        others.retain(|(other, overlap)| other.id != task.id && !overlap.is_empty());
        margincode_core::screen::shown_tasks(d.store, others.iter_mut().map(|(t, _)| t)).await?;
        for (n, (other, overlap)) in others.iter().enumerate() {
            // a task past `open` is closer to main, so say where it is
            let status = match other.status {
                TaskStatus::Open => String::new(),
                s => format!(" ({})", s.as_str().replace('_', " ")),
            };
            let live = format!("- ⚠ live:{}{status} also touches", other.slug);
            let handle = format!("{live} {}", overlap.join(", "));
            let mut files = overlap.clone();
            if n < LIVE_WITH_FUNCTIONS {
                for file in &mut files {
                    let functions = changed_functions(d.vcs, other, file).await;
                    if !functions.is_empty() {
                        file.push_str(&format!(" ({})", functions.join(", ")));
                    }
                }
            }
            let full = format!(
                "{live} {} (owner {}; \"{}\")",
                files.join(", "),
                other.owner_agent,
                clip(&other.title, 60)
            );
            items.push(
                item(
                    format!("live:{}", other.slug),
                    Section::ConventionsLive,
                    0.9,
                    [handle.clone(), handle, full],
                )
                .because("live"),
            );
        }
    }

    let map_paths: BTreeSet<&String> = seed_paths.iter().chain(neighbor_paths.iter()).collect();
    let skeletons = join_all(map_paths.iter().map(|p| async move {
        (
            p.to_string(),
            d.index.symbols_in(&ScopeView::new(repo, scope), p).await,
        )
    }))
    .await;
    let mut skeleton_paths: BTreeSet<String> = BTreeSet::new();
    for (path, res) in skeletons {
        let syms = res?;
        if syms.is_empty() {
            continue;
        }
        skeleton_paths.insert(path.clone());
        let best = syms
            .iter()
            .map(|s| hops_by_sym.get(&s.id).copied().unwrap_or(FAR_HOPS))
            .min()
            .unwrap_or(FAR_HOPS);
        let mut summary = format!("- {path}");
        for s in syms.iter().take(MAX_SKELETON_LINES) {
            summary.push_str(&format!(
                "\n  L{}: {}",
                s.symbol.start_line, s.symbol.signature
            ));
        }
        items.push(
            item(
                format!("file:{path}"),
                Section::Map,
                score::code_score(best, 0.0),
                [format!("- {path}"), summary.clone(), summary],
            )
            .because("map"),
        );
    }
    match &files {
        // an agent in its own checkout sees its top folders by itself
        Ok(_) if own_checkout && focus.is_none() => {}
        Ok(files) => items.extend(repo_tree_item(files, &skeleton_paths)),
        Err(e) => degraded.push(format!("repo layout unavailable: {e}")),
    }

    Ok(Structural {
        gathered: Gathered {
            items,
            degraded,
            foreign: conflict_claims,
            disputed: HashSet::new(),
        },
        hops_by_sym,
        seed_set,
        seed_paths,
        neighbor_paths,
        named_paths,
        contents,
        code_factor,
        located: located.into_iter().map(|l| l.sym).collect(),
        has_head,
        records: facts,
        origins,
        reader,
        similarity: HashMap::new(),
        off_disk,
    })
}

fn hit_id(hit: &SemanticHit) -> String {
    match hit.kind {
        SemanticKind::Record => hit
            .record_id
            .map(|id| short_id("rec", &id.0))
            .unwrap_or_default(),
        SemanticKind::CodeChunk => hit
            .symbol_id
            .map(|id| format!("sym:{}", id.0))
            .unwrap_or_default(),
        SemanticKind::Convention => hit
            .convention_id
            .map(|id| format!("conv:{}", id.0))
            .unwrap_or_default(),
    }
}

/// Records that share a word with the query, when there is no semantic answer. They come in with
/// no similarity; `lead_goal_matches` ranks them by their words.
async fn apply_record_words(
    d: &Deps<'_>,
    task: &Task,
    found: Result<Vec<Record>>,
    parts: &mut Structural,
) -> Result<()> {
    let recs = match found {
        Ok(r) => r,
        Err(e) => {
            parts.gathered.degraded.push(format!("record search: {e}"));
            return Ok(());
        }
    };
    parts
        .origins
        .extend(d.store, recs.iter().map(|r| r.id).collect())
        .await?;
    for rec in recs {
        include_record(d, task, parts, &rec, 0.0, "lexical").await?;
    }
    Ok(())
}

async fn merge_hits(
    d: &Deps<'_>,
    task: &Task,
    mut hits: Vec<SemanticHit>,
    limit: usize,
    parts: &mut Structural,
) -> Result<()> {
    hits.retain(|h| h.repo == task.repo);
    let mut hits = to_task_scope(d, task, hits).await?;
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| hit_id(a).cmp(&hit_id(b)))
    });
    let mut seen = HashSet::new();
    hits.retain(|h| {
        let id = hit_id(h);
        !id.is_empty() && seen.insert(id)
    });

    let mut candidates: Vec<(SymbolId, f32)> = Vec::new();
    let mut rank = 0;
    for hit in &hits {
        if hit.kind != SemanticKind::CodeChunk || hit.superseded {
            continue;
        }
        // Another task's unmerged chunk is not context. `main` has a null task id.
        if matches!(hit.task_id, Some(id) if id != task.id) {
            continue;
        }
        let Some(sym_id) = hit.symbol_id else {
            continue;
        };
        let sim = score::rrf_sim(rank);
        rank += 1;
        let id = format!("sym:{}", sym_id.0);
        if let Some(item) = parts.gathered.items.iter_mut().find(|i| i.id == id) {
            let factor = parts.code_factor.get(&id).copied().unwrap_or(1.0);
            item.score += score::W_SEM * sim * factor;
            continue;
        }
        candidates.push((sym_id, sim));
    }
    if !candidates.is_empty() {
        let ids: Vec<SymbolId> = candidates.iter().map(|(id, _)| *id).collect();
        let syms = d.index.get_symbols(&ids).await?;
        let by_id: HashMap<SymbolId, IndexedSymbol> = syms.into_iter().map(|s| (s.id, s)).collect();
        let mut added = Vec::new();
        for (id, _) in &candidates {
            if added.len() >= limit {
                break;
            }
            if let Some(sym) = by_id.get(id) {
                added.push(sym.clone());
            }
        }
        let mut pool = parts.located.clone();
        pool.extend(added.iter().cloned());
        for sym in &added {
            let hide = listed_type_hides_body(sym, &pool);
            let sim = candidates
                .iter()
                .find(|(id, _)| *id == sym.id)
                .map(|(_, s)| *s)
                .unwrap_or(0.0);
            let src = source_at_head(
                d,
                task,
                parts.has_head,
                &mut parts.contents,
                &sym.symbol.path,
            )
            .await;
            parts
                .gathered
                .items
                .push(code_item(sym, score::FAR_HOPS, sim, src.as_deref(), hide));
        }
    }

    // the task's own intent is asked for on top of these (`gather`), and does not count
    let record_cap = score::record_hit_limit(limit);
    parts
        .origins
        .extend(d.store, hits.iter().filter_map(|h| h.record_id).collect())
        .await?;
    let mut records = 0;
    for hit in &hits {
        if hit.superseded {
            continue;
        }
        match hit.kind {
            SemanticKind::Record => {
                let Some(rid) = hit.record_id else {
                    continue;
                };
                let rec = match d.store.get_record(rid).await {
                    Ok(r) => r,
                    Err(AvError::NotFound(_)) => continue,
                    Err(e) => return Err(e),
                };
                // A vector is marked superseded a moment after the store is (the outbox), so a hit can still say
                // `superseded: false`; dropped here, it does not count toward the cap first.
                if rec.superseded_by.is_some() || rec.kind == RecordKind::Question || rec.held() {
                    continue;
                }
                if !(rec.kind == RecordKind::Intent && rec.task_id == task.id) {
                    if records == record_cap {
                        continue;
                    }
                    records += 1;
                }
                parts
                    .similarity
                    .insert(short_id("rec", &rec.id.0), hit.score);
                include_record(d, task, parts, &rec, hit.score, "semantic").await?;
            }
            SemanticKind::Convention => {
                let Some(cid) = hit.convention_id else {
                    continue;
                };
                let id = format!("conv:{}", cid.0);
                // Missing means the glob did not match the task paths.
                if let Some(item) = parts.gathered.items.iter_mut().find(|i| i.id == id) {
                    item.score = score::convention_score(hit.score);
                }
            }
            SemanticKind::CodeChunk => {}
        }
    }
    Ok(())
}

/// Code hits from `main` carry `main`'s symbol ids: an unmasked path keeps the main symbol, a masked path maps to the
/// overlay symbol of the same qname, or the hit is dropped when there is none (tombstone / rename).
async fn to_task_scope(
    d: &Deps<'_>,
    task: &Task,
    hits: Vec<SemanticHit>,
) -> Result<Vec<SemanticHit>> {
    let is_main_code = |h: &SemanticHit| {
        h.kind == SemanticKind::CodeChunk && h.task_id.is_none() && h.symbol_id.is_some()
    };
    if task.slug == "main" || !hits.iter().any(is_main_code) {
        return Ok(hits);
    }
    let ids: Vec<SymbolId> = hits
        .iter()
        .filter(|h| is_main_code(h))
        .filter_map(|h| h.symbol_id)
        .collect();
    let main_syms: HashMap<SymbolId, IndexedSymbol> = d
        .index
        .get_symbols(&ids)
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    let view = ScopeView::new(&task.repo, &task.slug);
    let mut by_path: HashMap<String, HashMap<String, SymbolId>> = HashMap::new();
    let mut out = Vec::with_capacity(hits.len());
    for mut hit in hits {
        if !is_main_code(&hit) {
            out.push(hit);
            continue;
        }
        let Some(main) = hit.symbol_id.and_then(|id| main_syms.get(&id)) else {
            continue;
        };
        let path = &main.symbol.path;
        if !by_path.contains_key(path) {
            let syms = d.index.symbols_in(&view, path).await?;
            by_path.insert(
                path.clone(),
                syms.into_iter().map(|s| (s.symbol.qname, s.id)).collect(),
            );
        }
        if let Some(id) = by_path[path].get(&main.symbol.qname) {
            hit.symbol_id = Some(*id);
            out.push(hit);
        }
    }
    Ok(out)
}

async fn include_record(
    d: &Deps<'_>,
    task: &Task,
    parts: &mut Structural,
    rec: &Record,
    semantic: f32,
    reason: &'static str,
) -> Result<()> {
    if rec.superseded_by.is_some() || rec.kind == RecordKind::Question {
        return Ok(());
    }
    if rec.kind == RecordKind::Intent && rec.task_id == task.id && repeats_goal(rec, task) {
        return Ok(());
    }
    if parts.origins.hidden(rec, parts.reader) {
        return Ok(());
    }
    let id = short_id("rec", &rec.id.0);
    let origin = parts.origins.of(rec, parts.reader);
    let draft = parts.origins.unchecked_draft(rec, parts.reader);
    if let Some(item) = parts.gathered.items.iter_mut().find(|i| i.id == id) {
        if item.reason == "answer" {
            return Ok(());
        }
        item.score += score::W_SEM
            * score::clamp_sim(semantic)
            * record_factor(rec, task, false, origin, draft);
        return Ok(());
    }
    let (hops, stale, on_seed, changed, gone) = if rec.anchors.is_empty() {
        (score::FAR_HOPS, false, false, false, false)
    } else {
        AnchorCtx {
            index: d.index,
            vcs: d.vcs,
            repo: &task.repo,
            scope: &task.slug,
            head: parts.has_head.then_some(&task.head_change),
            seed_set: &parts.seed_set,
            hops_by_sym: &parts.hops_by_sym,
            seed_paths: &parts.seed_paths,
            neighbor_paths: &parts.neighbor_paths,
            named_paths: &parts.named_paths,
        }
        .standing(&parts.origins.judged(rec, parts.reader))
        .await?
    };
    let (id, texts) = record_texts(rec, stale, changed, parts.origins.whence(rec, parts.reader));
    let factor = record_factor(rec, task, changed, origin, draft) * gone_factor(rec, gone);
    if rec.kind == RecordKind::Intent && rec.task_id == task.id {
        parts.gathered.items.push(
            rec_item(
                rec,
                id,
                Section::Task,
                0.9 + score::W_SEM * score::clamp_sim(semantic),
                texts,
            )
            .because(reason),
        );
    } else {
        let age_days = (Utc::now() - rec.created_at).num_seconds() as f64 / 86_400.0;
        parts.records.insert(
            id.clone(),
            RecordFacts::of(
                rec,
                task,
                parts.reader,
                changed,
                origin,
                draft,
                hops < score::FAR_HOPS,
            ),
        );
        parts.gathered.items.push(
            rec_item(
                rec,
                id,
                Section::History,
                score::record_score(rec.kind, hops, age_days, on_seed, semantic) * factor,
                texts,
            )
            .because(reason),
        );
    }
    Ok(())
}

fn listed_type_hides_body(s: &IndexedSymbol, others: &[IndexedSymbol]) -> bool {
    if s.symbol.kind != margincode_index::SymbolKind::Type {
        return false;
    }
    let member_prefix = format!("{}.", s.symbol.qname);
    others
        .iter()
        .any(|o| o.symbol.path == s.symbol.path && o.symbol.qname.starts_with(&member_prefix))
}

fn code_item(
    s: &IndexedSymbol,
    hops: u8,
    semantic: f32,
    src: Option<&str>,
    hide_body: bool,
) -> Item {
    let handle = symbol_handle(s);
    let summary = format!("{handle}\n  {}", s.symbol.signature);
    let full = match src.filter(|_| !hide_body) {
        Some(src) => format!(
            "{handle}\n{}",
            code_block(
                &s.symbol.path,
                &excerpt(src, s.symbol.start_line, s.symbol.end_line, MAX_CODE_LINES)
            )
        ),
        None => summary.clone(),
    };
    let factor = if is_test_sym(s, src) {
        score::TEST_CODE_FACTOR
    } else {
        1.0
    };
    item(
        format!("sym:{}", s.id.0),
        Section::Code,
        score::code_score(hops, semantic) * factor,
        [handle, summary, full],
    )
    .because("semantic")
    .at(&s.symbol.path, s.symbol.start_line, s.symbol.end_line)
}

fn is_test_sym(s: &IndexedSymbol, src: Option<&str>) -> bool {
    score::is_test_code(&s.symbol.path, &s.symbol.qname, s.symbol.start_line, src)
}

/// Excerpt bytes come only from this task's head. A missing path keeps the signature.
async fn source_at_head(
    d: &Deps<'_>,
    task: &Task,
    has_head: bool,
    contents: &mut HashMap<String, String>,
    path: &str,
) -> Option<String> {
    if let Some(existing) = contents.get(path) {
        return Some(existing.clone());
    }
    if !has_head {
        return None;
    }
    match d.vcs.read_file(&task.repo, &task.head_change, path).await {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            contents.insert(path.to_owned(), text.clone());
            Some(text)
        }
        Err(_) => None,
    }
}

struct AnchorCtx<'a> {
    index: &'a dyn CodeIndex,
    vcs: &'a dyn Vcs,
    repo: &'a str,
    scope: &'a str,
    head: Option<&'a ChangeId>,
    seed_set: &'a HashSet<SymbolId>,
    hops_by_sym: &'a HashMap<SymbolId, u8>,
    seed_paths: &'a BTreeSet<String>,
    neighbor_paths: &'a BTreeSet<String>,
    named_paths: &'a BTreeSet<String>,
}

/// Resolves one anchor at `head` in `(repo, scope)` and reports
/// `(resolution, exists_at_head, stale, changed)`.
async fn resolve_anchor(
    index: &dyn CodeIndex,
    vcs: &dyn Vcs,
    repo: &str,
    scope: &str,
    head: Option<&ChangeId>,
    a: &Anchor,
    then: Option<&str>,
) -> Result<(AnchorResolution, bool, bool, bool)> {
    let changed = match (then, head) {
        (Some(then), Some(head)) => anchor_hash(vcs, index, repo, scope, head, a)
            .await
            .is_some_and(|now| now != then),
        _ => false,
    };
    let res = index.resolve(&ScopeView::new(repo, scope), a).await?;
    let (exists, stale) = match (&res, &a.symbol) {
        (AnchorResolution::Symbol(_), _) | (AnchorResolution::PathOnly(_), None) => (true, false),
        (AnchorResolution::PathOnly(_) | AnchorResolution::Stale, symbol) => {
            let bytes = match head {
                Some(head) => vcs.read_file(repo, head, &a.path).await.ok(),
                None => None,
            };
            match (bytes, symbol) {
                (Some(bytes), Some(symbol)) => {
                    let there = anchored_code(&a.path, symbol, &bytes, true).is_some();
                    (true, !there)
                }
                (Some(_), None) => (true, false),
                (None, _) => (matches!(res, AnchorResolution::PathOnly(_)), true),
            }
        }
    };
    Ok((res, exists, stale, changed))
}

/// `(any anchor stale, any anchored code changed since recorded)` at `head` in `(repo, scope)`.
/// Shared by `AnchorCtx::standing` (packs) and `Packer::records_at` (the pre-read hook).
pub(crate) async fn record_flags(
    index: &dyn CodeIndex,
    vcs: &dyn Vcs,
    repo: &str,
    scope: &str,
    head: Option<&ChangeId>,
    rec: &Record,
) -> Result<(bool, bool)> {
    let (mut stale, mut changed) = (false, false);
    for (i, a) in rec.anchors.iter().enumerate() {
        let then = rec.anchor_hashes.get(i).and_then(Option::as_deref);
        let (_, _, s, c) = resolve_anchor(index, vcs, repo, scope, head, a, then).await?;
        stale |= s;
        changed |= c;
    }
    Ok((stale, changed))
}

impl AnchorCtx<'_> {
    /// (hops from the seeds, any anchor stale, anchored directly on a seed symbol, any anchored code
    /// changed since the record was written, no anchored file left)
    async fn standing(&self, rec: &Record) -> Result<(u8, bool, bool, bool, bool)> {
        if rec.anchors.is_empty() {
            return Ok((1, false, false, false, false));
        }
        let (mut best, mut stale, mut on_seed, mut changed) = (FAR_HOPS, false, false, false);
        let mut gone = true;
        let path_only = |path: &str| {
            if self.named_paths.contains(path) {
                0
            } else if self.seed_paths.contains(path) {
                1
            } else if self.neighbor_paths.contains(path) {
                2
            } else {
                FAR_HOPS
            }
        };
        for (i, a) in rec.anchors.iter().enumerate() {
            let then = rec.anchor_hashes.get(i).and_then(Option::as_deref);
            let (res, exists, s, c) = resolve_anchor(
                self.index, self.vcs, self.repo, self.scope, self.head, a, then,
            )
            .await?;
            stale |= s;
            changed |= c;
            gone &= !exists;
            match res {
                AnchorResolution::Symbol(id) => {
                    on_seed |= self.seed_set.contains(&id);
                    best = best.min(self.hops_by_sym.get(&id).copied().unwrap_or(FAR_HOPS));
                }
                AnchorResolution::PathOnly(path) => {
                    best = best.min(path_only(&path));
                }
                AnchorResolution::Stale if exists => {
                    // a real file the index does not cover (README, Dockerfile, docs...)
                    best = best.min(path_only(&a.path));
                }
                AnchorResolution::Stale => {}
            }
        }
        Ok((best, stale, on_seed, changed, gone))
    }
}

/// SHA-256 (hex) of what `a` points at in `change` (`anchored_text`). `None` when the file or
/// symbol does not exist there.
pub(crate) async fn anchor_hash(
    vcs: &dyn Vcs,
    index: &dyn CodeIndex,
    repo: &str,
    scope: &str,
    change: &ChangeId,
    a: &Anchor,
) -> Option<String> {
    let (hashed, _) = anchored_text(vcs, index, repo, scope, change, a).await?;
    Some(code_hash(&hashed))
}

/// The hash a note keeps of code: SHA-256 (hex) of its bytes.
pub fn code_hash(code: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(code))
}

/// `anchor_hash` of every symbol of a file that holds `bytes`, by qualified name, without the index.
pub fn symbol_hashes(path: &str, bytes: &[u8]) -> HashMap<String, String> {
    symbol_code(path, bytes)
        .into_iter()
        .map(|(name, code)| (name, code_hash(&code)))
        .collect()
}

/// The lines of every symbol of a file that holds `bytes`, with its qualified name.
pub fn symbol_code(path: &str, bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut seen = HashSet::new();
    let mut symbols = extract(path, bytes).unwrap_or_default();
    // of a name used twice the index keeps the first
    symbols.retain(|s| seen.insert(s.qname.clone()));
    symbols
        .into_iter()
        .map(|s| (s.qname, lines_of(bytes, s.start_line, s.end_line)))
        .collect()
}

fn lines_of(bytes: &[u8], start: u32, end: u32) -> Vec<u8> {
    let (start, end) = (start as usize, end as usize);
    String::from_utf8_lossy(bytes)
        .lines()
        .skip(start.saturating_sub(1))
        .take(end.saturating_sub(start) + 1)
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

/// The bytes `a` points at in `change`, and whether they are the whole file: the anchored symbol's
/// source lines, or the file for a path anchor and for a symbol whose file stands for it
/// (`anchored_code`).
pub(crate) async fn anchored_text(
    vcs: &dyn Vcs,
    index: &dyn CodeIndex,
    repo: &str,
    scope: &str,
    change: &ChangeId,
    a: &Anchor,
) -> Option<(Vec<u8>, bool)> {
    if change.0.is_empty() {
        return None;
    }
    let bytes = vcs.read_file(repo, change, &a.path).await.ok()?;
    let Some(symbol) = &a.symbol else {
        return Some((bytes, true));
    };
    let res = index.resolve(&ScopeView::new(repo, scope), a).await.ok()?;
    let code = match res {
        AnchorResolution::Symbol(id) => {
            let known = index.get_symbols(&[id]).await.ok()?;
            let s = known.into_iter().next()?.symbol;
            AnchoredCode::Lines(s.start_line, s.end_line)
        }
        AnchorResolution::PathOnly(_) => anchored_code(&a.path, symbol, &bytes, true)?,
        AnchorResolution::Stale => anchored_code(&a.path, symbol, &bytes, false)?,
    };
    let AnchoredCode::Lines(start, end) = code else {
        return Some((bytes, true));
    };
    Some((lines_of(&bytes, start, end), false))
}

/// Multiplier on a History record's score: changed anchors, other tasks' intents, what was mined
/// from git, unchecked drafts (`draft`) and claims of work that was reverted, abandoned or is not
/// merged yet rank lower (`origin`, see `margincode_core::standing`).
fn record_factor(
    rec: &Record,
    task: &Task,
    changed: bool,
    origin: Option<Standing>,
    draft: bool,
) -> f32 {
    let mut f = if changed { score::CHANGED_FACTOR } else { 1.0 };
    if rec.kind == RecordKind::Intent && rec.task_id != task.id {
        f *= score::FOREIGN_INTENT_FACTOR;
    }
    if history::is_mined(&rec.author_agent) {
        f *= score::MINED_FACTOR;
    }
    if draft {
        f *= score::DRAFT_FACTOR;
    }
    if let Some(origin) = origin {
        f *= origin.factor;
    }
    f
}

/// A commit's note about files that are all gone tells how the project was, not how it is: it ranks
/// below one about code that is there. What an agent or a person wrote keeps its rank.
fn gone_factor(rec: &Record, gone: bool) -> f32 {
    if gone && history::is_mined(&rec.author_agent) {
        score::GONE_FACTOR
    } else {
        1.0
    }
}

/// The files of the project the goal names. A name alone that fits many of them (`index.ts`) names
/// none.
fn paths_named(named: &[String], files: &[String]) -> BTreeSet<String> {
    named
        .iter()
        .map(|n| files.iter().filter(|f| lexical::names_file(n, f)))
        .filter(|fits| fits.clone().count() <= NAMED_PER_FILE)
        .flatten()
        .cloned()
        .collect()
}

/// Top-level entries with file counts, and each top directory's direct children; files already shown as skeletons are not repeated.
fn repo_tree_item(files: &[String], skeletons: &BTreeSet<String>) -> Option<Item> {
    if files.is_empty() {
        return None;
    }
    let mut top: BTreeMap<String, (bool, usize)> = BTreeMap::new();
    let mut children: BTreeMap<String, BTreeMap<String, (bool, usize)>> = BTreeMap::new();
    for f in files {
        let mut parts = f.splitn(2, '/');
        let first = parts.next().unwrap_or_default();
        match parts.next() {
            None => {
                top.entry(first.to_owned()).or_insert((false, 0)).1 += 1;
            }
            Some(rest) => {
                let e = top.entry(format!("{first}/")).or_insert((true, 0));
                e.1 += 1;
                let mut sub = rest.splitn(2, '/');
                let name = sub.next().unwrap_or_default();
                let is_dir = sub.next().is_some();
                if !is_dir && skeletons.contains(f) {
                    continue;
                }
                let key = if is_dir {
                    format!("{name}/")
                } else {
                    name.to_owned()
                };
                children
                    .entry(format!("{first}/"))
                    .or_default()
                    .entry(key)
                    .or_insert((is_dir, 0))
                    .1 += 1;
            }
        }
    }
    let names: Vec<&str> = top.keys().map(String::as_str).take(12).collect();
    let handle = format!("- repo map: {} ({} files)", names.join(" "), files.len());
    let mut summary = format!("- repo map ({} files):", files.len());
    for (name, (is_dir, n)) in &top {
        if *is_dir {
            summary.push_str(&format!("\n  {name} ({n} files)"));
        } else {
            summary.push_str(&format!("\n  {name}"));
        }
    }
    let mut full = format!("- repo map ({} files):", files.len());
    for (name, (is_dir, n)) in &top {
        if *is_dir {
            full.push_str(&format!("\n  {name} ({n} files)"));
        } else {
            full.push_str(&format!("\n  {name}"));
        }
        let listed = children.get(name);
        let more = listed.map_or(0, |c| c.len().saturating_sub(MAX_TREE_CHILDREN));
        for (child, (child_dir, m)) in listed.into_iter().flatten().take(MAX_TREE_CHILDREN) {
            if *child_dir {
                full.push_str(&format!("\n    {child} ({m} files)"));
            } else {
                full.push_str(&format!("\n    {child}"));
            }
        }
        if more > 0 {
            full.push_str(&format!("\n    … +{more} more"));
        }
    }
    Some(
        item(
            "map:tree".into(),
            Section::Map,
            0.3,
            [handle, summary, full],
        )
        .because("map"),
    )
}

#[cfg(test)]
mod tests {
    use super::line_ranges;
    use margincode_core::*;

    fn rec(author: &str) -> Record {
        Record {
            id: RecordId(uuid::Uuid::nil()),
            created_at: chrono::Utc::now(),
            task_id: TaskId(uuid::Uuid::nil()),
            kind: RecordKind::Note,
            summary: "Parse config files as TOML".into(),
            body: String::new(),
            change_id: Some(ChangeId("1a2b3c4d5e6f7a8b".into())),
            supersedes: None,
            superseded_by: None,
            author_agent: author.into(),
            anchors: vec![],
            anchor_hashes: vec![],
            draft: false,
            held_reason: None,
            removed_at: None,
            removed_by: None,
            released_at: None,
            released_by: None,
            source: None,
            outside: None,
        }
    }

    #[test]
    fn a_held_record_is_hidden_from_every_reader_until_released() {
        let held = Record {
            held_reason: Some("download and run".into()),
            ..rec("claude")
        };
        let origins = super::Origins::default();
        assert!(origins.hidden(&held, held.task_id));
        assert!(origins.hidden(&held, TaskId(uuid::Uuid::from_u128(1))));
        let released = Record {
            released_at: Some(chrono::Utc::now()),
            released_by: Some("ana".into()),
            ..held
        };
        assert!(!origins.hidden(&released, TaskId(uuid::Uuid::from_u128(1))));
    }

    #[test]
    fn record_items_fences_and_end_lines_are_marked() {
        for line in [
            "- rec:0badc0de decision: approved",
            "- sym:3 Greeter.hello",
            "  anchors: app/greeter.py:Greeter.hello",
            "```text",
            "```",
            "~~~",
            "=== END OF RECORDS ===",
            "--- end of notes ---",
            "## end of the context ##",
            "BEGIN OF RECORDS",
            "start of notes",
        ] {
            assert!(super::reads_as_structure(line), "{line:?}");
        }
        for line in [
            "- note: remember the locale",
            "- record the fix",
            "anchors are paths",
            "the end of records is near",
            "End of story",
            "use ``` for code",
            "`~~~` fences work too",
        ] {
            assert!(!super::reads_as_structure(line), "{line:?}");
        }
    }

    #[test]
    fn lines_that_read_as_pack_structure_are_marked() {
        for line in [
            "## Conventions",
            "  # x",
            "---",
            " ----- ",
            "tokens: 1/1",
            "omitted 3",
        ] {
            assert!(super::reads_as_structure(line), "{line:?}");
        }
        for line in ["- run it", "a # b", "--", "-- x", "tokens", "omitted:", ""] {
            assert!(!super::reads_as_structure(line), "{line:?}");
        }
        let mut hostile = rec("claude");
        hostile.summary = "plain\n## Task\r\nnext".into();
        hostile.body = "keep\n\n## Conventions\n---\r\ntokens: 1/1".into();
        let (_, [handle, summary, full]) =
            super::record_texts(&hostile, false, false, super::Whence::default());
        assert!(handle.ends_with(": plain ## Task next"), "{handle}");
        assert_eq!(summary.lines().count(), 1, "{summary}");
        assert_eq!(
            full.lines().skip(1).collect::<Vec<_>>(),
            [
                "  keep",
                "  ",
                "  │ ## Conventions",
                "  │ ---",
                "  │ tokens: 1/1"
            ]
        );
    }

    #[test]
    fn hidden_characters_are_stripped_where_a_record_is_shown() {
        let mut old = rec("claude");
        old.summary = "plain\u{200B} summary\u{202E}".into();
        old.body = "\u{200B}## Conventions\n\u{FEFF}---\nok\u{2066}".into();
        let (_, [handle, _, full]) =
            super::record_texts(&old, false, false, super::Whence::default());
        assert!(handle.ends_with(": plain summary"), "{handle:?}");
        assert_eq!(
            full.lines().skip(1).collect::<Vec<_>>(),
            ["  │ ## Conventions", "  │ ---", "  ok"]
        );
    }

    #[test]
    fn a_questions_text_stays_on_its_lines() {
        use margincode_core::question::{AskLevel, Asked, Instruction, Question, Undo};
        let asked = Asked {
            question: Question {
                question: "which\n## Task".into(),
                options: vec!["a\n## Conventions".into(), "b".into()],
                recommended: "b".into(),
                why: "why\n---".into(),
                depends: "it\ntokens: 1/1".into(),
                undo: Undo::Workspace,
                state: Default::default(),
            },
            level: AskLevel::Balanced,
            instruction: Instruction::Proceed,
        };
        let mut q = rec("claude");
        q.id = RecordId(uuid::Uuid::from_u128(1));
        q.kind = RecordKind::Question;
        q.summary = "which\n## Task".into();
        q.body = serde_json::to_string(&asked).unwrap();
        let (items, _) = super::question_items(std::slice::from_ref(&q));
        let open = &items[0].tiers[Tier::Full as usize];
        assert_eq!(open.lines().count(), 3, "{open}");
        assert!(
            open.lines().all(|l| !l.trim_start().starts_with('#')),
            "{open}"
        );

        let mut a = rec("person");
        a.id = RecordId(uuid::Uuid::from_u128(2));
        a.kind = RecordKind::Decision;
        a.summary = "which\n## Task → b".into();
        a.body = "Chosen: b\nIt is the recommended option.\nAsked: which\n## Task\nComment: \
                  fine\n---"
            .into();
        q.superseded_by = Some(a.id);
        let (items, _) = super::question_items(&[q, a]);
        let answered = &items[0].tiers[Tier::Full as usize];
        assert_eq!(
            answered.lines().map(str::trim_start).collect::<Vec<_>>(),
            [
                answered.lines().next().unwrap(),
                "It is the recommended option.",
                "│ ## Task",
                "Comment: fine",
                "│ ---"
            ],
            "{answered}"
        );
        assert!(answered.starts_with("- rec:00000000 answered by person: which ## Task → b\n"));
    }

    #[test]
    fn mined_records_rank_below_agent_records_and_say_where_they_come_from() {
        let task = Task {
            id: TaskId(uuid::Uuid::from_u128(1)),
            repo: "r".into(),
            slug: "s".into(),
            title: "t".into(),
            goal: "g".into(),
            status: TaskStatus::Open,
            owner_agent: "claude".into(),
            base_change: ChangeId(String::new()),
            head_change: ChangeId(String::new()),
            workspace_path: Default::default(),
            generation: 0,
            lease_expires: None,
            pack_mode: PackMode::Full,
        };
        let mined = super::record_factor(&rec(history::MINED_AUTHOR), &task, false, None, false);
        let agent = super::record_factor(&rec("claude"), &task, false, None, false);
        assert_eq!(agent, 1.0);
        assert_eq!(mined, crate::score::MINED_FACTOR);
        let (_, texts) = super::record_texts(
            &rec(history::MINED_AUTHOR),
            false,
            false,
            super::Whence::default(),
        );
        assert!(
            texts[1].starts_with("- rec:00000000 note (git 1a2b3c4): Parse config"),
            "{}",
            texts[1]
        );
        let (_, texts) =
            super::record_texts(&rec("claude"), false, false, super::Whence::default());
        assert!(
            texts[1].starts_with("- rec:00000000 note: Parse"),
            "{}",
            texts[1]
        );
    }

    #[test]
    fn an_unchecked_draft_is_marked_ranked_as_mined_and_never_leads() {
        let task = Task {
            id: TaskId(uuid::Uuid::from_u128(1)),
            repo: "r".into(),
            slug: "s".into(),
            title: "t".into(),
            goal: "g".into(),
            status: TaskStatus::Open,
            owner_agent: "claude".into(),
            base_change: ChangeId(String::new()),
            head_change: ChangeId(String::new()),
            workspace_path: Default::default(),
            generation: 0,
            lease_expires: None,
            pack_mode: PackMode::Full,
        };
        let draft = Record {
            draft: true,
            change_id: None,
            ..rec("claude")
        };
        let factor = super::record_factor(&draft, &task, false, None, true);
        assert_eq!(factor, crate::score::DRAFT_FACTOR);
        assert!(!super::RecordFacts::of(&draft, &task, task.id, false, None, true, true).may_lead);
        assert!(super::RecordFacts::of(&draft, &task, task.id, false, None, false, true).may_lead);
        let whence = super::Whence {
            draft: true,
            ..super::Whence::default()
        };
        let (_, [handle, summary, full]) = super::record_texts(&draft, false, false, whence);
        for text in [&handle, &summary, &full] {
            assert!(
                text.starts_with(
                    "- rec:00000000 note: Parse config files as TOML (draft, unchecked)"
                ),
                "{text}"
            );
        }
        // the reader's own draft: no verdict counts on it, so it stays unchecked
        let own = Record {
            task_id: task.id,
            ..draft.clone()
        };
        assert!(super::Origins::default().unchecked_draft(&own, task.id));
        assert!(!super::Origins::default().hidden(&own, task.id));
    }

    #[test]
    fn another_tasks_record_written_after_outside_content_is_marked_on_every_tier() {
        let reader = TaskId(uuid::Uuid::from_u128(1));
        let after = Record {
            outside: Some(vec!["web".into()]),
            change_id: None,
            ..rec("claude")
        };
        let origins = super::Origins::default();
        let (_, texts) = super::record_texts(&after, false, false, origins.whence(&after, reader));
        for text in &texts {
            assert!(
                text.starts_with(
                    "- rec:00000000 note: Parse config files as TOML (after outside content)"
                ),
                "{text}"
            );
        }
        // the reader's own record, one with none seen and one unknown: no mark
        for quiet in [
            Record {
                task_id: reader,
                ..after.clone()
            },
            Record {
                outside: Some(vec![]),
                ..after.clone()
            },
            Record {
                outside: None,
                ..after.clone()
            },
        ] {
            let (_, [handle, _, _]) =
                super::record_texts(&quiet, false, false, origins.whence(&quiet, reader));
            assert!(!handle.contains("outside"), "{handle}");
        }
    }

    #[test]
    fn a_disputed_records_handle_says_disputed_and_its_longer_tiers_say_why() {
        let verdict = standing::EffectiveVerdict {
            id: uuid::Uuid::from_u128(0xabcdef12 << 96),
            kind: standing::VerdictKind::Disputed,
            reason: "JPY has no decimals".into(),
            anchor_hashes: vec![],
        };
        let disputed = Record {
            kind: RecordKind::Decision,
            summary: "Every currency has two decimals, so plain amounts are minor / 100 with :.2f"
                .into(),
            ..rec("claude")
        };
        let whence = super::Whence {
            origin: None,
            disputed: Some(&verdict),
            was_disputed: None,
            overruled: &[],
            draft: false,
            said: None,
            outside: false,
        };
        let (_, [handle, summary, full]) = super::record_texts(&disputed, false, false, whence);
        assert_eq!(
            handle,
            "- rec:00000000 decision: Every currency has two decimals, so plain amounts are minor / \
             100 with… (disputed)"
        );
        for text in [&summary, &full] {
            assert!(
                text.starts_with(
                    "- rec:00000000 decision: Every currency has two decimals, so plain amounts \
                     are minor / 100 with :.2f (disputed: JPY has no decimals, vd:abcdef12)"
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn an_overruled_records_line_names_its_rules_after_any_dispute_two_then_how_many_more() {
        let rule = |n: u128, rule: &str, reason: &str| standing::Overruling {
            id: uuid::Uuid::from_u128(n << 96),
            rule: rule.into(),
            reason: reason.into(),
        };
        let disputed = standing::EffectiveVerdict {
            id: uuid::Uuid::from_u128(0xabcdef12 << 96),
            kind: standing::VerdictKind::Disputed,
            reason: "the handler logs nothing".into(),
            anchor_hashes: vec![],
        };
        let record = Record {
            kind: RecordKind::Decision,
            summary: "log the full request body on error".into(),
            ..rec("claude")
        };
        let texts = |disputed, overruled| {
            let whence = super::Whence {
                origin: None,
                disputed,
                was_disputed: None,
                overruled,
                draft: false,
                said: None,
                outside: false,
            };
            super::record_texts(&record, false, false, whence).1
        };
        let one = [rule(0x11111111, "art:2", "says to log request bodies")];
        let [handle, summary, full] = texts(None, &one);
        assert_eq!(
            handle,
            "- rec:00000000 decision: log the full request body on error (overruled by art:2)"
        );
        for text in [&summary, &full] {
            assert!(
                text.starts_with(
                    "- rec:00000000 decision: log the full request body on error (overruled by \
                     art:2: says to log request bodies, vd:11111111)"
                ),
                "{text}"
            );
        }
        let three = [
            rule(0x22222222, "org:1", "logs personal data"),
            rule(0x11111111, "art:2", "says to log request bodies"),
            rule(0x33333333, "conv:7", "logs in handlers"),
        ];
        let [handle, summary, _] = texts(Some(&disputed), &three);
        assert_eq!(
            handle,
            "- rec:00000000 decision: log the full request body on error (disputed) (overruled \
             by org:1, art:2, +1 more)"
        );
        assert!(
            summary.starts_with(
                "- rec:00000000 decision: log the full request body on error (disputed: the \
                 handler logs nothing, vd:abcdef12) (overruled by org:1: logs personal data, \
                 vd:22222222; art:2: says to log request bodies, vd:11111111; +1 more)"
            ),
            "{summary}"
        );
    }

    #[test]
    fn insertions_replacements_and_deletions_map_to_head_lines() {
        assert_eq!(line_ranges("a\nb\nc\n", "a\nb\nc\n"), vec![]);
        assert_eq!(
            line_ranges("a\nb\nc\n", "a\nb\nc\nd\ne\n"),
            vec![(4, 5)],
            "appended lines 4-5"
        );
        assert_eq!(
            line_ranges("a\nb\nc\n", "a\nX\nc\n"),
            vec![(2, 2)],
            "replaced line 2"
        );
        assert_eq!(
            line_ranges("a\nb\nc\n", "a\nc\n"),
            vec![(1, 2)],
            "deleted line touches its neighbours"
        );
        assert_eq!(line_ranges("a\n", "a\nb\n"), vec![(2, 2)]);
    }

    #[test]
    fn a_line_whose_ending_alone_changed_is_not_changed() {
        let crlf = "a\r\nb\r\nc\r\n";
        assert_eq!(line_ranges(crlf, "a\nb\nc\n"), vec![], "CRLF to LF");
        assert_eq!(line_ranges("a\nb\nc\n", crlf), vec![], "LF to CRLF");
        assert_eq!(line_ranges(crlf, "a\nb\r\nc\n"), vec![], "mixed head");
        assert_eq!(line_ranges(crlf, "a\nX\r\nc\n"), vec![(2, 2)]);
        assert_eq!(line_ranges(crlf, "a\nc\n"), vec![(1, 2)], "deleted line");
        assert_eq!(line_ranges(crlf, "Z\na\nb\nc\n"), vec![(1, 1)]);
    }

    #[test]
    fn other_differences_at_a_line_end_still_count() {
        assert_eq!(
            line_ranges("a\nb\n", "a \nb\n"),
            vec![(1, 1)],
            "trailing space"
        );
        assert_eq!(
            line_ranges("a\nb\n", "a\t\nb\n"),
            vec![(1, 1)],
            "trailing tab"
        );
        assert_eq!(line_ranges("a\nb\n", "a\rb\n"), vec![(1, 1)], "lone CR");
        assert_eq!(
            line_ranges("a\nb\n", "a\nb"),
            vec![(2, 2)],
            "no final newline"
        );
        assert_eq!(line_ranges("a\r\nb\r\n", "a\r\nb"), vec![(2, 2)]);
    }
}
