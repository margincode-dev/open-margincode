//! `av import claude-mem`: claude-mem's SQLite file, built here at test time, read only and
//! brought in as unchecked drafts.

use super::*;
use rusqlite::{Connection, params};

/// The `observations` table as claude-mem 17.3.7 makes it (the columns av reads).
const NEW_SCHEMA: &str = "CREATE TABLE observations (
    id INTEGER PRIMARY KEY, memory_session_id TEXT, project TEXT, text TEXT, type TEXT,
    title TEXT, subtitle TEXT, facts TEXT, narrative TEXT, concepts TEXT, files_read TEXT,
    files_modified TEXT, prompt_number INTEGER, created_at TEXT, created_at_epoch INTEGER,
    content_hash TEXT, merged_into_project TEXT, agent_type TEXT)";

/// An older database: no title, facts, narrative or file lists.
const OLD_SCHEMA: &str = "CREATE TABLE observations (
    id INTEGER PRIMARY KEY, project TEXT, text TEXT, type TEXT, created_at TEXT)";

struct Obs<'a> {
    id: i64,
    project: &'a str,
    title: &'a str,
    narrative: &'a str,
    facts: &'a str,
    modified: &'a str,
    read: &'a str,
    epoch: i64,
}

fn obs<'a>(id: i64, project: &'a str, title: &'a str) -> Obs<'a> {
    Obs {
        id,
        project,
        title,
        narrative: "",
        facts: "[]",
        modified: "[]",
        read: "[]",
        epoch: 1_767_225_600 + id,
    }
}

fn new_db(dir: &Path, rows: &[Obs]) -> PathBuf {
    let path = dir.join("claude-mem.db");
    let c = Connection::open(&path).unwrap();
    c.execute(NEW_SCHEMA, []).unwrap();
    for o in rows {
        c.execute(
            "INSERT INTO observations (id, project, type, title, subtitle, narrative, facts,
               files_read, files_modified, created_at, created_at_epoch)
             VALUES (?1, ?2, 'discovery', ?3, 'A subtitle', ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                o.id,
                o.project,
                o.title,
                o.narrative,
                o.facts,
                o.read,
                o.modified,
                format!("2026-11-02T10:00:{:02}.000Z", o.id % 60),
                o.epoch
            ],
        )
        .unwrap();
    }
    path
}

fn records(d: &Daemon) -> Vec<serde_json::Value> {
    let tasks = get_json(d, "/v1/tasks?repo=demo&status=merged");
    let Some(t) = tasks["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["owner_agent"] == "claude-mem")
    else {
        return vec![];
    };
    let id = t["id"].as_str().unwrap();
    get_json(d, &format!("/v1/tasks/{id}/records"))["records"]
        .as_array()
        .unwrap()
        .clone()
}

fn summary_of<'a>(recs: &'a [serde_json::Value], start: &str) -> &'a serde_json::Value {
    recs.iter()
        .find(|r| r["summary"].as_str().unwrap().starts_with(start))
        .unwrap_or_else(|| panic!("{start}: {recs:?}"))
}

fn anchor_paths(r: &serde_json::Value) -> Vec<&str> {
    r["anchors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["path"].as_str().unwrap())
        .collect()
}

#[test]
fn notes_of_the_repos_project_arrive_as_drafts_and_a_second_run_adds_nothing() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let abs = serde_json::json!([ws.join("app/greeter.py")]).to_string();
    let mut greeter = obs(1, "demo", "Greeter keeps the name as given");
    greeter.modified = &abs;
    greeter.narrative = "The greeter returns the name untouched.";
    greeter.facts = "[\"hello returns name\", \"no formatting\"]";
    let mut elsewhere = obs(2, "demo", "README names the demo");
    // another checkout of the same project, and a file main does not have
    elsewhere.modified = "[\"/home/someone/demo/README.md\", \"/tmp/x/gone.py\"]";
    let mut broken = obs(3, "demo", "Facts that are not JSON");
    broken.facts = "not json at all";
    broken.modified = "[\"app/greeter.py\"";
    broken.read = "[\"app/greeter.py\"]";
    let mut private = obs(4, "demo", "Greeter <private>for Initech</private> is plain");
    private.narrative = "<private>Initech asked</private> Nothing else.";
    let fake_key = format!("{}_{}", "ghp", "aB3".repeat(12));
    let title = format!("Deploy with {fake_key}");
    let keyed = obs(5, "demo", &title);
    let path = new_db(
        dir.path(),
        &[
            greeter,
            elsewhere,
            broken,
            private,
            keyed,
            obs(6, "other", "Another project's note"),
        ],
    );
    let db = path.to_str().unwrap();
    let before = std::fs::read(&path).unwrap();
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();

    let printed = ok(av(&d, &ws, &["import", "claude-mem", "--db", db]));
    assert!(printed.contains("imported 4"), "{printed}");
    assert!(printed.contains("refused 1"), "{printed}");
    assert!(printed.contains("claude-mem:demo:5"), "{printed}");
    assert!(!printed.contains(&fake_key), "never echoed: {printed}");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "the file is only read"
    );
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), mtime);
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["claude-mem.db"], "no journal or shm written");

    let recs = records(&d);
    assert_eq!(recs.len(), 4, "{recs:?}");
    for r in &recs {
        assert_eq!(r["draft"], true, "{r}");
        assert_eq!(r["author_agent"], "claude-mem", "{r}");
    }
    let g = summary_of(&recs, "Greeter keeps");
    assert_eq!(
        anchor_paths(g),
        vec!["app/greeter.py"],
        "absolute made relative"
    );
    let body = g["body"].as_str().unwrap();
    assert!(
        body.starts_with("A subtitle\n\nThe greeter returns"),
        "{body}"
    );
    assert!(
        body.contains("- hello returns name\n- no formatting"),
        "{body}"
    );
    assert!(
        body.ends_with("claude-mem observation demo:1, discovery, 2026-11-02T10:00:01.000Z"),
        "{body}"
    );
    let readme = summary_of(&recs, "README names");
    assert_eq!(anchor_paths(readme), vec!["README.md"], "{readme}");
    let b = summary_of(&recs, "Facts that are not JSON");
    assert!(
        b["body"].as_str().unwrap().contains("- not json at all"),
        "{b}"
    );
    assert_eq!(anchor_paths(b), vec!["app/greeter.py"], "files read: {b}");
    let p = summary_of(&recs, "Greeter [private]");
    assert!(!p.to_string().contains("Initech"), "{p}");

    let again = ok(av(&d, &ws, &["import", "claude-mem", "--db", db]));
    assert!(again.contains("imported 0"), "{again}");
    assert!(again.contains("4 imported before"), "{again}");
    assert_eq!(records(&d).len(), 4);
}

#[test]
fn a_dry_run_sends_nothing_and_no_match_lists_the_projects() {
    let (d, ws, scratch) = started();
    let dir = TempDir::new().unwrap();
    let db = new_db(
        dir.path(),
        &[
            obs(1, "demo", "Greeter keeps the name"),
            obs(2, "other", "Other note one"),
            obs(3, "other", "Other note two"),
            obs(4, "third", "Third note"),
        ],
    );
    let db = db.to_str().unwrap();
    let dry = ok(av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", db, "--dry-run"],
    ));
    assert!(dry.contains("would import 1"), "{dry}");
    assert!(dry.contains("Greeter keeps the name"), "{dry}");
    assert!(records(&d).is_empty(), "a dry run sends nothing");

    // outside a task workspace, with the repo named
    let o = av(
        &d,
        scratch.path(),
        &[
            "import",
            "claude-mem",
            "--db",
            db,
            "--repo",
            "demo",
            "--project",
            "nope",
        ],
    );
    assert!(!o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(e.contains("other (2)") && e.contains("third (1)"), "{e}");
    assert!(e.contains("--project"), "{e}");
    assert!(records(&d).is_empty());
}

#[test]
fn newest_first_up_to_the_limit_and_paged_past_500() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("claude-mem.db");
    let c = Connection::open(&path).unwrap();
    c.execute(NEW_SCHEMA, []).unwrap();
    c.execute_batch("BEGIN").unwrap();
    for id in 1..=520 {
        c.execute(
            "INSERT INTO observations (id, project, type, title, created_at, created_at_epoch)
             VALUES (?1, 'demo', 'change', ?2, '2026-11-02', ?3)",
            params![id, format!("Note number {id}"), 1_767_225_600 + id],
        )
        .unwrap();
    }
    c.execute_batch("COMMIT").unwrap();
    drop(c);
    let db = path.to_str().unwrap();
    let printed = ok(av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", db, "--limit", "2"],
    ));
    assert!(
        printed.contains("518 older notes") && printed.contains("--limit 520"),
        "{printed}"
    );
    let dry = ok(av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", db, "--dry-run"],
    ));
    assert!(dry.contains("20 older notes"), "{dry}");
    let mut got: Vec<String> = records(&d)
        .iter()
        .map(|r| r["summary"].as_str().unwrap().to_owned())
        .collect();
    got.sort();
    assert_eq!(got, vec!["Note number 519", "Note number 520"]);
    let printed = ok(av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", db, "--limit", "600"],
    ));
    assert!(printed.contains("imported 518"), "{printed}");
    assert!(!printed.contains("older notes"), "all were read: {printed}");
    assert_eq!(records(&d).len(), 520);
}

#[test]
fn a_limit_of_zero_is_refused_before_the_database_is_read() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let db = new_db(dir.path(), &[obs(1, "demo", "Greeter keeps the name")]);
    let o = av(
        &d,
        &ws,
        &[
            "import",
            "claude-mem",
            "--db",
            db.to_str().unwrap(),
            "--limit",
            "0",
        ],
    );
    assert!(!o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(e.contains("--limit"), "{e}");
    assert!(e.contains("at least 1"), "{e}");
    assert!(!e.contains("no claude-mem notes"), "{e}");
    assert!(records(&d).is_empty());
}

#[test]
fn an_old_database_and_a_missing_one() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("old.db");
    let c = Connection::open(&path).unwrap();
    // a WAL database: opened read-only but not immutable, SQLite would add -wal and -shm files
    c.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))
        .unwrap();
    c.execute(OLD_SCHEMA, []).unwrap();
    c.execute(
        "INSERT INTO observations VALUES (1, 'demo', 'Greeter returns the name\nas it was given', 'discovery', '2026-01-05')",
        [],
    )
    .unwrap();
    drop(c);
    let printed = ok(av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", path.to_str().unwrap()],
    ));
    assert!(printed.contains("imported 1"), "{printed}");
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["old.db"], "nothing written beside it");
    let recs = records(&d);
    assert_eq!(recs[0]["summary"], "Greeter returns the name");
    assert!(
        recs[0]["body"]
            .as_str()
            .unwrap()
            .contains("as it was given"),
        "{}",
        recs[0]
    );

    let missing = dir.path().join("none.db");
    let o = av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", missing.to_str().unwrap()],
    );
    assert!(!o.status.success());
    assert!(err(&o).contains("none.db"), "{}", err(&o));
    assert!(!missing.exists(), "a missing database is not made");
}

#[test]
fn a_relative_db_path_is_read_from_the_working_directory() {
    let (d, _ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    new_db(dir.path(), &[obs(1, "demo", "Greeter keeps the name")]);
    let dry = ok(av(
        &d,
        dir.path(),
        &[
            "import",
            "claude-mem",
            "--db",
            "claude-mem.db",
            "--repo",
            "demo",
            "--dry-run",
        ],
    ));
    assert!(dry.contains("would import 1"), "{dry}");
}

#[test]
fn a_wal_that_is_not_empty_is_named_when_no_note_matches_too() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let path = new_db(dir.path(), &[obs(1, "other", "Other note")]);
    std::fs::write(dir.path().join("claude-mem.db-wal"), b"not empty").unwrap();
    let o = av(
        &d,
        &ws,
        &["import", "claude-mem", "--db", path.to_str().unwrap()],
    );
    assert!(!o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(e.contains("claude-mem.db-wal is not empty"), "{e}");
    assert!(e.contains("other (1)"), "{e}");
}

#[test]
fn large_notes_are_clipped_and_paged_by_size() {
    let (d, ws, _scratch) = started();
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("claude-mem.db");
    let c = Connection::open(&path).unwrap();
    c.execute(NEW_SCHEMA, []).unwrap();
    // six bytes a character in JSON: 200 of these, clipped, are 19 MB, more than one request takes
    let long = "\u{1}".repeat(12_000);
    let crabs = "\u{1F980}".repeat(12_000);
    c.execute_batch("BEGIN").unwrap();
    for id in 1..=205 {
        let text = if id > 200 { &crabs } else { &long };
        c.execute(
            "INSERT INTO observations (id, project, type, title, narrative, created_at,
               created_at_epoch)
             VALUES (?1, 'demo', 'change', ?2, ?3, '2026-11-02', ?4)",
            params![id, format!("Note {id} {text}"), text, 1_767_225_600 + id],
        )
        .unwrap();
    }
    c.execute_batch("COMMIT").unwrap();
    drop(c);
    let printed = ok(av(
        &d,
        &ws,
        &[
            "import",
            "claude-mem",
            "--db",
            path.to_str().unwrap(),
            "--limit",
            "600",
        ],
    ));
    assert!(printed.contains("imported 205"), "{printed}");
    let recs = records(&d);
    assert_eq!(recs.len(), 205);
    for r in &recs {
        let body = r["body"].as_str().unwrap();
        assert!(
            body.chars().count() < 16_200,
            "clipped: {}",
            body.chars().count()
        );
        assert!(
            body.lines()
                .last()
                .unwrap()
                .starts_with("claude-mem observation demo:"),
            "{}",
            body.lines().last().unwrap()
        );
    }
}
