//! `POST /v1/reindex` runs on its own, whatever its client does, and a daemon whose vector index
//! lost its notes fills it again (`tests/serve.rs` starts one on an empty index).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::common::{Env, call, env_with, eventually, start_task};

use axum::http::StatusCode;
use margincode_core::{SemanticHit, SemanticKind};
use margincode_daemon::{refill_if_lost, worker_tick};
use margincode_semantic::{Embedder, MemoryIndex, ScriptedEmbedder, UpsertPoint, VectorIndex};
use serde_json::json;
use tokio::sync::Semaphore;

const DIM: usize = 8;

/// An embedder that is asked, then answers only as often as `gate` lets it.
#[derive(Clone)]
struct Gated {
    asked: Arc<AtomicUsize>,
    gate: Arc<Semaphore>,
}

#[async_trait::async_trait]
impl Embedder for Gated {
    async fn dimension(&self) -> margincode_core::Result<usize> {
        Ok(DIM)
    }
    async fn embed(&self, texts: &[String]) -> margincode_core::Result<Vec<Vec<f32>>> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.gate.acquire().await.unwrap().forget();
        ScriptedEmbedder::new(DIM).embed(texts).await
    }
}

async fn gated_env() -> (Env, Gated) {
    let gated = Gated {
        asked: Arc::default(),
        gate: Arc::new(Semaphore::new(0)),
    };
    let embedder = Arc::new(gated.clone());
    let e = env_with(|s| s.with_index_backend(embedder, Arc::new(MemoryIndex::new()))).await;
    start_task(&e, "Improve greeting").await;
    gated.asked.store(0, Ordering::SeqCst); // the task's pack asked too, and gave up
    (e, gated)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reindex_goes_on_when_its_client_goes_away() {
    let (e, gated) = gated_env().await;
    let app = e.app.clone();
    let client =
        tokio::spawn(async move { call(&app, "POST", "/v1/reindex", Some(json!({}))).await });
    eventually("the reindex to embed", async || {
        gated.asked.load(Ordering::SeqCst) > 0
    })
    .await;
    client.abort();
    assert!(client.await.unwrap_err().is_cancelled());
    gated.gate.add_permits(10_000);

    eventually("the queue to empty with no worker running", async || {
        e.store.outbox_count(None).await.unwrap() == 0
    })
    .await;
    let worker = e.state.worker().unwrap();
    eventually("the worker's lock to be free", async || {
        let tick = worker_tick(e.state.pool(), &worker).await;
        tick.unwrap().is_some()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reindex_asked_not_to_wait_is_polled() {
    let (e, gated) = gated_env().await;
    let ask = json!({"repo": "demo", "wait": false});
    let (status, none) = call(&e.app, "GET", "/v1/reindex?repo=demo", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{none}");

    for _ in 0..2 {
        let (status, job) = call(&e.app, "POST", "/v1/reindex", Some(ask.clone())).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{job}");
        assert_eq!(job["state"], "running", "{job}");
    }
    eventually("the reindex to embed", async || {
        gated.asked.load(Ordering::SeqCst) > 0
    })
    .await;
    let (_, job) = call(&e.app, "GET", "/v1/reindex?repo=demo", None).await;
    assert_eq!(job["state"], "running", "{job}");
    assert!(job["left"].as_i64().unwrap() > 0, "{job}");

    gated.gate.add_permits(10_000);
    let mut done = json!(null);
    eventually("the reindex to end", async || {
        done = call(&e.app, "GET", "/v1/reindex?repo=demo", None).await.1;
        done["state"] != "running"
    })
    .await;
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["left"], 0, "{done}");
    assert_eq!(done["degraded"], json!([]), "{done}");
    assert!(done["enqueued"].as_i64().unwrap() > 0, "{done}");
    assert_eq!(done["upserted"], done["enqueued"], "one run only: {done}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_note_written_while_a_reindex_reads_is_embedded_too() {
    let memory = MemoryIndex::new();
    let vectors = Arc::new(memory.clone());
    let e = env_with(|s| s.with_index_backend(Arc::new(ScriptedEmbedder::new(DIM)), vectors)).await;
    start_task(&e, "Improve greeting").await;
    // the reindex reads the conventions after the notes: it waits there
    let mut tx = e.state.pool().begin().await.unwrap();
    sqlx::query("LOCK TABLE conventions IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let app = e.app.clone();
    let reindex =
        tokio::spawn(async move { call(&app, "POST", "/v1/reindex", Some(json!({}))).await });
    eventually("the reindex to wait", async || {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE NOT granted
                             AND relation = 'conventions'::regclass
                             AND database = (SELECT oid FROM pg_database
                                             WHERE datname = current_database()))",
        )
        .fetch_one(e.state.pool())
        .await
        .unwrap()
    })
    .await;
    let note = json!({"kind": "note", "summary": "hello is cached", "agent": "claude"});
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/records", Some(note)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    tx.commit().await.unwrap();
    let (status, r) = reindex.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{r}");

    assert_eq!(e.store.outbox_count(None).await.unwrap(), 0);
    let embedded = memory.count(SemanticKind::Record).await.unwrap();
    assert_eq!(embedded, e.store.count_embedded_records().await.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_index_that_lost_its_notes_is_filled_again_and_no_other() {
    let memory = MemoryIndex::new();
    let vectors = Arc::new(memory.clone());
    let e = env_with(|s| s.with_index_backend(Arc::new(ScriptedEmbedder::new(DIM)), vectors)).await;
    start_task(&e, "Improve greeting").await;
    assert!(
        !refill_if_lost(&e.state).await.unwrap(),
        "its notes still wait in the queue"
    );
    let worker = e.state.worker().unwrap();
    let drain = async || {
        while e.store.outbox_count(None).await.unwrap() > 0 {
            worker.drain_once().await.unwrap();
        }
    };
    drain().await;
    let held = memory.count(SemanticKind::Record).await.unwrap();
    assert!(held > 0);
    assert!(!refill_if_lost(&e.state).await.unwrap(), "it has them all");

    memory.recreate(DIM).await.unwrap();
    let of_another_daemon = UpsertPoint {
        entity_id: "chunk:1".into(),
        vector: vec![1.0; DIM],
        payload: SemanticHit {
            kind: SemanticKind::CodeChunk,
            score: 0.0,
            repo: "theirs".into(),
            task_id: None,
            record_id: None,
            symbol_id: None,
            convention_id: None,
            path: None,
            change_id: None,
            superseded: false,
        },
    };
    let chunks = SemanticKind::CodeChunk;
    memory.upsert(chunks, &[of_another_daemon]).await.unwrap();
    assert!(refill_if_lost(&e.state).await.unwrap());
    assert!(!refill_if_lost(&e.state).await.unwrap(), "queued once");
    drain().await;
    assert_eq!(memory.count(SemanticKind::Record).await.unwrap(), held);
    let theirs = memory.search(chunks, "theirs", &[1.0; DIM], 5).await;
    assert_eq!(theirs.unwrap().len(), 1, "a Qdrant two daemons share");
}
