//! Agent sessions and the records the pre-read hook showed in them (`agent_sessions`,
//! `record_shows`).

use margincode_core::*;
use margincode_store::PgStore;
use margincode_testutil::TestDb;

async fn store() -> (TestDb, PgStore) {
    let db = TestDb::new().await;
    let store = PgStore::connect(&db.url).await.unwrap();
    (db, store)
}

async fn task(s: &PgStore, repo: &str, title: &str) -> Task {
    s.create_task(NewTask {
        repo: repo.into(),
        title: title.into(),
        goal: "goal".into(),
        owner_agent: "claude".into(),
    })
    .await
    .unwrap()
}

async fn note(s: &PgStore, t: &Task, summary: &str) -> RecordId {
    s.add_record(NewRecord {
        task_id: t.id,
        kind: RecordKind::Note,
        summary: summary.into(),
        body: String::new(),
        change_id: None,
        supersedes: None,
        author_agent: "claude".into(),
        anchors: vec![],
        draft: false,
        source: None,
        outside: None,
    })
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn a_session_keeps_its_first_seen_and_a_later_value_never_erases_an_earlier_one() {
    let (_db, s) = store().await;
    let t = task(&s, "demo", "a").await;
    s.note_session(t.id, "s-1", Some("claude-code"), None)
        .await
        .unwrap();
    s.note_session(t.id, "s-1", None, Some("claude-opus-5"))
        .await
        .unwrap();
    let first = s.sessions("demo", 30, 500).await.unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].tool.as_deref(), Some("claude-code"));
    assert_eq!(first[0].model.as_deref(), Some("claude-opus-5"));

    s.note_session(t.id, "s-1", Some("codex"), None)
        .await
        .unwrap();
    let again = s.sessions("demo", 30, 500).await.unwrap();
    assert_eq!(again.len(), 1);
    assert_eq!(
        again[0].tool.as_deref(),
        Some("codex"),
        "a later value wins"
    );
    assert_eq!(again[0].model.as_deref(), Some("claude-opus-5"));
    assert_eq!(again[0].first_seen, first[0].first_seen);
    assert!(again[0].last_seen >= first[0].last_seen);
    assert_eq!(again[0].task_id, t.id);
    assert_eq!(again[0].session, "s-1");
}

#[tokio::test]
async fn shown_records_count_once_per_session_and_sessions_stay_in_their_repo() {
    let (_db, s) = store().await;
    let writer = task(&s, "demo", "writer").await;
    let (a, b) = (
        note(&s, &writer, "one").await,
        note(&s, &writer, "two").await,
    );
    let reader = task(&s, "demo", "reader").await;
    s.note_session(reader.id, "s-1", Some("cursor"), None)
        .await
        .unwrap();
    s.note_shown(reader.id, "s-1", "app/a.py", &[a, b])
        .await
        .unwrap();
    s.note_shown(reader.id, "s-1", "app/b.py", &[a])
        .await
        .unwrap();
    s.note_shown(reader.id, "s-1", "app/b.py", &[])
        .await
        .unwrap();
    let other = task(&s, "elsewhere", "other").await;
    s.note_session(other.id, "s-9", None, None).await.unwrap();

    let rows = s.sessions("demo", 30, 500).await.unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].shown, 2);
    let paths: Vec<(String,)> =
        sqlx::query_as("SELECT path FROM record_shows WHERE record_id = $1")
            .bind(a.0)
            .fetch_all(s.pool())
            .await
            .unwrap();
    assert_eq!(
        paths,
        vec![("app/a.py".to_owned(),)],
        "the first show stays"
    );
    assert_eq!(s.sessions("elsewhere", 30, 500).await.unwrap().len(), 1);

    sqlx::query("UPDATE agent_sessions SET last_seen = now() - interval '40 days'")
        .execute(s.pool())
        .await
        .unwrap();
    assert!(s.sessions("demo", 30, 500).await.unwrap().is_empty());
    assert_eq!(s.sessions("demo", 41, 500).await.unwrap().len(), 1);
}

#[tokio::test]
async fn outside_marks_gather_kinds_and_tools_and_keep_the_first_time() {
    let (_db, s) = store().await;
    let t = task(&s, "demo", "a").await;
    let row = |all: Vec<margincode_core::provenance::SessionOutside>, id: &str| {
        all.into_iter().find(|r| r.session == id)
    };
    assert!(s.task_outside(t.id).await.unwrap().is_empty());
    s.note_session(t.id, "s-1", Some("claude-code"), None)
        .await
        .unwrap();
    let none = row(s.task_outside(t.id).await.unwrap(), "s-1").unwrap();
    assert_eq!(none.tool.as_deref(), Some("claude-code"));
    assert!(none.kinds.is_empty());
    assert!(!none.outside_hook, "until its start hook says so");
    s.note_outside_hook(t.id, "s-1").await.unwrap();
    s.note_session(t.id, "s-1", Some("claude-code"), None)
        .await
        .unwrap();
    assert!(
        row(s.task_outside(t.id).await.unwrap(), "s-1")
            .unwrap()
            .outside_hook,
        "kept by a later context request"
    );

    s.note_outside(t.id, "s-1", "web", None).await.unwrap();
    s.note_outside(t.id, "s-1", "mcp", Some("mcp__web__fetch"))
        .await
        .unwrap();
    s.note_outside(t.id, "s-1", "web", None).await.unwrap();
    s.note_outside(t.id, "s-1", "mcp", Some("mcp__web__fetch"))
        .await
        .unwrap();
    let marked = row(s.task_outside(t.id).await.unwrap(), "s-1").unwrap();
    assert_eq!(marked.kinds, vec!["mcp", "web"], "sorted, each once");
    let rows = s.sessions("demo", 30, 500).await.unwrap();
    assert_eq!(rows[0].outside_kinds, vec!["mcp", "web"]);
    assert_eq!(rows[0].outside_tools, vec!["mcp__web__fetch"]);
    let (first, last) = (
        rows[0].outside_first.unwrap(),
        rows[0].outside_last.unwrap(),
    );
    assert!(first <= last);
    assert_eq!(
        rows[0].tool.as_deref(),
        Some("claude-code"),
        "a mark keeps the tool"
    );

    // a mark alone makes the session's row; an MCP session's row is listed too
    s.note_outside(t.id, "s-2", "download", None).await.unwrap();
    s.note_session(t.id, "mcp-0123456789abcdef", Some("codex"), None)
        .await
        .unwrap();
    let all = s.task_outside(t.id).await.unwrap();
    assert_eq!(all.len(), 3, "{all:?}");
    let alone = row(all.clone(), "s-2").unwrap();
    assert_eq!(
        (alone.tool, alone.kinds, alone.outside_hook),
        (None, vec!["download".to_owned()], false)
    );
    assert!(row(all, "mcp-0123456789abcdef").is_some());
}

#[tokio::test]
async fn a_record_keeps_its_source_and_tells_unknown_from_none_seen() {
    let (_db, s) = store().await;
    let t = task(&s, "demo", "a").await;
    let with = |source: Option<&str>, outside: Option<Vec<String>>| NewRecord {
        task_id: t.id,
        kind: RecordKind::Note,
        summary: "a note".into(),
        body: String::new(),
        change_id: None,
        supersedes: None,
        author_agent: "claude".into(),
        anchors: vec![],
        draft: false,
        source: source.map(str::to_owned),
        outside,
    };
    let unknown = s.add_record(with(None, None)).await.unwrap();
    let none = s.add_record(with(Some("cli"), Some(vec![]))).await.unwrap();
    let kinds = s
        .add_record(with(
            Some("mcp"),
            Some(vec!["web".into(), "download".into()]),
        ))
        .await
        .unwrap();
    let read = |id: RecordId| {
        let s = &s;
        async move { s.get_record(id).await.unwrap() }
    };
    let u = read(unknown.id).await;
    assert_eq!((u.source, u.outside), (None, None));
    let n = read(none.id).await;
    assert_eq!(
        (n.source.as_deref(), n.outside),
        (Some("cli"), Some(vec![]))
    );
    let k = read(kinds.id).await;
    assert_eq!(k.source.as_deref(), Some("mcp"));
    assert_eq!(
        k.outside,
        Some(vec!["download".to_owned(), "web".to_owned()]),
        "stored sorted"
    );
    let listed = s.task_records(t.id).await.unwrap();
    assert_eq!(listed.iter().filter(|r| r.outside.is_some()).count(), 2);
}
