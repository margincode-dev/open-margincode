use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use margincode_semantic::{Embedder, OpenAiEmbedder};
use serde_json::{Value, json};
use tokio::net::TcpListener;

#[derive(Clone, Default)]
struct Fake {
    bodies: Arc<Mutex<Vec<Value>>>,
    auth: Arc<Mutex<Vec<Option<String>>>>,
}

// answers in reverse order, as the API allows: the client must sort by `index`
async fn embeddings(
    State(f): State<Fake>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    f.auth.lock().unwrap().push(
        headers
            .get("authorization")
            .map(|v| v.to_str().unwrap().to_owned()),
    );
    let n = body["input"].as_array().map(Vec::len).unwrap_or(0);
    f.bodies.lock().unwrap().push(body.clone());
    if body["model"] == "missing" {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": {"message": "no such model"}})),
        );
    }
    let data: Vec<Value> = (0..n)
        .rev()
        .map(|i| json!({"object": "embedding", "index": i, "embedding": vec![i as f32; 4]}))
        .collect();
    (
        StatusCode::OK,
        Json(json!({"object": "list", "data": data, "model": body["model"]})),
    )
}

async fn spawn_fake() -> (String, Fake) {
    let fake = Fake::default();
    let app = Router::new()
        .route("/v1/embeddings", post(embeddings))
        .with_state(fake.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/v1"), fake)
}

#[tokio::test]
async fn posts_model_and_input_and_returns_vectors_in_input_order() {
    let (url, fake) = spawn_fake().await;
    let e = OpenAiEmbedder::new(
        &format!("{url}/"),
        "text-embedding-3-small",
        Some("sk-x".into()),
    );
    let out = e
        .embed(&["a".into(), "b".into(), "c".into()])
        .await
        .unwrap();
    assert_eq!(out, vec![vec![0.0; 4], vec![1.0; 4], vec![2.0; 4]]);
    assert_eq!(
        fake.bodies.lock().unwrap()[0],
        json!({"model": "text-embedding-3-small", "input": ["a", "b", "c"]})
    );
    assert_eq!(fake.auth.lock().unwrap()[0].as_deref(), Some("Bearer sk-x"));
    assert_eq!(
        e.dimension().await.unwrap(),
        4,
        "learned from the first call"
    );
    assert_eq!(fake.bodies.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn no_key_sends_no_authorization_and_dimension_probes_once() {
    let (url, fake) = spawn_fake().await;
    let e = OpenAiEmbedder::new(&url, "m", Some("  ".into()));
    assert_eq!(e.dimension().await.unwrap(), 4);
    assert_eq!(e.dimension().await.unwrap(), 4);
    assert_eq!(fake.auth.lock().unwrap().as_slice(), &[None]);
    assert!(e.embed(&[]).await.unwrap().is_empty());
}

#[tokio::test]
async fn an_http_error_is_a_semantic_error_naming_the_status() {
    let (url, _fake) = spawn_fake().await;
    let e = OpenAiEmbedder::new(&url, "missing", None);
    let err = e.embed(&["a".into()]).await.unwrap_err().to_string();
    assert!(err.contains("404"), "{err}");
}
