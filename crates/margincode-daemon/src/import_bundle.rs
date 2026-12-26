//! `POST /v1/repos/{name}/import/bundle?branch=B&mine_history=N`: a repository from another
//! machine, sent by `av send` as a git bundle of one branch with its whole history. The body is
//! written to a staging directory under the store root, made a bare repository there
//! (`margincode_vcs::unbundle`) and imported as `POST /v1/repos` imports a path; the directory
//! goes at the end. Answers 202 with the job of `GET /v1/repos/{name}/import`.
//!
//! `POST /v1/repos/{name}/trunk/bundle?branch=B`: what that branch gained since. The body is a
//! bundle of `refs/heads/B` from a commit of trunk on; trunk is fast-forwarded to it. Answers as
//! `POST /v1/repos/{name}/trunk/advance`.
//!
//! `GET /v1/repos/{name}/trunk/bundle?branch=B&since=COMMIT` is the way back (`av pull`): the
//! commits trunk has after that one, as such a bundle. Without `since` it is all of trunk, and
//! without `branch` under its own name: a computer that has nothing of the project (`av start`).

use std::path::{Path as FsPath, PathBuf};

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures::{Stream, StreamExt, stream};
use margincode_core::{Advance, AvError, Result, check_backup_branch};
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::api::{ImportJob, start_import};
use crate::backup::{advance_trunk, advanced, guard};
use crate::error::ApiError;
use crate::{AppState, BackupAction};

pub(crate) const MAX_BUNDLE_BYTES: u64 = 512 << 20;
const STAGING: &str = ".incoming-";

#[derive(Deserialize)]
pub(crate) struct BundleQuery {
    /// What the bundle's one ref is called here; the repository's trunk.
    branch: String,
    /// As for `POST /v1/repos`.
    #[serde(default)]
    mine_history: usize,
}

pub(crate) async fn post_bundle(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<BundleQuery>,
    headers: HeaderMap,
    body: Body,
) -> std::result::Result<(StatusCode, Json<ImportJob>), ApiError> {
    if name.trim().is_empty() {
        return Err(AvError::Invalid("repo name must not be blank".into()).into());
    }
    margincode_vcs::valid_component("repo", &name)?;
    check_backup_branch(&q.branch)?;
    if st.store.list_repos().await?.iter().any(|r| r.name == name) {
        return Err(AvError::Conflict(format!(
            "repo {name} is already here; nothing was changed (send this one under another name)"
        ))
        .into());
    }
    let (staging, sent) = received(&st, &headers, body).await?;
    let repo = staging.path().join("repo");
    let (branch, into) = (q.branch.clone(), repo.clone());
    tokio::task::spawn_blocking(move || {
        margincode_vcs::unbundle(&sent, &branch, &into)?;
        std::fs::remove_file(&sent).map_err(io)
    })
    .await
    .map_err(|e| AvError::Vcs(format!("reading the bundle stopped: {e}")))??;

    let (job, _) = start_import(&st, &name, repo, Some(staging), q.mine_history)?;
    Ok((StatusCode::ACCEPTED, Json(job)))
}

#[derive(Deserialize)]
pub(crate) struct NewerQuery {
    branch: String,
}

/// What an event says of where these commits came from.
const SENT: &str = "a checkout (av send)";

pub(crate) async fn post_newer(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<NewerQuery>,
    headers: HeaderMap,
    body: Body,
) -> std::result::Result<Response, ApiError> {
    check_backup_branch(&q.branch)?;
    let repos = st.store.list_repos().await?;
    let repo = repos
        .iter()
        .find(|r| r.name == name)
        .ok_or_else(|| AvError::NotFound(format!("repo {name}")))?;
    if repo.git_source.is_some() {
        return Err(AvError::Conflict(format!(
            "{name} was not sent from a checkout: it follows what it was imported from"
        ))
        .into());
    }
    guard(&st, &name, BackupAction::Sent { branch: &q.branch }).await?;

    let (_staging, sent) = received(&st, &headers, body).await?;
    let file = sent.clone();
    let holds = tokio::task::spawn_blocking(move || margincode_vcs::bundle_ref(&file))
        .await
        .map_err(|e| AvError::Vcs(format!("reading the bundle stopped: {e}")))??;
    let wanted = format!("refs/heads/{}", q.branch);
    if holds != wanted {
        return Err(AvError::Invalid(format!("the bundle holds {holds}, not {wanted}")).into());
    }
    let outcome = advance_trunk(&st, &name, &sent.to_string_lossy(), SENT, &q.branch)
        .await
        .map_err(|e| match e {
            AvError::Vcs(why) => {
                tracing::warn!(repo = %name, error = %why, "commits sent from a checkout were not taken");
                AvError::Invalid(
                    "the bundle is damaged, or starts from a commit this project does not have"
                        .into(),
                )
            }
            e => e,
        })?;
    if matches!(outcome, Advance::FastForwarded { .. }) {
        crate::memory::follow_after_advance(&st, &name).await?;
    }
    Ok(advanced(&st, &name, &q.branch, outcome))
}

#[derive(Deserialize)]
pub(crate) struct SinceQuery {
    branch: Option<String>,
    since: Option<String>,
}

pub(crate) async fn get_newer(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<SinceQuery>,
) -> std::result::Result<Response, ApiError> {
    if let Some(branch) = &q.branch {
        check_backup_branch(branch)?;
    }
    if !st.store.list_repos().await?.iter().any(|r| r.name == name) {
        return Err(AvError::NotFound(format!("repo {name}")).into());
    }
    let branch = match q.branch {
        Some(branch) => branch,
        None => st.vcs.trunk_branch(&name).await?,
    };
    crate::disk::ensure_room(&st).await?;
    let staging = staging_dir(&st)?;
    let (repo, bundle) = (staging.path().join("repo"), staging.path().join("b"));
    // through the engine's own push, whichever engine keeps the repository
    margincode_vcs::init_bare(&repo)?;
    st.vcs
        .push_backup(&name, &repo.to_string_lossy(), Some(&branch))
        .await?;
    let to = bundle.clone();
    tokio::task::spawn_blocking(move || {
        margincode_vcs::bundle_since(&repo, &branch, q.since.as_deref(), &to)
    })
    .await
    .map_err(|e| AvError::Vcs(format!("making the bundle stopped: {e}")))??;
    let file = tokio::fs::File::open(&bundle).await.map_err(io)?;
    let size = file.metadata().await.map_err(io)?.len();
    let body = stream::try_unfold((file, staging), async |(mut file, staging)| {
        let mut chunk = vec![0; 64 << 10];
        let n = file.read(&mut chunk).await?;
        chunk.truncate(n);
        Ok::<_, std::io::Error>((n > 0).then_some((chunk, (file, staging))))
    });
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_LENGTH, size.to_string()),
    ];
    Ok((headers, Body::from_stream(body)).into_response())
}

/// The request's body as a file in a staging directory, which goes with the first value.
async fn received(
    st: &AppState,
    headers: &HeaderMap,
    body: Body,
) -> Result<(tempfile::TempDir, PathBuf)> {
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|n| n > MAX_BUNDLE_BYTES) {
        return Err(too_large(MAX_BUNDLE_BYTES));
    }
    crate::disk::ensure_room(st).await?;
    let staging = staging_dir(st)?;
    let sent = staging.path().join("sent.bundle");
    write_limited(body.into_data_stream(), &sent, MAX_BUNDLE_BYTES).await?;
    Ok((staging, sent))
}

fn staging_dir(st: &AppState) -> Result<tempfile::TempDir> {
    let root = st.store_root.clone().unwrap_or_else(std::env::temp_dir);
    tempfile::Builder::new()
        .prefix(STAGING)
        .tempdir_in(root)
        .map_err(io)
}

/// Removes the staging directories a stopped daemon left under its store root.
pub(crate) fn clear_staging(st: &AppState) {
    let Some(root) = &st.store_root else { return };
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(STAGING)
            && entry.file_type().is_ok_and(|t| t.is_dir())
            && let Err(e) = std::fs::remove_dir_all(entry.path())
        {
            tracing::warn!(error = %e, "a staging directory of a sent repository was not removed");
        }
    }
}

async fn write_limited(
    mut body: impl Stream<Item = std::result::Result<Bytes, axum::Error>> + Unpin,
    to: &FsPath,
    limit: u64,
) -> Result<()> {
    let mut file = tokio::fs::File::create(to).await.map_err(io)?;
    let mut seen = 0;
    while let Some(chunk) = body.next().await {
        let chunk =
            chunk.map_err(|e| AvError::Invalid(format!("the bundle did not arrive whole: {e}")))?;
        seen += chunk.len() as u64;
        if seen > limit {
            return Err(too_large(limit));
        }
        file.write_all(&chunk).await.map_err(io)?;
    }
    file.flush().await.map_err(io)
}

fn too_large(limit: u64) -> AvError {
    AvError::Invalid(format!(
        "the bundle is over {} MiB, the most this route takes",
        limit >> 20
    ))
}

fn io(e: std::io::Error) -> AvError {
    AvError::Store(format!("staging a sent repository: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_body_over_the_limit_is_cut_off() {
        let dir = tempfile::tempdir().unwrap();
        let chunks =
            |n: usize| futures::stream::iter((0..n).map(|_| Ok(Bytes::from_static(&[0; 1024]))));
        let to = dir.path().join("b");
        write_limited(chunks(4), &to, 4096).await.unwrap();
        assert_eq!(std::fs::metadata(&to).unwrap().len(), 4096);
        let over = write_limited(chunks(5), &to, 4096).await;
        assert!(matches!(over, Err(AvError::Invalid(_))), "{over:?}");
    }
}
