//! Which agent tool and model a session came from and which records the pre-read hook showed in
//! it (`agent_sessions`, `record_shows`), and `GET /v1/repos/{name}/sessions`.

use crate::common::*;

async fn get(e: &Env, uri: &str) -> Value {
    let (status, body) = call(&e.app, "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {body}");
    body
}

async fn sessions(e: &Env) -> Vec<Value> {
    get(e, "/v1/repos/demo/sessions").await["sessions"]
        .as_array()
        .unwrap()
        .clone()
}

/// Waits for the session named `session` to be listed with `shown` records, then returns it.
async fn seen(e: &Env, session: &str, shown: u64) -> Value {
    let mut found = Value::Null;
    eventually(
        &format!("session {session} with {shown} shown"),
        async || {
            found = sessions(e)
                .await
                .into_iter()
                .find(|s| s["session"] == session)
                .unwrap_or(Value::Null);
            found["shown"] == shown
        },
    )
    .await;
    found
}

async fn note_on(e: &Env, t: &Value, summary: &str, path: &str) -> String {
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(t)),
        Some(
            json!({"kind": "note", "summary": summary, "agent": "claude",
                    "anchors": [{"path": path}]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

async fn shown_ids(e: &Env, session: &str) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT record_id::text, path FROM record_shows WHERE session = $1 ORDER BY record_id",
    )
    .bind(session)
    .fetch_all(e.store.pool())
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pack_with_a_session_records_its_tool_and_model() {
    let e = env().await;
    let t = start_task(&e, "Louder").await;
    get(
        &e,
        &format!(
            "/v1/tasks/{}/context?session=s-1&tool=claude-code&model=claude-opus-5",
            id(&t)
        ),
    )
    .await;
    let s = seen(&e, "s-1", 0).await;
    assert_eq!(s["task_id"], id(&t), "{s}");
    assert_eq!(s["tool"], "claude-code", "{s}");
    assert_eq!(s["model"], "claude-opus-5", "{s}");
    assert!(
        s["first_seen"].is_string() && s["last_seen"].is_string(),
        "{s}"
    );

    // a pre-read without a model keeps it
    get(
        &e,
        &format!(
            "/v1/tasks/{}/records/at?path=app/util.py&session=s-1&tool=claude-code",
            id(&t)
        ),
    )
    .await;
    eventually("last_seen to move", async || {
        sessions(&e).await[0]["last_seen"] != s["last_seen"]
    })
    .await;
    assert_eq!(sessions(&e).await[0]["model"], "claude-opus-5");
}

#[tokio::test(flavor = "multi_thread")]
async fn records_at_logs_the_records_it_showed_once_per_session() {
    let e = env().await;
    let a = start_task(&e, "Earlier work").await;
    let util = note_on(&e, &a, "format_name strips first", "app/util.py").await;
    let greeter = note_on(&e, &a, "greeter keeps its punctuation", "app/greeter.py").await;
    let b = start_task(&e, "Later work").await;
    let at = |path: &'static str| {
        format!(
            "/v1/tasks/{}/records/at?path={path}&session=r-1&tool=cursor",
            id(&b)
        )
    };

    let first = get(&e, &at("app/util.py")).await;
    assert_eq!(first["records"].as_array().unwrap().len(), 1, "{first}");
    seen(&e, "r-1", 1).await;
    assert_eq!(
        shown_ids(&e, "r-1").await,
        vec![(util.clone(), "app/util.py".into())]
    );

    let again = get(&e, &at("app/util.py")).await;
    assert_eq!(again["markdown"], "", "{again}");
    get(&e, &at("app/greeter.py")).await;
    let s = seen(&e, "r-1", 2).await;
    assert_eq!(s["tool"], "cursor", "{s}");
    let mut want = vec![
        (util, "app/util.py".to_owned()),
        (greeter, "app/greeter.py".to_owned()),
    ];
    want.sort();
    assert_eq!(shown_ids(&e, "r-1").await, want);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_session_nothing_is_recorded_and_a_bad_label_is_dropped() {
    let e = env().await;
    let a = start_task(&e, "Earlier work").await;
    note_on(&e, &a, "format_name strips first", "app/util.py").await;
    let b = start_task(&e, "Later work").await;
    get(
        &e,
        &format!("/v1/tasks/{}/context?tool=codex&model=gpt-5", id(&b)),
    )
    .await;
    get(
        &e,
        &format!(
            "/v1/tasks/{}/records/at?path=app/util.py&tool=codex",
            id(&b)
        ),
    )
    .await;
    let long = "m".repeat(65);
    get(
        &e,
        &format!(
            "/v1/tasks/{}/context?session=x-1&tool=%20codex%20&model={long}",
            id(&b)
        ),
    )
    .await;
    let s = seen(&e, "x-1", 0).await;
    assert_eq!(s["tool"], "codex", "trimmed: {s}");
    assert!(s["model"].is_null(), "too long, dropped: {s}");
    get(
        &e,
        &format!("/v1/tasks/{}/context?session=x-2&tool=co%0Adex", id(&b)),
    )
    .await;
    let s = seen(&e, "x-2", 0).await;
    assert!(s["tool"].is_null(), "a control character, dropped: {s}");
    // a recorded pre-read after the unrecorded ones: once its row is there, theirs would be too
    get(
        &e,
        &format!(
            "/v1/tasks/{}/records/at?path=app/util.py&session=x-3",
            id(&b)
        ),
    )
    .await;
    seen(&e, "x-3", 1).await;
    assert_eq!(sessions(&e).await.len(), 3, "no session, no row");
    let shows: Vec<(String,)> = sqlx::query_as("SELECT session FROM record_shows")
        .fetch_all(e.store.pool())
        .await
        .unwrap();
    assert_eq!(shows, vec![("x-3".to_owned(),)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_too_long_or_with_a_control_character_is_not_recorded() {
    let e = env().await;
    let t = start_task(&e, "Louder").await;
    let long = "s".repeat(201);
    for session in [long.as_str(), "s%01x"] {
        get(
            &e,
            &format!("/v1/tasks/{}/context?session={session}&tool=codex", id(&t)),
        )
        .await;
    }
    let longest = "s".repeat(200);
    get(
        &e,
        &format!("/v1/tasks/{}/context?session={longest}", id(&t)),
    )
    .await;
    seen(&e, &longest, 0).await;
    assert_eq!(sessions(&e).await.len(), 1, "{:?}", sessions(&e).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sessions_route_keeps_to_its_limit_newest_first() {
    let e = env().await;
    let t = start_task(&e, "Louder").await;
    for s in ["l-1", "l-2", "l-3"] {
        get(&e, &format!("/v1/tasks/{}/context?session={s}", id(&t))).await;
        seen(&e, s, 0).await;
    }
    let two = get(&e, "/v1/repos/demo/sessions?limit=2").await;
    let names: Vec<&str> = two["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["session"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["l-3", "l-2"], "{two}");
    assert_eq!(two["limit"], 2, "{two}");
    assert_eq!(get(&e, "/v1/repos/demo/sessions").await["limit"], 500);
    let most = get(&e, "/v1/repos/demo/sessions?limit=99999").await;
    assert_eq!(most["limit"], 5000, "{most}");
    assert_eq!(most["sessions"].as_array().unwrap().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_sessions_are_recorded_on_the_memory_task() {
    let e = env().await;
    let (status, r) = call(
        &e.app,
        "POST",
        "/v1/repos/demo/records",
        Some(
            json!({"kind": "decision", "summary": "names are title case", "agent": "claude",
                    "anchors": [{"path": "app/util.py"}]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{r}");
    get(
        &e,
        "/v1/repos/demo/context?session=memory-1&tool=codex&model=gpt-5.2-codex",
    )
    .await;
    // each request's row is written after its answer, in no order: the one with the model first
    seen(&e, "memory-1", 0).await;
    let at = get(
        &e,
        "/v1/repos/demo/records/at?path=app/util.py&session=memory-1&tool=codex",
    )
    .await;
    // the memory pack may have sent the decision already; what records/at showed is logged
    let want = at["records"].as_array().unwrap().len() as u64;
    let s = seen(&e, "memory-1", want).await;
    assert_eq!(s["task_id"], r["task_id"], "{s}");
    assert_eq!(s["model"], "gpt-5.2-codex", "{s}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sessions_route_keeps_to_its_days_and_repo() {
    let e = env().await;
    let t = start_task(&e, "Louder").await;
    get(&e, &format!("/v1/tasks/{}/context?session=old-1", id(&t))).await;
    seen(&e, "old-1", 0).await;
    sqlx::query("UPDATE agent_sessions SET last_seen = now() - interval '40 days'")
        .execute(e.store.pool())
        .await
        .unwrap();
    assert!(sessions(&e).await.is_empty(), "30 days by default");
    let wide = get(&e, "/v1/repos/demo/sessions?days=41").await;
    assert_eq!(wide["sessions"].as_array().unwrap().len(), 1, "{wide}");
    let (status, _) = call(&e.app, "GET", "/v1/repos/nope/sessions", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/repos",
        Some(json!({"name": "other", "git_source": e.src_path})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, theirs) = call(
        &e.app,
        "POST",
        "/v1/tasks",
        Some(
            json!({"repo": "other", "title": "Other work", "goal": "Make hello louder",
                    "agent": "claude", "session": "s-2"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    get(
        &e,
        &format!("/v1/tasks/{}/context?session=theirs-1", id(&theirs)),
    )
    .await;
    eventually("the other repo's session", async || {
        get(&e, "/v1/repos/other/sessions").await["sessions"][0]["session"] == "theirs-1"
    })
    .await;
    let ours = get(&e, "/v1/repos/demo/sessions?days=41").await;
    let ours = ours["sessions"].as_array().unwrap();
    assert_eq!(ours.len(), 1, "{ours:?}");
    assert_eq!(ours[0]["session"], "old-1", "{ours:?}");
}
