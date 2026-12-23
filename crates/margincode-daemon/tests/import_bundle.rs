//! `POST /v1/repos/{name}/import/bundle`: a repository sent as a git bundle.

use std::path::Path;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

use crate::common::*;

/// The bytes of a bundle of `what` in `repo`.
fn bundle(repo: &Path, what: &str) -> Vec<u8> {
    let out = TempDir::new().unwrap();
    let file = out.path().join("b");
    git(
        repo,
        &["bundle", "create", "-q", file.to_str().unwrap(), what],
    );
    std::fs::read(file).unwrap()
}

async fn send(e: &Env, uri: &str, body: Vec<u8>) -> (StatusCode, Value) {
    let req = Request::builder().method("POST").uri(uri);
    let resp = e
        .app
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::String(text)),
    )
}

async fn finished(e: &Env, name: &str) -> Value {
    let mut body = Value::Null;
    eventually("the import to finish", async || {
        body = call(&e.app, "GET", &format!("/v1/repos/{name}/import"), None)
            .await
            .1;
        body["state"] != "running"
    })
    .await;
    body
}

async fn env_in(store_root: &TempDir) -> Env {
    let root = store_root.path().to_owned();
    env_with(|s| s.with_disk_paths(Some(root), None)).await
}

fn is_empty(dir: &TempDir) -> bool {
    std::fs::read_dir(dir.path()).unwrap().next().is_none()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sent_bundle_becomes_a_repository_with_its_code_and_history() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    let (status, job) = send(
        &e,
        "/v1/repos/sent/import/bundle?branch=trunk&mine_history=5",
        bundle(&e.src_path, "main"),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{job}");
    assert_eq!(job["state"], "running", "{job}");
    let done = finished(&e, "sent").await;
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["indexed_files"], 2, "{done}");
    assert!(done["mined_records"].is_number(), "{done}");
    assert_eq!(
        done["main_change"].as_str().unwrap(),
        git_out(&e.src_path, &["rev-parse", "main"])
    );

    let (_, repos) = call(&e.app, "GET", "/v1/repos", None).await;
    let sent = repos
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "sent")
        .unwrap();
    assert!(sent["git_source"].is_null(), "{sent}");
    let (status, _) = call(
        &e.app,
        "GET",
        "/v1/repos/sent/files/app/greeter.py?at=main",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(is_empty(&staging), "the staging directory is gone");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_never_replaces_a_repository() {
    let e = env().await;
    let (status, body) = send(
        &e,
        "/v1/repos/demo/import/bundle?branch=main",
        bundle(&e.src_path, "main"),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("demo"), "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_that_is_no_bundle_fails_and_leaves_the_name_free() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    let uri = "/v1/repos/sent/import/bundle?branch=main";
    let (status, body) = send(&e, uri, b"no bundle".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("not a git bundle"),
        "{body}"
    );
    assert!(is_empty(&staging));

    let (status, body) = send(&e, uri, bundle(&e.src_path, "main")).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(finished(&e, "sent").await["state"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_or_branch_no_repository_can_have_is_refused_before_the_body_is_read() {
    let e = env().await;
    for uri in [
        "/v1/repos/%20/import/bundle?branch=main",
        "/v1/repos/.hidden/import/bundle?branch=main",
        "/v1/repos/a%2Fb/import/bundle?branch=main",
        "/v1/repos/sent/import/bundle?branch=--x",
        "/v1/repos/sent/import/bundle",
    ] {
        let (status, body) = send(&e, uri, Vec::new()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}: {body}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_of_one_empty_commit_keeps_notes() {
    let e = env().await;
    let empty = TempDir::new().unwrap();
    git(empty.path(), &["init", "-q", "-b", "main"]);
    git(
        empty.path(),
        &["commit", "-q", "--allow-empty", "-m", "notes only"],
    );
    let (status, body) = send(
        &e,
        "/v1/repos/notes/import/bundle?branch=main",
        bundle(empty.path(), "main"),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let done = finished(&e, "notes").await;
    assert_eq!(done["state"], "done", "{done}");

    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/repos/notes/records",
        Some(
            json!({"kind": "decision", "summary": "cart totals are kept in cents",
                    "anchors": [{"path": "src/cart.ts"}], "agent": "claude", "session": "s1"}),
        ),
    )
    .await;
    assert!(status.is_success(), "{status} {body}");
}
