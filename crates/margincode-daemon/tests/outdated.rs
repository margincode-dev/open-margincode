//! An agent that removes code another agent's note names is told of the note (`outdated.rs`).

use crate::common::*;
use axum::http::StatusCode;
use serde_json::{Value, json};

const UTIL: &str = "app/util.py";
const GREETER: &str = "app/greeter.py";

/// Another task whose agent noted `summary` at `path`; the note's handle.
async fn noted(e: &Env, title: &str, path: &str, summary: &str) -> (Value, String) {
    let t = start_task(e, title).await;
    let rec = note(e, &t, path, summary, None).await;
    (t, rec)
}

async fn note(e: &Env, t: &Value, path: &str, summary: &str, old: Option<&str>) -> String {
    let (status, body) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{}/records", id(t)),
        Some(
            json!({"kind": "decision", "summary": summary, "agent": "claude",
                    "anchors": [{"path": path}], "supersedes": old}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let uuid = body["id"].as_str().unwrap_or_else(|| panic!("{body}"));
    format!("rec:{}", &uuid[..8])
}

async fn write(e: &Env, t: &Value, files: &[(&str, &str)]) -> Vec<String> {
    for (path, text) in files {
        std::fs::write(ws_dir(e, t).join(path), text).unwrap();
    }
    let uri = format!("/v1/tasks/{}/checkpoint", id(t));
    let (status, body) = call(&e.app, "POST", &uri, Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let all: Vec<String> = serde_json::from_value(body["notices"].clone()).unwrap_or_default();
    all.into_iter().filter(|n| n.contains("removed")).collect()
}

const NOTE: &str = "Names go through `format_name`, never through title() alone";
const NEW_UTIL: &str = "def tidy(n):\n    return n.title()\n";
const NEW_GREETER: &str = "from util import tidy\n\nclass Greeter:\n    def hello(self, name):\n        return tidy(name)\n";

#[tokio::test(flavor = "multi_thread")]
async fn removing_code_a_note_names_is_told_once_with_the_note() {
    let e = env().await;
    let (_, rec) = noted(&e, "Tidy names", UTIL, NOTE).await;
    let t = start_task(&e, "Rename the helper").await;
    // the greeter still calls it
    assert!(write(&e, &t, &[(UTIL, NEW_UTIL)]).await.is_empty());

    let told = write(&e, &t, &[(GREETER, NEW_GREETER)]).await;
    assert_eq!(told.len(), 1, "{told:?}");
    for part in ["`format_name`", &rec, NOTE, "--kind decision --supersedes"] {
        assert!(told[0].contains(part), "{part} is not in {told:?}");
    }
    let again = write(&e, &t, &[(UTIL, &format!("{NEW_UTIL}\n"))]).await;
    assert!(again.is_empty(), "{again:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn code_that_moved_or_is_only_told_about_in_prose() {
    let e = env().await;
    noted(&e, "Tidy names", UTIL, NOTE).await;
    let moved = start_task(&e, "Move the helper").await;
    let names = "def format_name(n):\n    return n.title()\n";
    let told = write(&e, &moved, &[(UTIL, ""), ("app/names.py", names)]).await;
    assert!(told.is_empty(), "it moved: {told:?}");

    let gone = start_task(&e, "Drop the helper").await;
    let files = [
        (UTIL, NEW_UTIL),
        (GREETER, NEW_GREETER),
        ("NOTES.md", "format_name was here"),
    ];
    assert_eq!(write(&e, &gone, &files).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn own_corrected_and_unnamed_notes_are_not_told() {
    let e = env().await;
    let (other, rec) = noted(&e, "Tidy names", UTIL, NOTE).await;
    note(
        &e,
        &other,
        UTIL,
        "Names are tidied in one place",
        Some(&rec),
    )
    .await;
    let t = start_task(&e, "Rename the helper").await;
    note(&e, &t, UTIL, "Replaced `format_name` by tidy", None).await;
    let told = write(&e, &t, &[(UTIL, NEW_UTIL), (GREETER, NEW_GREETER)]).await;
    assert!(told.is_empty(), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_put_back_as_it_was_uses_the_name_again() {
    let e = env().await;
    noted(&e, "Tidy names", UTIL, NOTE).await;
    let t = start_task(&e, "Rename the helper").await;
    let greeter = std::fs::read_to_string(ws_dir(&e, &t).join(GREETER)).unwrap();
    let both = [(UTIL, NEW_UTIL), (GREETER, NEW_GREETER)];
    assert_eq!(write(&e, &t, &both).await.len(), 1);
    assert!(write(&e, &t, &[(GREETER, &greeter)]).await.is_empty());
    let told = write(&e, &t, &[(GREETER, NEW_GREETER)]).await;
    assert_eq!(told.len(), 1, "{told:?}");
}
