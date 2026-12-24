//! `av import claude-mem`: reads claude-mem's SQLite database (its `observations` table, as
//! claude-mem 17.3.7 lays it out; older files lack later columns, so each is read only when
//! `pragma_table_info` lists it) and sends the notes to `POST /v1/repos/{repo}/import/notes`.
//!
//! The file is opened read-only and `immutable`: SQLite then takes no lock and writes no
//! journal, `-wal` or `-shm` file, and a missing path is an error, never a new database.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use margincode_core::history::clip_chars;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};
use serde_json::{Value, json};

use crate::client::{CliError, Client, Result};

pub const DEFAULT_LIMIT: usize = 500;
pub const MAX_LIMIT: usize = 5000;

/// `--limit`: a whole number of at least 1 (0 would read nothing and blame the project).
pub fn parse_limit(raw: &str) -> std::result::Result<usize, String> {
    match raw.parse::<usize>() {
        Ok(0) => Err("--limit must be at least 1".to_owned()),
        Ok(n) => Ok(n),
        Err(e) => Err(e.to_string()),
    }
}
/// Items per call: the daemon's cap (`import_notes::MAX_ITEMS`).
const PAGE: usize = 500;
/// Bytes of items per call, well under the route's limit (`import_notes::MAX_REQUEST_BYTES`).
const PAGE_BYTES: usize = 4 << 20;
/// Characters of a summary or body sent: what the daemon keeps of a body (`import_notes::MAX_BODY`).
const MAX_BODY: usize = 8000;
/// Paths of each list sent: what the daemon looks at (`import_notes::MAX_PATHS`).
const MAX_PATHS: usize = 100;

/// The columns read, in this order; one an older database lacks reads as NULL.
const COLUMNS: [&str; 11] = [
    "id",
    "project",
    "type",
    "title",
    "subtitle",
    "text",
    "narrative",
    "facts",
    "files_modified",
    "files_read",
    "created_at",
];

#[derive(Debug, Default)]
pub struct Observation {
    pub id: i64,
    pub project: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub text: String,
    pub narrative: String,
    pub facts: String,
    pub files_modified: String,
    pub files_read: String,
    pub created_at: String,
}

fn local(e: impl std::fmt::Display) -> CliError {
    CliError::Local(e.to_string())
}

/// `$HOME/.claude-mem/claude-mem.db`.
pub fn default_db() -> Option<PathBuf> {
    crate::local::home_dir().map(|h| h.join(".claude-mem").join("claude-mem.db"))
}

/// `file:` URI of `path`, made absolute, with `immutable=1`.
fn immutable_uri(path: &Path) -> Result<String> {
    let abs = std::path::absolute(path).map_err(|e| local(format!("{}: {e}", path.display())))?;
    let text = abs
        .to_str()
        .ok_or_else(|| local(format!("{}: not a UTF-8 path", path.display())))?;
    Ok(uri_of(text))
}

/// `file:` URI of an absolute path with `immutable=1`: every byte but unreserved ones, `/` and
/// `:` escaped; a Windows verbatim drive path (`\\?\C:\...`) as its plain form.
fn uri_of(path: &str) -> String {
    let path = match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest,
        _ => path,
    };
    let text = path.replace('\\', "/");
    let mut uri = String::from("file:");
    if !text.starts_with('/') {
        uri.push('/'); // a Windows drive: file:/C:/...
    }
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri.push_str("?immutable=1");
    uri
}

pub fn open(path: &Path) -> Result<Connection> {
    if !path.is_file() {
        return Err(local(format!(
            "no claude-mem database at {} (pass --db PATH)",
            path.display()
        )));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(immutable_uri(path)?, flags)
        .map_err(|e| local(format!("{}: {e}", path.display())))
}

fn columns(c: &Connection) -> Result<HashSet<String>> {
    let mut st = c
        .prepare("SELECT name FROM pragma_table_info('observations')")
        .map_err(local)?;
    let names = st
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(local)?
        .collect::<rusqlite::Result<HashSet<String>>>()
        .map_err(local)?;
    if !names.contains("id") || !names.contains("project") {
        return Err(local(
            "this database has no observations table with id and project: is it claude-mem's?",
        ));
    }
    Ok(names)
}

/// Any SQLite value as text; NULL and blobs as empty.
fn text(r: &Row, i: usize) -> rusqlite::Result<String> {
    Ok(match r.get_ref(i)? {
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
        ValueRef::Integer(n) => n.to_string(),
        ValueRef::Real(x) => x.to_string(),
        ValueRef::Null | ValueRef::Blob(_) => String::new(),
    })
}

/// Projects in the database with their counts, most notes first.
pub fn projects(c: &Connection) -> Result<Vec<(String, i64)>> {
    columns(c)?;
    let mut st = c
        .prepare(
            "SELECT COALESCE(project, ''), count(*) FROM observations
             GROUP BY 1 ORDER BY 2 DESC, 1",
        )
        .map_err(local)?;
    st.query_map([], |r| Ok((text(r, 0)?, r.get::<_, i64>(1)?)))
        .map_err(local)?
        .collect::<rusqlite::Result<_>>()
        .map_err(local)
}

/// At most `limit` observations of `project`, newest first.
pub fn read(c: &Connection, project: &str, limit: usize) -> Result<Vec<Observation>> {
    let have = columns(c)?;
    let select: Vec<String> = COLUMNS
        .iter()
        .map(|&col| {
            if have.contains(col) {
                format!("\"{col}\"")
            } else {
                "NULL".to_owned()
            }
        })
        .collect();
    let newest = if have.contains("created_at_epoch") {
        "created_at_epoch DESC, id DESC"
    } else {
        "id DESC"
    };
    let sql = format!(
        "SELECT {} FROM observations WHERE project = ?1 ORDER BY {newest} LIMIT ?2",
        select.join(", ")
    );
    let mut st = c.prepare(&sql).map_err(local)?;
    st.query_map(rusqlite::params![project, limit as i64], |r| {
        Ok(Observation {
            id: r.get(0)?,
            project: text(r, 1)?,
            kind: text(r, 2)?,
            title: text(r, 3)?,
            subtitle: text(r, 4)?,
            text: text(r, 5)?,
            narrative: text(r, 6)?,
            facts: text(r, 7)?,
            files_modified: text(r, 8)?,
            files_read: text(r, 9)?,
            created_at: text(r, 10)?,
        })
    })
    .map_err(local)?
    .collect::<rusqlite::Result<_>>()
    .map_err(local)
}

/// The strings of a JSON array; text that is not one is a list of itself for facts, and of
/// nothing for paths (a guess at a path is no anchor).
fn list(raw: &str, whole_if_not_json: bool) -> Vec<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return vec![];
    }
    match serde_json::from_str::<Vec<Value>>(raw) {
        Ok(v) => v
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect(),
        Err(_) if whole_if_not_json => vec![raw.to_owned()],
        Err(_) => vec![],
    }
}

/// `path` relative to the repo: as given when relative, else under `roots` (the checkout this
/// runs in), else after the last component named `project` (another checkout of it). None
/// otherwise.
fn relative(path: &str, roots: &[PathBuf], project: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let p = Path::new(&path);
    if !p.is_absolute() && !path.starts_with('/') {
        return Some(path.trim_start_matches("./").to_owned());
    }
    for root in roots {
        if let Ok(rest) = p.strip_prefix(root) {
            return Some(rest.to_string_lossy().replace('\\', "/"));
        }
    }
    let marker = format!("/{project}/");
    path.rfind(&marker)
        .map(|at| path[at + marker.len()..].to_owned())
        .filter(|rest| !rest.is_empty())
}

fn first_line(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
}

/// The item the daemon's route takes for `o`.
pub fn item(o: &Observation, roots: &[PathBuf]) -> Value {
    let summary = [&o.title, &o.text, &o.narrative]
        .iter()
        .map(|t| first_line(t))
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut parts: Vec<String> = Vec::new();
    for t in [&o.subtitle, &o.narrative] {
        if !t.trim().is_empty() {
            parts.push(t.trim().to_owned());
        }
    }
    if o.narrative.trim().is_empty() && !o.text.trim().is_empty() {
        parts.push(o.text.trim().to_owned());
    }
    let facts = list(&o.facts, true);
    if !facts.is_empty() {
        parts.push(
            facts
                .iter()
                .map(|f| format!("- {f}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    let paths = |raw: &str| -> Vec<String> {
        list(raw, false)
            .iter()
            .filter_map(|p| relative(p, roots, &o.project))
            .take(MAX_PATHS)
            .collect()
    };
    json!({
        "key": format!("claude-mem:{}:{}", o.project, o.id),
        "kind_hint": o.kind,
        "summary": clip_chars(summary, MAX_BODY),
        "body": clip_chars(&parts.join("\n\n"), MAX_BODY),
        "paths": paths(&o.files_modified),
        "read_paths": paths(&o.files_read),
        "created_at": o.created_at,
    })
}

/// The checkout this runs in, as written and as the filesystem names it: the task workspace's
/// root (its `.av-task`), else the nearest directory with `.git` or `.jj`, else the directory.
pub fn roots(cwd: &Path) -> Vec<PathBuf> {
    let root = crate::taskfile::find(cwd)
        .map(|(dir, _)| dir)
        .or_else(|| {
            cwd.ancestors()
                .find(|d| d.join(".git").exists() || d.join(".jj").exists())
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| cwd.to_path_buf());
    let mut out = vec![root.clone()];
    if let Ok(real) = root.canonicalize()
        && real != root
    {
        out.push(real);
    }
    out
}

/// `items` in calls of at most `PAGE` items and, but for one larger item alone, `PAGE_BYTES`.
fn pages(items: &[Value]) -> Vec<&[Value]> {
    let mut out = Vec::new();
    let (mut start, mut bytes) = (0, 0);
    for (i, it) in items.iter().enumerate() {
        let size = it.to_string().len() + 1;
        if i > start && (i - start == PAGE || bytes + size > PAGE_BYTES) {
            out.push(&items[start..i]);
            (start, bytes) = (i, 0);
        }
        bytes += size;
    }
    if start < items.len() {
        out.push(&items[start..]);
    }
    out
}

pub struct Run<'a> {
    pub db: &'a Path,
    pub project: &'a str,
    pub repo: &'a str,
    pub limit: usize,
    pub dry_run: bool,
    pub roots: Vec<PathBuf>,
}

pub fn run(client: &Client, r: Run) -> Result<()> {
    let c = open(r.db)?;
    let limit = r.limit.min(MAX_LIMIT);
    if r.limit > MAX_LIMIT {
        eprintln!("av: --limit is at most {MAX_LIMIT}; reading {MAX_LIMIT}");
    }
    let found = read(&c, r.project, limit)?;
    let wal = PathBuf::from(format!("{}-wal", r.db.display()));
    if std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0) {
        eprintln!(
            "av: {} is not empty: notes claude-mem wrote since its last checkpoint are not read \
             (the file is opened immutable). Stop claude-mem's worker and run again to include them.",
            wal.display()
        );
    }
    if found.is_empty() {
        let listed: Vec<String> = projects(&c)?
            .iter()
            .map(|(p, n)| format!("  {p} ({n})"))
            .collect();
        let listed = if listed.is_empty() {
            "  (none: the database holds no observations)".to_owned()
        } else {
            listed.join("\n")
        };
        return Err(local(format!(
            "no claude-mem notes for project {:?} in {}. Projects found:\n{listed}\n\
             Pass the one to import with --project NAME.",
            r.project,
            r.db.display()
        )));
    }
    let items: Vec<Value> = found.iter().map(|o| item(o, &r.roots)).collect();
    let all = projects(&c)?
        .iter()
        .find(|(p, _)| p == r.project)
        .map_or(0, |(_, n)| *n as usize);
    let left_out = match all.saturating_sub(found.len()) {
        0 => String::new(),
        n => format!(
            "{n} older notes were not read (--limit {limit}): pass --limit {} to read {}\n",
            all.min(MAX_LIMIT),
            if all > MAX_LIMIT {
                "the most it takes"
            } else {
                "all"
            }
        ),
    };
    if r.dry_run {
        println!(
            "would import {} notes from claude-mem project {} into {} (newest first; nothing sent):",
            items.len(),
            r.project,
            r.repo
        );
        for it in &items {
            let anchored = it["paths"].as_array().is_some_and(|p| !p.is_empty())
                || it["read_paths"].as_array().is_some_and(|p| !p.is_empty());
            println!(
                "  {}  {}{}",
                it["key"].as_str().unwrap_or_default(),
                it["summary"].as_str().unwrap_or_default(),
                if anchored { "" } else { "  (no file named)" }
            );
        }
        print!("{left_out}");
        return Ok(());
    }
    let (mut imported, mut already, mut unanchored) = (0, 0, 0);
    let mut refused: Vec<Value> = Vec::new();
    let mut task = String::new();
    for page in pages(&items) {
        let a = client.post(
            &format!("/v1/repos/{}/import/notes", r.repo),
            &json!({"source": "claude-mem", "items": page}),
        )?;
        imported += a["imported"].as_u64().unwrap_or(0);
        already += a["already"].as_u64().unwrap_or(0);
        unanchored += a["unanchored"].as_u64().unwrap_or(0);
        refused.extend(a["refused"].as_array().cloned().unwrap_or_default());
        task = a["task"].as_str().unwrap_or_default().to_owned();
    }
    println!(
        "imported {imported} claude-mem notes into {task} as unchecked drafts ({already} imported \
         before, refused {}, {unanchored} with no file main has)",
        refused.len()
    );
    for f in &refused {
        println!(
            "  refused {}: {}",
            f["key"].as_str().unwrap_or_default(),
            f["reason"].as_str().unwrap_or_default()
        );
    }
    print!("{left_out}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_escaped_into_an_immutable_uri() {
        assert_eq!(
            uri_of("/home/a b/x?#%.db"),
            "file:/home/a%20b/x%3F%23%25.db?immutable=1"
        );
        assert_eq!(
            uri_of("C:\\Users\\me\\claude-mem.db"),
            "file:/C:/Users/me/claude-mem.db?immutable=1"
        );
        assert_eq!(
            uri_of("\\\\?\\C:\\Users\\me\\claude-mem.db"),
            "file:/C:/Users/me/claude-mem.db?immutable=1"
        );
    }

    #[test]
    fn a_relative_path_is_made_absolute_first() {
        let here = std::env::current_dir().unwrap().join("claude-mem.db");
        assert_eq!(
            immutable_uri(Path::new("claude-mem.db")).unwrap(),
            immutable_uri(&here).unwrap()
        );
        assert!(
            immutable_uri(&here).unwrap().len() > "file:/claude-mem.db?immutable=1".len(),
            "the working directory is in it"
        );
    }

    #[test]
    fn what_is_sent_is_clipped_to_the_daemons_caps() {
        let o = Observation {
            project: "app".into(),
            title: "t".repeat(MAX_BODY + 50),
            narrative: "n".repeat(MAX_BODY + 50),
            files_modified: serde_json::to_string(
                &(0..MAX_PATHS + 5)
                    .map(|i| format!("src/{i}.rs"))
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
            ..Observation::default()
        };
        let it = item(&o, &[]);
        assert_eq!(it["summary"].as_str().unwrap().chars().count(), MAX_BODY);
        assert_eq!(it["body"].as_str().unwrap().chars().count(), MAX_BODY);
        assert_eq!(it["paths"].as_array().unwrap().len(), MAX_PATHS);
    }

    #[test]
    fn pages_split_by_count_and_by_size() {
        let small: Vec<Value> = (0..PAGE + 1).map(|i| json!({"key": i})).collect();
        let sizes: Vec<usize> = pages(&small).iter().map(|p| p.len()).collect();
        assert_eq!(sizes, vec![PAGE, 1]);
        let big = json!({"body": "x".repeat(PAGE_BYTES / 3)});
        let sizes: Vec<usize> = pages(&vec![big; 5]).iter().map(|p| p.len()).collect();
        assert_eq!(sizes, vec![2, 2, 1]);
    }

    #[test]
    fn paths_are_made_relative_to_the_checkout_or_the_project() {
        let roots = [PathBuf::from("/work/app")];
        assert_eq!(
            relative("src/a.rs", &roots, "app").as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(
            relative("./src/a.rs", &roots, "app").as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(
            relative("/work/app/src/a.rs", &roots, "app").as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(
            relative("/home/u/app/src/a.rs", &roots, "app").as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(relative("/elsewhere/b.rs", &roots, "app"), None);
    }
}
