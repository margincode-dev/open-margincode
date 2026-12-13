//! Key-shaped text is refused at the door on every path that writes a record, and the refusal,
//! the records and the events never carry it.

use axum::http::StatusCode;
use axum::{body::Body, http::Request};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::{Env, call, edit_greeter, env, id, record_decision, start_task, submit};

/// A fake token made at run time, so no key-shaped literal is in the repository.
fn fake_key() -> String {
    format!("{}-ant-api03-{}", "sk", "aB3".repeat(20))
}

/// The refusal is a 400 that names the kind and holds no part of the key.
fn refused(status: StatusCode, body: &Value) {
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let said = body.to_string();
    assert!(said.contains("an Anthropic API key"), "{said}");
    assert!(!said.contains(&fake_key()[10..30]), "{said}");
}

async fn records(e: &Env, t: &Value) -> Vec<Value> {
    let (status, body) = call(&e.app, "GET", &format!("/v1/tasks/{}/records", id(t)), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["records"].as_array().unwrap().clone()
}

/// Every event so far, as text, so a test can tell the key never reached one.
async fn events(e: &Env) -> String {
    let all = e.state.events_after(0, 500).await.unwrap();
    serde_json::to_string(&all.iter().map(|ev| &ev.payload).collect::<Vec<_>>()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_record_route_refuses_a_key_in_any_field_and_writes_nothing() {
    let e = env().await;
    let t = start_task(&e, "Auth client").await;
    let before = records(&e, &t).await.len();
    let key = fake_key();
    for body in [
        json!({"kind": "note", "summary": format!("use {key}"), "agent": "claude"}),
        json!({"kind": "decision", "summary": "how auth works", "body": format!("KEY={key}"),
               "agent": "claude"}),
        json!({"kind": "attempt", "summary": "tried a file", "agent": "claude",
               "anchors": [{"path": format!("conf/{key}.env")}]}),
    ] {
        let (status, said) = call(
            &e.app,
            "POST",
            &format!("/v1/tasks/{}/records", id(&t)),
            Some(body),
        )
        .await;
        refused(status, &said);
    }
    assert_eq!(records(&e, &t).await.len(), before);
    assert!(!events(&e).await.contains(&key[10..30]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_whose_goal_holds_a_key_is_not_started() {
    let e = env().await;
    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/tasks",
        Some(json!({"repo": "demo", "title": "Deploy",
                    "goal": format!("deploy with {}", fake_key()),
                    "agent": "claude", "session": "s-1"})),
    )
    .await;
    refused(status, &body);
    let (_, tasks) = call(&e.app, "GET", "/v1/tasks?repo=demo", None).await;
    assert_eq!(tasks["tasks"].as_array().map(Vec::len), Some(0), "{tasks}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_submit_with_one_key_shaped_inline_record_writes_none_of_them() {
    let e = env().await;
    let t = start_task(&e, "Inline records").await;
    edit_greeter(&e, &t);
    let before = records(&e, &t).await.len();
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/submit", id(&t)),
        Some(json!({"agent": "claude", "records": [
            {"kind": "decision", "summary": "hello shouts"},
            {"kind": "note", "summary": "the token", "body": fake_key()},
        ]})),
    )
    .await;
    refused(status, &body);
    assert_eq!(records(&e, &t).await.len(), before);
    let (_, task) = call(&e.app, "GET", &format!("/v1/tasks/{}", id(&t)), None).await;
    assert_eq!(task["task"]["status"], "open", "{task}");
}

#[tokio::test(flavor = "multi_thread")]
async fn review_findings_and_questions_holding_a_key_are_refused_whole() {
    let e = env().await;
    let t = start_task(&e, "Findings").await;
    let question = json!({
        "question": format!("May I commit {}?", fake_key()),
        "options": ["yes", "no"], "recommended": "no", "why": "it is the deploy key",
        "depends": "the deploy", "undo": "outside", "agent": "claude",
        "state": {"done": "", "remaining": "the deploy"},
    });
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/questions", id(&t)),
        Some(question),
    )
    .await;
    refused(status, &body);

    edit_greeter(&e, &t);
    record_decision(&e, &t).await;
    let (status, body) = submit(&e, &t).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let before = records(&e, &t).await.len();
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/review", id(&t)),
        Some(
            json!({"reviewer": "reviewer", "verdict": "request_changes", "findings": [
                {"summary": "hello is too loud"},
                {"summary": "the test leaks a key", "body": fake_key()},
            ]}),
        ),
    )
    .await;
    refused(status, &body);
    assert!(body.to_string().contains("findings[1]"), "{body}");
    assert_eq!(records(&e, &t).await.len(), before);
    let (_, task) = call(&e.app, "GET", &format!("/v1/tasks/{}", id(&t)), None).await;
    assert_eq!(task["task"]["status"], "in_review", "{task}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_mcp_record_tool_answers_the_refusal_without_the_key() {
    let e = env().await;
    let t = start_task(&e, "Over MCP").await;
    let before = records(&e, &t).await.len();
    let init = mcp(
        &e,
        None,
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "claude", "version": "1"}}}),
    )
    .await;
    let session = init.0.expect("initialize returns Mcp-Session-Id");
    mcp(
        &e,
        Some(&session),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;
    let (_, reply) = mcp(
        &e,
        Some(&session),
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
            "name": "record", "arguments": {
                "task_id": id(&t), "kind": "note", "summary": "the deploy key",
                "body": format!("it is {}", fake_key())}}}),
    )
    .await;
    // `Invalid` is the tool's invalid-params error, as for any malformed record
    assert_eq!(reply["error"]["code"], -32602, "{reply}");
    let said = reply.to_string();
    assert!(said.contains("an Anthropic API key"), "{said}");
    assert!(!said.contains(&fake_key()[10..30]), "{said}");
    assert_eq!(records(&e, &t).await.len(), before);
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
