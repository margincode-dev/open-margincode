//! Text inside `<private>` ... `</private>` is never stored, on every route that writes it; the
//! rows are read back to prove it.

use axum::http::StatusCode;
use axum::{body::Body, http::Request};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::{Env, call, edit_greeter, env, id, start_task};

const HIDDEN: &str = "the client is Initech";

/// A fake token made at run time, so no key-shaped literal is in the repository.
fn fake_key() -> String {
    format!("{}-ant-api03-{}", "sk", "aB3".repeat(20))
}

fn private(text: &str) -> String {
    format!("<private>{text}</private>")
}

/// Every row of the tables private text could reach, as one text.
async fn stored(e: &Env) -> String {
    let mut all = String::new();
    for table in ["records", "tasks", "outbox", "events", "backlog"] {
        let sql = format!("SELECT coalesce(string_agg(t::text, ' '), '') FROM {table} t");
        let text: String = sqlx::query_scalar(&sql)
            .fetch_one(e.store.pool())
            .await
            .unwrap();
        all.push_str(&text);
    }
    all
}

async fn assert_not_stored(e: &Env) {
    let all = stored(e).await;
    assert!(!all.contains(HIDDEN), "private text was stored: {all}");
    assert!(
        !all.contains(&fake_key()[10..30]),
        "a private key was stored"
    );
}

async fn records(e: &Env, t: &Value) -> Vec<Value> {
    let (status, body) = call(&e.app, "GET", &format!("/v1/tasks/{}/records", id(t)), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["records"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_record_route_stores_none_of_the_private_text() {
    let e = env().await;
    let t = start_task(&e, "Auth client").await;
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(&t)),
        Some(json!({"kind": "decision", "agent": "claude",
                    "summary": format!("retry login for {}", private(HIDDEN)),
                    "body": format!("reproduce with {}", private(&fake_key()))})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a key inside the tags is not refused: {body}"
    );
    assert_eq!(body["summary"], "retry login for [private]");
    assert_eq!(body["body"], "reproduce with [private]");
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_record_whose_summary_is_all_private_is_refused() {
    let e = env().await;
    let t = start_task(&e, "Auth client").await;
    let before = records(&e, &t).await.len();
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(&t)),
        Some(json!({"kind": "note", "agent": "claude", "summary": private(HIDDEN)})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let said = body.to_string();
    assert!(said.contains("private") && said.contains("av"), "{said}");
    assert!(!said.contains(HIDDEN), "{said}");
    assert_eq!(records(&e, &t).await.len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_keeps_no_private_text_and_an_all_private_goal_is_refused() {
    let e = env().await;
    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/tasks",
        Some(
            json!({"repo": "demo", "title": format!("Fix {}", private("Initech")),
                    "goal": format!("{}\nmake login retry", private(HIDDEN)),
                    "agent": "claude", "session": "s-1"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["task"]["title"], "Fix [private]");
    let intent = records(&e, &body).await;
    assert_eq!(intent[0]["kind"], "intent", "{intent:?}");
    assert_eq!(intent[0]["summary"], "make login retry", "{intent:?}");
    assert_not_stored(&e).await;
    assert!(!stored(&e).await.contains("Initech"));

    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/tasks",
        Some(
            json!({"repo": "demo", "title": "Fix", "goal": private(HIDDEN),
                    "agent": "claude", "session": "s-2"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (_, tasks) = call(&e.app, "GET", "/v1/tasks?repo=demo", None).await;
    assert_eq!(tasks["tasks"].as_array().map(Vec::len), Some(1), "{tasks}");
}

#[tokio::test(flavor = "multi_thread")]
async fn inline_records_and_findings_count_only_what_is_stored() {
    let e = env().await;
    let t = start_task(&e, "Inline").await;
    edit_greeter(&e, &t);
    // over 200 characters as sent, well under once the span is gone
    let long = format!("hello shouts {}", private(&"x".repeat(300)));
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/submit", id(&t)),
        Some(json!({"agent": "claude", "records": [
            {"kind": "decision", "summary": long},
            {"kind": "note", "summary": "the token", "body": private(&fake_key())},
        ]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/review", id(&t)),
        Some(
            json!({"reviewer": "reviewer", "verdict": "request_changes", "findings": [
                {"summary": format!("too loud for {}", private(HIDDEN)),
                 "body": private(&fake_key())},
            ]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let all = records(&e, &t).await;
    let summaries: Vec<&str> = all.iter().filter_map(|r| r["summary"].as_str()).collect();
    assert!(
        summaries.contains(&"hello shouts [private]"),
        "{summaries:?}"
    );
    assert!(
        summaries.contains(&"too loud for [private]"),
        "{summaries:?}"
    );
    assert_not_stored(&e).await;
}

async fn mcp(e: &Env, session: Option<&str>, msg: Value) -> (Option<String>, Value) {
    let mut req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream");
    if let Some(s) = session {
        req = req.header("mcp-session-id", s);
    }
    let resp = e
        .app
        .clone()
        .oneshot(req.body(Body::from(msg.to_string())).unwrap())
        .await
        .unwrap();
    let session = resp
        .headers()
        .get("mcp-session-id")
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        session,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn mcp_record(e: &Env, session: &str, args: Value) -> Value {
    let (_, reply) = mcp(
        e,
        Some(session),
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
               "params": {"name": "record", "arguments": args}}),
    )
    .await;
    reply
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mcp_record_tool_stores_none_of_the_private_text() {
    let e = env().await;
    let t = start_task(&e, "Auth client").await;
    let (session, _) = mcp(
        &e,
        None,
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "claude", "version": "1"}}}),
    )
    .await;
    let session = session.expect("initialize returns Mcp-Session-Id");
    mcp(
        &e,
        Some(&session),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;
    // a summary that would be cut at 200 characters as sent fits once the span is gone
    let reply = mcp_record(
        &e,
        &session,
        json!({"task_id": id(&t), "kind": "note",
               "summary": format!("deploy needs {} first", private(&"x".repeat(300))),
               "body": format!("{} and {}", private(HIDDEN), private(&fake_key()))}),
    )
    .await;
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    let all = records(&e, &t).await;
    assert!(
        all.iter()
            .any(|r| r["summary"] == "deploy needs [private] first"
                && r["body"] == "[private] and [private]"),
        "{all:?}"
    );
    assert_not_stored(&e).await;

    let before = all.len();
    let reply = mcp_record(
        &e,
        &session,
        json!({"task_id": id(&t), "kind": "note", "summary": private(HIDDEN)}),
    )
    .await;
    assert_eq!(reply["error"]["code"], -32602, "{reply}");
    assert!(!reply.to_string().contains(HIDDEN), "{reply}");
    assert_eq!(records(&e, &t).await.len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_validation_strips_its_command_but_keeps_the_programs_output_whole() {
    let e = env().await;
    let t = start_task(&e, "Login page").await;
    // a program printed an unclosed tag: the rest of the log must still be stored
    let output = format!("<html><private>\nleaked {}\nFAILED test_login", fake_key());
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/validate", id(&t)),
        Some(json!({"agent": "claude", "exit_code": 1,
                    "command": format!("pytest {}", private(HIDDEN)),
                    "output_tail": output,
                    "checks": [{"convention_id": 1, "exit_code": 1,
                                "command": format!("lint {}", private(HIDDEN)),
                                "output_tail": "<private>fixture"}]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let all = records(&e, &t).await;
    let v = all
        .iter()
        .find(|r| r["kind"] == "validation")
        .expect("the validation is stored");
    assert_eq!(v["summary"], "`pytest [private]` exit 1");
    let body: Value = serde_json::from_str(v["body"].as_str().unwrap()).unwrap();
    assert_eq!(body["command"], "pytest [private]");
    assert_eq!(
        body["output_tail"],
        "<html><private>\nleaked [removed: looks like an Anthropic API key]\nFAILED test_login"
    );
    assert_eq!(body["checks"][0]["command"], "lint [private]");
    assert_eq!(body["checks"][0]["output_tail"], "<private>fixture");
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_json_key_an_escaped_tag_and_a_repeated_key_in_a_record_body_are_stripped() {
    let e = env().await;
    let t = start_task(&e, "Auth client").await;
    // `<` and `>` spell `<` and `>` in a JSON string, as Go's encoder writes them
    let (lt, gt) = (format!("{}u003c", '\\'), format!("{}u003e", '\\'));
    let escaped = format!("{lt}private{gt}{HIDDEN}{lt}/private{gt}");
    for (body, kept) in [
        (
            json!({ private(HIDDEN): "uses OIDC" }).to_string(),
            json!({"[private]": "uses OIDC"}),
        ),
        (
            format!(r#"{{"note":"{escaped} uses OIDC"}}"#),
            json!({"note": "[private] uses OIDC"}),
        ),
        (
            // a repeated key: the parser keeps the last value, and so does the store
            format!(r#"{{"note":"{}","note":"uses OIDC"}}"#, private(HIDDEN)),
            json!({"note": "uses OIDC"}),
        ),
    ] {
        let (status, said) = call(
            &e.app,
            "POST",
            &format!("/v1/tasks/{}/records", id(&t)),
            Some(json!({"kind": "note", "agent": "claude", "summary": "login", "body": body})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let got: Value = serde_json::from_str(said["body"].as_str().unwrap()).unwrap();
        assert_eq!(got, kept);
    }
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handoff_summary_is_cut_after_its_private_spans_are_gone() {
    let e = env().await;
    let t = start_task(&e, "Token refresh").await;
    edit_greeter(&e, &t);
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(&t)),
        Some(json!({"kind": "decision", "agent": "claude", "summary": "refresh early"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/handoff", id(&t)),
        Some(json!({"agent": "claude",
                    "remaining": format!("{} wire up retry backoff",
                                         private(&format!("{HIDDEN} {}", "x".repeat(200)))),
                    "done": "implemented token refresh",
                    "questions": private(HIDDEN)})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let all = records(&e, &t).await;
    let h = all
        .iter()
        .find(|r| r["kind"] == "handoff")
        .expect("the handoff is stored");
    assert_eq!(h["summary"], "[private] wire up retry backoff");
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_private_review_finding_retried_at_the_same_head_is_stored_once() {
    let e = env().await;
    let t = start_task(&e, "Louder hello").await;
    edit_greeter(&e, &t);
    let review = json!({"reviewer": "reviewer", "verdict": "request_changes", "findings": [
        {"summary": format!("too loud for {}", private(HIDDEN)), "body": private(HIDDEN)},
    ]});
    for _ in 0..2 {
        let (status, body) = call(
            &e.app,
            "POST",
            &format!("/v1/tasks/{}/submit", id(&t)),
            Some(json!({"agent": "claude", "records": [
                {"kind": "decision", "summary": "hello shouts"}]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, body) = call(
            &e.app,
            "POST",
            &format!("/v1/tasks/{}/review", id(&t)),
            Some(review.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let findings = records(&e, &t)
        .await
        .into_iter()
        .filter(|r| r["kind"] == "review")
        .count();
    assert_eq!(findings, 1, "the retried finding is not stored again");
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_validation_command_is_cut_after_its_private_spans_are_gone() {
    let e = env().await;
    let t = start_task(&e, "Login page").await;
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/validate", id(&t)),
        Some(json!({"agent": "claude", "exit_code": 1,
                    "command": format!("pytest {} -q", private(&"x".repeat(300)))})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let all = records(&e, &t).await;
    let v = all.iter().find(|r| r["kind"] == "validation").unwrap();
    assert_eq!(v["summary"], "`pytest [private] -q` exit 1");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_inline_validation_is_checked_as_the_store_will_see_it() {
    let e = env().await;
    let t = start_task(&e, "Inline").await;
    edit_greeter(&e, &t);
    let before = records(&e, &t).await.len();
    // a program's output keeps its tags, so a key inside them is still a key
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/submit", id(&t)),
        Some(json!({"agent": "claude", "records": [
            {"kind": "decision", "summary": "hello shouts"},
            {"kind": "validation", "summary": "`pytest` exit 1",
             "body": json!({"command": "pytest", "exit_code": 1,
                            "output_tail": private(&fake_key())}).to_string()},
        ]})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        records(&e, &t).await.len(),
        before,
        "the batch is refused whole"
    );
}

async fn ask(e: &Env, t: &Value, body: Value) -> (StatusCode, Value) {
    call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/questions", id(t)),
        Some(body),
    )
    .await
}

fn question(options: Value, recommended: &str) -> Value {
    json!({"question": format!("Which login provider for {}?", private(&"x".repeat(250))),
           "options": options, "recommended": recommended,
           "why": format!("the client is {}", private(HIDDEN)),
           "depends": "the login page", "undo": "workspace",
           "state": {"done": private(HIDDEN), "remaining": "the callback"},
           "agent": "claude"})
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_and_its_answer_are_checked_as_stored() {
    let e = env().await;
    let t = start_task(&e, "Login provider").await;
    // two options that differ only inside the tags are one option once stored
    let (status, body) = ask(
        &e,
        &t,
        question(
            json!([
                format!("Use {}", private("Okta")),
                format!("Use {}", private("Auth0"))
            ]),
            &format!("Use {}", private("Okta")),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.to_string().contains("twice"), "{body}");
    assert!(!body.to_string().contains("Okta"), "{body}");
    // a multi-line span is one line once stored, and a long one does not count
    let (status, asked) = ask(
        &e,
        &t,
        question(
            json!([
                format!("OIDC {}", private(&format!("{HIDDEN}\nsecond line"))),
                "SAML"
            ]),
            "SAML",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    let q = asked["id"].as_str().unwrap().to_owned();
    let (status, refused) = call(
        &e.app,
        "POST",
        &format!("/v1/questions/{q}/answer"),
        Some(json!({"option": private(HIDDEN), "by": "alice"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert!(!refused.to_string().contains(HIDDEN), "{refused}");
    let (status, answered) = call(
        &e.app,
        "POST",
        &format!("/v1/questions/{q}/answer"),
        Some(json!({"option": "1", "by": "alice",
                    "comment": format!("fine {}", private(&"y".repeat(3000)))})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answered}");
    let decision = &answered["decision"];
    assert_eq!(
        decision["summary"],
        "Which login provider for [private]? → OIDC [private]"
    );
    let body = decision["body"].as_str().unwrap();
    assert!(body.contains("fine [private]"), "{body}");
    assert!(body.contains("not the recommended option (SAML)"), "{body}");
    assert_not_stored(&e).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_backlog_item_whose_goal_is_all_private_is_dropped_and_cannot_wedge_next() {
    use margincode_core::IntentStore as _;
    let e = env().await;
    let item = |title: &str, priority| margincode_core::routing::NewBacklogItem {
        repo: "demo".into(),
        title: title.into(),
        goal: "Make hello louder".into(),
        needs: vec![],
        prefer: None,
        priority,
        reserve_secs: 0,
        posted_by: "me".into(),
        after: vec![],
        target: None,
        propose: false,
        why: None,
    };
    // posted before the tags were stripped: its goal is written as it was
    let old = e.store.post_backlog(item("Deploy", 9)).await.unwrap();
    sqlx::query("UPDATE backlog SET goal = $1 WHERE id = $2")
        .bind(private(HIDDEN))
        .bind(old.item.id)
        .execute(e.store.pool())
        .await
        .unwrap();
    e.store.post_backlog(item("Louder hello", 0)).await.unwrap();
    let next = async |agent: &str| {
        call(
            &e.app,
            "POST",
            "/v1/backlog/next",
            Some(json!({"agent": agent, "session": format!("s-{agent}")})),
        )
        .await
    };
    let (status, first) = next("claude").await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["task"]["title"], "Louder hello", "{first}");
    let (status, second) = next("codex").await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second, json!({"task": null, "queued": 0}));
    assert_eq!(
        e.store.get_backlog(old.item.id).await.unwrap().state,
        margincode_core::routing::BacklogState::Dropped
    );
    for said in [&first, &second] {
        assert!(!said.to_string().contains(HIDDEN), "{said}");
    }
}
