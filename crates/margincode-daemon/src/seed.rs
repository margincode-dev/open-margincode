//! Day-one memory: `POST /v1/repos/{name}/seed` (`av init`, `av repo seed`) reads the agent rule
//! files on `main` (`CLAUDE.md`, `AGENTS.md`, Cursor's rules, ...) and keeps each markdown
//! section as one unchecked draft `note`, so the first session's pack already knows what the
//! repository says about itself; dreams check the drafts against the code later. With `mine`, the
//! same call also mines git history (`history::mine`).
//!
//! As `import_notes.rs` does, the notes live on one merged task per repo (`rule-files`, owned by
//! `rules`, no workspace), and a note's body's last line names its section and a hash of the
//! section's text: seeding again skips a section unchanged, and an edited one is a new note
//! (a draft supersedes nothing, `check_draft`: the old one stays until a dream finds it outdated).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::{Path, State};
use margincode_core::{
    Anchor, AvError, NewRecord, RecordKind, Result, fit_summary, history::clip_chars, private,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::error::ApiResult;
use crate::history::{Mined, ensure_holding_task, mine};
use crate::import_notes::{MAX_ANCHORS, MAX_BODY};

pub const AUTHOR: &str = "rules";
pub const TITLE: &str = "Rule files";
pub const SLUG: &str = "rule-files";
/// Most rule files one seed reads, the shallowest first.
pub const MAX_FILES: usize = 50;
pub const MAX_FILE_BYTES: usize = 256 << 10;
const LINE: &str = "rule file ";
const ROOT_FILES: [&str; 6] = [
    "CLAUDE.md",
    "AGENTS.md",
    "GEMINI.md",
    ".cursorrules",
    ".windsurfrules",
    ".github/copilot-instructions.md",
];

/// One seed at a time in this daemon: two would both see a section as new.
static SEEDING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
pub(crate) struct SeedBody {
    /// Read the rule files (default true); `false` with `mine` only mines.
    #[serde(default = "yes")]
    rules: bool,
    /// Also mine at most this many records from git history.
    mine: Option<usize>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Seeded {
    /// The rule files read, in the order read.
    files: Vec<String>,
    notes: usize,
    already: usize,
    refused: Vec<Refused>,
    skipped: Vec<Skipped>,
    task: Option<String>,
    mined: Option<Mined>,
}

#[derive(Debug, Serialize)]
struct Refused {
    /// `<file>#<section slug>`.
    section: String,
    reason: String,
}

#[derive(Debug, Serialize)]
struct Skipped {
    path: String,
    reason: String,
}

fn is_rule_file(path: &str) -> bool {
    if ROOT_FILES.contains(&path) {
        return true;
    }
    if let Some(rest) = path.strip_prefix(".cursor/rules/") {
        return rest.ends_with(".mdc") || rest.ends_with(".md");
    }
    matches!(path.rsplit('/').next(), Some("CLAUDE.md" | "AGENTS.md"))
}

struct Section {
    heading: Option<String>,
    slug: String,
    /// The heading line and the text under it, as written.
    raw: String,
    /// The text under the heading, trimmed.
    text: String,
}

fn slug(heading: &str) -> String {
    let mut out = String::new();
    for c in heading.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "section".to_owned()
    } else {
        out.to_owned()
    }
}

fn heading_of(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    let rest = &line[hashes..];
    ((1..=6).contains(&hashes) && (rest.is_empty() || rest.starts_with([' ', '\t'])))
        .then(|| rest.trim().trim_end_matches('#').trim())
}

/// A heading and the text up to the next heading of any level; the text before the first
/// heading is the section `intro`. A `#` line inside a code fence is text. Sections with no
/// text are left out.
fn sections(text: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut heading: Option<String> = None;
    let mut lines: Vec<&str> = Vec::new();
    let mut fence = false;
    let mut flush = |heading: Option<String>, lines: &[&str]| {
        let body: Vec<&str> = lines
            .iter()
            .skip(usize::from(heading.is_some()))
            .copied()
            .collect();
        let text = body.join("\n").trim().to_owned();
        if text.is_empty() {
            return;
        }
        let base = heading.as_deref().map_or_else(|| "intro".to_owned(), slug);
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        let slug = if *n == 1 { base } else { format!("{base}-{n}") };
        out.push(Section {
            heading,
            slug,
            raw: lines.join("\n"),
            text,
        });
    };
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        if !fence && let Some(h) = heading_of(line) {
            flush(heading.take(), &lines);
            lines.clear();
            heading = Some(h.to_owned());
        }
        lines.push(line);
    }
    flush(heading, &lines);
    out
}

/// The text after a leading YAML front matter block, and that block's `globs`.
fn front_matter(text: &str) -> (&str, Vec<String>) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (text, vec![]);
    };
    let Some(end) = rest.find("\n---") else {
        return (text, vec![]);
    };
    let block = &rest[..end];
    let after = rest[end + 4..].split_once('\n').map_or("", |(_, r)| r);
    let mut globs = Vec::new();
    let mut in_list = false;
    for line in block.lines() {
        if let Some(v) = line.strip_prefix("globs:") {
            let v = v.trim().trim_start_matches('[').trim_end_matches(']');
            globs.extend(v.split(',').map(unquote).filter(|g| !g.is_empty()));
            in_list = v.is_empty();
        } else if in_list && let Some(item) = line.trim_start().strip_prefix("- ") {
            globs.push(unquote(item));
        } else {
            in_list = false;
        }
    }
    (after, globs)
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(['"', '\'']).trim().to_owned()
}

/// The paths on main the text names (as `path`, or plain), then what `globs` match, at most
/// `MAX_ANCHORS`; `file` itself when there are none.
fn anchors(text: &str, globs: &[String], file: &str, on_main: &[String]) -> Vec<Anchor> {
    let main: HashSet<&str> = on_main.iter().map(String::as_str).collect();
    let mut out: Vec<String> = Vec::new();
    let add = |p: &str, out: &mut Vec<String>| {
        if out.len() < MAX_ANCHORS && main.contains(p) && !out.iter().any(|o| o == p) {
            out.push(p.to_owned());
        }
    };
    let words = text.split(|c: char| c.is_whitespace() || "`'\"()[]<>,;*".contains(c));
    for w in words {
        let w = w
            .trim_end_matches(['.', ':', '!', '?'])
            .trim_start_matches("./");
        add(w, &mut out);
    }
    for g in globs {
        let Ok(glob) = globset::Glob::new(g) else {
            continue;
        };
        let m = glob.compile_matcher();
        for p in on_main.iter().filter(|p| m.is_match(p.as_str())) {
            add(p, &mut out);
        }
    }
    if out.is_empty() {
        out.push(file.to_owned());
    }
    out.into_iter()
        .map(|path| Anchor { path, symbol: None })
        .collect()
}

/// `<file>#<slug>` and the hash a body's last line names, if this seed wrote it.
fn source_of(body: &str) -> Option<(&str, &str)> {
    body.lines().last()?.strip_prefix(LINE)?.rsplit_once(", ")
}

fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))[..12].to_owned()
}

/// The note `s` of `file` becomes, or why it is not kept.
fn note(
    s: &Section,
    file: &str,
    globs: &[String],
    on_main: &[String],
    task: margincode_core::TaskId,
) -> Result<NewRecord> {
    let title = match &s.heading {
        Some(h) => format!("{h} ({file})"),
        None => file.to_owned(),
    };
    let stripped = private::strip(&title);
    if (matches!(stripped, Cow::Owned(_)) && private::only_private(&stripped))
        || stripped.trim().is_empty()
    {
        return Err(AvError::Invalid(
            "the heading is all inside <private>...</private>".into(),
        ));
    }
    let text = private::strip(&s.text);
    let body = clip_chars(text.trim(), MAX_BODY);
    if body.is_empty() || (matches!(text, Cow::Owned(_)) && private::only_private(&text)) {
        return Err(AvError::Invalid(
            "the text is all inside <private>...</private>".into(),
        ));
    }
    let (summary, body) = fit_summary(&stripped, &body).unwrap_or((stripped.into_owned(), body));
    let last = format!("{LINE}{file}#{}, {}", s.slug, hash(&s.raw));
    Ok(NewRecord {
        task_id: task,
        kind: RecordKind::Note,
        summary,
        body: format!("{body}\n\n{last}"),
        change_id: None,
        supersedes: None,
        author_agent: AUTHOR.to_owned(),
        anchors: anchors(&text, globs, file, on_main),
        draft: true,
    })
}

async fn seed_rules(st: &AppState, repo: &str, out: &mut Seeded) -> Result<()> {
    let trunk = st.vcs.trunk(repo).await?;
    let _one = SEEDING.lock().await;
    let mut on_main = st.vcs.list_files(repo, &trunk).await?;
    on_main.sort();
    let mut rule_files: Vec<&String> = on_main.iter().filter(|p| is_rule_file(p)).collect();
    rule_files.sort_by_key(|p| (p.matches('/').count(), p.as_str()));
    if rule_files.is_empty() {
        return Ok(());
    }
    let task = ensure_holding_task(
        st,
        repo,
        SLUG,
        AUTHOR,
        TITLE,
        "Sections of the repository's agent rule files (CLAUDE.md, AGENTS.md, ...): unchecked \
         drafts until a dream or a person confirms them.",
    )
    .await?;
    out.task = Some(format!("{repo}/{}", task.slug));
    // every section text a note was written from: a draft cannot supersede, so an edited
    // section's old note stays until a dream finds it outdated
    let mut done: HashSet<(String, String)> = HashSet::new();
    for r in st.store.task_records(task.id).await? {
        if let Some((source, h)) = source_of(&r.body) {
            done.insert((source.to_owned(), h.to_owned()));
        }
    }
    for (i, path) in rule_files.into_iter().enumerate() {
        let skip = |reason: String| Skipped {
            path: path.clone(),
            reason,
        };
        if i >= MAX_FILES {
            out.skipped.push(skip(format!(
                "over the {MAX_FILES} rule files one seed reads"
            )));
            continue;
        }
        if path.contains(['<', '>']) || path.chars().any(char::is_control) {
            out.skipped
                .push(skip("its path holds <, > or a control character".into()));
            continue;
        }
        let bytes = st.vcs.read_file(repo, &trunk, path).await?;
        if bytes.len() > MAX_FILE_BYTES {
            out.skipped.push(skip(format!(
                "{} KiB, over the {} KiB a rule file may have",
                bytes.len().div_ceil(1024),
                MAX_FILE_BYTES >> 10
            )));
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            out.skipped.push(skip("not UTF-8 text".into()));
            continue;
        };
        out.files.push(path.clone());
        let (text, globs) = if path.ends_with(".mdc") {
            front_matter(&text)
        } else {
            (text.as_str(), vec![])
        };
        for s in sections(text) {
            let source = format!("{path}#{}", s.slug);
            if !done.insert((source.clone(), hash(&s.raw))) {
                out.already += 1;
                continue;
            }
            let checked = note(&s, path, &globs, &on_main, task.id).and_then(|n| {
                // a key-shaped string: refused here, never copied into a record
                st.pg.check_record(&n.clone().without_private()?)?;
                Ok(n)
            });
            match checked {
                Ok(n) => {
                    st.store.add_record(n).await?;
                    out.notes += 1;
                }
                Err(e) => out.refused.push(Refused {
                    section: source,
                    reason: e.to_string(),
                }),
            }
        }
    }
    Ok(())
}

pub(crate) async fn post_seed(
    State(st): State<AppState>,
    Path(repo): Path<String>,
    Json(b): Json<SeedBody>,
) -> ApiResult<Seeded> {
    st.vcs.trunk(&repo).await?; // an unknown repo is 404 before any task is made
    let mut out = Seeded::default();
    if b.rules {
        seed_rules(&st, &repo, &mut out).await?;
    }
    if let Some(n) = b.mine {
        out.mined = Some(mine(&st, &repo, n).await?);
    }
    Ok(Json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_split_at_headings_outside_fences_with_unique_slugs() {
        let s = sections("Intro.\n\n# A b!\n\nx\n\n```\n# code\n```\n## A b\n\ny\n## Empty\n");
        let got: Vec<(&str, &str)> = s
            .iter()
            .map(|s| (s.slug.as_str(), s.text.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("intro", "Intro."),
                ("a-b", "x\n\n```\n# code\n```"),
                ("a-b-2", "y")
            ]
        );
        assert!(heading_of("#hashtag").is_none());
    }

    #[test]
    fn front_matter_globs_in_both_spellings() {
        let (rest, g) = front_matter("---\nglobs: a/*.py, \"b.rs\"\n---\nText\n");
        assert_eq!((rest, g), ("Text\n", vec!["a/*.py".into(), "b.rs".into()]));
        let (_, g) = front_matter("---\nglobs:\n  - x/**\n  - y\nalwaysApply: true\n---\n");
        assert_eq!(g, vec!["x/**".to_owned(), "y".to_owned()]);
        assert_eq!(front_matter("no block").1, Vec::<String>::new());
    }

    #[test]
    fn rule_files_are_known_names_only() {
        for p in [
            "CLAUDE.md",
            ".cursorrules",
            ".github/copilot-instructions.md",
            ".cursor/rules/a/b.mdc",
            "crates/x/AGENTS.md",
        ] {
            assert!(is_rule_file(p), "{p}");
        }
        for p in [
            "README.md",
            "docs/GEMINI.md",
            ".cursor/rules/x.txt",
            "MYCLAUDE.md",
        ] {
            assert!(!is_rule_file(p), "{p}");
        }
    }
}
