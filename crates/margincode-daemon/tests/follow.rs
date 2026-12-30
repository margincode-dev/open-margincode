//! Main goes with a remote whose history was rewritten (`Advance::Rewritten`): the route's
//! answer, the feed, the index, the records and the backup.

use std::sync::Mutex;

use margincode_core::ChangeId;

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

/// Main's index as a pass that was cut off leaves it: main has `app/greeter.py`, the index does
/// not, and holds a file main no longer has; `forgotten`, it does not say which commit it holds.
async fn cut_off(e: &Env, holds: &str, forgotten: bool) {
    let run = async |sql: &str| {
        let q = sqlx::query(sql).execute(e.store.pool()).await;
        q.unwrap();
    };
    run("DELETE FROM symbols WHERE scope = 'main' AND path = 'app/greeter.py'").await;
    run("DELETE FROM index_files WHERE scope = 'main' AND path = 'app/greeter.py'").await;
    if forgotten {
        run("INSERT INTO index_files (repo, scope, path, content_hash)
             VALUES ('demo', 'main', 'app/gone.py', 'x')")
        .await;
        run(
            "INSERT INTO symbols (repo, scope, path, qname, name, kind, signature, start_line, end_line)
             VALUES ('demo', 'main', 'app/gone.py', 'gone', 'gone', 'function', 'def gone()', 1, 2)",
        )
        .await;
        run("DELETE FROM index_scopes WHERE scope = 'main'").await;
    } else {
        run(&format!(
            "UPDATE index_scopes SET change_id = '{holds}' WHERE scope = 'main'"
        ))
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_a_revert_and_an_undo_finish_an_index_that_was_cut_off() {
    let e = env().await;
    // the commit before `app/greeter.py`
    let greeter = std::fs::read_to_string(e.src_path.join("app/greeter.py")).unwrap();
    let bare = commit(&e, &[("app/greeter.py", None)], false);
    advance(&e).await;
    commit(&e, &[("app/greeter.py", Some(&greeter))], false);
    advance(&e).await;
    let all = indexed(&e).await;
    assert!(
        all.iter().any(|s| s.starts_with("app/greeter.py")),
        "{all:?}"
    );

    let last = async |op: &str, agent: &str| {
        let (_, tasks) = call(&e.app, "GET", "/v1/tasks?repo=demo", None).await;
        // newest first
        let mut tasks = tasks["tasks"].as_array().unwrap().iter();
        let t = tasks.find(|t| t["status"] == "merged").unwrap();
        let uri = format!("/v1/tasks/{}/{op}", t["id"].as_str().unwrap());
        let (status, r) = call(&e.app, "POST", &uri, Some(json!({"agent": agent}))).await;
        assert_eq!(status, StatusCode::OK, "{op}: {r}");
    };
    for (i, forgotten) in [false, true].into_iter().enumerate() {
        cut_off(&e, &bare, forgotten).await;
        merge_change(&e, &format!("Upper {i}"), "app/util.py", UPPER).await;
        assert_eq!(indexed(&e).await, all, "merge, forgotten: {forgotten}");
        cut_off(&e, &bare, forgotten).await;
        last("revert", "merger").await;
        assert_eq!(indexed(&e).await, all, "revert, forgotten: {forgotten}");
        merge_change(&e, &format!("Strip {i}"), "app/util.py", STRIP).await;
        cut_off(&e, &bare, forgotten).await;
        last("undo", "merger").await;
        assert_eq!(indexed(&e).await, all, "undo, forgotten: {forgotten}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reindex_drops_the_files_main_no_longer_has() {
    let e = env().await;
    let all = indexed(&e).await;
    cut_off(&e, "", true).await;
    let (status, r) = call(&e.app, "POST", "/v1/reindex", Some(json!({"repo": "demo"}))).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(indexed(&e).await, all);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_cut_off_by_a_restart_is_finished_by_the_same_import() {
    let e = env().await;
    let other = TempDir::new().unwrap();
    let src = e.src_path.to_str().unwrap();
    git(other.path(), &["clone", "-q", src, "."]);
    let import = async |source: &std::path::Path| {
        let body = json!({"name": "demo", "git_source": source, "mine_history": 10});
        call(&e.app, "POST", "/v1/repos", Some(body)).await
    };
    let refused = json!({"error": "invalid input: repo demo already exists"});
    let all = indexed(&e).await;
    let first = trunk(&e).await;
    commit(&e, &[("app/util.py", Some(UPPER))], false);
    assert_eq!(
        import(&e.src_path).await,
        (StatusCode::BAD_REQUEST, refused.clone())
    );

    // stopped while it was indexing
    for table in ["symbols", "index_files", "index_scopes"] {
        let gone = format!("DELETE FROM {table} WHERE repo = 'demo'");
        sqlx::query(&gone).execute(e.store.pool()).await.unwrap();
    }
    let (status, r) = import(other.path()).await;
    assert_eq!(
        (status, &r),
        (StatusCode::BAD_REQUEST, &refused),
        "another source"
    );
    assert!(indexed(&e).await.is_empty());
    let (status, r) = import(&e.src_path).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["state"], "done", "{r}");
    assert_eq!(r["main_change"], first.as_str(), "{r}");
    assert_eq!(r["indexed_files"], 2, "{r}");
    assert!(r["mined_records"].is_u64(), "{r}");
    assert_eq!(indexed(&e).await, all);
    assert_eq!(
        import(&e.src_path).await,
        (StatusCode::BAD_REQUEST, refused)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_indexes_last_so_a_stop_while_it_mines_can_be_finished_too() {
    let seen: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let calls = seen.clone();
    let wrap = move |inner| -> Arc<dyn margincode_core::Vcs> {
        Arc::new(CountingVcs {
            seen: calls,
            ..CountingVcs::new(inner)
        })
    };
    let e = env_with_vcs(wrap, |s| s).await;
    seen.lock().unwrap().clear();
    let body = json!({"name": "two", "git_source": e.src_path, "mine_history": 10});
    let (status, r) = call(&e.app, "POST", "/v1/repos", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let seen = seen.lock().unwrap();
    let mined = seen.iter().position(|c| *c == "history").unwrap();
    assert!(seen[mined..].contains(&"read_files"), "{seen:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pull_mines_its_commits_when_the_history_was_mined_before() {
    let e = env().await;
    // a commit of its own with `message` and what follows it, pulled in one advance
    let pull = async |messages: &[&str]| {
        for message in messages {
            std::fs::write(e.src_path.join("app/util.py"), format!("# {message}\n")).unwrap();
            git(&e.src_path, &["commit", "-qam", message]);
        }
        let (status, r) = advance(&e).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        assert_eq!(r["outcome"], "fast_forwarded", "{r}");
    };
    let notes = async || -> Vec<String> {
        sqlx::query_scalar("SELECT summary FROM records WHERE author_agent = 'git' ORDER BY 1")
            .fetch_all(e.store.pool())
            .await
            .unwrap()
    };
    // nobody mined this project: its pulls stay out of the notes
    pull(&["Badges print names in upper case"]).await;
    pull(&["Cache the names per process"]).await;
    let body = json!({"limit": 1});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/history", Some(body)).await;
    assert_eq!((status, &r["records"]), (StatusCode::OK, &json!(1)), "{r}");

    pull(&["Drop the cache: names change at night", "wip"]).await;
    let mined = async |n: usize| {
        eventually("the pull's commits to be mined", async || {
            notes().await.len() >= n
        })
        .await;
    };
    mined(2).await;
    pull(&[
        "Read names from the staff list",
        "Sort the staff list by surname",
    ])
    .await;
    mined(4).await;
    assert_eq!(
        notes().await,
        [
            "Cache the names per process",
            "Drop the cache: names change at night",
            "Read names from the staff list",
            "Sort the staff list by surname",
        ],
        "each once, and nothing older than the pulls"
    );
}

/// The marks `records/at` gives the record of `summary` on `path`: (stale, changed).
async fn marks(e: &Env, path: &str, summary: &str) -> (Value, Value) {
    let uri = format!("/v1/repos/demo/records/at?path={path}");
    let (status, r) = call(&e.app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let mut items = r["items"].as_array().unwrap().iter();
    let i = items.find(|i| i["summary"] == summary);
    let i = i.unwrap_or_else(|| panic!("no {summary}: {r}"));
    (i["stale"].clone(), i["changed"].clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_symbol_in_a_language_the_index_does_not_read_is_judged_by_its_file() {
    let e = env().await;
    let greet = |text: &str| format!("func greet() string {{ return \"{text}\" }}\n");
    commit(&e, &[("app.go", Some(&greet("hi")))], false);
    advance(&e).await;
    let summary = "greet answers in lower case";
    let body = json!({"kind": "decision", "summary": summary, "agent": "claude",
                      "anchors": [{"path": "app.go", "symbol": "greet"}]});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let state = async || {
        let (_, map) = call(&e.app, "GET", "/v1/repos/demo/memory", None).await;
        map["records"][0]["state"].clone()
    };
    let none = (json!(false), json!(false));
    assert_eq!(marks(&e, "app.go", summary).await, none);
    let line = memory_line(&e, "j-1", summary).await;
    assert!(
        !line.contains("anchor_stale") && !line.contains("changed"),
        "{line}"
    );
    assert_eq!(state().await, "current");
    // a dream is handed the whole file it is, not the head of it as the symbol's lines
    let dream = json!({"agent": "dreamer", "mode": "review"});
    let (_, d) = call(&e.app, "POST", "/v1/repos/demo/dreams", Some(dream)).await;
    let code = &d["items"][0]["code"][0];
    assert_eq!(code["lines"], 1, "{d}");
    assert_eq!(code["symbol"], Value::Null, "{d}");
    let end = format!("/v1/dreams/{}/finish", d["dream"]["id"].as_str().unwrap());
    call(&e.app, "POST", &end, Some(json!({"agent": "dreamer"}))).await;

    // the first push is taken as the record's own code, the next one is an edit
    commit(&e, &[("app.go", Some(&greet("hello")))], false);
    advance(&e).await;
    assert_eq!(marks(&e, "app.go", summary).await, none);
    commit(&e, &[("app.go", Some(&greet("good day")))], false);
    advance(&e).await;
    assert_eq!(
        marks(&e, "app.go", summary).await,
        (json!(false), json!(true))
    );
    let line = memory_line(&e, "j-2", summary).await;
    assert!(line.contains("changed since recorded"), "{line}");
    assert_eq!(state().await, "code_changed");

    // a file that is gone is still gone
    commit(&e, &[("app.go", None)], false);
    advance(&e).await;
    assert_eq!(marks(&e, "app.go", summary).await.0, json!(true));
    assert_eq!(state().await, "anchor_gone");
}

/// A daemon from before the index read JavaScript kept the hash of the whole file for a note on one
/// of its functions, and so did a verdict. The file enters main's index when somebody changes it, or
/// with a reindex; in neither order does a note on a function that is as it was read as changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_reads_a_new_language_marks_no_note_as_changed() {
    let e = env().await;
    let js = "function greet() { return 'hi' }\nfunction leave() { return 'bye' }\n";
    let files = ["app.js", "late.js", "web.js"].map(|p| (p, Some(js)));
    commit(&e, &files, false);
    advance(&e).await;
    let note = async |summary: &str, anchors: Value| {
        let body = json!({"kind": "decision", "summary": summary, "agent": "claude",
                          "anchors": anchors});
        let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        r["id"].as_str().unwrap().to_owned()
    };
    let greet = |path: &str| json!({"path": path, "symbol": "greet"});
    note("greet is short", json!([greet("app.js")])).await;
    let judged = note(
        "both are short",
        json!([{"path": "app.js"}, greet("app.js")]),
    )
    .await;
    note("web greets too", json!([greet("web.js")])).await;
    // a task that changed the file before the upgrade, with a note on what it wrote
    let t = start_task(&e, "greet louder").await;
    let louder = js.replace("hi", "HI");
    std::fs::write(ws_dir(&e, &t).join("late.js"), &louder).unwrap();
    let id = t["task"]["id"].as_str().unwrap();
    let body = json!({"kind": "decision", "summary": "late greets loudly",
                      "agent": t["task"]["owner_agent"], "anchors": [greet("late.js")]});
    let uri = format!("/v1/tasks/{id}/checkpoint");
    let (status, r) = call(&e.app, "POST", &uri, Some(json!({"summary": "wip"}))).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let (status, r) = call(
        &e.app,
        "POST",
        &format!("/v1/tasks/{id}/records"),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{r}");

    // as the older version left it all
    let sql = async |sql: &str, hash: &str| {
        let done = sqlx::query(sql).bind(hash).execute(e.store.pool()).await;
        assert!(done.unwrap().rows_affected() > 0, "{sql}");
    };
    let whole = |text: &str| {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(text))
    };
    let was = whole(js);
    for table in ["symbols", "index_files"] {
        sql(&format!("DELETE FROM {table} WHERE $1 <> ''"), &was).await;
    }
    sql(
        "UPDATE anchors SET content_hash = $1 WHERE path = 'app.js'",
        &was,
    )
    .await;
    let of_task = "UPDATE anchors SET content_hash = $1 WHERE path = 'late.js'";
    sql(of_task, &whole(&louder)).await;
    // old enough that the next change to the code is an edit, not the push of what was noted
    let older = "UPDATE records SET created_at = created_at - interval '30 days' WHERE $1 <> ''";
    sql(older, &was).await;
    // edited after the note, before the upgrade
    sql(
        "UPDATE anchors SET content_hash = $1 WHERE path = 'web.js'",
        "old",
    )
    .await;
    sqlx::query(
        "INSERT INTO record_verdicts (id, record_id, verdict, reason, anchor_hashes, author_agent)
         VALUES (gen_random_uuid(), $1::uuid, 'confirmed', 'it is so', $2, 'dreamer')",
    )
    .bind(&judged)
    .bind(json!([was, was]))
    .execute(e.store.pool())
    .await
    .unwrap();

    margincode_daemon::rehash_newly_read(&e.state)
        .await
        .unwrap();
    let states = async |both: &str, when: &str| {
        let (_, map) = call(&e.app, "GET", "/v1/repos/demo/memory", None).await;
        let state = |summary: &str| {
            let mut all = map["records"].as_array().unwrap().iter();
            all.find(|r| r["summary"] == summary).unwrap()["state"].clone()
        };
        assert_eq!(state("greet is short"), "current", "{when}: {map}");
        assert_eq!(state("both are short"), both, "{when}: {map}");
        assert_eq!(state("web greets too"), "code_changed", "{when}: {map}");
        assert_eq!(state("late greets loudly"), "current", "{when}: {map}");
    };
    let hash = async |path: &str| -> String {
        let sql = "SELECT min(content_hash) FROM anchors WHERE path = $1 AND symbol IS NOT NULL";
        let row = sqlx::query_scalar(sql).bind(path);
        row.fetch_one(e.store.pool()).await.unwrap()
    };
    assert_eq!(
        hash("app.js").await,
        whole("function greet() { return 'hi' }")
    );
    assert_eq!(
        hash("late.js").await,
        whole("function greet() { return 'HI' }")
    );
    assert!(indexed(&e).await.is_empty());
    states("current", "started").await;
    let none = (json!(false), json!(false));
    assert_eq!(marks(&e, "app.js", "greet is short").await, none);

    // the normal way in: somebody changes another function of the file
    commit(
        &e,
        &[("app.js", Some(&js.replace("bye", "goodbye")))],
        false,
    );
    advance(&e).await;
    assert_eq!(indexed(&e).await, ["app.js:greet", "app.js:leave"]);
    assert_eq!(marks(&e, "app.js", "greet is short").await, none);
    merge_task(&e, &t, "late.js").await;
    states("code_changed", "changed by hand").await;

    let (status, r) = call(&e.app, "POST", "/v1/reindex", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert!(indexed(&e).await.contains(&"web.js:greet".to_owned()));
    states("code_changed", "reindexed").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_the_index_takes_no_symbol_for_is_judged_by_its_file() {
    let e = env().await;
    let cart = |tag: &str| format!("export const Cart = memo(() => <{tag}/>);\n");
    commit(&e, &[("cart.tsx", Some(&cart("div")))], false);
    advance(&e).await;
    let summary = "the cart is memoized";
    let body = json!({"kind": "decision", "summary": summary, "agent": "claude",
                      "anchors": [{"path": "cart.tsx", "symbol": "Cart"}]});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let state = async || {
        let (_, map) = call(&e.app, "GET", "/v1/repos/demo/memory", None).await;
        map["records"][0]["state"].clone()
    };
    let none = (json!(false), json!(false));
    assert_eq!(marks(&e, "cart.tsx", summary).await, none);
    assert_eq!(state().await, "current");
    let dream = json!({"agent": "dreamer", "mode": "review"});
    let (_, d) = call(&e.app, "POST", "/v1/repos/demo/dreams", Some(dream)).await;
    let code = &d["items"][0]["code"][0];
    assert_eq!(code["lines"], 1, "{d}");
    assert_eq!(code["symbol"], Value::Null, "{d}");
    let end = format!("/v1/dreams/{}/finish", d["dream"]["id"].as_str().unwrap());
    call(&e.app, "POST", &end, Some(json!({"agent": "dreamer"}))).await;

    // the first push is taken as the record's own code, the next one is an edit
    commit(&e, &[("cart.tsx", Some(&cart("p")))], false);
    advance(&e).await;
    assert_eq!(marks(&e, "cart.tsx", summary).await, none);
    commit(&e, &[("cart.tsx", Some(&cart("ul")))], false);
    advance(&e).await;
    let changed = (json!(false), json!(true));
    assert_eq!(marks(&e, "cart.tsx", summary).await, changed);
    assert_eq!(state().await, "code_changed");

    // the file stays and the name goes
    commit(&e, &[("cart.tsx", Some("export {};\n"))], false);
    advance(&e).await;
    assert_eq!(marks(&e, "cart.tsx", summary).await.0, json!(true));
    assert_eq!(state().await, "anchor_gone");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_anchor_is_stored_as_the_repository_names_its_file() {
    let e = env().await;
    let src = e.src_path.canonicalize().unwrap();
    let record = async |path: &str| {
        let body = json!({"kind": "note", "summary": "names", "agent": "claude",
                          "anchors": [{"path": path, "symbol": "format_name"}]});
        let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{r}");
        r
    };
    for path in [
        "app/util.py",
        "./app/util.py",
        &format!("{}/app/util.py", src.display()),
        // another machine's checkout, in a folder named as the project
        "/home/demo/work/demo/app/util.py",
        r"C:\work\demo\app\util.py",
    ] {
        let r = record(path).await;
        assert_eq!(r["anchors"][0]["path"], "app/util.py", "{path}: {r}");
        assert!(r["anchor_hashes"][0].is_string(), "{path}: {r}");
        assert_eq!(r["warnings"], json!([]), "{path}: {r}");
    }
    let r = record("/etc/util.py").await;
    assert_eq!(r["anchors"][0]["path"], "/etc/util.py", "{r}");
    let warning = r["warnings"][0].as_str().unwrap_or_default();
    assert!(warning.contains("/etc/util.py"), "{r}");

    // in a task the full path is the one of its workspace
    let t = start_task(&e, "Names").await;
    let full = format!(
        "{}/app/util.py",
        t["task"]["workspace_path"].as_str().unwrap()
    );
    let body = json!({"kind": "note", "summary": "names", "agent": "claude",
                      "anchors": [{"path": full, "symbol": null}]});
    let uri = format!("/v1/tasks/{}/records", id(&t));
    let (status, r) = call(&e.app, "POST", &uri, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    assert_eq!(r["anchors"][0]["path"], "app/util.py", "{r}");
}

/// The summaries `records/at` shows for `path`.
async fn shown_at(e: &Env, path: &str) -> Vec<String> {
    let uri = format!("/v1/repos/demo/records/at?path={path}");
    let (status, r) = call(&e.app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let items = r["items"].as_array().cloned().unwrap_or_default();
    let summaries = items
        .iter()
        .map(|i| i["summary"].as_str().unwrap().to_owned());
    summaries.collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_files_records_are_shown_at_its_new_place() {
    let e = env().await;
    let rest: String = (0..9).map(|i| format!("LIMIT_{i} = {i}\n")).collect();
    let text = format!("def format_name(n):\n    return n.title()\n\n{rest}");
    commit(&e, &[("app/util.py", Some(&text))], false);
    advance(&e).await;
    let summary = "names are title case";
    remember(&e, summary).await;
    // a line more on the way: a move with an edit is a move still
    let moved = format!("{text}LAST = 9\n");
    std::fs::create_dir(e.src_path.join("lib")).unwrap();
    commit(
        &e,
        &[("app/util.py", None), ("lib/names.py", Some(&moved))],
        false,
    );
    advance(&e).await;
    let none = (json!(false), json!(false));
    assert_eq!(marks(&e, "lib/names.py", summary).await, none);

    // another file at the old place, and what is recorded there from now on, are not the moved one
    commit(&e, &[("app/util.py", Some(STRIP))], false);
    advance(&e).await;
    remember(&e, "names are stripped here").await;
    assert_eq!(shown_at(&e, "lib/names.py").await, [summary]);

    // and once more, by a task's merge, with a change of the code the record is about
    let t = start_task(&e, "Move the names").await;
    let ws = ws_dir(&e, &t);
    std::fs::remove_file(ws.join("lib/names.py")).unwrap();
    std::fs::write(
        ws.join("app/names.py"),
        moved.replace(".title()", ".upper()"),
    )
    .unwrap();
    let post = async |op: &str, body: Value| {
        let uri = format!("/v1/tasks/{}/{op}", id(&t));
        let (status, r) = call(&e.app, "POST", &uri, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{op}: {r}");
    };
    post(
        "records",
        json!({"kind": "note", "summary": "moved", "agent": "claude"}),
    )
    .await;
    post("submit", json!({"agent": "claude"})).await;
    let ran = json!({"agent": "claude", "command": "pytest", "exit_code": 0});
    post("validate", ran).await;
    post("review", json!({"reviewer": "codex", "verdict": "approve"})).await;
    post("merge", json!({"agent": "merger"})).await;
    assert_eq!(
        marks(&e, "app/names.py", summary).await,
        (json!(false), json!(true))
    );

    // the record itself is as it was written
    let path: String = sqlx::query_scalar(
        "SELECT path FROM anchors a JOIN records r ON r.id = a.record_id WHERE r.summary = $1",
    )
    .bind(summary)
    .fetch_one(e.store.pool())
    .await
    .unwrap();
    assert_eq!(path, "app/util.py");
}

/// What is recorded on a file's old path after it moved, with no other file there, is about it: what
/// replaces a record takes its code, and a task that began before the move has the old path still.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_recorded_after_a_move_on_the_old_path_is_shown_at_the_new_one() {
    let e = env().await;
    commit(&e, &[("app/util.py", Some(UPPER))], false);
    advance(&e).await;
    remember(&e, "names are title case").await;
    let t = start_task(&e, "Name people").await;
    let asked = json!({"question": "Which names are cut?", "options": ["long ones", "none"],
        "recommended": "none", "why": "nobody asked", "depends": "the page", "undo": "workspace",
        "state": {"done": "nothing", "remaining": "all of it"}, "agent": "claude",
        "anchors": [{"path": "app/util.py"}]});
    let uri = format!("/v1/tasks/{}/questions", id(&t));
    let (status, q) = call(&e.app, "POST", &uri, Some(asked)).await;
    assert_eq!(status, StatusCode::OK, "{q}");
    for (from, to) in [
        ("app/util.py", "app/names.py"),
        ("app/names.py", "app/people.py"),
    ] {
        commit(&e, &[(from, None), (to, Some(UPPER))], false);
        advance(&e).await;
    }

    let old: uuid::Uuid = sqlx::query_scalar("SELECT id FROM records WHERE summary = $1")
        .bind("names are title case")
        .fetch_one(e.store.pool())
        .await
        .unwrap();
    let body = json!({"kind": "decision", "summary": "names are upper case", "agent": "claude",
                      "supersedes": old});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let uri = format!("/v1/questions/{}/answer", q["id"].as_str().unwrap());
    let answer = json!({"by": "alice", "option": "long ones"});
    let (status, r) = call(&e.app, "POST", &uri, Some(answer)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let body = json!({"kind": "note", "summary": "cutting is slow", "agent": "claude",
                      "anchors": [{"path": "app/util.py"}]});
    let uri = format!("/v1/tasks/{}/records", id(&t));
    let (status, r) = call(&e.app, "POST", &uri, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");

    let mut shown = shown_at(&e, "app/people.py").await;
    shown.sort();
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown[0].contains("long ones"), "{shown:?}");
    assert_eq!(shown[1..], ["cutting is slow", "names are upper case"]);
}

/// A dream reads a moved file's code where it is now, and is not told that it is gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_dream_is_given_the_code_of_a_moved_file() {
    let e = env().await;
    commit(&e, &[("app/util.py", Some(UPPER))], false);
    advance(&e).await;
    remember(&e, "names are upper case").await;
    commit(
        &e,
        &[("app/util.py", None), ("app/names.py", Some(UPPER))],
        false,
    );
    advance(&e).await;
    let ask = json!({"agent": "dreamer", "mode": "review"});
    let (status, d) = call(&e.app, "POST", "/v1/repos/demo/dreams", Some(ask)).await;
    assert_eq!(status, StatusCode::OK, "{d}");
    let code = json!([{"path": "app/names.py", "symbol": "format_name", "text": UPPER.trim_end(),
                       "moved_from": "app/util.py"}]);
    assert_eq!(d["items"][0]["code"], code, "{d}");
}

async fn links(e: &Env) -> Vec<(String, String, f32)> {
    sqlx::query_as(
        "SELECT s.path || ':' || s.qname, d.path || ':' || d.qname, r.weight FROM symbol_refs r
         JOIN symbols s ON s.id = r.src JOIN symbols d ON d.id = r.dst
         WHERE s.scope = 'main' ORDER BY 1, 2",
    )
    .fetch_all(e.store.pool())
    .await
    .unwrap()
}

/// Takes `app/greeter.py` out of main's index and writes it again as an import or a reindex does,
/// its links left for the end.
async fn without_links(e: &Env) -> PgIndex {
    let index = PgIndex::new(e.store.pool().clone());
    let path = "app/greeter.py".to_owned();
    index
        .remove_paths("demo", "main", std::slice::from_ref(&path))
        .await
        .unwrap();
    let bytes = std::fs::read(e.src_path.join(&path)).unwrap();
    index
        .index_paths_unlinked("demo", "main", None, true, vec![(path, bytes)])
        .await
        .unwrap();
    assert_eq!(links(e).await, vec![]);
    index
}

async fn reindex(e: &Env) {
    let body = json!({"repo": "demo"});
    let (status, r) = call(&e.app, "POST", "/v1/reindex", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn links_a_stopped_import_did_not_make_are_made_by_what_finishes_it() {
    let e = env().await;
    let all = links(&e).await;
    assert!(!all.is_empty());
    without_links(&e).await;
    advance(&e).await;
    assert_eq!(links(&e).await, all, "by an advance");
    without_links(&e).await;
    reindex(&e).await;
    assert_eq!(links(&e).await, all, "by a reindex");
}

/// A reindex does not hold the merge lock while it writes, so a merge may index its own files and
/// record its commit before the reindex has linked.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_during_a_reindex_does_not_hide_that_links_are_missing() {
    let e = env().await;
    let all = links(&e).await;
    let index = without_links(&e).await;
    let merged = ChangeId(trunk(&e).await);
    index
        .set_scope_change("demo", "main", &merged)
        .await
        .unwrap();
    assert_eq!(index.scope_change("demo", "main").await.unwrap(), None);
    reindex(&e).await;
    assert_eq!(links(&e).await, all);
    assert_eq!(
        index.scope_change("demo", "main").await.unwrap(),
        Some(merged)
    );
}
