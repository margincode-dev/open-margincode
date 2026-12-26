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

/// `sent`, made from the source's `main` as it is now.
async fn sent(e: &Env) -> String {
    let uri = "/v1/repos/sent/import/bundle?branch=main";
    let (status, body) = send(e, uri, bundle(&e.src_path, "main")).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(finished(e, "sent").await["state"], "done");
    git_out(&e.src_path, &["rev-parse", "main"])
}

fn commit(repo: &Path, file: &str, text: &str) -> String {
    std::fs::write(repo.join(file), text).unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", file]);
    git_out(repo, &["rev-parse", "HEAD"])
}

const NEWER: &str = "/v1/repos/sent/trunk/bundle?branch=main";

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_of_new_commits_moves_main_and_its_index() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    let old = sent(&e).await;
    let new = commit(&e.src_path, "app/later.py", "def later_on():\n    pass\n");
    let newer = bundle(&e.src_path, &format!("{old}..main"));
    let git_dir = e._store.path().join("sent/git");
    let seen = || git_out(&git_dir, &["for-each-ref", "refs/av/seen"]);
    let before = seen();

    let (status, body) = send(&e, NEWER, newer.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({"outcome": "fast_forwarded", "from": old, "to": new})
    );
    let indexed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM index_files WHERE repo = 'sent' AND scope = 'main' AND path = 'app/later.py'",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(indexed, 1);
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM events WHERE repo = 'sent' AND kind = 'trunk:advanced'",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(payload["remote"], "a checkout (av send)", "{payload}");
    assert!(is_empty(&staging), "the staging directory is gone");
    assert_eq!(seen(), before, "a bundle has no branch to follow");

    let (status, body) = send(&e, NEWER, newer).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({"outcome": "up_to_date", "head": new}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_that_does_not_follow_main_leaves_it_alone() {
    let e = env().await;
    let old = sent(&e).await;
    commit(&e.src_path, "one.txt", "one\n");
    let (status, _) = send(&e, NEWER, bundle(&e.src_path, &format!("{old}..main"))).await;
    assert_eq!(status, StatusCode::OK);

    git(&e.src_path, &["reset", "-q", "--hard", &old]);
    commit(&e.src_path, "other.txt", "other\n");
    let (status, body) = send(&e, NEWER, bundle(&e.src_path, &format!("{old}..main"))).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["outcome"], "diverged", "{body}");
    let main = "/v1/repos/sent/files/one.txt?at=main";
    assert_eq!(call(&e.app, "GET", main, None).await.0, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread")]
async fn new_commits_are_refused_where_they_cannot_be_right() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    sent(&e).await;
    let missing = commit(&e.src_path, "never-sent.txt", "x\n");
    commit(&e.src_path, "later.txt", "x\n");
    let gap = bundle(&e.src_path, &format!("{missing}..main"));
    let whole = bundle(&e.src_path, "main");
    for (uri, body, status, says) in [
        // imported from a path the daemon reads: it does not follow a checkout elsewhere
        (
            "/v1/repos/demo/trunk/bundle?branch=main",
            whole.clone(),
            StatusCode::CONFLICT,
            "demo was not sent",
        ),
        (
            "/v1/repos/nowhere/trunk/bundle?branch=main",
            whole.clone(),
            StatusCode::NOT_FOUND,
            "nowhere",
        ),
        (
            NEWER,
            b"no bundle".to_vec(),
            StatusCode::BAD_REQUEST,
            "not a git bundle",
        ),
        (
            NEWER,
            gap,
            StatusCode::BAD_REQUEST,
            "commit this project does not have",
        ),
        (
            "/v1/repos/sent/trunk/bundle?branch=other",
            whole,
            StatusCode::BAD_REQUEST,
            "refs/heads/other",
        ),
    ] {
        let (got, answer) = send(&e, uri, body).await;
        assert_eq!(got, status, "{uri}: {answer}");
        let error = answer["error"].as_str().unwrap();
        assert!(error.contains(says), "{uri}: {error}");
        let root = staging.path().to_str().unwrap();
        assert!(!error.contains(root), "no path of the daemon: {error}");
    }
    assert!(is_empty(&staging));
}

struct NoneSent(std::sync::Mutex<Vec<String>>);

#[async_trait::async_trait]
impl margincode_daemon::MergeGuard for NoneSent {
    async fn check(&self, action: margincode_daemon::Guarded<'_>) -> Result<(), String> {
        let margincode_daemon::Guarded::Backup { repo, action } = action else {
            return Ok(());
        };
        self.0.lock().unwrap().push(format!("{repo}: {action:?}"));
        Err("not from here".into())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guard_can_refuse_new_commits() {
    let guard = std::sync::Arc::new(NoneSent(Default::default()));
    let g = guard.clone();
    let e = env_with(move |s| s.with_merge_guard(g)).await;
    let old = sent(&e).await;
    commit(&e.src_path, "later.txt", "x\n");
    let newer = bundle(&e.src_path, &format!("{old}..main"));
    let (status, body) = send(&e, NEWER, newer).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("not from here"),
        "{body}"
    );
    let (_, log) = call(&e.app, "GET", "/v1/repos/sent/log?limit=1", None).await;
    assert_eq!(log["commits"][0]["change"], old.as_str(), "{log}");
    assert_eq!(
        *guard.0.lock().unwrap(),
        [r#"sent: Sent { branch: "main" }"#]
    );
}

/// What `GET .../trunk/bundle` answers, and its body as text when it is an error.
async fn since(e: &Env, name: &str, commit: &str) -> (StatusCode, Vec<u8>) {
    let uri = format!("/v1/repos/{name}/trunk/bundle?branch=main&since={commit}");
    get(e, &uri).await
}

async fn get(e: &Env, uri: &str) -> (StatusCode, Vec<u8>) {
    let resp = e
        .app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20).await;
    (status, body.unwrap().to_vec())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_checkout_gets_the_commits_main_gained_since_one_it_has() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    let old = sent(&e).await;
    let checkout = TempDir::new().unwrap();
    let mine = checkout.path().join("mine");
    let from = e.src_path.to_str().unwrap();
    git(
        checkout.path(),
        &["clone", "-q", from, mine.to_str().unwrap()],
    );
    let new = commit(&e.src_path, "later.txt", "later\n");
    let newer = bundle(&e.src_path, &format!("{old}..main"));
    assert_eq!(send(&e, NEWER, newer).await.0, StatusCode::OK);

    let (status, body) = since(&e, "sent", &old).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert!(is_empty(&staging), "the staging directory is gone");
    let file = checkout.path().join("newer.bundle");
    std::fs::write(&file, body).unwrap();
    let heads = git_out(&mine, &["bundle", "list-heads", file.to_str().unwrap()]);
    assert_eq!(heads, format!("{new} refs/heads/main"));
    git(&mine, &["fetch", "-q", file.to_str().unwrap(), "main"]);
    git(&mine, &["merge", "-q", "--ff-only", &new]);
    assert!(mine.join("later.txt").exists());

    for (name, commit, status) in [
        ("sent", new.as_str(), StatusCode::BAD_REQUEST),
        ("sent", &"0".repeat(40), StatusCode::BAD_REQUEST),
        ("sent", "--all", StatusCode::BAD_REQUEST),
        ("nope", old.as_str(), StatusCode::NOT_FOUND),
    ] {
        let (got, body) = since(&e, name, commit).await;
        let said = String::from_utf8_lossy(&body);
        assert_eq!(got, status, "{name} {commit}: {said}");
        assert!(!said.contains(".incoming"), "{said}");
    }
    assert!(is_empty(&staging));
}

/// `av start` in a folder that is not the project's: it knows the project's name and nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn a_computer_without_the_project_gets_all_of_main_under_its_own_name() {
    let staging = TempDir::new().unwrap();
    let e = env_in(&staging).await;
    let (status, job) = send(
        &e,
        "/v1/repos/sent/import/bundle?branch=trunk",
        bundle(&e.src_path, "main"),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{job}");
    assert_eq!(finished(&e, "sent").await["state"], "done");
    let head = git_out(&e.src_path, &["rev-parse", "main"]);

    let (status, body) = get(&e, "/v1/repos/sent/trunk/bundle").await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert!(is_empty(&staging), "the staging directory is gone");
    let there = TempDir::new().unwrap();
    let file = there.path().join("whole.bundle");
    std::fs::write(&file, body).unwrap();
    git(there.path(), &["init", "-q", "new"]);
    let (new, file) = (there.path().join("new"), file.to_str().unwrap());
    let heads = git_out(&new, &["bundle", "list-heads", file]);
    assert_eq!(heads, format!("{head} refs/heads/trunk"));
    git(&new, &["fetch", "-q", file, "trunk"]);
    let count = ["rev-list", "--count"];
    assert_eq!(
        git_out(&new, &[&count[..], &["FETCH_HEAD"]].concat()),
        git_out(&e.src_path, &[&count[..], &["main"]].concat())
    );

    // with what was merged here and is nowhere else yet
    merge_change(&e, "louder", "app/louder.txt", "LOUD\n").await;
    let (status, body) = get(&e, "/v1/repos/demo/trunk/bundle").await;
    assert_eq!(status, StatusCode::OK);
    std::fs::write(file, body).unwrap();
    git(&new, &["fetch", "-q", file, "main"]);
    let merged = git_out(&new, &["show", "FETCH_HEAD:app/louder.txt"]);
    assert_eq!(merged, "LOUD");

    let (status, _) = get(&e, "/v1/repos/nope/trunk/bundle").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(is_empty(&staging));
}
