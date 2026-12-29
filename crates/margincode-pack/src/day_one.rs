//! What leads the pack of a session with no task while a project's agents have written almost
//! nothing: from what its import brought, the commits that undid another or say why, and the rule
//! files' notes. A commit's title alone is what `git log` shows, so it is no part of that pack at
//! all, lead or not (`keep_telling`).

use std::collections::{HashMap, HashSet};

use margincode_core::{Record, RecordId, history, rulefile};

/// Lines for commits, the undone ones among them, and for rule files' notes.
const COMMITS: usize = 4;
const UNDONE: usize = 2;
const RULES: usize = 2;
const MAX_CHARS: usize = 200;

pub(crate) struct Lead {
    /// 0 leads.
    pub rank: usize,
    /// Goes on the record's first line, after its summary.
    pub says: String,
}

/// `X` of `Revert "X"` or `Reapply "X"`.
fn quoted<'a>(subject: &'a str, verb: &str) -> Option<&'a str> {
    let rest = subject.strip_prefix(verb)?.strip_prefix(" \"")?;
    rest.strip_suffix('"')
}

/// Of the commits' notes in `records`, keeps those that undid another commit or say why and are
/// about a file that is still one of the project's `files` (empty when they are not known).
pub(crate) fn keep_telling(records: &mut Vec<Record>, files: &[String]) {
    let mined = |r: &Record| history::is_mined(&r.author_agent);
    // what came back is neither a dead end nor news
    let back: HashSet<String> = records
        .iter()
        .filter(|r| mined(r))
        .filter_map(|r| {
            quoted(&r.summary, "Reapply")
                .or_else(|| quoted(quoted(&r.summary, "Revert")?, "Revert"))
        })
        .map(str::to_owned)
        .collect();
    let undid = |r: &Record| {
        history::undoes(&r.summary)
            && quoted(&r.summary, "Revert").is_none_or(|x| !back.contains(x) && !history::undoes(x))
    };
    let files: HashSet<&str> = files.iter().map(String::as_str).collect();
    let there = |r: &Record| {
        files.is_empty()
            || r.anchors.is_empty()
            || r.anchors.iter().any(|a| files.contains(a.path.as_str()))
    };
    records.retain(|r| !mined(r) || (there(r) && (undid(r) || tells_why(r))));
}

fn tells_why(r: &Record) -> bool {
    !history::undoes(&r.summary) && history::reason(&r.body).is_some()
}

/// `imported` is newest first (`IntentStore::imported_records`), without what `keep_telling` leaves
/// out.
pub(crate) fn leads(imported: &[Record]) -> HashMap<RecordId, Lead> {
    let (mined, rest): (Vec<&Record>, Vec<&Record>) = imported
        .iter()
        .partition(|r| history::is_mined(&r.author_agent));
    let (undone, others): (Vec<&Record>, Vec<&Record>) =
        mined.into_iter().partition(|r| history::undoes(&r.summary));
    let undone = undone
        .into_iter()
        .map(|r| (r, why(&r.body).unwrap_or_default()))
        .take(UNDONE);
    let reasoned = others.into_iter().filter_map(|r| Some((r, why(&r.body)?)));
    let rules = rest
        .into_iter()
        .filter(|r| r.author_agent == rulefile::AUTHOR)
        .filter_map(|r| {
            let first = r.body.trim_start().split("\n\n").next()?;
            let first = first.split_whitespace().collect::<Vec<_>>().join(" ");
            let first = first.trim_start_matches(['-', '*', ' ']);
            Some((r, format!(": {}", history::clip_chars(first, MAX_CHARS))))
        })
        .take(RULES);
    undone
        .chain(reasoned)
        .take(COMMITS)
        .chain(rules)
        .enumerate()
        .map(|(rank, (r, says))| (r.id, Lead { rank, says }))
        .collect()
}

fn why(body: &str) -> Option<String> {
    let why = history::reason(body)?;
    Some(format!(". Why: {}", history::clip_chars(&why, MAX_CHARS)))
}
