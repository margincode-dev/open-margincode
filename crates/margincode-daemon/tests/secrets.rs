//! Key-shaped text is refused at the door on every path that writes a record, and the refusal,
//! the records and the events never carry it.

use axum::http::StatusCode;
use axum::{body::Body, http::Request};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::{Env, call, edit_greeter, env, git, id, record_decision, start_task, submit};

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

/// A password has no shape of its own, only the name it is written after.
#[tokio::test(flavor = "multi_thread")]
async fn a_written_out_password_is_refused_on_every_way_into_a_repos_memory() {
    let e = env().await;
    let secret = "password=hunter2";
    let note = json!({"kind": "note", "summary": format!("staging: {secret}"), "agent": "claude"});
    let route = "/v1/repos/demo/records";
    let (status, said) = call(&e.app, "POST", route, Some(note)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(said.to_string().contains("password"), "{said}");
    assert!(!said.to_string().contains("hunter2"), "{said}");

    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "claude", "version": "1"}}});
    let session = mcp(&e, None, init).await.0.unwrap();
    let args = json!({"repo": "demo", "kind": "note", "summary": "staging", "body": secret});
    let record = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
                        "params": {"name": "record", "arguments": args}});
    let (_, reply) = mcp(&e, Some(&session), record).await;
    assert_eq!(reply["error"]["code"], -32602, "{reply}");

    let items = json!({"source": "claude-mem", "items": [
        {"key": "claude-mem:demo:1", "summary": "staging", "body": secret, "paths": []}]});
    let (_, r) = call(&e.app, "POST", "/v1/repos/demo/import/notes", Some(items)).await;
    assert_eq!(r["imported"], 0, "{r}");

    std::fs::write(
        e.src_path.join("CLAUDE.md"),
        format!("# Staging\n\nLog in with {secret}\n"),
    )
    .unwrap();
    git(&e.src_path, &["add", "-A"]);
    git(
        &e.src_path,
        &["commit", "-qm", &format!("Log in to staging with {secret}")],
    );
    let src = e.src_path.to_str().unwrap();
    let advance = "/v1/repos/demo/trunk/advance";
    let (status, r) = call(&e.app, "POST", advance, Some(json!({"remote": src}))).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let seed = json!({"mine": 5});
    let (_, r) = call(&e.app, "POST", "/v1/repos/demo/seed", Some(seed)).await;
    assert_eq!(r["notes"], 0, "{r}");
    assert_eq!(r["refused"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!(r["mined"]["records"], 0, "{r}");
    assert!(!r.to_string().contains("hunter2"), "{r}");

    // what names a password, and tells none, is kept
    let note = json!({"kind": "note", "agent": "claude",
                      "summary": "password = input() here; CI sets token=$TOKEN"});
    let (status, said) = call(&e.app, "POST", route, Some(note)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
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

/// A fake JSON web token made at run time.
fn fake_jwt() -> String {
    format!(
        "{}{}.{}{}.{}",
        "ey",
        "JhbGciOiJIUzI1NiJ9",
        "ey",
        "JzdWIiOiIxIn0",
        "aB3".repeat(15)
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_validation_whose_output_holds_keys_is_stored_blanked_and_approval_goes_on() {
    let e = env().await;
    let t = start_task(&e, "Token parsing").await;
    edit_greeter(&e, &t);
    record_decision(&e, &t).await;
    let (status, body) = submit(&e, &t).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (jwt, gh) = (fake_jwt(), format!("{}_{}", "ghp", "aB3".repeat(12)));
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/validate", id(&t)),
        Some(
            json!({"agent": "claude", "command": "pytest", "exit_code": 0,
                    "output_tail": format!("test_parse ... ok\ntoken={jwt}\nagain {jwt}\n1 passed"),
                    "checks": [{"convention_id": 1, "exit_code": 0,
                                "output_tail": format!("fixture {gh}")}]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["passed"], true, "{body}");

    let stored = records(&e, &t).await;
    let v = stored
        .iter()
        .find(|r| r["kind"] == "validation")
        .expect("the validation is stored");
    let said = v.to_string();
    for slice in [&jwt[5..25], &jwt[jwt.len() - 20..], &gh[4..24]] {
        assert!(!said.contains(slice), "{said}");
    }
    let body: Value = serde_json::from_str(v["body"].as_str().unwrap()).unwrap();
    assert_eq!(
        body["output_tail"],
        "test_parse ... ok\ntoken=[removed: looks like a JSON web token]\n\
         again [removed: looks like a JSON web token]\n1 passed"
    );
    assert_eq!(
        body["checks"][0]["output_tail"],
        "fixture [removed: looks like a GitHub token]"
    );
    let ev = events(&e).await;
    assert!(
        !ev.contains(&jwt[5..25]) && !ev.contains(&gh[4..24]),
        "{ev}"
    );

    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/review", id(&t)),
        Some(json!({"reviewer": "reviewer", "verdict": "approve"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_validation_command_holding_a_key_is_still_refused() {
    let e = env().await;
    let t = start_task(&e, "Command").await;
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/validate", id(&t)),
        Some(
            json!({"agent": "claude", "command": format!("deploy --key {}", fake_key()),
                    "exit_code": 0}),
        ),
    )
    .await;
    refused(status, &body);
}

async fn next(e: &Env, agent: &str) -> (StatusCode, Value) {
    call(
        &e.app,
        "POST",
        "/v1/backlog/next",
        Some(json!({"agent": agent, "session": format!("s-{agent}")})),
    )
    .await
}

fn item(title: &str, goal: &str, priority: i32) -> margincode_core::routing::NewBacklogItem {
    margincode_core::routing::NewBacklogItem {
        repo: "demo".into(),
        title: title.into(),
        goal: goal.into(),
        needs: vec![],
        prefer: None,
        priority,
        reserve_secs: 0,
        posted_by: "me".into(),
        after: vec![],
        target: None,
        propose: false,
        why: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_backlog_item_holding_a_key_is_dropped_and_cannot_wedge_next() {
    use margincode_core::IntentStore as _;
    let e = env().await;
    // posted before the check existed: written by a store with the check off
    let old = (*e.store).clone().with_record_secret_check(false);
    let key = fake_key();
    let bad = old
        .post_backlog(item("Deploy", &format!("deploy with {key}"), 9))
        .await
        .unwrap();
    old.post_backlog(item("Louder hello", "Make hello louder", 0))
        .await
        .unwrap();

    let (status, first) = next(&e, "claude").await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["task"]["title"], "Louder hello", "{first}");

    old.post_backlog(item("Quieter hello", "Make hello quieter", 0))
        .await
        .unwrap();
    let (status, second) = next(&e, "codex").await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["task"]["title"], "Quieter hello", "{second}");

    // nothing good is left: the old item is not offered again, and nothing errs
    let (status, third) = next(&e, "grok").await;
    assert_eq!(status, StatusCode::OK, "{third}");
    assert_eq!(third, json!({"task": null, "queued": 0}));

    assert_eq!(
        e.store.get_backlog(bad.item.id).await.unwrap().state,
        margincode_core::routing::BacklogState::Dropped
    );
    for said in [&first, &second, &third] {
        assert!(!said.to_string().contains(&key[10..30]), "{said}");
    }
    assert!(!events(&e).await.contains(&key[10..30]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_target_holding_a_key_is_refused_and_not_listed() {
    let e = env().await;
    let key = fake_key();
    for body in [
        json!({"repo": "demo", "title": format!("Ship {key}")}),
        json!({"repo": "demo", "title": "Ship v1", "detail": format!("token {key}")}),
    ] {
        let (status, said) = call(&e.app, "POST", "/v1/targets", Some(body)).await;
        refused(status, &said);
    }
    let (status, body) = call(&e.app, "GET", "/v1/targets?repo=demo", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["targets"].as_array().map(Vec::len), Some(0), "{body}");
    assert!(!events(&e).await.contains(&key[10..30]));
}
