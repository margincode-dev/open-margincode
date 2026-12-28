//! `GET /v1/repos/{name}/memory`: the dashboard's memory graph.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::common::*;

/// An effective verdict on `rec` (a person agreed with it), written straight to the store.
async fn verdict(
    e: &Env,
    rec: &Value,
    kind: &str,
    reason: &str,
    hashes: Value,
    against: Option<i64>,
) {
    let id = uuid::Uuid::new_v4();
    let rid: uuid::Uuid = rec["id"].as_str().unwrap().parse().unwrap();
    sqlx::query(
        "INSERT INTO record_verdicts (id, record_id, verdict, reason, anchor_hashes, author_agent, against, canonical)
         VALUES ($1, $2, $3, $4, $5, 'dreamer', $6, CASE WHEN $3 = 'duplicate' THEN $2 END)",
    )
    .bind(id)
    .bind(rid)
    .bind(kind)
    .bind(reason)
    .bind(hashes)
    .bind(against)
    .execute(e.store.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO verdict_reviews (verdict_id, reviewer, agree) VALUES ($1, 'owner', true)",
    )
    .bind(id)
    .execute(e.store.pool())
    .await
    .unwrap();
}

async fn abandon(e: &Env, t: &Value) {
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/abandon", id(t)),
        Some(json!({"agent": "claude"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

async fn record(e: &Env, t: &Value, body: Value) -> Value {
    let (status, rec) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(t)),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rec}");
    rec
}

fn handle(rec: &Value) -> String {
    format!("rec:{}", &rec["id"].as_str().unwrap().replace('-', "")[..8])
}

async fn graph(e: &Env) -> Value {
    let (status, body) = call(&e.app, "GET", "/v1/repos/demo/memory", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn node<'a>(g: &'a Value, rec: &Value) -> &'a Value {
    g["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == handle(rec).as_str())
        .unwrap_or_else(|| panic!("{} not in {g}", handle(rec)))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_graph_links_records_to_their_anchors_and_to_what_they_replaced() {
    let e = env().await;
    let t = start_task(&e, "Greeting work").await;
    let old = record(
        &e,
        &t,
        json!({"kind": "decision", "summary": "names stay lower case",
        "agent": "claude", "anchors": [{"path": "app/util.py", "symbol": "format_name"}]}),
    )
    .await;
    let new = record(
        &e,
        &t,
        json!({"kind": "decision", "summary": "names are title case",
        "agent": "grok", "supersedes": handle(&old),
        "anchors": [{"path": "app/util.py", "symbol": "format_name"}]}),
    )
    .await;
    let dead = record(
        &e,
        &t,
        json!({"kind": "attempt", "summary": "caching hello broke tests",
        "agent": "claude", "anchors": [{"path": "app/greeter.py"}]}),
    )
    .await;
    let g = graph(&e).await;
    assert_eq!(g["records"].as_array().unwrap().len(), 3, "{g}");
    assert_eq!(g["truncated"], false, "{g}");
    assert_eq!(g["files"], 2, "{g}");

    let n = node(&g, &new);
    assert_eq!(n["supersedes"], handle(&old).as_str(), "{n}");
    assert_eq!(n["state"], "current", "{n}");
    assert_eq!(n["task"], "greeting-work", "{n}");
    assert_eq!(n["author"], "grok", "{n}");
    assert_eq!(
        n["anchors"],
        json!([{"path": "app/util.py", "symbol": "format_name"}])
    );
    assert_eq!(node(&g, &old)["state"], "corrected", "{g}");
    assert_eq!(node(&g, &dead)["kind"], "attempt", "{g}");
    assert_eq!(g["counts"], json!({"corrected": 1, "current": 2}), "{g}");

    let (status, body) = call(&e.app, "GET", "/v1/repos/demo/memory?limit=1", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["records"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(
        body["records"][0]["id"],
        handle(&dead).as_str(),
        "newest first: {body}"
    );
    assert_eq!(body["truncated"], true, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_record_whose_anchored_code_left_main_is_marked() {
    let e = env().await;
    let t = start_task(&e, "Gone work").await;
    let here = record(
        &e,
        &t,
        json!({"kind": "note", "summary": "util stays small",
        "agent": "claude", "anchors": [{"path": "app/util.py"}]}),
    )
    .await;
    let gone = record(
        &e,
        &t,
        json!({"kind": "note", "summary": "the old helper",
        "agent": "claude", "anchors": [{"path": "app/old.py"}]}),
    )
    .await;
    // under way: its code is not on main, so nothing is judged against main
    let g = graph(&e).await;
    assert_eq!(node(&g, &gone)["state"], "current", "{g}");

    abandon(&e, &t).await;
    let g = graph(&e).await;
    assert_eq!(node(&g, &gone)["state"], "anchor_gone", "{g}");
    assert_eq!(node(&g, &here)["state"], "current", "{g}");
    assert_eq!(node(&g, &here)["origin"], "abandoned", "{g}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_repo_is_not_found() {
    let e = env().await;
    let (status, body) = call(&e.app, "GET", "/v1/repos/nope/memory", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn verdicts_and_changed_code_give_their_states() {
    let e = env().await;
    let t = start_task(&e, "Judged work").await;
    let note = |summary: &str| {
        json!({"kind": "note", "summary": summary, "agent": "claude",
               "anchors": [{"path": "app/util.py", "symbol": "format_name"}]})
    };
    let hidden = record(&e, &t, note("an outdated note")).await;
    let disputed = record(&e, &t, note("a disputed note")).await;
    let overruled = record(&e, &t, note("an overruled note")).await;
    let changed = record(&e, &t, note("a note whose code changed")).await;
    let confirmed = record(&e, &t, note("a confirmed note on changed code")).await;
    abandon(&e, &t).await;

    verdict(
        &e,
        &hidden,
        "outdated",
        "util was rewritten",
        json!([]),
        None,
    )
    .await;
    verdict(
        &e,
        &disputed,
        "disputed",
        "the code lower-cases names",
        json!([]),
        None,
    )
    .await;
    let rule = margincode_core::IntentStore::add_convention(
        e.store.as_ref(),
        "demo",
        "app/**",
        "names are never changed",
    )
    .await
    .unwrap();
    verdict(
        &e,
        &overruled,
        "confirmed",
        "matches format_name",
        json!([]),
        None,
    )
    .await;
    verdict(
        &e,
        &overruled,
        "conflict",
        "it changes names",
        json!([]),
        Some(rule.0),
    )
    .await;
    // the code on main now is not what the record saw; a confirmed verdict that saw it counts
    let now: Option<String> =
        sqlx::query_scalar("SELECT content_hash FROM anchors WHERE record_id = $1")
            .bind(
                changed["id"]
                    .as_str()
                    .unwrap()
                    .parse::<uuid::Uuid>()
                    .unwrap(),
            )
            .fetch_one(e.store.pool())
            .await
            .unwrap();
    assert!(now.is_some(), "the record kept a hash of its code");
    sqlx::query("UPDATE anchors SET content_hash = 'older' WHERE record_id = ANY($1)")
        .bind(
            [&changed, &confirmed]
                .map(|r| r["id"].as_str().unwrap().parse::<uuid::Uuid>().unwrap())
                .to_vec(),
        )
        .execute(e.store.pool())
        .await
        .unwrap();
    verdict(
        &e,
        &confirmed,
        "confirmed",
        "still true",
        json!([now]),
        None,
    )
    .await;

    let g = graph(&e).await;
    assert_eq!(node(&g, &hidden)["state"], "hidden", "{g}");
    assert_eq!(node(&g, &disputed)["state"], "disputed", "{g}");
    assert_eq!(
        node(&g, &disputed)["verdict"]["reason"],
        "the code lower-cases names"
    );
    let o = node(&g, &overruled);
    assert_eq!(o["state"], "disputed", "{o}");
    assert_eq!(o["overruled"][0]["reason"], "it changes names", "{o}");
    assert!(
        o["overruled"][0]["rule"]
            .as_str()
            .unwrap()
            .starts_with("conv:"),
        "{o}"
    );
    assert_eq!(node(&g, &changed)["state"], "code_changed", "{g}");
    assert_eq!(node(&g, &confirmed)["state"], "current", "{g}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_record_of_reverted_work_says_so_before_its_code_does() {
    let e = env().await;
    let t = start_task(&e, "Upper names").await;
    std::fs::write(
        ws_dir(&e, &t).join("app/util.py"),
        "def format_name(n):\n    return n.upper()\n",
    )
    .unwrap();
    let rec = record(
        &e,
        &t,
        json!({"kind": "decision", "summary": "names are upper case",
        "agent": "claude", "anchors": [{"path": "app/util.py", "symbol": "format_name"}]}),
    )
    .await;
    let step = |op: &'static str, body: Value| {
        let e = &e;
        let t = &t;
        async move {
            let (status, b) = call(
                &e.app,
                "POST",
                &format!("/v1/tasks/{}/{op}", id(t)),
                Some(body),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{op}: {b}");
            b
        }
    };
    assert_eq!(submit(&e, &t).await.0, StatusCode::OK);
    step(
        "validate",
        json!({"agent": "claude", "command": "pytest", "exit_code": 0}),
    )
    .await;
    step(
        "review",
        json!({"reviewer": "reviewer", "verdict": "approve"}),
    )
    .await;
    step("merge", json!({"agent": "merger"})).await;
    assert_eq!(node(&graph(&e).await, &rec)["state"], "current");

    step("revert", json!({"agent": "merger", "reason": "broke main"})).await;
    let g = graph(&e).await;
    assert_eq!(node(&g, &rec)["origin"], "reverted", "{g}");
    assert_eq!(node(&g, &rec)["state"], "reverted", "not code_changed: {g}");
}
