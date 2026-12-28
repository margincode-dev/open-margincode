//! Text inside `<private>` ... `</private>` is never stored: each row is read back to prove it.

use margincode_core::routing::{DEFAULT_RESERVE_SECS, NewBacklogItem, NewTarget};
use margincode_core::*;
use margincode_store::{NewVerdict, PgStore};
use margincode_testutil::TestDb;
use serde_json::json;

const HIDDEN: &str = "the client is Initech";

/// A fake GitHub token made at run time, so no key-shaped literal is in the repository.
fn fake_token() -> String {
    format!("{}_{}", "ghp", "aB3".repeat(12))
}

fn private(text: &str) -> String {
    format!("<private>{text}</private>")
}

/// Every text column of `table` joined, so one `contains` covers the whole row set.
async fn all_text(s: &PgStore, table: &str) -> String {
    let sql = format!("SELECT coalesce(string_agg(t::text, ' '), '') FROM {table} t");
    sqlx::query_scalar(&sql).fetch_one(s.pool()).await.unwrap()
}

async fn assert_nowhere(s: &PgStore, tables: &[&str], hidden: &str) {
    for table in tables {
        let text = all_text(s, table).await;
        assert!(!text.contains(hidden), "{table} holds private text: {text}");
    }
}

fn new_task(title: &str, goal: &str) -> NewTask {
    NewTask {
        repo: "demo".into(),
        title: title.into(),
        goal: goal.into(),
        owner_agent: "claude".into(),
    }
}

fn note(task: TaskId, summary: &str, body: &str) -> NewRecord {
    NewRecord {
        task_id: task,
        kind: RecordKind::Note,
        summary: summary.into(),
        body: body.into(),
        change_id: None,
        supersedes: None,
        author_agent: "claude".into(),
        anchors: vec![],
        draft: false,
        source: None,
        outside: None,
    }
}

#[tokio::test]
async fn a_record_keeps_no_private_text_and_a_key_inside_is_not_refused() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let t = s.create_task(new_task("Auth", "goal")).await.unwrap();
    let summary = format!("login fails for {}", private(HIDDEN));
    let body = format!("use {} to reproduce", private(&fake_token()));
    let r = s.add_record(note(t.id, &summary, &body)).await.unwrap();
    assert_eq!(r.summary, "login fails for [private]");
    assert_eq!(r.body, "use [private] to reproduce");
    let (_, r2) = s
        .transition_with_record(
            t.id,
            lifecycle::Event::Handoff,
            note(
                t.id,
                &summary,
                &format!(r#"{{"done":"{}"}}"#, private(HIDDEN)),
            ),
        )
        .await
        .unwrap();
    assert_eq!(r2.body, r#"{"done":"[private]"}"#);
    let token = fake_token();
    for hidden in [HIDDEN, &token[4..]] {
        assert_nowhere(&s, &["records", "outbox", "events"], hidden).await;
    }
}

#[tokio::test]
async fn a_record_whose_summary_is_all_private_is_refused() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let t = s.create_task(new_task("Auth", "goal")).await.unwrap();
    let e = s
        .add_record(note(t.id, &private(HIDDEN), "body"))
        .await
        .unwrap_err();
    assert!(matches!(e, AvError::Invalid(_)), "{e}");
    assert!(!e.to_string().contains(HIDDEN), "{e}");
    assert_eq!(s.task_records(t.id).await.unwrap().len(), 0);
}

#[tokio::test]
async fn a_task_keeps_no_private_text_and_an_all_private_goal_is_refused() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let t = s
        .create_task(new_task(
            &format!("Fix {}", private("Initech")),
            &format!("make login work; {}", private(HIDDEN)),
        ))
        .await
        .unwrap();
    assert_eq!(t.title, "Fix [private]");
    assert_eq!(t.goal, "make login work; [private]");
    assert!(!t.slug.contains("initech"), "{}", t.slug);
    assert_nowhere(&s, &["tasks", "events"], "Initech").await;

    let e = s
        .create_task(new_task("Fix", &private(HIDDEN)))
        .await
        .unwrap_err();
    assert!(matches!(e, AvError::Invalid(_)), "{e}");
    assert_eq!(s.list_tasks(None, None, 10).await.unwrap().len(), 1);
}

fn item(title: &str, goal: &str, why: &str) -> NewBacklogItem {
    NewBacklogItem {
        repo: "demo".into(),
        title: title.into(),
        goal: goal.into(),
        needs: vec![],
        prefer: None,
        priority: 0,
        reserve_secs: DEFAULT_RESERVE_SECS,
        posted_by: "me".into(),
        after: vec![],
        target: None,
        propose: false,
        why: Some(why.into()),
    }
}

#[tokio::test]
async fn a_backlog_item_keeps_no_private_text() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let p = private(HIDDEN);
    let e = s
        .post_backlog(item(
            &format!("Fix {p}"),
            &format!("goal {p}"),
            &format!("why {p}"),
        ))
        .await
        .unwrap();
    assert_eq!(
        (e.item.title.as_str(), e.item.goal.as_str()),
        ("Fix [private]", "goal [private]")
    );
    assert_nowhere(&s, &["backlog", "events"], HIDDEN).await;
    let refused = s.post_backlog(item("Fix", &p, "")).await.unwrap_err();
    assert!(matches!(refused, AvError::Invalid(_)), "{refused}");
}

#[tokio::test]
async fn a_target_keeps_no_private_text() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let p = private(HIDDEN);
    let t = s
        .add_target(NewTarget {
            repo: "demo".into(),
            title: format!("Ship {p}"),
            detail: format!("for {p}"),
            due: None,
            created_by: "me".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        (t.title.as_str(), t.detail.as_str()),
        ("Ship [private]", "for [private]")
    );
    assert_nowhere(&s, &["targets"], HIDDEN).await;
}

#[tokio::test]
async fn a_verdict_reason_keeps_no_private_text() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let t = s.create_task(new_task("Auth", "goal")).await.unwrap();
    let rec = s.add_record(note(t.id, "a note", "")).await.unwrap();
    let reason = format!("stale, {}", private(HIDDEN));
    s.insert_verdict(NewVerdict {
        record: rec.id,
        verdict: "confirmed",
        reason: &reason,
        canonical: None,
        retracts: None,
        evidence: json!([]),
        anchor_hashes: json!([]),
        author_agent: "dreamer",
        dream: None,
        convention: None,
        against: None,
    })
    .await
    .unwrap();
    assert_nowhere(&s, &["record_verdicts"], HIDDEN).await;
}

#[tokio::test]
async fn a_check_output_is_program_output_and_is_stored_whole_but_its_keys() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    // an unclosed tag a program printed (HTML, a fixture) must not hide the rest of the log
    let output = format!(
        "<html><private>\nleaked {}\nFAILED test_login",
        fake_token()
    );
    s.add_check(
        "demo",
        &CheckRow {
            change: "c1".into(),
            command: "cargo test".into(),
            exit_code: 1,
            output_tail: output.clone(),
            runner: "runner".into(),
            at: chrono::Utc::now(),
        },
    )
    .await
    .unwrap();
    let stored = s.checks_for("demo", &["c1".into()]).await.unwrap();
    assert_eq!(
        stored[0].output_tail,
        "<html><private>\nleaked [removed: looks like a GitHub token]\nFAILED test_login"
    );
}

#[tokio::test]
async fn a_task_keeps_only_the_characters_a_person_can_see() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let unseen = "\u{200b}\u{e0041}\u{202e}";
    let t = s
        .create_task(new_task(
            &format!("Fix{unseen} it"),
            &format!("One{unseen} word"),
        ))
        .await
        .unwrap();
    assert_eq!((t.title.as_str(), t.goal.as_str()), ("Fix it", "One word"));
}
