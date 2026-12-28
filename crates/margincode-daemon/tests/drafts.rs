//! Drafted notes: what av writes from an agent's closing words when no record explains its
//! changes. A draft explains nothing, is marked and ranked low until a verdict confirms it, and
//! a dispute hides it.

use crate::common::*;

/// A line of `main`'s `app/greeter.py`, long enough to be a quote.
const GREETER_LINE: &str = "return format_name(name)";

async fn post_json(e: &Env, path: &str, body: Value) -> (StatusCode, Value) {
    call(&e.app, "POST", path, Some(body)).await
}

async fn post_record(e: &Env, t: &Value, body: Value) -> (StatusCode, Value) {
    post_json(e, &format!("/v1/tasks/{}/records", id(t)), body).await
}

fn draft(summary: &str) -> Value {
    json!({"kind": "note", "summary": summary, "agent": "claude", "draft": true,
           "body": format!("{summary}\n\nThe agent's closing words."),
           "anchors": [{"path": "app/greeter.py", "symbol": "Greeter.hello"}]})
}

async fn record_ok(e: &Env, t: &Value, body: Value) -> Value {
    let (status, body) = post_record(e, t, body).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn handle(rec: &Value) -> String {
    format!("rec:{}", &rec["id"].as_str().unwrap().replace('-', "")[..8])
}

async fn checkpoint(e: &Env, t: &Value) {
    let (status, cp) = post_json(e, &format!("/v1/tasks/{}/checkpoint", id(t)), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{cp}");
}

/// The later task edits the greeter, so its packs show the earlier task's records.
async fn two_tasks(e: &Env) -> (Value, Value) {
    let earlier = start_task(e, "Earlier work").await;
    let reader = start_task(e, "Louder hello").await;
    edit_greeter(e, &reader);
    checkpoint(e, &reader).await;
    (earlier, reader)
}

async fn pack(e: &Env, t: &Value, session: &str) -> String {
    let (status, body) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/context?budget=3000&session={session}", id(t)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["markdown"].as_str().unwrap().to_owned()
}

fn line_of<'a>(md: &'a str, needle: &str) -> &'a str {
    md.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?}:\n{md}"))
}

async fn start_review(e: &Env) -> Value {
    let (status, body) = post_json(
        e,
        "/v1/repos/demo/dreams",
        json!({"agent": "dreamer", "mode": "review"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Proposes `kind` on `rec` in a review run of its own and has a person agree. The verdict's
/// handle.
async fn judged(e: &Env, rec: &Value, kind: &str) -> String {
    let d = start_review(e).await;
    let dream = d["dream"]["id"].as_str().unwrap();
    let mut verdict = json!({"record": handle(rec), "verdict": kind,
                             "evidence": [{"code": "app/greeter.py", "quote": GREETER_LINE}]});
    if kind == "disputed" {
        verdict["reason"] = json!("the greeter adds a mark");
    }
    let (status, body) = post_json(
        e,
        &format!("/v1/dreams/{dream}/verdicts"),
        json!({"verdicts": [verdict]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let vd = body["results"][0]["verdict"]["handle"]
        .as_str()
        .unwrap_or_else(|| panic!("{body}"))
        .to_owned();
    let (status, body) = post_json(
        e,
        &format!("/v1/verdicts/{vd}/review"),
        json!({"reviewer": "owner", "agree": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["verdict"]["state"], "effective", "{body}");
    vd
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_explains_nothing_and_only_a_real_record_supersedes_it() {
    let e = env().await;
    let t = start_task(&e, "Louder hello").await;
    edit_greeter(&e, &t);
    let written = record_ok(&e, &t, draft("made hello add a mark")).await;
    assert_eq!(written["draft"], true, "{written}");
    assert_eq!(written["kind"], "note");

    let (status, unrecorded) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/unrecorded", id(&t)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unrecorded}");
    assert_eq!(unrecorded["explained"], false, "{unrecorded}");
    let names = unrecorded["unrecorded_symbols"].as_array().unwrap();
    assert!(names.contains(&json!("Greeter.hello")), "{unrecorded}");
    assert!(
        unrecorded["unrecorded_anchors"]
            .as_array()
            .unwrap()
            .contains(&json!({"path": "app/greeter.py", "symbol": "Greeter.hello"})),
        "{unrecorded}"
    );
    let (status, body) = submit(&e, &t).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let mut decision = draft("hello adds a mark");
    decision["kind"] = json!("decision");
    let (status, body) = post_record(&e, &t, decision).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a draft is a note: {body}");
    let mut correcting = draft("hello adds a mark");
    correcting["supersedes"] = json!(handle(&written));
    let (status, body) = post_record(&e, &t, correcting).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a draft supersedes nothing: {body}"
    );

    let real = record_ok(
        &e,
        &t,
        json!({"kind": "decision", "summary": "hello adds a mark", "agent": "claude",
               "supersedes": handle(&written)}),
    )
    .await;
    assert_eq!(real["draft"], false, "{real}");
    assert_eq!(
        real["anchors"], written["anchors"],
        "the correction takes its anchors"
    );
    let (status, body) = submit(&e, &t).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_draft_is_marked_in_packs_until_confirmed_and_a_dream_looks_at_it_first() {
    let e = env().await;
    let (earlier, reader) = two_tasks(&e).await;
    let note = record_ok(
        &e,
        &earlier,
        json!({"kind": "note", "summary": "hello keeps the name as given", "agent": "claude",
               "anchors": [{"path": "app/greeter.py"}]}),
    )
    .await;
    // shown in five packs before the draft exists, so without its weight the note would lead
    for n in 0..5 {
        pack(&e, &reader, &format!("before-{n}")).await;
    }
    let written = record_ok(&e, &earlier, draft("hello formats the name first")).await;

    let md = pack(&e, &reader, "p1").await;
    assert!(
        line_of(&md, "hello formats the name first").contains("(draft, unchecked)"),
        "{md}"
    );
    assert!(
        !line_of(&md, "hello keeps the name as given").contains("draft"),
        "{md}"
    );
    let (_, expanded) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/items/{}", id(&reader), handle(&written)),
        None,
    )
    .await;
    assert!(
        expanded["full"]
            .as_str()
            .unwrap()
            .contains("(draft, unchecked)"),
        "{expanded}"
    );

    let d = start_review(&e).await;
    let first = &d["items"][0]["record"];
    assert_eq!(first["id"], json!(handle(&written)), "{d}");
    assert!(
        first["draft"].as_str().unwrap().contains("unchecked"),
        "{first}"
    );
    assert!(d["items"][1]["record"].get("draft").is_none(), "{d}");
    assert_eq!(d["items"][1]["record"]["id"], json!(handle(&note)));
    let dream = d["dream"]["id"].as_str().unwrap();
    let (status, body) = post_json(
        &e,
        &format!("/v1/dreams/{dream}/finish"),
        json!({"left_out": []}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    judged(&e, &written, "confirmed").await;
    let md = pack(&e, &reader, "p2").await;
    assert!(
        !line_of(&md, "hello formats the name first").contains("draft"),
        "{md}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disputed_draft_leaves_packs_and_the_pre_read_hook_but_search_finds_it() {
    let e = env().await;
    let (earlier, reader) = two_tasks(&e).await;
    let written = record_ok(&e, &earlier, draft("hello shouts the name")).await;
    let records_at = async |session: &str| {
        let (status, body) = call(
            &e.app,
            "GET",
            &format!(
                "/v1/tasks/{}/records/at?path=app/greeter.py&session={session}",
                id(&reader)
            ),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body.to_string()
    };
    assert!(records_at("h1").await.contains("hello shouts the name"));
    assert!(
        pack(&e, &reader, "p1")
            .await
            .contains("hello shouts the name")
    );

    let vd = judged(&e, &written, "disputed").await;
    let (status, shown) = call(&e.app, "GET", &format!("/v1/verdicts/{vd}"), None).await;
    assert_eq!(status, StatusCode::OK, "{shown}");
    assert!(
        shown["record"]["draft"]
            .as_str()
            .is_some_and(|d| d.contains("unchecked")),
        "a person reading the verdict is told the record is a draft: {shown}"
    );
    assert!(
        !pack(&e, &reader, "p2")
            .await
            .contains("hello shouts the name")
    );
    assert!(!records_at("h2").await.contains("hello shouts the name"));
    let (status, found) = call(&e.app, "GET", "/v1/repos/demo/search?q=shouts", None).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let hit = found["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == written["id"])
        .unwrap_or_else(|| panic!("{found}"));
    assert_eq!(hit["draft"], true, "{hit}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pre_read_hook_lists_a_draft_after_agents_records() {
    let e = env().await;
    let (earlier, reader) = two_tasks(&e).await;
    // the draft matches the reader's goal ("Louder hello") better and is newer, so only the
    // draft rule puts it last
    record_ok(
        &e,
        &earlier,
        json!({"kind": "note", "summary": "names keep their case", "agent": "claude",
               "anchors": [{"path": "app/greeter.py"}]}),
    )
    .await;
    record_ok(&e, &earlier, draft("hello gets louder")).await;
    let (status, body) = call(
        &e.app,
        "GET",
        &format!("/v1/tasks/{}/records/at?path=app/greeter.py", id(&reader)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let md = body["markdown"].as_str().unwrap();
    let at = |needle: &str| {
        md.find(needle)
            .unwrap_or_else(|| panic!("{needle:?}:\n{md}"))
    };
    assert!(
        at("names keep their case") < at("hello gets louder"),
        "{md}"
    );
    assert!(
        line_of(md, "hello gets louder").contains("(draft, unchecked)"),
        "{md}"
    );
}
