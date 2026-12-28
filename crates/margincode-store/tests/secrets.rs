use margincode_core::routing::{DEFAULT_RESERVE_SECS, NewBacklogItem, NewTarget};
use margincode_core::*;
use margincode_store::PgStore;
use margincode_testutil::TestDb;

/// A fake GitHub token made at run time, so no key-shaped literal is in the repository.
fn fake_token() -> String {
    format!("{}_{}", "ghp", "aB3".repeat(12))
}

fn task(title: &str, goal: &str) -> NewTask {
    NewTask {
        repo: "demo".into(),
        title: title.into(),
        goal: goal.into(),
        owner_agent: "claude".into(),
    }
}

fn note(task: TaskId, body: &str) -> NewRecord {
    NewRecord {
        task_id: task,
        kind: RecordKind::Note,
        summary: "how the client authenticates".into(),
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

fn refused_without_the_text(e: AvError) {
    let msg = e.to_string();
    assert!(matches!(e, AvError::Invalid(_)), "{msg}");
    assert!(msg.contains("a GitHub token"), "{msg}");
    assert!(!msg.contains(&fake_token()[..10]), "{msg}");
}

async fn outbox_rows(s: &PgStore) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM outbox")
        .fetch_one(s.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_record_holding_a_key_is_refused_and_nothing_is_written() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let t = s.create_task(task("Auth", "goal")).await.unwrap();
    s.add_record(note(t.id, "plain")).await.unwrap();
    let before = (
        s.task_records(t.id).await.unwrap().len(),
        outbox_rows(&s).await,
    );

    let body = format!("export GH_TOKEN={}", fake_token());
    refused_without_the_text(s.add_record(note(t.id, &body)).await.unwrap_err());
    let e = s
        .transition_with_record(t.id, lifecycle::Event::Handoff, note(t.id, &body))
        .await
        .unwrap_err();
    refused_without_the_text(e);

    assert_eq!(
        (
            s.task_records(t.id).await.unwrap().len(),
            outbox_rows(&s).await
        ),
        before
    );
    assert_eq!(s.get_task(t.id).await.unwrap().status, TaskStatus::Open);
}

#[tokio::test]
async fn a_task_or_backlog_item_holding_a_key_is_refused() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let goal = format!("use {} to push", fake_token());
    refused_without_the_text(s.create_task(task("Push", &goal)).await.unwrap_err());
    assert!(s.list_tasks(None, None, 10).await.unwrap().is_empty());
    let item = NewBacklogItem {
        repo: "demo".into(),
        title: "Push".into(),
        goal,
        needs: vec![],
        prefer: None,
        priority: 0,
        reserve_secs: DEFAULT_RESERVE_SECS,
        posted_by: "me".into(),
        after: vec![],
        target: None,
        propose: false,
        why: None,
    };
    refused_without_the_text(s.post_backlog(item).await.unwrap_err());
    assert!(s.list_backlog(None, None).await.unwrap().is_empty());
}

fn target(title: &str, detail: &str) -> NewTarget {
    NewTarget {
        repo: "demo".into(),
        title: title.into(),
        detail: detail.into(),
        due: None,
        created_by: "me".into(),
    }
}

#[tokio::test]
async fn a_target_holding_a_key_in_its_title_or_detail_is_refused() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url).await.unwrap();
    let key = format!("use {} to push", fake_token());
    refused_without_the_text(s.add_target(target(&key, "")).await.unwrap_err());
    refused_without_the_text(s.add_target(target("Ship v1", &key)).await.unwrap_err());
    assert!(s.list_targets(None, None).await.unwrap().is_empty());

    let off = s.clone().with_record_secret_check(false);
    let t = off.add_target(target("Ship v1", &key)).await.unwrap();
    assert_eq!(t.detail, key);
}

#[tokio::test]
async fn with_the_check_off_a_key_shaped_record_is_stored() {
    let db = TestDb::new().await;
    let s = PgStore::connect(&db.url)
        .await
        .unwrap()
        .with_record_secret_check(false);
    let goal = format!("the format of {}", fake_token());
    let t = s.create_task(task("Formats", &goal)).await.unwrap();
    let r = s.add_record(note(t.id, &goal)).await.unwrap();
    assert_eq!(r.body, goal);
}

fn check(output: &str) -> CheckRow {
    CheckRow {
        change: "c1".into(),
        command: "cargo test".into(),
        exit_code: 1,
        output_tail: output.into(),
        runner: "runner".into(),
        at: chrono::Utc::now(),
    }
}

#[tokio::test]
async fn a_check_output_is_blanked_not_refused_and_kept_with_the_check_off() {
    let db = TestDb::new().await;
    let on = PgStore::connect(&db.url).await.unwrap();
    let off = on.clone().with_record_secret_check(false);
    let output = format!("ok 1\nleaked {} in a fixture\nFAILED", fake_token());

    assert_eq!(
        on.blank_secrets(&output),
        "ok 1\nleaked [removed: looks like a GitHub token] in a fixture\nFAILED"
    );
    assert_eq!(off.blank_secrets(&output), output);

    on.add_check("demo", &check(&output)).await.unwrap();
    let stored = on.checks_for("demo", &["c1".into()]).await.unwrap();
    assert!(
        !stored[0].output_tail.contains(&fake_token()[4..]),
        "{stored:?}"
    );
    assert!(
        stored[0]
            .output_tail
            .contains("[removed: looks like a GitHub token]")
    );

    off.add_check("demo", &check(&output)).await.unwrap();
    let stored = off.checks_for("demo", &["c1".into()]).await.unwrap();
    assert_eq!(stored[0].output_tail, output);
}
