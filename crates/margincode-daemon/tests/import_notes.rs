//! `POST /v1/repos/{name}/import/notes` (`import_notes.rs`): notes another memory tool kept
//! (claude-mem) arrive as unchecked drafts on one merged task per repo.

use crate::common::*;
use margincode_core::IntentStore as _;

const ROUTE: &str = "/v1/repos/demo/import/notes";

fn item(id: u32, summary: &str, paths: &[&str]) -> Value {
    json!({"key": format!("claude-mem:demo:{id}"), "kind_hint": "discovery",
           "summary": summary, "body": format!("What {summary} means."),
           "paths": paths, "created_at": "2026-11-02T10:00:00.000Z"})
}

async fn import(e: &Env, items: Vec<Value>) -> Value {
    let (status, body) = call(
        &e.app,
        "POST",
        ROUTE,
        Some(json!({"source": "claude-mem", "items": items})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn imported(e: &Env, slug: &str) -> Vec<margincode_core::Record> {
    let t = e.store.task_by_slug("demo", slug).await.unwrap();
    assert_eq!(t.owner_agent, "claude-mem");
    assert_eq!(t.status, margincode_core::TaskStatus::Merged, "never open");
    e.store.task_records(t.id).await.unwrap()
}

fn paths(r: &margincode_core::Record) -> Vec<&str> {
    r.anchors.iter().map(|a| a.path.as_str()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_arrive_as_drafts_anchored_to_files_main_has_and_once_only() {
    let e = env().await;
    let long = format!("The greeter keeps names as given. {}", "word ".repeat(60));
    let mut fallback = item(3, "Read the util module", &["app/gone.py"]);
    fallback["read_paths"] = json!(["app/util.py"]);
    let items = vec![
        item(
            1,
            "Greeter formats names",
            &["app/greeter.py", "app/gone.py"],
        ),
        item(2, &long, &["/abs/elsewhere.py"]),
        fallback,
    ];
    let r = import(&e, items.clone()).await;
    assert_eq!(r["imported"], 3, "{r}");
    assert_eq!(r["already"], 0, "{r}");
    assert_eq!(r["unanchored"], 1, "{r}");
    assert_eq!(r["refused"], json!([]), "{r}");
    assert_eq!(r["task"], "demo/claude-mem-import", "{r}");

    let recs = imported(&e, "claude-mem-import").await;
    assert_eq!(recs.len(), 3);
    for rec in &recs {
        assert_eq!(rec.kind, margincode_core::RecordKind::Note);
        assert!(rec.draft, "{rec:?}");
        assert_eq!(rec.author_agent, "claude-mem");
        assert_eq!(rec.source.as_deref(), Some("import:claude-mem"));
        assert_eq!(rec.outside, None);
        assert!(rec.summary.chars().count() <= 200, "{}", rec.summary);
    }
    let first = recs
        .iter()
        .find(|r| r.summary == "Greeter formats names")
        .unwrap();
    assert_eq!(paths(first), vec!["app/greeter.py"], "only files main has");
    assert!(
        first.body.starts_with("What Greeter formats names means."),
        "{}",
        first.body
    );
    assert_eq!(
        first.body.lines().last().unwrap(),
        "claude-mem observation demo:1, discovery, 2026-11-02T10:00:00.000Z"
    );
    let cut = recs
        .iter()
        .find(|r| r.summary.starts_with("The greeter keeps names as given."))
        .unwrap();
    assert!(paths(cut).is_empty());
    assert!(cut.body.contains(long.trim()), "the whole title is kept");
    let read = recs
        .iter()
        .find(|r| r.summary == "Read the util module")
        .unwrap();
    assert_eq!(
        paths(read),
        vec!["app/util.py"],
        "files read when none modified exists"
    );

    let again = import(&e, items).await;
    assert_eq!(again["imported"], 0, "{again}");
    assert_eq!(again["already"], 3, "{again}");
    assert_eq!(imported(&e, "claude-mem-import").await.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_item_is_counted_with_its_reason_and_the_rest_are_imported() {
    let e = env().await;
    let fake_key = format!("{}_{}", "ghp", "aB3".repeat(12));
    let mut bad_key = item(9, "Any summary", &[]);
    bad_key["key"] = json!("claude-mem:demo:nine");
    let mut private_body = item(
        5,
        "Greeter <private>for Initech</private> formats names",
        &[],
    );
    private_body["body"] = json!("<private>Initech asked</private> The util does the work.");
    let r = import(
        &e,
        vec![
            item(1, &format!("Use the token {fake_key}"), &[]),
            item(2, "<private>Initech hotfix</private>", &[]),
            item(3, "  ", &[]),
            bad_key,
            private_body,
        ],
    )
    .await;
    assert_eq!(r["imported"], 1, "{r}");
    let refused = r["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 4, "{r}");
    for (key, word) in [
        ("claude-mem:demo:1", "looks like it holds"),
        ("claude-mem:demo:2", "private"),
        ("claude-mem:demo:3", "empty"),
        ("claude-mem:demo:nine", "claude-mem:<project>:<id>"),
    ] {
        let found = refused
            .iter()
            .find(|f| f["key"] == key)
            .unwrap_or_else(|| panic!("{key}: {r}"));
        assert!(found["reason"].as_str().unwrap().contains(word), "{found}");
    }
    assert!(!r.to_string().contains(&fake_key), "never echoed: {r}");
    let recs = imported(&e, "claude-mem-import").await;
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].summary, "Greeter [private] formats names");
    assert!(!recs[0].body.contains("Initech"), "{}", recs[0].body);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_slug_taken_by_an_agent_gets_ours_a_suffix_and_reruns_find_it() {
    let e = env().await;
    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/tasks",
        Some(
            json!({"repo": "demo", "title": "claude-mem import", "goal": "an agent's own task",
                    "agent": "claude", "session": "s-1"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let r = import(&e, vec![item(1, "Greeter formats names", &[])]).await;
    let ours = r["task"].as_str().unwrap().to_owned();
    assert_ne!(ours, "demo/claude-mem-import", "{r}");
    let slug = ours.trim_start_matches("demo/");
    assert_eq!(imported(&e, slug).await.len(), 1);
    let again = import(&e, vec![item(1, "Greeter formats names", &[])]).await;
    assert_eq!(again["task"], json!(ours));
    assert_eq!(again["already"], 1, "{again}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_over_the_cap_an_unknown_source_and_an_unknown_repo_are_refused() {
    let e = env().await;
    let many: Vec<Value> = (0..501)
        .map(|i| item(i, "Greeter formats names", &[]))
        .collect();
    let (status, body) = call(
        &e.app,
        "POST",
        ROUTE,
        Some(json!({"source": "claude-mem", "items": many})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, body) = call(
        &e.app,
        "POST",
        ROUTE,
        Some(json!({"source": "elsewhere", "items": [item(1, "Greeter formats names", &[])]})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, _) = call(
        &e.app,
        "POST",
        "/v1/repos/nope/import/notes",
        Some(json!({"source": "claude-mem", "items": []})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        e.store
            .task_by_slug("demo", "claude-mem-import")
            .await
            .is_err(),
        "nothing made"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_imported_note_is_marked_ranked_below_agents_and_on_the_dream_worklist() {
    let e = env().await;
    let earlier = start_task(&e, "Earlier work").await;
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(&earlier)),
        Some(
            json!({"kind": "note", "summary": "names keep their case", "agent": "codex",
                    "anchors": [{"path": "app/greeter.py"}]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // newer than the agent's note and closer to the reader's goal, so only the draft rules
    // put it after
    import(
        &e,
        vec![item(
            1,
            "hello gets louder with a mark",
            &["app/greeter.py"],
        )],
    )
    .await;
    let reader = start_task(&e, "Louder hello").await;
    edit_greeter(&e, &reader);
    let (status, cp) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/checkpoint", id(&reader)),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cp}");

    let (status, body) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/context?budget=3000&session=p1", id(&reader)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let md = body["markdown"].as_str().unwrap();
    let line = md
        .lines()
        .find(|l| l.contains("hello gets louder with a mark"))
        .unwrap_or_else(|| panic!("{md}"));
    assert!(line.contains("(draft, unchecked)"), "{md}");
    assert!(
        md.find("names keep their case").expect(md) < md.find("hello gets louder").unwrap(),
        "{md}"
    );
    let (status, body) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/records/at?path=app/greeter.py", id(&reader)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let md = body["markdown"].as_str().unwrap();
    assert!(
        md.find("names keep their case").expect(md) < md.find("hello gets louder").expect(md),
        "{md}"
    );

    let (status, d) = call(
        &e.app,
        "POST",
        "/v1/repos/demo/dreams",
        Some(json!({"agent": "dreamer", "mode": "review"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{d}");
    let first = &d["items"][0]["record"];
    assert_eq!(first["summary"], "hello gets louder with a mark", "{d}");
    assert!(
        first["draft"].as_str().unwrap().contains("unchecked"),
        "{first}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn private_text_in_a_body_never_takes_the_last_line_and_a_rerun_adds_nothing() {
    let e = env().await;
    let mut unclosed = item(1, "Greeter keeps names", &[]);
    unclosed["body"] = json!("Kept text. <private>Initech asked, and the tag never closes");
    // the cut at 8000 characters falls inside the span: its closing tag is clipped away
    let mut crossing = item(2, "Util does the work", &[]);
    crossing["body"] = json!(format!(
        "{} <private>Initech {}</private> after",
        "a".repeat(7980),
        "b".repeat(100)
    ));
    let mut tagged = item(3, "Hints with tags", &[]);
    tagged["kind_hint"] = json!("<private>Initech kind</private>");
    tagged["created_at"] = json!("<private>Initech time");
    let items = vec![unclosed, crossing, tagged];
    let r = import(&e, items.clone()).await;
    assert_eq!(r["imported"], 3, "{r}");
    let recs = imported(&e, "claude-mem-import").await;
    assert_eq!(recs.len(), 3);
    for rec in &recs {
        assert!(!rec.body.contains("Initech"), "{}", rec.body);
        assert!(
            rec.body
                .lines()
                .last()
                .unwrap()
                .starts_with("claude-mem observation demo:"),
            "{}",
            rec.body
        );
    }
    let first = recs
        .iter()
        .find(|r| r.summary == "Greeter keeps names")
        .unwrap();
    assert!(
        first
            .body
            .starts_with("Kept text. [private]\n\nclaude-mem observation demo:1, discovery,"),
        "{}",
        first.body
    );
    let hints = recs
        .iter()
        .find(|r| r.summary == "Hints with tags")
        .unwrap();
    assert_eq!(
        hints.body.lines().last().unwrap(),
        "claude-mem observation demo:3, [private], [private]"
    );

    let again = import(&e, items).await;
    assert_eq!(again["imported"], 0, "{again}");
    assert_eq!(again["already"], 3, "{again}");
    assert_eq!(imported(&e, "claude-mem-import").await.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_whose_project_holds_a_tag_is_refused_without_echoing_it() {
    let e = env().await;
    let mut tagged = item(1, "Greeter keeps names", &[]);
    tagged["key"] = json!("claude-mem:<private>Initech</private>:1");
    let r = import(&e, vec![tagged]).await;
    assert_eq!(r["imported"], 0, "{r}");
    let reason = r["refused"][0]["reason"].as_str().unwrap();
    assert!(!reason.contains("Initech"), "{reason}");
    assert!(reason.contains("claude-mem:<project>:<id>"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_summary_that_is_literally_the_marker_is_imported() {
    let e = env().await;
    let r = import(&e, vec![item(1, "[private]", &[])]).await;
    assert_eq!(r["imported"], 1, "{r}");
    let recs = imported(&e, "claude-mem-import").await;
    assert_eq!(recs[0].summary, "[private]");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_of_500_full_size_bodies_fits_the_route() {
    let e = env().await;
    let body = "word ".repeat(1600);
    let many: Vec<Value> = (0..500)
        .map(|i| {
            let mut it = item(i, &format!("Note number {i}"), &[]);
            it["body"] = json!(body);
            it
        })
        .collect();
    let r = import(&e, many).await;
    assert_eq!(r["imported"], 500, "{}", r["refused"]);
}
