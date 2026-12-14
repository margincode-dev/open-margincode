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
