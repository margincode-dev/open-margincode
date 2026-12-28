//! OpenAI-compatible `/embeddings` client: OpenAI, and the many providers that speak its API.

use std::sync::Mutex;

use async_trait::async_trait;
use margincode_core::{AvError, Result};
use serde::{Deserialize, Serialize};

use crate::embed::{Embedder, cached_dim, http_client, validate_dim};

/// `POST {base}/embeddings` with `{"model", "input"}`, `Authorization: Bearer` when a key is set
/// (the value is never logged). `new` does not connect; the dimension is learned from the first
/// successful call.
pub struct OpenAiEmbedder {
    base: String,
    model: String,
    api_key: Option<String>,
    client: reqwest::Client,
    dim: Mutex<Option<usize>>,
}

#[derive(Serialize)]
struct Request<'a> {
    model: &'a str,
    input: &'a [String],
}

#[derive(Deserialize)]
struct Response {
    data: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    index: usize,
    embedding: Vec<f32>,
}

impl OpenAiEmbedder {
    pub fn new(base_url: &str, model: &str, api_key: Option<String>) -> Self {
        Self {
            base: base_url.trim_end_matches('/').to_string(),
            model: model.to_string(),
            api_key: api_key
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty()),
            client: http_client().expect("reqwest client"),
            dim: Mutex::new(None),
        }
    }

    async fn post(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let mut request = self
            .client
            .post(format!("{}/embeddings", self.base))
            .json(&Request {
                model: &self.model,
                input: texts,
            });
        if let Some(key) = &self.api_key {
            request = request.bearer_auth(key);
        }
        let response = request
            .send()
            .await
            .map_err(|e| AvError::Semantic(format!("embeddings request failed: {e}")))?;
        let status = response.status();
        if !status.is_success() {
            let body: String = response
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(500)
                .collect();
            return Err(AvError::Semantic(format!(
                "embeddings HTTP {status}: {body}"
            )));
        }
        let mut parsed: Response = response
            .json()
            .await
            .map_err(|e| AvError::Semantic(format!("embeddings response had no data: {e}")))?;
        // the API may answer out of order; `index` is the input's position
        parsed.data.sort_by_key(|item| item.index);
        let vectors: Vec<Vec<f32>> = parsed.data.into_iter().map(|i| i.embedding).collect();
        validate_dim(&self.dim, texts.len(), &vectors)?;
        Ok(vectors)
    }
}

#[async_trait]
impl Embedder for OpenAiEmbedder {
    async fn dimension(&self) -> Result<usize> {
        if let Some(dim) = cached_dim(&self.dim) {
            return Ok(dim);
        }
        self.post(&["ping".to_string()]).await?;
        cached_dim(&self.dim)
            .ok_or_else(|| AvError::Semantic("embeddings returned no vector".into()))
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        self.post(texts).await
    }
}
