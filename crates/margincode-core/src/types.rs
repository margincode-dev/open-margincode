use std::borrow::Cow;
use std::path::PathBuf;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AvError, Result};

pub const MAX_SUMMARY_CHARS: usize = 200;

/// A summary over `MAX_SUMMARY_CHARS` as a headline that fits, and a body that starts with the
/// whole summary, then a blank line and `body` when there is one. `None` when the summary fits.
/// The headline ends at the last sentence end in the second half of the limit, else at the last
/// word with `…`, else (no whitespace) after `MAX_SUMMARY_CHARS - 1` characters with `…`.
/// It measures the summary as it will be stored: `<private>` spans stripped (`private::strip`).
/// `None` too for a summary that was all private, so the daemon refuses it (`private::required`)
/// instead of storing a headline of markers.
pub fn fit_summary(summary: &str, body: &str) -> Option<(String, String)> {
    let stripped = crate::private::strip(summary);
    if matches!(stripped, Cow::Owned(_)) && crate::private::only_private(&stripped) {
        return None;
    }
    let summary = &*stripped;
    let chars: Vec<char> = summary.chars().collect();
    if chars.len() <= MAX_SUMMARY_CHARS {
        return None;
    }
    let sentence_end = (MAX_SUMMARY_CHARS / 2..MAX_SUMMARY_CHARS)
        .rev()
        .find(|&i| matches!(chars[i], '.' | '!' | '?') && chars[i + 1].is_whitespace());
    let headline = match sentence_end {
        Some(i) => chars[..=i].iter().collect(),
        None => {
            let keep = MAX_SUMMARY_CHARS - 1;
            let word: String = (1..=keep)
                .rev()
                .find(|&i| chars[i].is_whitespace())
                .map(|i| chars[..i].iter().collect::<String>().trim_end().to_owned())
                .unwrap_or_default();
            let cut = if word.is_empty() {
                chars[..keep].iter().collect()
            } else {
                word
            };
            cut + "…"
        }
    };
    let body = if body.trim().is_empty() {
        summary.to_owned()
    } else {
        format!("{summary}\n\n{body}")
    };
    Some((headline, body))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TaskId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SymbolId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChangeId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConventionId(pub i64);

impl std::fmt::Display for TaskId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::fmt::Display for RecordId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

macro_rules! str_enum {
    ($name:ident { $($variant:ident => $s:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn as_str(&self) -> &'static str {
                match self { $(Self::$variant => $s),+ }
            }
        }

        impl FromStr for $name {
            type Err = AvError;
            fn from_str(s: &str) -> Result<Self> {
                match s {
                    $($s => Ok(Self::$variant),)+
                    other => Err(AvError::Invalid(format!(
                        "unknown {}: {other}", stringify!($name)
                    ))),
                }
            }
        }
    };
}
pub(crate) use str_enum;

str_enum!(TaskStatus {
    Open => "open",
    HandedOff => "handed_off",
    InReview => "in_review",
    Conflicted => "conflicted",
    Merged => "merged",
    Abandoned => "abandoned",
});

str_enum!(RecordKind {
    Intent => "intent",
    Decision => "decision",
    Attempt => "attempt",
    Note => "note",
    Handoff => "handoff",
    Review => "review",
    Validation => "validation",
    Question => "question",
});

/// Why a record of kind `by`, of another task (`own_task` false) or of the same one, must not
/// supersede a record of kind `old`; `None` when it may. The one rule for the daemon, the store
/// and the packer (which asks with `by` a note: could any record of another task correct this).
///
/// Superseding hides a record from every pack, hook and search, so no agent may hide a review
/// finding or a validation (a failed check stays visible), and only a task itself restates its
/// `intent` or its `handoff` state, with a record of the same kind (a note in its place would
/// leave the task without the intent a pack leads with, or without the state a claim reads).
/// What corrects a decision, an attempt or a note is one of those three: packs and the pre-read
/// hook show them where the old record was, and would not show an intent, a handoff or a
/// validation there, so the claim would vanish instead of being corrected. A `question` is closed
/// only in its own task: a decision is its answer, a note withdraws it.
pub fn supersede_refusal(old: RecordKind, by: RecordKind, own_task: bool) -> Option<&'static str> {
    use RecordKind::*;
    match (old, by) {
        (Review | Validation, _) => Some("reviews and validations cannot be superseded"),
        (Intent | Handoff, _) if !own_task => {
            Some("only its own task can supersede a task's intent or handoff")
        }
        (Intent, Intent) | (Handoff, Handoff) => None,
        (Intent, _) => Some("a task restates its intent with an intent record only"),
        (Handoff, _) => Some("a task restates its handoff with a handoff record only"),
        (Decision | Attempt | Note, Decision | Attempt | Note) => None,
        (Decision | Attempt | Note, _) => {
            Some("only a decision, attempt or note corrects a decision, attempt or note")
        }
        (Question, _) if !own_task => Some("only its own task answers or withdraws a question"),
        (Question, Decision | Note) => None,
        (Question, _) => {
            Some("a question is answered with a decision or withdrawn with a note, nothing else")
        }
    }
}

/// ` (superseded by <handle>)` from a why row's `superseded_by_latest` (the newest record of the
/// chain), or nothing when the record is live.
pub fn superseded_mark_from_json(rec: &serde_json::Value) -> String {
    rec["superseded_by_latest"]
        .as_str()
        .map(|h| format!(" (superseded by {h})"))
        .unwrap_or_default()
}

str_enum!(Verdict {
    Approve => "approve",
    RequestChanges => "request_changes",
});

str_enum!(Tier {
    Handle => "handle",
    Summary => "summary",
    Full => "full",
});

str_enum!(SemanticKind {
    Record => "record",
    Convention => "convention",
    CodeChunk => "code_chunk",
});

str_enum!(OutboxOp {
    Upsert => "upsert",
    Delete => "delete",
    Supersede => "supersede",
});

impl PartialOrd for Tier {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Tier {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (*self as u8).cmp(&(*other as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentFamily {
    Claude,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Anchor {
    pub path: String,
    pub symbol: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub repo: String,
    pub slug: String,
    pub title: String,
    pub goal: String,
    pub status: TaskStatus,
    pub owner_agent: String,
    pub base_change: ChangeId,
    pub head_change: ChangeId,
    pub workspace_path: PathBuf,
    /// Incremented by every claim; writes that carry an older generation are refused.
    pub generation: i64,
    /// While in the future, only the owner works on an open task; after it, another agent may
    /// claim it. Renewed by the owner's fenced writes.
    pub lease_expires: Option<DateTime<Utc>>,
    #[serde(default)]
    pub pack_mode: PackMode,
}

/// `TaskOnly` packs keep just the Task section: the av engine and workflow without the context
/// compiler (the benchmark's `av_no_packs` arm).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackMode {
    #[default]
    Full,
    TaskOnly,
}

impl PackMode {
    pub fn as_str(self) -> &'static str {
        match self {
            PackMode::Full => "full",
            PackMode::TaskOnly => "task_only",
        }
    }
}

/// A row of the `repos` table. `git_source` is `None` for a repo imported before the table existed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoEntry {
    pub name: String,
    pub git_source: Option<String>,
    pub added_at: chrono::DateTime<chrono::Utc>,
}

/// `base_change` / `workspace_path` are empty until `IntentStore::set_workspace`:
/// the workspace needs the slug the store generates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTask {
    pub repo: String,
    pub title: String,
    pub goal: String,
    pub owner_agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewRecord {
    pub task_id: TaskId,
    pub kind: RecordKind,
    pub summary: String,
    pub body: String,
    pub change_id: Option<ChangeId>,
    pub supersedes: Option<RecordId>,
    pub author_agent: String,
    pub anchors: Vec<Anchor>,
    /// Written by av from the agent's own closing words, not by the agent (the Stop hook):
    /// unchecked until a verdict confirms it. Always a `note`; it explains nothing.
    #[serde(default)]
    pub draft: bool,
    /// How the write reached the daemon (`provenance::Source`); `None` when it cannot tell.
    #[serde(default)]
    pub source: Option<String>,
    /// The kinds of outside content (`provenance::OUTSIDE_KINDS`) the writing session had read
    /// by then: empty when none was reported, `None` when unknown.
    #[serde(default)]
    pub outside: Option<Vec<String>>,
}

impl NewRecord {
    pub fn validate(&self) -> Result<()> {
        let n = self.summary.chars().count();
        if n > MAX_SUMMARY_CHARS {
            return Err(AvError::SummaryTooLong(n));
        }
        check_draft(self.draft, self.kind, self.supersedes.is_some())
    }

    /// The record as it is stored: hidden characters removed from its summary and body
    /// (`hidden::strip`), then each `<private>` span replaced by `[private]` (`private::strip`,
    /// `private::strip_body`); `Invalid` when the summary was all private. Anchors are paths and
    /// symbols, not free text: they are kept. A validation's captured output is not authored text
    /// and keeps its `<private>` tags (`private::strip_validation_body`).
    pub fn as_stored(mut self) -> Result<Self> {
        if let Cow::Owned(s) = crate::hidden::strip(&self.summary) {
            self.summary = s;
        }
        if let Cow::Owned(b) = crate::hidden::strip(&self.body) {
            self.body = b;
        }
        if let Cow::Owned(s) = crate::private::required("this record's summary", &self.summary)? {
            self.summary = s;
        }
        let body = if self.kind == RecordKind::Validation {
            crate::private::strip_validation_body(&self.body)
        } else {
            crate::private::strip_body(&self.body)
        };
        if let Cow::Owned(b) = body {
            self.body = b;
        }
        Ok(self)
    }

    /// Why the record, as stored (`as_stored`), is held for a person (`screen::screen`). A
    /// validation's captured output is not authored text and is not screened.
    pub fn held(&self) -> Option<crate::screen::Held> {
        if self.kind == RecordKind::Validation {
            return None;
        }
        crate::screen::screen(&self.summary, &self.body)
    }

    /// A credential-shaped string in the record's free text (`secretscan::in_record`).
    pub fn secret_like(&self) -> Option<crate::secretscan::SecretKind> {
        crate::secretscan::in_record(&self.summary, &self.body, &self.anchors)
    }
}

/// A draft (`NewRecord::draft`) is a `note` and supersedes nothing: `Invalid` otherwise.
pub fn check_draft(draft: bool, kind: RecordKind, supersedes: bool) -> Result<()> {
    if draft && kind != RecordKind::Note {
        return Err(AvError::Invalid(format!(
            "a draft is a note, not a {}",
            kind.as_str()
        )));
    }
    if draft && supersedes {
        return Err(AvError::Invalid("a draft supersedes nothing".into()));
    }
    Ok(())
}

/// What the handing-off agent says about the task; stored as the JSON body of a `handoff` record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffState {
    #[serde(default)]
    pub done: String,
    #[serde(default)]
    pub remaining: String,
    #[serde(default)]
    pub broken: String,
    #[serde(default)]
    pub questions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: RecordId,
    pub created_at: DateTime<Utc>,
    pub task_id: TaskId,
    pub kind: RecordKind,
    pub summary: String,
    pub body: String,
    pub change_id: Option<ChangeId>,
    pub supersedes: Option<RecordId>,
    pub superseded_by: Option<RecordId>,
    pub author_agent: String,
    pub anchors: Vec<Anchor>,
    /// Per anchor (same order): SHA-256 of the anchored code when the record was written, if known.
    #[serde(default)]
    pub anchor_hashes: Vec<Option<String>>,
    /// See `NewRecord::draft`.
    #[serde(default)]
    pub draft: bool,
    /// Why the screen held it (`NewRecord::held`); `None` when it was not held.
    #[serde(default)]
    pub held_reason: Option<String>,
    /// When and by whom a person released a held record.
    #[serde(default)]
    pub released_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub released_by: Option<String>,
    /// When and by whom a person removed its text for good (`screen::REMOVED_TEXT` is its
    /// summary since).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_by: Option<String>,
    /// See `NewRecord::source`.
    #[serde(default)]
    pub source: Option<String>,
    /// See `NewRecord::outside`.
    #[serde(default)]
    pub outside: Option<Vec<String>>,
}

impl Record {
    /// Held for a person and not yet released, or removed by one: no other agent is shown it.
    pub fn held(&self) -> bool {
        self.removed_at.is_some() || (self.held_reason.is_some() && self.released_at.is_none())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Convention {
    pub id: ConventionId,
    pub repo: String,
    pub scope_glob: String,
    pub text: String,
    /// Hard constraint: never dropped from a pack by ranking.
    #[serde(default)]
    pub required: bool,
    /// For a required convention: a command whose exit 0 shows the change follows the rule.
    /// `av validate` runs it; approval needs it to pass at the head.
    #[serde(default)]
    pub check_command: Option<String>,
    /// Where it came from: empty when written by hand, `vd:<verdict id>` for a decision an
    /// accepted `promote` verdict promoted (its retraction removes it).
    #[serde(default)]
    pub source: String,
    /// For an article of a constitution: its number. `None` for an ordinary convention.
    #[serde(default)]
    pub article: Option<i32>,
    /// An article's title (what a pack shows); `None` for an ordinary convention.
    #[serde(default)]
    pub title: Option<String>,
}

impl Convention {
    /// A shared (organisation) article: its row has no repository.
    pub fn is_shared(&self) -> bool {
        self.repo.is_empty() && self.article.is_some()
    }

    /// What packs and messages call it: `art:N`, `org:N` or `conv:<id>`.
    pub fn handle(&self) -> String {
        match self.article {
            Some(n) => article_handle(self.repo.is_empty(), n),
            None => format!("conv:{}", self.id.0),
        }
    }
}

/// `org:N` for a shared article, `art:N` for a repository's own.
pub fn article_handle(shared: bool, number: i32) -> String {
    format!("{}:{number}", if shared { "org" } else { "art" })
}

/// The most articles in force for one repository, the shared ones included.
pub const MAX_ARTICLES: usize = 10;
/// Limits in characters: an article's title and text, an amendment's reason.
pub const MAX_ARTICLE_TITLE: usize = 60;
pub const MAX_ARTICLE_TEXT: usize = 400;
pub const MAX_AMENDMENT_REASON: usize = 200;

/// `v` trimmed; refused (`IllegalState`, HTTP 422) when empty or over `max` characters.
pub fn within_limit(what: &str, v: &str, max: usize) -> Result<String> {
    let v = v.trim();
    let n = v.chars().count();
    if n == 0 {
        return Err(AvError::IllegalState(format!("{what} must not be empty")));
    }
    if n > max {
        return Err(AvError::IllegalState(format!(
            "{what} is {n} characters; the limit is {max}"
        )));
    }
    Ok(v.to_owned())
}

/// Which constitution an amendment changes or a read returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstitutionLevel<'a> {
    /// The shared (organisation) level, which every repository's constitution starts with.
    Shared,
    /// One repository's own articles (a read also returns the shared ones, first).
    Repo(&'a str),
}

str_enum!(AmendAction {
    Add => "add",
    Amend => "amend",
    Repeal => "repeal",
});

/// One change to a constitution. A level's version is the number of amendments it has had.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Amendment {
    /// Empty for the shared level.
    pub repo: String,
    /// `art:N` or `org:N`.
    pub handle: String,
    pub version: i32,
    pub at: DateTime<Utc>,
    pub by: String,
    pub action: AmendAction,
    pub article: i32,
    /// The convention row in force after it; `None` for a repeal.
    pub convention_id: Option<ConventionId>,
    pub reason: String,
}

/// An article in force.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Article {
    /// `art:N` or `org:N`.
    pub handle: String,
    pub number: i32,
    pub shared: bool,
    pub title: String,
    pub text: String,
    /// A command whose exit 0 shows a change follows it, as a required convention's check.
    pub check: Option<String>,
    /// Its row in `conventions`: what approval's checks and `av validate` name.
    pub convention_id: ConventionId,
    pub last: Amendment,
}

/// A repository's constitution: the shared articles first, then its own, each by number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constitution {
    /// Empty when only the shared level was read.
    pub repo: String,
    /// The repository's own version (the shared level's, when only it was read).
    pub version: i32,
    pub shared_version: i32,
    pub articles: Vec<Article>,
}

/// A change to one level's articles. `Amend` keeps what it leaves `None`; a `check` of `""`
/// removes the check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ArticleChange {
    Add {
        title: String,
        text: String,
        #[serde(default)]
        check: Option<String>,
    },
    Amend {
        number: i32,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        check: Option<String>,
    },
    Repeal {
        number: i32,
    },
}

/// A convention written by hand, with its `required` flag and check in the same write.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewConvention {
    pub repo: String,
    pub scope_glob: String,
    pub text: String,
    #[serde(default)]
    pub required: bool,
    /// Only for a required convention.
    #[serde(default)]
    pub check: Option<String>,
}

/// Where a task stands with respect to trunk: the last merge (until undone) and the paths of the
/// last conflicted merge attempt.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MergeState {
    pub pre_merge: Option<ChangeId>,
    pub merge_commit: Option<ChangeId>,
    pub merged_by: Option<String>,
    pub conflicts: Vec<String>,
}

/// Result of merging a task into trunk. A conflicted merge leaves trunk untouched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum MergeOutcome {
    Merged { pre_merge: ChangeId, main: ChangeId },
    Conflicted { paths: Vec<String> },
}

/// Git backup of a repo's trunk. `remote: None` = no backup configured.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BackupState {
    pub remote: Option<String>,
    /// The remote branch main is pushed to; `None` = the trunk's own name.
    #[serde(default)]
    pub branch: Option<String>,
    pub last_pushed: Option<ChangeId>,
    /// Consecutive failed pushes since the last success.
    pub failures: u32,
    pub last_error: Option<String>,
    pub next_retry: Option<DateTime<Utc>>,
    /// Before each push, advance trunk from the remote's `main` (`Vcs::advance_trunk`).
    #[serde(default)]
    pub advance: bool,
}

/// Result of advancing trunk from a remote branch (`Vcs::advance_trunk`). Only
/// `FastForwarded` and `Rewritten` change anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Advance {
    /// The remote branch descended from trunk; trunk now points at it.
    FastForwarded { from: ChangeId, to: ChangeId },
    /// The remote branch was rewritten (an amend or a rebase, then a forced push) or put back to
    /// an older commit, and trunk held nothing the branch did not have before: trunk now points
    /// at it, and commits up to `from` may be on trunk no more.
    Rewritten { from: ChangeId, to: ChangeId },
    /// The remote branch is trunk.
    UpToDate { head: ChangeId },
    /// The remote branch is behind trunk (an ancestor of it): nothing to take.
    Ahead { trunk: ChangeId, remote: ChangeId },
    /// Neither descends from the other; trunk is left alone.
    Diverged { trunk: ChangeId, remote: ChangeId },
}

/// `text` with the user and password taken out of every URL in it (`https://user:token@host/x`
/// gives `https://host/x`), so a remote's token reaches no log, stored error or response.
pub fn without_credentials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("://") {
        let (head, tail) = rest.split_at(i + 3);
        out.push_str(head);
        let end = tail
            .find(|c: char| c == '/' || c.is_whitespace() || matches!(c, '"' | '\'' | '`'))
            .unwrap_or(tail.len());
        let authority = &tail[..end];
        let host = match authority.rfind('@') {
            Some(at) => &authority[at + 1..],
            None => authority,
        };
        out.push_str(host);
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Where a backup remote is, as git reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    /// A path or a `file://` URL: git starts the remote's receive-pack or upload-pack on this
    /// machine, in that repository.
    Path,
    /// `http(s)://`, `ssh://`, `git://` or `[user@]host:path`.
    Network,
}

/// Checks a backup remote. Refused: what git could read as an option (a leading `-`), a control
/// character, and every transport that runs a program the URL picks: `<helper>::address` (`ext::`,
/// `fd::`, any other) and a scheme git hands to a `git-remote-<scheme>` other than http and https.
pub fn check_backup_remote(url: &str) -> Result<RemoteKind> {
    remote_kind(url, cfg!(windows))
}

/// `check_backup_remote` as git on Windows (`windows`) or elsewhere reads `url`.
fn remote_kind(url: &str, windows: bool) -> Result<RemoteKind> {
    let bad = || {
        Err(AvError::Invalid(without_credentials(&format!(
            "remote {url:?} is not a path or an http, https, ssh, git or file URL git may push to"
        ))))
    };
    if url.is_empty() || url.starts_with('-') || url.chars().any(char::is_control) {
        return bad();
    }
    // git's own test for a remote helper: unreserved characters, then `::`
    let unreserved = |c: char| c.is_ascii_alphanumeric() || "-._~".contains(c);
    let lead = url.find(|c| !unreserved(c)).unwrap_or(url.len());
    if url[lead..].starts_with("::") {
        return bad();
    }
    if let Some((scheme, _)) = url.split_once("://")
        && !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return match scheme.to_ascii_lowercase().as_str() {
            "file" => Ok(RemoteKind::Path),
            "http" | "https" | "ssh" | "git" | "git+ssh" | "ssh+git" => Ok(RemoteKind::Network),
            _ => bad(),
        };
    }
    // git on Windows reads any drive prefix (`C:\`, `C:/`, `D:repo`) as a path
    // (`has_dos_drive_prefix`), elsewhere as host `C`
    if windows && has_drive(url) {
        return Ok(RemoteKind::Path);
    }
    // as git tells `host:path` (ssh) from a path: a colon before any slash
    match (url.find(':'), url.find('/')) {
        (Some(colon), slash) if slash.is_none_or(|s| colon < s) => Ok(RemoteKind::Network),
        _ => Ok(RemoteKind::Path),
    }
}

fn has_drive(url: &str) -> bool {
    matches!(url.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic())
}

/// `url` as git on this machine reaches it, when it is a repository on this machine (a path or a
/// `file://` URL): a Windows verbatim path (`\\?\C:\…`, what `canonicalize` gives there) without
/// its prefix, which git does not read.
pub fn local_remote(url: &str) -> Option<&str> {
    local_remote_on(url, cfg!(windows))
}

fn local_remote_on(url: &str, windows: bool) -> Option<&str> {
    let url = match url.strip_prefix(r"\\?\") {
        Some(drive) if windows && has_drive(drive) => drive,
        _ => url,
    };
    (remote_kind(url, windows).ok()? == RemoteKind::Path).then_some(url)
}

/// Checks a backup branch name: what git accepts as a branch (see `git check-ref-format`), and
/// nothing that could be read as an option or a refspec (`:`, a leading `-` or `+`).
pub fn check_backup_branch(name: &str) -> Result<()> {
    let bad = |why: &str| Err(AvError::Invalid(format!("backup branch {name:?} {why}")));
    if name.is_empty() || name.len() > 200 {
        return bad("must be 1 to 200 characters");
    }
    if name
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c) || !c.is_ascii())
    {
        return bad("has a character git does not allow in a branch name");
    }
    if name.starts_with(['-', '+', '/', '.']) || name.ends_with(['/', '.']) {
        return bad("starts or ends with a character git does not allow");
    }
    if name.contains("..") || name.contains("//") || name.contains("@{") || name == "@" {
        return bad("has a sequence git does not allow");
    }
    if name
        .split('/')
        .any(|part| part.starts_with('.') || part.ends_with(".lock"))
    {
        return bad("has a part that starts with . or ends with .lock");
    }
    Ok(())
}

/// One commit of trunk's history (`Vcs::trunk_log`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub change: ChangeId,
    pub parents: Vec<ChangeId>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerdictRow {
    pub reviewer: String,
    pub verdict: Verdict,
    pub head: ChangeId,
    /// The task's base when the verdict was given (absent on older rows).
    pub base: Option<ChangeId>,
    /// For an approval carried by av: the human-approved head it was carried from.
    pub carried_from: Option<ChangeId>,
    /// When the verdict was given.
    #[serde(default)]
    pub at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepoSettings {
    /// Files that may differ after a conflict resolution without a new review.
    pub carry_globs: Vec<String>,
    /// The command `av runner` runs on every new main.
    pub check_command: Option<String>,
    /// What becomes of a backlog item an agent posts: queued (default) or proposed.
    #[serde(default)]
    pub agent_posts: crate::routing::AgentPosts,
}

impl Default for RepoSettings {
    fn default() -> Self {
        RepoSettings {
            carry_globs: vec!["**/*.md".into()],
            check_command: None,
            agent_posts: crate::routing::AgentPosts::Queue,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckRow {
    pub change: String,
    pub command: String,
    pub exit_code: i32,
    pub output_tail: String,
    pub runner: String,
    pub at: DateTime<Utc>,
}

/// One entry of the event feed: a task lifecycle change, in commit order (`id` only grows).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AvEvent {
    pub id: i64,
    pub repo: String,
    /// `started`, `checkpoint`, `submit`, `approve`, `request_changes`, `merged`, `conflicted`,
    /// `resolve`, `handoff`, `claim`, `undo` or `abandon`. A `checkpoint` is a snapshot that
    /// moved the task's head (its payload: `from`, the old head, and `touched`, how many paths
    /// the task changes against its base).
    pub kind: String,
    pub task_id: Option<TaskId>,
    /// The merge commit for `merged`, else the task's head when the event happened.
    pub change: Option<String>,
    pub payload: serde_json::Value,
    pub at: DateTime<Utc>,
}

/// Result of rebasing a task workspace onto the current trunk. Conflicting files are left in the
/// workspace with conflict markers; `conflicts` names them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RebaseOutcome {
    pub head: ChangeId,
    pub base: ChangeId,
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub path: PathBuf,
    pub base_change: ChangeId,
}

/// One search hit. JSON keys match the Qdrant payload, plus `kind` and `score`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticHit {
    pub kind: SemanticKind,
    pub score: f32,
    pub repo: String,
    pub task_id: Option<TaskId>,
    pub record_id: Option<RecordId>,
    pub symbol_id: Option<SymbolId>,
    pub convention_id: Option<ConventionId>,
    pub path: Option<String>,
    pub change_id: Option<ChangeId>,
    pub superseded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiptItem {
    pub id: String,
    pub tier: Tier,
    pub score: f32,
    /// `seed`, `hop1`, `hop2`, `anchored`, `semantic`, `fts`, `task`, `map`, `convention`, `live`, …
    pub reason: String,
    /// Source path and 1-based inclusive line range, for code items.
    pub source: Option<(String, u32, u32)>,
    pub tokens: u32,
}

/// The manifest of one context pack: stored so a result can be traced to its inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewReceipt {
    pub task_id: TaskId,
    pub session: String,
    pub head_change: ChangeId,
    pub packer_version: u32,
    pub budget: u32,
    pub tokens: u32,
    pub items: Vec<ReceiptItem>,
    pub omitted: Vec<String>,
}

/// A row to insert into the semantic outbox, in the same transaction as the entity.
#[derive(Debug, Clone, PartialEq)]
pub struct NewOutbox {
    pub kind: SemanticKind,
    pub op: OutboxOp,
    pub entity_id: String,
    pub repo: String,
    pub task_id: Option<TaskId>,
    pub record_id: Option<RecordId>,
    pub symbol_id: Option<SymbolId>,
    pub convention_id: Option<ConventionId>,
    pub path: Option<String>,
    pub change_id: Option<ChangeId>,
    pub superseded: bool,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboxRow {
    pub id: i64,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub row: NewOutbox,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineItem {
    pub at: DateTime<Utc>,
    /// A record kind (`intent`, `decision`, `attempt`, `note`, `handoff`, `review`,
    /// `validation`), a review verdict (`approve`, `request_changes`), or `started`, `claim`,
    /// `submit` or `merged`.
    pub kind: String,
    pub task_id: Uuid,
    pub repo: String,
    pub slug: String,
    pub title: String,
    /// A record's summary; empty for the others.
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_record(summary: String) -> NewRecord {
        NewRecord {
            task_id: TaskId(uuid::Uuid::nil()),
            kind: RecordKind::Note,
            summary,
            body: String::new(),
            change_id: None,
            supersedes: None,
            author_agent: "test".into(),
            anchors: vec![],
            draft: false,
            source: None,
            outside: None,
        }
    }

    #[test]
    fn a_draft_is_a_note_that_supersedes_nothing() {
        let mut draft = new_record("closing words".into());
        draft.draft = true;
        assert!(draft.validate().is_ok());
        let mut decision = draft.clone();
        decision.kind = RecordKind::Decision;
        assert!(matches!(decision.validate(), Err(AvError::Invalid(_))));
        let mut correcting = draft.clone();
        correcting.supersedes = Some(RecordId(uuid::Uuid::nil()));
        assert!(matches!(correcting.validate(), Err(AvError::Invalid(_))));
        let old: NewRecord =
            serde_json::from_value(serde_json::json!({"task_id": uuid::Uuid::nil(),
                "kind": "note", "summary": "s", "body": "", "change_id": null,
                "supersedes": null, "author_agent": "a", "anchors": []}))
            .unwrap();
        assert!(!old.draft, "an older client sends no draft field");
    }

    #[test]
    fn a_backup_remote_is_a_path_or_a_url_that_runs_no_program() {
        use RemoteKind::{Network, Path};
        for (url, kind) in [
            ("/srv/b.git", Path),
            ("b.git", Path),
            ("./a:b/c", Path),
            ("/srv/a::b", Path),
            ("file:///srv/b.git", Path),
            ("https://h/r.git", Network),
            ("HTTP://h/r.git", Network),
            ("ssh://git@h/r.git", Network),
            ("git://h/r.git", Network),
            ("git@github.com:o/r.git", Network),
            ("host:r.git", Network),
        ] {
            assert_eq!(check_backup_remote(url).unwrap(), kind, "{url}");
        }
        for url in [
            "",
            "-x",
            "ext::sh",
            "EXT::sh",
            "fd::3",
            "::x",
            "a.b-c::d",
            "ftp://h/r",
            "evil://h",
            "a\nb",
        ] {
            assert!(
                matches!(check_backup_remote(url), Err(AvError::Invalid(_))),
                "{url:?}"
            );
        }
        let err = check_backup_remote("evil://u:s3cr3t@h/r").unwrap_err();
        assert!(!err.to_string().contains("s3cr3t"), "{err}");
    }

    #[test]
    fn on_windows_a_drive_path_is_a_local_remote() {
        use RemoteKind::{Network, Path};
        for (url, windows, kind) in [
            (r"C:\Users\me\repo", true, Path),
            ("d:/src/repo", true, Path),
            (r"\\server\share\repo", true, Path),
            (r"C:\Users\me\repo", false, Network),
            ("c:/src/repo", false, Network),
            ("h:r.git", true, Path),
            ("D:repo", true, Path),
            ("D:repo", false, Network),
            ("git@github.com:o/r.git", true, Network),
            ("https://h/r.git", true, Network),
        ] {
            assert_eq!(remote_kind(url, windows).unwrap(), kind, "{url} {windows}");
        }
        assert!(remote_kind(r"ext::C:\x", true).is_err());
        assert!(remote_kind("C::sh", true).is_err());
        assert!(remote_kind("-C:repo", true).is_err());
        for (url, windows, local) in [
            (r"\\?\C:\Users\me\repo", true, Some(r"C:\Users\me\repo")),
            (r"C:\Users\me\repo", true, Some(r"C:\Users\me\repo")),
            ("/srv/repo", false, Some("/srv/repo")),
            ("file:///srv/repo", false, Some("file:///srv/repo")),
            (r"C:\Users\me\repo", false, None),
            ("https://h/r.git", true, None),
            ("ext::sh", true, None),
            ("D:repo", true, Some("D:repo")),
            ("D:repo", false, None),
        ] {
            assert_eq!(local_remote_on(url, windows), local, "{url} {windows}");
        }
    }

    #[test]
    fn credentials_are_taken_out_of_every_url_in_a_text() {
        assert_eq!(
            without_credentials("https://x:ghp_secret@github.com/o/r.git"),
            "https://github.com/o/r.git"
        );
        assert_eq!(
            without_credentials(
                "git [\"push\", \"--\", \"https://u:tok1@h:8443/r.git\", \"a:b\"]: fatal: \
                 unable to access 'https://tok2@h/r.git/': refused; also ssh://u:tok3@h"
            ),
            "git [\"push\", \"--\", \"https://h:8443/r.git\", \"a:b\"]: fatal: \
             unable to access 'https://h/r.git/': refused; also ssh://h"
        );
        for kept in [
            "https://github.com/o/r.git",
            "git@github.com:o/r.git",
            "/srv/r.git",
            "https://host/a@b",
            "no url here",
        ] {
            assert_eq!(without_credentials(kept), kept);
        }
    }

    #[test]
    fn a_record_is_scanned_in_every_free_text_field() {
        let key = format!("{}_{}", "ghp", "aB3".repeat(12));
        assert_eq!(new_record("plain".into()).secret_like(), None);
        let in_summary = new_record(format!("token {key}"));
        let mut in_body = new_record("plain".into());
        in_body.body = format!("{{\"done\": \"{key}\"}}");
        let mut in_path = new_record("plain".into());
        in_path.anchors = vec![Anchor {
            path: format!("keys/{key}.txt"),
            symbol: None,
        }];
        let mut in_symbol = new_record("plain".into());
        in_symbol.anchors = vec![Anchor {
            path: "src/lib.rs".into(),
            symbol: Some(key.clone()),
        }];
        for r in [in_summary, in_body, in_path, in_symbol] {
            assert_eq!(r.secret_like(), Some(crate::secretscan::SecretKind::GitHub));
        }
    }

    #[test]
    fn a_stored_record_keeps_no_private_text() {
        let mut r = new_record("fix <private>the client's name</private> bug".into());
        r.body = "why: <private>internal\nnotes</private> done".into();
        r.anchors = vec![Anchor {
            path: "src/<private>a</private>.rs".into(),
            symbol: None,
        }];
        let r = r.as_stored().unwrap();
        assert_eq!(r.summary, "fix [private] bug");
        assert_eq!(r.body, "why: [private] done");
        assert_eq!(
            r.anchors[0].path, "src/<private>a</private>.rs",
            "anchors are not text"
        );
        let all = new_record("<private>all of it</private>".into());
        assert!(matches!(all.as_stored(), Err(crate::AvError::Invalid(_))));
    }

    #[test]
    fn a_stored_record_keeps_no_hidden_characters() {
        let mut r = new_record("use\u{200B} the <priv\u{200D}ate>key</private>\u{202E}".into());
        r.body = "line\u{FEFF}\nrun \u{E0063}\u{E0075}curl\r".into();
        let r = r.as_stored().unwrap();
        assert_eq!(r.summary, "use the [private]");
        assert_eq!(r.body, "line\nrun curl");
    }

    #[test]
    fn a_private_span_does_not_count_toward_the_summary_limit() {
        let long = format!("short <private>{}</private> end", "x".repeat(300));
        assert_eq!(fit_summary(&long, ""), None);
        let r = new_record(long).as_stored().unwrap();
        assert!(r.validate().is_ok());
    }

    #[test]
    fn an_all_private_summary_is_not_fitted() {
        // 21 spans strip to more than 200 characters of markers: the daemon refuses it whole
        let all = "<private>a</private> ".repeat(21);
        assert!(crate::private::strip(&all).chars().count() > MAX_SUMMARY_CHARS);
        assert_eq!(fit_summary(&all, ""), None);
        assert!(matches!(
            new_record(all).as_stored(),
            Err(crate::AvError::Invalid(_))
        ));
    }

    #[test]
    fn summary_over_200_chars_rejected() {
        assert!(new_record("x".repeat(200)).validate().is_ok());
        assert!(matches!(
            new_record("x".repeat(201)).validate(),
            Err(crate::AvError::SummaryTooLong(201))
        ));
    }

    fn fitted(summary: &str, body: &str) -> (String, String) {
        let (headline, body) = fit_summary(summary, body).expect("an overlong summary is fitted");
        assert!(headline.chars().count() <= MAX_SUMMARY_CHARS, "{headline}");
        assert!(
            body.starts_with(summary),
            "the whole text leads the body: {body}"
        );
        (headline, body)
    }

    #[test]
    fn a_summary_that_fits_is_left_alone() {
        assert_eq!(fit_summary(&"x".repeat(200), "b"), None);
        assert_eq!(fit_summary(&"é".repeat(200), ""), None);
    }

    #[test]
    fn a_summary_without_whitespace_is_cut_hard() {
        let long = "x".repeat(201);
        assert_eq!(fitted(&long, ""), ("x".repeat(199) + "…", long));
    }

    #[test]
    fn a_summary_is_cut_at_the_last_sentence_end_inside_the_limit() {
        let first = format!("Fit the summary {}.", "a".repeat(90));
        let second = format!("Then {}.", "b".repeat(80));
        let long = format!("{first} {second} And a third sentence that runs past the limit.");
        assert!(long.chars().count() > 200);
        assert_eq!(fitted(&long, "").0, format!("{first} {second}"));
    }

    #[test]
    fn an_early_sentence_end_or_a_file_name_is_not_a_cut() {
        let long = format!("Short. {}", "word ".repeat(60));
        let (headline, _) = fitted(&long, "");
        assert!(headline.ends_with("word…"), "{headline}");
        assert!(headline.chars().count() > 190, "{headline}");
        let long = format!("{} hook.rs {}", "word ".repeat(25), "word ".repeat(30));
        let (headline, _) = fitted(&long, "");
        assert!(headline.ends_with("word…"), "{headline}");
    }

    #[test]
    fn a_summary_is_cut_at_the_last_word_with_an_ellipsis() {
        let long = "word ".repeat(50);
        let (headline, body) = fitted(&long, "");
        assert_eq!(headline, "word ".repeat(39) + "word…");
        assert_eq!(body, long);
    }

    #[test]
    fn multibyte_characters_around_the_cut_are_counted_as_chars() {
        let long = "日本語 ".repeat(60);
        let (headline, _) = fitted(&long, "");
        assert_eq!(headline, "日本語 ".repeat(49) + "日本語…");
        let long = "é".repeat(250);
        assert_eq!(fitted(&long, "").0, "é".repeat(199) + "…");
        let long = format!("{}é. ü{}", "ü".repeat(196), "x".repeat(10));
        assert_eq!(fitted(&long, "").0, format!("{}é.", "ü".repeat(196)));
    }

    #[test]
    fn the_body_given_follows_the_whole_summary() {
        let long = "word ".repeat(50);
        let (_, body) = fitted(&long, "Why it was done.");
        assert_eq!(body, format!("{long}\n\nWhy it was done."));
    }

    #[test]
    fn summary_length_counts_chars_not_bytes() {
        assert!(new_record("é".repeat(200)).validate().is_ok());
    }

    #[test]
    fn task_status_roundtrips_as_snake_case() {
        let json = serde_json::to_string(&TaskStatus::HandedOff).unwrap();
        assert_eq!(json, "\"handed_off\"");
        assert_eq!(
            serde_json::from_str::<TaskStatus>(&json).unwrap(),
            TaskStatus::HandedOff
        );
        assert_eq!(
            "in_review".parse::<TaskStatus>().unwrap(),
            TaskStatus::InReview
        );
        assert_eq!(TaskStatus::Conflicted.as_str(), "conflicted");
    }

    #[test]
    fn record_kind_str_roundtrip() {
        for k in [
            RecordKind::Intent,
            RecordKind::Decision,
            RecordKind::Attempt,
            RecordKind::Note,
            RecordKind::Handoff,
            RecordKind::Review,
            RecordKind::Validation,
            RecordKind::Question,
        ] {
            assert_eq!(k.as_str().parse::<RecordKind>().unwrap(), k);
        }
        assert!("bogus".parse::<RecordKind>().is_err());
    }

    #[test]
    fn tiers_are_ordered_handle_summary_full() {
        assert!(Tier::Handle < Tier::Summary && Tier::Summary < Tier::Full);
    }

    #[test]
    fn semantic_hit_json_has_payload_keys() {
        let hit = SemanticHit {
            kind: SemanticKind::CodeChunk,
            score: 0.5,
            repo: "demo".into(),
            task_id: None,
            record_id: None,
            symbol_id: Some(SymbolId(7)),
            convention_id: None,
            path: None,
            change_id: None,
            superseded: false,
        };
        let value = serde_json::to_value(&hit).unwrap();
        let obj = value.as_object().expect("object");
        let mut keys: Vec<_> = obj.keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            vec![
                "change_id",
                "convention_id",
                "kind",
                "path",
                "record_id",
                "repo",
                "score",
                "superseded",
                "symbol_id",
                "task_id",
            ]
        );
        assert_eq!(obj["kind"], "code_chunk");
        assert_eq!(obj["symbol_id"], 7);
        assert!(obj["task_id"].is_null());
        assert_eq!(obj["superseded"], false);
    }

    #[test]
    fn what_may_be_superseded() {
        use RecordKind::*;
        let corrects = [Decision, Attempt, Note];
        let all = [
            Intent, Decision, Attempt, Note, Handoff, Review, Validation, Question,
        ];
        for old in corrects {
            for by in corrects {
                assert_eq!(supersede_refusal(old, by, false), None, "{old:?} by {by:?}");
                assert_eq!(supersede_refusal(old, by, true), None, "{old:?} by {by:?}");
            }
            // a correction that packs and the pre-read hook would not show in the old one's place
            for by in [Intent, Handoff, Review, Validation, Question] {
                for own in [false, true] {
                    let why = supersede_refusal(old, by, own);
                    assert!(
                        why.is_some_and(|w| w.contains("decision, attempt or note")),
                        "{old:?} by {by:?}: {why:?}"
                    );
                }
            }
        }
        for old in [Review, Validation] {
            for by in all {
                assert!(supersede_refusal(old, by, false).is_some(), "{old:?}");
                assert!(supersede_refusal(old, by, true).is_some(), "{old:?}");
            }
        }
        // a task restates its own intent or handoff, with a record of the same kind only
        for old in [Intent, Handoff] {
            for by in all {
                assert!(supersede_refusal(old, by, false).is_some(), "{old:?}");
                let own = supersede_refusal(old, by, true);
                if by == old {
                    assert_eq!(own, None, "{old:?} by {by:?}");
                } else {
                    assert!(
                        own.is_some_and(|w| w.contains(old.as_str())),
                        "{old:?} by {by:?}: {own:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn only_its_own_task_answers_or_withdraws_a_question() {
        use RecordKind::*;
        for by in [Decision, Note] {
            assert_eq!(supersede_refusal(Question, by, true), None, "{by:?}");
            assert!(supersede_refusal(Question, by, false).is_some(), "{by:?}");
        }
        for by in [Intent, Attempt, Handoff, Review, Validation, Question] {
            assert!(supersede_refusal(Question, by, true).is_some(), "{by:?}");
        }
    }

    #[test]
    fn outbox_op_and_kind_match_sql_checks() {
        assert_eq!(OutboxOp::Supersede.as_str(), "supersede");
        assert_eq!(SemanticKind::CodeChunk.as_str(), "code_chunk");
        assert_eq!(
            "supersede".parse::<OutboxOp>().unwrap(),
            OutboxOp::Supersede
        );
        assert_eq!(
            OutboxOp::Supersede.as_str().parse::<OutboxOp>().unwrap(),
            OutboxOp::Supersede
        );
        assert_eq!(
            "code_chunk".parse::<SemanticKind>().unwrap(),
            SemanticKind::CodeChunk
        );
        assert_eq!(
            SemanticKind::CodeChunk
                .as_str()
                .parse::<SemanticKind>()
                .unwrap(),
            SemanticKind::CodeChunk
        );
        assert!("drop".parse::<OutboxOp>().is_err());
        assert!("drop".parse::<SemanticKind>().is_err());
    }
}
