//! `serve_with` / `run_with`: the daemon's start-up as a library call, so a binary built on
//! Margincode starts like `margincode-daemon` and adds its own routes and migrations.

use crate::common::{HANG, call, eventually, git};

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use margincode_daemon::{AppState, BoxError, Config, serve_with};
use margincode_testutil::TestDb;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static EXT: sqlx::migrate::Migrator = sqlx::migrate!("./tests/ext_migrations");

fn config(db: &TestDb, dir: &std::path::Path, token: Option<&str>) -> Config {
    config_at(Some(db.url.clone()), dir, token)
}

fn config_at(database_url: Option<String>, dir: &std::path::Path, token: Option<&str>) -> Config {
    Config {
        database_url,
        pg_dir: dir.join("pg"),
        pg_install_dir: None,
        store_root: dir.join("store"),
        ws_root: dir.join("ws"),
        ws_host_root: dir.join("ws"),
        listen: "127.0.0.1:0".into(),
        embed_api_key: None,
        embed: None,
        qdrant_url: None,
        expand_cap: None,
        index_max_fanout: None,
        pg_max_connections: 4,
        max_concurrent_starts: None,
        lease_secs: 1800,
        attention: Default::default(),
        build_cache: true,
        commit_author: None,
        plain_records: false,
        exec_bit: Default::default(),
        ws_retain_secs: Some(3600),
        disk_min_free_bytes: 0,
        build_budget_bytes: 0,
        build_idle_secs: 1800,
        backup_remotes: Vec::new(),
        token: token.map(str::to_owned),
    }
}

async fn board_rows(State(st): State<AppState>) -> String {
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ee.board")
        .fetch_one(st.pool())
        .await
        .unwrap();
    format!("rows={n}")
}

async fn get_raw(addr: std::net::SocketAddr, path: &str, token: Option<&str>) -> (u16, String) {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let auth = token
        .map(|t| format!("authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!("GET {path} HTTP/1.1\r\nhost: x\r\n{auth}connection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).await.unwrap();
    let code = buf[9..12].parse().unwrap();
    let body = buf.split("\r\n\r\n").nth(1).unwrap_or_default().to_owned();
    (code, body)
}

async fn wait_up(addr: std::net::SocketAddr) {
    eventually(&format!("the daemon to listen on {addr}"), async || {
        tokio::net::TcpStream::connect(addr).await.is_ok()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_with_serves_core_and_extension_routes_and_runs_extension_migrations() {
    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&db, dir.path(), Some("secret"));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();

    // Not spawned: the `customize` future holds sqlx borrows that are not `Send` for every
    // lifetime, which a binary's `main` never needs; the test drives server and client together.
    let server = serve_with(
        cfg,
        listener,
        |state: AppState| async move {
            state.migrate_extension("ee", &EXT).await?;
            let extra = Router::new().route("/v1/ee/board", get(board_rows));
            Ok::<_, BoxError>((state, extra))
        },
        async move {
            let _ = stopped.await;
        },
    );
    let client = async move {
        wait_up(addr).await;
        assert_eq!(get_raw(addr, "/healthz", None).await, (200, "ok".into()));
        assert_eq!(get_raw(addr, "/v1/repos", None).await.0, 401);
        let (code, body) = get_raw(addr, "/v1/repos", Some("secret")).await;
        assert_eq!(code, 200, "{body}");
        assert_eq!(get_raw(addr, "/v1/ee/board", None).await.0, 401);
        assert_eq!(
            get_raw(addr, "/v1/ee/board", Some("secret")).await,
            (200, "rows=0".into())
        );
        stop.send(()).unwrap();
    };
    let (served, ()) = tokio::time::timeout(HANG, async { tokio::join!(server, client) })
        .await
        .expect("daemon stops on the shutdown future");
    served.unwrap();
}

/// What `rehash_newly_read` does is in `tests/follow.rs`; here, that a start does it.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_puts_a_functions_own_hash_on_a_note_from_before_its_language_was_read() {
    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir(&src).unwrap();
    std::fs::write(src.join("a.js"), "function a() {}\nfunction b() {}\n").unwrap();
    git(&src, &["init", "-q", "-b", "main"]);
    git(&src, &["add", "-A"]);
    git(&src, &["commit", "-qm", "init"]);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let hash = "SELECT content_hash FROM anchors WHERE symbol IS NOT NULL";
    let file = "SELECT content_hash FROM anchors WHERE symbol IS NULL";
    let (own, owned) = tokio::sync::oneshot::channel::<String>();

    let server = serve_with(
        config(&db, dir.path(), None),
        listener,
        |state: AppState| async move {
            let app = margincode_daemon::router(state.clone());
            let repo = serde_json::json!({"name": "demo", "git_source": src});
            let (status, r) = call(&app, "POST", "/v1/repos", Some(repo)).await;
            assert_eq!(status, 200, "{r}");
            let note = serde_json::json!({"kind": "note", "summary": "b is empty", "agent": "x",
                "anchors": [{"path": "a.js"}, {"path": "a.js", "symbol": "b"}]});
            let (status, r) = call(&app, "POST", "/v1/repos/demo/records", Some(note)).await;
            assert_eq!(status, 200, "{r}");
            let pool = state.pool();
            let now: String = sqlx::query_scalar(hash).fetch_one(pool).await?;
            own.send(now).unwrap();
            for old in [
                "DELETE FROM symbols",
                "DELETE FROM index_files",
                &format!("UPDATE anchors SET content_hash = ({file})"),
            ] {
                sqlx::query(old).execute(pool).await?;
            }
            Ok::<_, BoxError>((state, Router::new()))
        },
        async move {
            let _ = stopped.await;
        },
    );
    let client = async {
        wait_up(addr).await;
        assert_eq!(get_raw(addr, "/healthz", None).await.0, 200);
        let pool = sqlx::PgPool::connect(&db.url).await.unwrap();
        let read =
            async |sql: &str| -> String { sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap() };
        let own = owned.await.unwrap();
        assert_ne!(read(file).await, own);
        assert_eq!(read(hash).await, own);
        stop.send(()).unwrap();
    };
    let (served, ()) = tokio::time::timeout(HANG, async { tokio::join!(server, client) })
        .await
        .expect("daemon stops on the shutdown future");
    served.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_error_from_customize_stops_start_up_before_serving() {
    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let err = serve_with(
        config(&db, dir.path(), None),
        listener,
        |_state: AppState| async move {
            Err::<(AppState, Router<AppState>), BoxError>("no master key".into())
        },
        std::future::pending(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.to_string(), "no master key");
}

#[tokio::test(flavor = "multi_thread")]
async fn customize_can_watch_for_the_daemons_shutdown() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let (ran, customized) = tokio::sync::oneshot::channel::<()>();
    let (saw, seen_down) = tokio::sync::oneshot::channel::<()>();
    let seen = Arc::new(AtomicBool::new(false));
    let flag = seen.clone();

    let server = serve_with(
        config(&db, dir.path(), None),
        listener,
        move |state: AppState| async move {
            let mut shutdown = state.shutdown();
            assert!(!*shutdown.borrow(), "not shutting down at start-up");
            tokio::spawn(async move {
                shutdown.wait_for(|down| *down).await.unwrap();
                flag.store(true, Ordering::SeqCst);
                let _ = saw.send(());
            });
            let _ = ran.send(());
            Ok::<_, BoxError>((state, Router::new()))
        },
        async move {
            let _ = stopped.await;
        },
    );
    let client = async move {
        customized.await.expect("serve_with ran customize");
        assert!(!seen.load(Ordering::SeqCst), "shutdown seen while serving");
        stop.send(()).unwrap();
        seen_down
            .await
            .expect("the extension task saw the shutdown");
        assert!(seen.load(Ordering::SeqCst));
    };
    let (served, ()) = tokio::time::timeout(HANG, async { tokio::join!(server, client) })
        .await
        .expect("daemon stops on the shutdown future");
    served.unwrap();
}

/// The vector index is made from Postgres, and a backup leaves it out: one that comes up empty is
/// filled again without anyone asking.
#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_starts_on_an_empty_vector_index_fills_it() {
    use margincode_core::{IntentStore, NewTask, RecordKind, SemanticKind};
    use margincode_semantic::{Embedder, MemoryIndex, ScriptedEmbedder, VectorIndex};
    use std::sync::Arc;

    let db = TestDb::new().await;
    let store = margincode_store::PgStore::connect(&db.url).await.unwrap();
    let task = NewTask {
        repo: "demo".into(),
        title: "Prices".into(),
        goal: "g".into(),
        owner_agent: "a".into(),
    };
    let task = store.create_task(task).await.unwrap();
    let note = margincode_core::NewRecord {
        task_id: task.id,
        kind: RecordKind::Note,
        summary: "prices are in cents".into(),
        body: String::new(),
        change_id: None,
        supersedes: None,
        author_agent: "a".into(),
        anchors: vec![],
        draft: false,
        source: None,
        outside: None,
    };
    store.add_record(note).await.unwrap();
    store.clear_outbox(None).await.unwrap(); // it was embedded, before the index was lost

    let (embedder, memory) = (ScriptedEmbedder::new(8), MemoryIndex::new());
    let asked = embedder
        .embed(&["prices are in cents".into()])
        .await
        .unwrap()
        .remove(0);
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let vectors = memory.clone();
    let server = serve_with(
        config(&db, dir.path(), None),
        listener,
        move |state: AppState| async move {
            let state = state.with_index_backend(Arc::new(embedder), Arc::new(vectors));
            Ok::<_, BoxError>((state, Router::new()))
        },
        async move {
            let _ = stopped.await;
        },
    );
    let client = async move {
        eventually("the old note to be in the index", async || {
            let hits = memory.search(SemanticKind::Record, "demo", &asked, 5).await;
            hits.is_ok_and(|hits| hits.len() == 1)
        })
        .await;
        stop.send(()).unwrap();
    };
    let (served, ()) = tokio::time::timeout(HANG, async { tokio::join!(server, client) })
        .await
        .expect("daemon stops on the shutdown future");
    served.unwrap();
}

#[test]
fn daemon_version_and_help_exit_without_opening_db_or_port() {
    let run = |args: &[&str]| {
        let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_margincode-daemon"))
            .args(args)
            .env("AV_DATABASE_URL", "postgres://127.0.0.1:1/nope")
            .env("AV_LISTEN", "not-a-valid-listen-addr")
            .env("AV_ASK_LEVEL", "invalid-level")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = std::time::Instant::now();
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > std::time::Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("margincode-daemon {args:?} hung instead of exiting");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        child.wait_with_output().unwrap()
    };

    for flag in ["--version", "-V"] {
        let out = run(&[flag]);
        assert!(
            out.status.success(),
            "{flag} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            stdout.trim(),
            format!("margincode-daemon {}", env!("CARGO_PKG_VERSION")),
            "{flag}: {stdout}"
        );
    }

    for flag in ["--help", "-h"] {
        let out = run(&[flag]);
        assert!(
            out.status.success(),
            "{flag} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("--version"), "{flag}: {stdout}");
    }

    let bad = run(&["--unknown-flag"]);
    assert!(!bad.status.success(), "unexpected flag should fail");
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("--version"), "{stderr}");
}

/// Lite mode in `dir`, on the Postgres installed in `install`, with a table of its own.
fn lite(
    dir: &std::path::Path,
    install: std::path::PathBuf,
    listener: TcpListener,
    stopped: tokio::sync::oneshot::Receiver<()>,
) -> impl Future<Output = Result<(), BoxError>> {
    let mut cfg = config_at(None, dir, None);
    cfg.pg_install_dir = Some(install);
    serve_with(
        cfg,
        listener,
        |state: AppState| async move {
            sqlx::query("CREATE TABLE kept (n int)")
                .execute(state.pool())
                .await?;
            Ok::<_, BoxError>((state, Router::new().route("/keep", get(keep))))
        },
        async move {
            let _ = stopped.await;
        },
    )
}

async fn keep(State(st): State<AppState>) -> Result<String, axum::http::StatusCode> {
    sqlx::query_scalar::<_, i64>(
        "WITH added AS (INSERT INTO kept VALUES (1) RETURNING n)
         SELECT (SELECT count(*) FROM kept) + (SELECT count(*) FROM added)",
    )
    .fetch_one(st.pool())
    .await
    .map(|n| n.to_string())
    .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
}

/// What `docker run` does without an init process: the server, once its starter has ended, is a
/// child of this process, which has to reap it.
#[cfg(target_os = "linux")]
fn adopt_orphans() {
    // SAFETY: PR_SET_CHILD_SUBREAPER reads only its integer argument
    assert_eq!(0, unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) });
}
#[cfg(not(target_os = "linux"))]
fn adopt_orphans() {}

#[tokio::test(flavor = "multi_thread")]
async fn lite_modes_postgres_is_started_again_when_it_dies() {
    let Some(install) = crate::embedded_pg::install_dir() else {
        return;
    };
    adopt_orphans();
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let server = lite(dir.path(), install.into(), listener, stopped);
    let client = async {
        assert_eq!(get_raw(addr, "/keep", None).await, (200, "1".into()));
        crate::embedded_pg::kill(&dir.path().join("pg"));
        let died = std::time::Instant::now();
        eventually("a second row", async || {
            get_raw(addr, "/keep", None).await == (200, "2".into())
        })
        .await;
        assert!(died.elapsed().as_secs() < 15, "{:?}", died.elapsed());
        stop.send(()).unwrap();
    };
    let (served, ()) = tokio::time::timeout(HANG, async { tokio::join!(server, client) })
        .await
        .expect("the daemon stops on the shutdown future");
    served.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_ends_with_an_error_when_its_postgres_cannot_be_started_again() {
    let Some(install) = crate::embedded_pg::install_dir() else {
        return;
    };
    adopt_orphans();
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("install");
    std::os::unix::fs::symlink(&install, &link).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (_stop, stopped) = tokio::sync::oneshot::channel();
    let server = lite(dir.path(), link.clone(), listener, stopped);
    let client = async {
        assert_eq!(get_raw(addr, "/keep", None).await, (200, "1".into()));
        std::fs::remove_file(&link).unwrap();
        crate::embedded_pg::kill(&dir.path().join("pg"));
        std::future::pending::<()>().await
    };
    let err = tokio::time::timeout(HANG, async {
        tokio::select! { served = server => served, () = client => unreachable!() }
    })
    .await
    .expect("the daemon ends")
    .unwrap_err();
    assert!(err.to_string().contains("start again"), "{err}");
}
