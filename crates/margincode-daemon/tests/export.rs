//! `GET /v1/repos/{name}/export`: every record of a repository as newline-delimited JSON.

use crate::common::*;
use margincode_core::RecordId;
use margincode_store::NewVerdict;

async fn post(e: &Env, path: &str, body: Value) -> Value {
    let (status, body) = call(&e.app, "POST", path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    body
}

fn note(summary: &str) -> Value {
    json!({"kind": "note", "summary": summary, "agent": "claude",
           "anchors": [{"path": "app/greeter.py", "symbol": "Greeter.hello"}]})
}

fn verdict<'a>(record: &Value, kind: &'a str, reason: &'a str) -> NewVerdict<'a> {
    NewVerdict {
        record: RecordId(record["id"].as_str().unwrap().parse().unwrap()),
        verdict: kind,
        reason,
        canonical: None,
        retracts: None,
        evidence: json!([{"code": "app/greeter.py", "quote": "return format_name(name)"}]),
        anchor_hashes: json!([]),
        author_agent: "dreamer",
        dream: None,
        convention: None,
        against: None,
    }
}

/// The raw answer: status, content type and body.
async fn export(e: &Env, query: &str) -> (StatusCode, String, String) {
    let req = Request::builder()
        .uri(format!("/v1/repos/demo/export{query}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(e.app.clone(), req)
        .await
        .unwrap();
    let status = resp.status();
    let kind = resp
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = axum::body::to_bytes(resp.into_body(), 10 << 20)
        .await
        .unwrap();
    (status, kind, String::from_utf8(bytes.to_vec()).unwrap())
}

fn lines(body: &str) -> Vec<Value> {
    assert!(
        body.ends_with('\n'),
        "every line ends with a newline: {body:?}"
    );
    body.lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|err| panic!("{err}: {l}")))
        .collect()
}

fn by_summary<'a>(recs: &'a [Value], summary: &str) -> &'a Value {
    recs.iter()
        .find(|r| r["summary"] == summary)
        .unwrap_or_else(|| panic!("no record {summary:?}"))
}

/// Two tasks, the memory task with a corrected note, a draft and judged records.
async fn filled(e: &Env) -> Vec<String> {
    let first = start_task(e, "First work").await;
    let second = start_task(e, "Second work").await;
    record_decision(e, &first).await;
    let tid = id(&second);
    post(
        e,
        &format!("/v1/tasks/{tid}/records"),
        note("greeter is plain"),
    )
    .await;
    let mut draft = note("drafted from closing words");
    draft["draft"] = json!(true);
    post(e, &format!("/v1/tasks/{tid}/records"), draft).await;
    let old = post(e, "/v1/repos/demo/records", note("names are lower case")).await;
    let mut fix = note("names keep their case");
    fix["supersedes"] = old["id"].clone();
    post(e, "/v1/repos/demo/records", fix).await;

    let shouted = post(
        e,
        &format!("/v1/tasks/{}/records", id(&first)),
        note("hello is old"),
    )
    .await;
    let outdated = e
        .store
        .insert_verdict(verdict(&shouted, "outdated", "main moved on"))
        .await
        .unwrap();
    e.store
        .add_verdict_review(outdated.id, "owner", None, true, &json!([]))
        .await
        .unwrap();
    let plain = post(
        e,
        &format!("/v1/tasks/{tid}/records"),
        note("greeter never pads"),
    )
    .await;
    e.store
        .insert_verdict(verdict(&plain, "disputed", "the greeter pads"))
        .await
        .unwrap();
    vec![
        "hello shouts".into(),
        "greeter is plain".into(),
        "drafted from closing words".into(),
        "names are lower case".into(),
        "names keep their case".into(),
        "hello is old".into(),
        "greeter never pads".into(),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn every_record_of_every_task_is_one_json_line_after_a_header() {
    let e = env().await;
    let written = filled(&e).await;
    let (status, kind, body) = export(&e, "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(kind, "application/x-ndjson");
    let lines = lines(&body);
    let header = &lines[0];
    assert_eq!(header["format"], "margincode-records", "{header}");
    assert_eq!(header["version"], 1, "{header}");
    assert_eq!(header["repo"], "demo", "{header}");
    assert!(header["exported_at"].is_string(), "{header}");
    let recs = &lines[1..];
    assert_eq!(header["records"], recs.len(), "{header}");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM records")
        .fetch_one(e.store.pool())
        .await
        .unwrap();
    assert_eq!(recs.len() as i64, total, "every record, intents and all");
    for s in &written {
        by_summary(recs, s);
    }
    let mut keys: Vec<(String, String)> = recs
        .iter()
        .map(|r| {
            (
                r["created_at"].as_str().unwrap().to_owned(),
                r["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let in_order = keys.clone();
    keys.sort();
    assert_eq!(keys, in_order, "oldest first");

    let decision = by_summary(recs, "hello shouts");
    assert_eq!(decision["kind"], "decision");
    assert_eq!(decision["author_agent"], "claude");
    assert_eq!(decision["draft"], false);
    assert_eq!(
        decision["anchors"],
        json!([{"path": "app/greeter.py", "symbol": "Greeter.hello"}])
    );
    assert_eq!(decision["task"]["slug"], "first-work", "{decision}");
    assert_eq!(decision["task"]["title"], "First work");
    assert_eq!(decision["task"]["goal"], "Make hello louder");
    assert_eq!(decision["task"]["status"], "open");
    assert_eq!(decision["task"]["owner_agent"], "claude");
    assert_eq!(decision["task"]["id"], decision["task_id"]);
    assert_eq!(decision["verdicts"], json!([]));
    assert!(
        decision.get("workspace_path").is_none()
            && decision["task"].get("workspace_path").is_none()
    );

    assert_eq!(
        by_summary(recs, "drafted from closing words")["draft"],
        true
    );

    let old = by_summary(recs, "names are lower case");
    let fix = by_summary(recs, "names keep their case");
    assert_eq!(old["superseded_by"], fix["id"], "{old}");
    assert_eq!(fix["supersedes"], old["id"], "{fix}");
    assert_eq!(fix["task"]["slug"], "memory", "{fix}");

    let hidden = &by_summary(recs, "hello is old")["verdicts"];
    assert_eq!(hidden.as_array().unwrap().len(), 1, "{hidden}");
    assert_eq!(hidden[0]["verdict"], "outdated");
    assert_eq!(hidden[0]["state"], "effective");
    assert_eq!(hidden[0]["reason"], "main moved on");
    assert_eq!(hidden[0]["author_agent"], "dreamer");
    assert_eq!(hidden[0]["evidence"][0]["code"], "app/greeter.py");
    assert_eq!(hidden[0]["reviews"][0]["reviewer"], "owner");
    assert_eq!(hidden[0]["reviews"][0]["agree"], true);
    let disputed = &by_summary(recs, "greeter never pads")["verdicts"][0];
    assert_eq!(disputed["state"], "proposed", "{disputed}");
    assert_eq!(disputed["reviews"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_page_still_exports_everything_once() {
    let e = env().await;
    filled(&e).await;
    let (_, _, whole) = export(&e, "").await;
    let (status, _, paged) = export(&e, "?page=2").await;
    assert_eq!(status, StatusCode::OK, "{paged}");
    let ids =
        |body: &str| -> Vec<Value> { lines(body)[1..].iter().map(|r| r["id"].clone()).collect() };
    assert!(ids(&paged).len() > 4);
    assert_eq!(ids(&paged), ids(&whole));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_repo_is_not_found() {
    let e = env().await;
    let (status, body) = call(&e.app, "GET", "/v1/repos/nope/export", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}
