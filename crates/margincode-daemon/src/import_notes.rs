//! Notes kept by another memory tool, brought in as records: `POST /v1/repos/{name}/import/notes`
//! (`av import claude-mem`, which reads claude-mem's SQLite file and pages its notes here).
//!
//! As mining does (`history.rs`), each item becomes one `note` on one task per repo
//! (`claude-mem-import`, owned by `claude-mem`, merged at once, no workspace), here a draft
//! (`records.draft`): a model wrote the text, so packs mark it unchecked until a dream or a
//! person confirms it. Its body's last line names the observation, and an item whose key a
//! record of that task already names is skipped, so importing again adds only what is new.

use std::borrow::Cow;
use std::collections::HashSet;

use axum::Json;
use axum::extract::{Path, State};
use margincode_core::{
    Anchor, AvError, NewRecord, RecordKind, Result, fit_summary, history::clip_chars, private,
};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::error::ApiResult;
use crate::history::ensure_holding_task;

pub const SOURCE: &str = "claude-mem";
pub const AUTHOR: &str = "claude-mem";
pub const TITLE: &str = "claude-mem import";
pub const SLUG: &str = "claude-mem-import";
pub const GOAL: &str = "Notes imported from claude-mem: unchecked drafts until a dream or a person \
                        confirms them, anchored to the files they name that main has.";
/// Most items one call takes: the CLI pages.
pub const MAX_ITEMS: usize = 500;
/// Most anchors one note gets.
pub const MAX_ANCHORS: usize = 8;
/// Paths of each list looked at per item; the CLI sends no more (`claude_mem::MAX_PATHS`).
pub const MAX_PATHS: usize = 100;
/// Body text kept per note, in characters, before its last line; the CLI clips to the same
/// (`claude_mem::MAX_BODY`).
pub const MAX_BODY: usize = 8000;
/// The route's body limit: 500 items with an 8,000-character body and summary of ASCII are
/// about 8 MB of JSON; the CLI keeps a page under 4 MiB (`claude_mem::PAGE_BYTES`).
pub const MAX_REQUEST_BYTES: usize = 16 << 20;
const LINE: &str = "claude-mem observation ";
const KEY_PREFIX: &str = "claude-mem:";

/// One import at a time in this daemon: two would both see an item as new.
pub(crate) static IMPORTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
pub(crate) struct ImportBody {
    source: String,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    /// `claude-mem:<project>:<observation id>`.
    key: String,
    /// The observation's type (`discovery`, `bugfix`, ...); every item is a `note`.
    #[serde(default)]
    kind_hint: String,
    summary: String,
    #[serde(default)]
    body: String,
    /// Repo-relative paths it changed; anchored when `main` has them.
    #[serde(default)]
    paths: Vec<String>,
    /// Paths it read: anchored only when none of `paths` is on `main`.
    #[serde(default)]
    read_paths: Vec<String>,
    #[serde(default)]
    created_at: String,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Imported {
    imported: usize,
    already: usize,
    refused: Vec<Refused>,
    /// Imported with no anchor: none of its files is on `main`.
    unanchored: usize,
    task: Option<String>,
}

#[derive(Debug, Serialize)]
struct Refused {
    key: String,
    reason: String,
}

/// `<project>:<id>` of a well-formed key: a project without commas or line breaks (the body's
/// last line is split at its first comma) or `<` and `>` (no tag in the last line), an id of
/// digits.
fn key_rest(key: &str) -> Option<&str> {
    let rest = key.strip_prefix(KEY_PREFIX)?;
    let (project, id) = rest.rsplit_once(':')?;
    let fine = !project.is_empty()
        && !project.contains([',', '<', '>'])
        && !project.chars().any(char::is_control)
        && !id.is_empty()
        && id.chars().all(|c| c.is_ascii_digit());
    fine.then_some(rest)
}

/// The key a record's last line names, if it is one this import wrote.
fn key_of(body: &str) -> Option<String> {
    let rest = body.lines().last()?.strip_prefix(LINE)?;
    let named = rest.split_once(", ").map_or(rest, |(k, _)| k);
    Some(format!("{KEY_PREFIX}{named}"))
}

/// What a removed note's body keeps (`held::remove`): its key, by which the next import knows it.
pub(crate) fn origin(body: &str) -> Option<String> {
    let key = key_of(body)?;
    Some(format!("{LINE}{}", key_rest(&key)?))
}

/// One line of at most `max` characters, private text stripped and `<` and `>` dropped: a
/// client's field that goes into the last line, where no tag may open.
pub(crate) fn one_line(text: &str, max: usize) -> String {
    let flat = private::strip(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['<', '>'], "");
    clip_chars(&flat, max)
}

fn anchors(wanted: &[String], on_main: &HashSet<String>) -> Vec<Anchor> {
    let mut out: Vec<Anchor> = Vec::new();
    for p in wanted.iter().take(MAX_PATHS) {
        let p = p.trim().trim_start_matches("./");
        if on_main.contains(p) && !out.iter().any(|a| a.path == p) {
            out.push(Anchor {
                path: p.to_owned(),
                symbol: None,
            });
        }
        if out.len() == MAX_ANCHORS {
            break;
        }
    }
    out
}

/// The note `it` becomes, or why it is not imported.
fn note(it: &Item, task: margincode_core::TaskId, on_main: &HashSet<String>) -> Result<NewRecord> {
    let Some(rest) = key_rest(&it.key) else {
        return Err(AvError::Invalid(format!(
            "a key reads {KEY_PREFIX}<project>:<id> (a project without commas, < or >, an id of \
             digits)"
        )));
    };
    let stripped = private::strip(it.summary.trim());
    if stripped.trim().is_empty() {
        return Err(AvError::Invalid("the summary is empty".into()));
    }
    if matches!(stripped, Cow::Owned(_)) && private::only_private(&stripped) {
        return Err(AvError::Invalid(
            "the summary is all inside <private>...</private>".into(),
        ));
    }
    // stripped before the cut and the last line: an unclosed span, or a closing tag cut off,
    // would otherwise take the last line with it when the store strips
    let body = clip_chars(private::strip(it.body.trim()).trim(), MAX_BODY);
    let (summary, body) =
        fit_summary(&stripped, &body).unwrap_or_else(|| (stripped.into_owned(), body));
    let kind = match one_line(&it.kind_hint, 40) {
        k if k.is_empty() => "note".to_owned(),
        k => k,
    };
    let at = match one_line(&it.created_at, 40) {
        t if t.is_empty() => "time unknown".to_owned(),
        t => t,
    };
    let last = format!("{LINE}{rest}, {kind}, {at}");
    let body = if body.is_empty() {
        last
    } else {
        format!("{body}\n\n{last}")
    };
    let mut found = anchors(&it.paths, on_main);
    if found.is_empty() {
        found = anchors(&it.read_paths, on_main);
    }
    Ok(NewRecord {
        task_id: task,
        kind: RecordKind::Note,
        summary,
        body,
        change_id: None,
        supersedes: None,
        author_agent: AUTHOR.to_owned(),
        anchors: found,
        draft: true,
        source: crate::provenance::imported(SOURCE).source,
        outside: None,
    })
}

async fn import(st: &AppState, repo: &str, items: Vec<Item>) -> Result<Imported> {
    let trunk = st.vcs.trunk(repo).await?;
    let _one = IMPORTING.lock().await;
    let task = ensure_holding_task(st, repo, SLUG, AUTHOR, TITLE, GOAL).await?;
    let mut done: HashSet<String> = st
        .store
        .task_records(task.id)
        .await?
        .iter()
        .filter_map(|r| key_of(&r.body))
        .collect();
    let on_main: HashSet<String> = st.vcs.list_files(repo, &trunk).await?.into_iter().collect();
    let mut out = Imported {
        task: Some(format!("{repo}/{}", task.slug)),
        ..Imported::default()
    };
    for it in items {
        if done.contains(&it.key) {
            out.already += 1;
            continue;
        }
        let checked = note(&it, task.id, &on_main).and_then(|n| {
            // a key-shaped string: refused here, never copied into a record
            st.pg.check_record(&n.clone().as_stored()?)?;
            Ok(n)
        });
        let n = match checked {
            Ok(n) => n,
            Err(e) => {
                out.refused.push(Refused {
                    key: it.key,
                    reason: e.to_string(),
                });
                continue;
            }
        };
        let unanchored = n.anchors.is_empty();
        st.store.add_record(n).await?;
        out.imported += 1;
        out.unanchored += usize::from(unanchored);
        done.insert(it.key);
    }
    Ok(out)
}

pub(crate) async fn post_import(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<ImportBody>,
) -> ApiResult<Imported> {
    if b.source != SOURCE {
        return Err(AvError::Invalid(format!(
            "source {:?}: the one source av imports notes from is {SOURCE}",
            b.source
        ))
        .into());
    }
    if b.items.len() > MAX_ITEMS {
        return Err(AvError::Invalid(format!(
            "{} items: send at most {MAX_ITEMS} per call",
            b.items.len()
        ))
        .into());
    }
    Ok(Json(import(&st, &repo, b.items).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_back_from_the_last_line_it_wrote() {
        assert_eq!(key_rest("claude-mem:my-app:42"), Some("my-app:42"));
        assert_eq!(key_rest("claude-mem:a:b:7"), Some("a:b:7"));
        for bad in [
            "claude-mem:app:x",
            "claude-mem::1",
            "claude-mem:a,b:1",
            "other:app:1",
            "claude-mem:app:",
            "claude-mem:a<b:1",
            "claude-mem:a>b:1",
        ] {
            assert_eq!(key_rest(bad), None, "{bad}");
        }
        let body = "text\n\nclaude-mem observation my-app:42, bugfix, 2026-11-02";
        assert_eq!(key_of(body).as_deref(), Some("claude-mem:my-app:42"));
        assert_eq!(key_of("a note an agent wrote"), None);
    }
}
