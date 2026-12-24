//! Main goes with a remote whose history was rewritten (`Advance::Rewritten`): the route's
//! answer, the feed, the index, the records and the backup.

use crate::common::*;

const UPPER: &str = "def format_name(n):\n    return n.upper()\n";
const STRIP: &str = "def format_name(n):\n    return n.strip()\n";

/// Commits `files` in the source checkout (`None` deletes one); with `amend`, into its last
/// commit. Answers the commit.
fn commit(e: &Env, files: &[(&str, Option<&str>)], amend: bool) -> String {
    for (path, text) in files {
        match text {
            Some(text) => std::fs::write(e.src_path.join(path), text).unwrap(),
            None => std::fs::remove_file(e.src_path.join(path)).unwrap(),
        }
    }
    git(&e.src_path, &["add", "-A"]);
    let mut args = vec!["commit", "-qm", "work"];
    args.extend(amend.then_some("--amend"));
    git(&e.src_path, &args);
    git_out(&e.src_path, &["rev-parse", "HEAD"])
}

async fn advance(e: &Env) -> (StatusCode, Value) {
    let body = json!({"remote": e.src_path.to_str().unwrap()});
    call(&e.app, "POST", "/v1/repos/demo/trunk/advance", Some(body)).await
}

async fn trunk(e: &Env) -> String {
    let (status, repos) = call(&e.app, "GET", "/v1/repos", None).await;
    assert_eq!(status, StatusCode::OK, "{repos}");
    repos[0]["main_change"].as_str().unwrap().to_owned()
}

async fn indexed(e: &Env) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT path || ':' || qname FROM symbols WHERE repo = 'demo' AND scope = 'main'
         ORDER BY 1",
    )
    .fetch_all(e.store.pool())
    .await
    .unwrap()
}

async fn remember(e: &Env, summary: &str) {
    let body = json!({"kind": "decision", "summary": summary, "agent": "claude",
                      "anchors": [{"path": "app/util.py", "symbol": "format_name"}]});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
}

async fn memory_line(e: &Env, session: &str, summary: &str) -> String {
    let uri = format!("/v1/repos/demo/context?budget=3000&session={session}");
    let (status, pack) = call(&e.app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "{pack}");
    let pack = pack["markdown"].as_str().unwrap();
    let line = pack.lines().find(|l| l.contains(summary));
    line.unwrap_or_else(|| panic!("no {summary}: {pack}"))
        .to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_advance_follows_an_amended_commit_and_says_so() {
    let e = env().await;
    let first = trunk(&e).await;
    remember(&e, "names are upper case").await;
    let amended = commit(
        &e,
        &[("app/util.py", Some(UPPER)), ("app/greeter.py", None)],
        true,
    );
    let (status, r) = advance(&e).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(
        r,
        json!({"outcome": "rewritten", "from": first, "to": amended})
    );
    assert_eq!(trunk(&e).await, amended);
    assert_eq!(indexed(&e).await, ["app/util.py:format_name"]);

    let (_, events) = call(&e.app, "GET", "/v1/events?repo=demo&since=0", None).await;
    let events = events["events"].as_array().unwrap();
    let ev = events.iter().find(|ev| ev["kind"] == "trunk:advanced");
    let payload = &ev.unwrap_or_else(|| panic!("{events:?}"))["payload"];
    let remote = e.src_path.to_str().unwrap();
    assert_eq!(
        *payload,
        json!({"from": first, "to": amended, "remote": remote, "branch": "main",
               "rewritten": true})
    );

    // the amended commit is the code the record was written with, and the next change is not
    let line = memory_line(&e, "r-1", "names are upper case").await;
    assert!(!line.contains("changed since recorded"), "{line}");
    let amended = commit(&e, &[("app/util.py", Some(STRIP))], true);
    advance(&e).await;
    // the follow that pack started may have been there first, so not what this answered
    assert_eq!(trunk(&e).await, amended);
    let line = memory_line(&e, "r-2", "names are upper case").await;
    assert!(line.contains("changed since recorded"), "{line}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_memory_pack_follows_a_rewritten_checkout_and_the_backup_branch_goes_along() {
    let e = env_with(|s| s.with_follow_interval(std::time::Duration::ZERO)).await;
    let dir = TempDir::new().unwrap();
    let remote = dir.path().join("backup.git");
    std::fs::create_dir(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    let backup = json!({"remote": remote.to_str().unwrap(), "branch": "av-main"});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/backup", Some(backup)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let pushed = async |head: &str| {
        eventually("the backup to hold main", async || {
            let state = e.state_of_backup().await;
            state["last_pushed"] == head && state["failures"] == 0
        })
        .await;
        assert_eq!(git_out(&remote, &["rev-parse", "av-main"]), head);
    };
    pushed(&trunk(&e).await).await;
    remember(&e, "names are upper case").await;
    let amended = commit(&e, &[("app/util.py", Some(UPPER))], true);
    memory_line(&e, "b-1", "names are upper case").await;
    pushed(&amended).await;
    assert_eq!(trunk(&e).await, amended);
}

impl Env {
    async fn state_of_backup(&self) -> Value {
        let (status, state) = call(&self.app, "GET", "/v1/repos/demo/backup", None).await;
        assert_eq!(status, StatusCode::OK, "{state}");
        state
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_started_before_the_rewrite_is_submitted_and_merged_after_it() {
    let e = env().await;
    let t = start_task(&e, "Wave").await;
    edit_greeter(&e, &t);
    let amended = commit(&e, &[("app/util.py", Some(UPPER))], true);
    let (_, r) = advance(&e).await;
    assert_eq!(r["outcome"], "rewritten", "{r}");

    let task = format!("/v1/tasks/{}", id(&t));
    let post = async |op: &str, body: Value| {
        let (status, r) = call(&e.app, "POST", &format!("{task}/{op}"), Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{op}: {r}");
        r
    };
    post(
        "records",
        json!({"kind": "decision", "summary": "wave too", "agent": "claude"}),
    )
    .await;
    let r = post("sync", json!({"agent": "claude"})).await;
    assert_eq!(r["conflicts"], json!([]), "{r}");
    post("submit", json!({"agent": "claude"})).await;
    let ran = json!({"agent": "claude", "command": "pytest", "exit_code": 0});
    post("validate", ran).await;
    let approve = json!({"reviewer": "codex", "verdict": "approve"});
    post("review", approve).await;
    let r = post("merge", json!({"agent": "merger"})).await;
    assert_eq!(r["changed"], json!(["app/greeter.py"]), "{r}");
    let (_, log) = call(&e.app, "GET", "/v1/repos/demo/log?limit=2", None).await;
    assert_eq!(log["commits"][1]["change"], amended.as_str(), "{log}");
}
