//! A note a person removed (`remove.rs`) and an older export that still holds it
//! (`import_records.rs`): its words stay out.

use crate::common::*;
use crate::export::{post, verdict};
use crate::import_records::{agreed, edited, exported, import, named, rows, send};
use crate::remove::{WORD, remove, tables_with, write};

fn nowhere() -> Vec<String> {
    vec![]
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_file_does_not_bring_a_removed_note_back() {
    let e = env().await;
    let t = start_task(&e, "First work").await;
    let secret = format!("the staging password is {WORD}");
    let r = write(
        &e,
        &t,
        json!({"summary": secret, "body": format!("Use {WORD}.")}),
    )
    .await;
    agreed(&e, verdict(&r, "disputed", WORD)).await;
    // held there for a reason that says what it is about
    let file = edited(&exported(&e, "demo").await, |all| {
        let r = named(all, &secret);
        r["held"] = json!(true);
        r["held_reason"] = json!(format!("held by a person: {WORD} is a password"));
    });
    let n = file.lines().count() - 2;
    remove(&e, &r).await;
    let before = rows(&e).await;

    let said = import(&e, &file).await;
    assert_eq!(tables_with(&e, WORD).await, nowhere(), "{said}");
    assert_eq!(rows(&e).await, before, "nothing is written: {said}");
    assert_eq!(said["removed"], 1, "{said}");
    assert_eq!(said["already"], n - 1, "{said}");
    assert_eq!(said["held"], 0, "{said}");
    assert_eq!(said["verdicts"], 0, "{said}");
    let (_, held) = call(&e.app, "GET", "/v1/repos/demo/held", None).await;
    assert_eq!(held["held"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_copy_with_an_id_of_its_own_stays_removed() {
    let e = env().await;
    let t = start_task(&e, "First work").await;
    let secret = format!("the staging password is {WORD}");
    write(&e, &t, json!({"summary": secret})).await;
    let copy = json!({"name": "copy", "git_source": e.src_path});
    post(&e, "/v1/repos", copy).await;
    let file = exported(&e, "demo").await;
    send(&e, "copy", "", &file).await;
    let there = async || -> Vec<uuid::Uuid> {
        sqlx::query_scalar(
            "SELECT r.id FROM records r JOIN tasks t ON t.id = r.task_id
              WHERE t.repo = 'copy' AND r.summary = $1",
        )
        .bind(&secret)
        .fetch_all(e.store.pool())
        .await
        .unwrap()
    };
    let twin = there().await;
    assert_eq!(twin.len(), 1, "it has another id in the second project");
    remove(&e, &json!({"id": twin[0]})).await;

    let (_, said) = send(&e, "copy", "", &file).await;
    assert_eq!(there().await, Vec::<uuid::Uuid>::new(), "{said}");
    assert_eq!(said["added"], 0, "{said}");
    assert_eq!(said["removed"], 1, "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_note_both_computers_read_from_the_same_source_stays_removed() {
    let (a, b) = (env().await, env().await);
    let rules = format!("# Demo\n\nA greeter.\n\n## Login {WORD}\n\nUse {WORD}.\n");
    std::fs::write(a.src_path.join("CLAUDE.md"), rules).unwrap();
    git(&a.src_path, &["add", "-A"]);
    let message = format!(
        "Log in with a password\n\nThe staging password is {WORD}, since the greeter needs one \
         to say hello to people it knows."
    );
    git(&a.src_path, &["commit", "-qm", &message]);
    let items = json!({"source": "claude-mem", "items": [
        {"key": "claude-mem:both:7", "kind_hint": "discovery", "summary": format!("login {WORD}"),
         "body": "", "paths": [], "created_at": "2026-11-02T10:00:00.000Z"}]});
    for e in [&a, &b] {
        let both = json!({"name": "both", "git_source": a.src_path});
        post(e, "/v1/repos", both).await;
        let what = json!({"rules": true, "mine": 50});
        post(e, "/v1/repos/both/seed", what).await;
        post(e, "/v1/repos/both/import/notes", items.clone()).await;
    }
    let found: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM records WHERE strpos(lower(summary || body), $1) > 0")
            .bind(WORD)
            .fetch_all(b.store.pool())
            .await
            .unwrap();
    assert_eq!(found.len(), 3, "a rule file, a commit and claude-mem");
    for id in found {
        remove(&b, &json!({ "id": id })).await;
    }

    let (_, said) = send(&b, "both", "", &exported(&a, "both").await).await;
    assert_eq!(tables_with(&b, WORD).await, nowhere(), "{said}");
    assert_eq!(said["added"], 0, "{said}");
    assert_eq!(said["removed"], 3, "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_other_notes_in_the_file_quote_of_a_removed_one_stays_out() {
    let (a, b) = (env().await, env().await);
    let t = start_task(&a, "First work").await;
    let r = write(
        &a,
        &t,
        json!({"summary": format!("the password is {WORD}")}),
    )
    .await;
    let other = write(
        &a,
        &t,
        json!({"summary": "the greeter asks for a password"}),
    )
    .await;
    let twin = write(&a, &t, json!({"summary": "log in before you greet"})).await;
    import(&b, &exported(&a, "demo").await).await;
    remove(&b, &r).await;

    // said on the first computer since
    let quote = json!([{"record": r["id"], "quote": format!("password is {WORD}")}]);
    let mut v = verdict(&other, "disputed", "it is zanzibar9 now");
    v.evidence = quote.clone();
    let made = a.store.insert_verdict(v).await.unwrap().id;
    a.store
        .add_verdict_review(made, "second", None, true, &quote)
        .await
        .unwrap();
    let mut v = verdict(&twin, "duplicate", "both give zanzibar9");
    v.canonical = Some(margincode_core::RecordId(
        r["id"].as_str().unwrap().parse().unwrap(),
    ));
    agreed(&a, v).await;

    let whole = exported(&a, "demo").await;
    // a file without the removed note itself can still quote it
    let part = edited(&whole, |all| all.retain(|x| x["id"] != r["id"]));
    for file in [part, whole] {
        let said = import(&b, &file).await;
        assert_eq!(tables_with(&b, WORD).await, nowhere(), "{said}");
        assert_eq!(said["added"], 0, "{said}");
    }
    let told: Vec<(String, String)> =
        sqlx::query_as("SELECT verdict, reason FROM record_verdicts ORDER BY verdict")
            .fetch_all(b.store.pool())
            .await
            .unwrap();
    let gone = margincode_core::screen::REMOVED_TEXT.to_owned();
    assert_eq!(
        told,
        [
            ("disputed".to_owned(), gone.clone()),
            ("duplicate".to_owned(), gone)
        ],
        "the verdicts themselves come in"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_note_removed_while_a_file_comes_in_stays_removed() {
    let (a, b) = (env().await, env().await);
    let t = start_task(&a, "First work").await;
    let r = write(
        &a,
        &t,
        json!({"summary": format!("the password is {WORD}")}),
    )
    .await;
    import(&b, &exported(&a, "demo").await).await;
    agreed(&a, verdict(&r, "disputed", WORD)).await;
    // enough notes that the removal falls into the import
    let file = edited(&exported(&a, "demo").await, |all| {
        for n in 0..1500 {
            let mut more = all[0].clone();
            more["id"] = json!(uuid::Uuid::new_v4());
            more["kind"] = json!("note");
            more["summary"] = json!(format!("note number {n}"));
            all.push(more);
        }
    });
    let (said, _) = tokio::join!(import(&b, &file), async {
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        remove(&b, &r).await
    });
    assert_eq!(said["added"], 1500, "{said}");
    assert_eq!(tables_with(&b, WORD).await, nowhere());
}
