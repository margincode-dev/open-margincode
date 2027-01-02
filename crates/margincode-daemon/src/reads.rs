//! What a verdict rests on: the `read` entries of its evidence, each kept with the hash of that
//! code, and the disputes taken back once it changes on `main`.

use std::collections::HashSet;

use margincode_core::{Anchor, ChangeId, Result};
use margincode_index::{anchored_code, is_indexable};
use margincode_pack::{code_hash, symbol_code, symbol_hashes};
use margincode_store::{DAEMON, VerdictRow};
use serde_json::{Value, json};

use crate::AppState;
use crate::dream::{quoted, retract_one, vd_handle};

/// At most so many `read` entries a verdict keeps, those the daemon adds for its quotes included.
pub(crate) const READS_MAX: usize = 20;
/// Why the daemon took a dispute back, kept on the retraction.
const CODE_CHANGED: &str = "the code it rests on changed";

fn whole_file(path: &str, bytes: &[u8]) -> Value {
    json!({"read": path, "hash": code_hash(bytes)})
}

/// The entry to store for `{"read": named}`, a file or `file:name` at `commit`. Hashed from the
/// file itself: the index may have moved on to a newer main. A name that the index has no symbol
/// for stands for its file, as an anchor's does.
pub(crate) async fn entry(
    st: &AppState,
    repo: &str,
    commit: &ChangeId,
    named: &str,
) -> std::result::Result<Value, String> {
    let named = named.trim();
    if let Ok(bytes) = st.vcs.read_file(repo, commit, named).await {
        return Ok(whole_file(named, &bytes));
    }
    let unknown = || {
        format!(
            "read {named:?} is not a file of commit {}, nor a `file:name` in one",
            commit.0
        )
    };
    let (path, name) = named.rsplit_once(':').ok_or_else(unknown)?;
    let bytes = (st.vcs.read_file(repo, commit, path).await).map_err(|_| unknown())?;
    if let Some(hash) = symbol_hashes(path, &bytes).get(name) {
        return Ok(json!({"read": format!("{path}:{name}"), "hash": hash}));
    }
    anchored_code(path, name, &bytes, true).ok_or_else(unknown)?;
    Ok(whole_file(path, &bytes))
}

/// The entry for the code that holds `quote` in `path`: its smallest symbol, else the file.
pub(crate) fn holding(path: &str, bytes: &[u8], quote: &str) -> Value {
    symbol_code(path, bytes)
        .into_iter()
        .filter(|(_, code)| quoted(&String::from_utf8_lossy(code), quote))
        .min_by_key(|(_, code)| code.len())
        .map(|(name, code)| json!({"read": format!("{path}:{name}"), "hash": code_hash(&code)}))
        .unwrap_or_else(|| whole_file(path, bytes))
}

/// The `read` entries of `evidence`, as anchors with their hashes.
fn kept(evidence: &Value) -> (Vec<Anchor>, Vec<Option<String>>) {
    (evidence.as_array().into_iter().flatten())
        .filter_map(|e| {
            let (read, hash) = (e["read"].as_str()?, e["hash"].as_str()?);
            // only a file the index reads is kept with a name
            let (path, symbol) = match read.rsplit_once(':') {
                Some((path, name)) if is_indexable(path) => (path, Some(name.to_owned())),
                _ => (read, None),
            };
            let path = path.to_owned();
            Some((Anchor { path, symbol }, Some(hash.to_owned())))
        })
        .unzip()
}

/// [`kept`], each on the path its file has on `main` now.
async fn kept_now(
    st: &AppState,
    repo: &str,
    v: &VerdictRow,
) -> Result<(Vec<Anchor>, Vec<Option<String>>)> {
    let (anchors, hashes) = kept(&v.evidence);
    if anchors.is_empty() {
        return Ok((anchors, hashes));
    }
    // it read the files where they were when its run began
    let seen_at = match v.dream_id {
        Some(run) => st.pg.get_dream(run).await?.started_at,
        None => v.created_at,
    };
    Ok((st.pg.moved_since(repo, seen_at, anchors).await?, hashes))
}

/// Whether code that `v` read differs on `main` from what it saw.
pub(crate) async fn changed(
    st: &AppState,
    repo: &str,
    main: &ChangeId,
    v: &VerdictRow,
) -> Result<bool> {
    let (reads, then) = kept_now(st, repo, v).await?;
    Ok(st.packer.anchor_hashes_on_main(repo, main, &reads).await != then)
}

/// Takes back, as `av`, each dispute in effect whose record's anchored code or read code is no
/// longer what it saw, now that the files `changed` differ on `main`. Main has moved: a failure
/// is logged and leaves that dispute as it is.
pub(crate) async fn drop_disputes(st: &AppState, repo: &str, main: &ChangeId, changed: &[String]) {
    if changed.is_empty() {
        return;
    }
    let changed: HashSet<&str> = changed.iter().map(String::as_str).collect();
    let disputes = match st.pg.disputes_in_effect(repo).await {
        Ok(disputes) => disputes,
        Err(e) => {
            tracing::warn!(%repo, error = %e, "disputes not looked at after main moved");
            return;
        }
    };
    for v in &disputes {
        let dropped = async {
            if rests_on(st, repo, main, &changed, v).await? {
                retract_one(st, repo, v, DAEMON, CODE_CHANGED, None).await?;
            }
            Result::Ok(())
        };
        if let Err(e) = dropped.await {
            tracing::warn!(%repo, verdict = vd_handle(v.id), error = %e, "dispute not looked at");
        }
    }
}

/// Whether `v` rests on one of the files `changed` and the code it saw is not there any more.
async fn rests_on(
    st: &AppState,
    repo: &str,
    main: &ChangeId,
    changed: &HashSet<&str>,
    v: &VerdictRow,
) -> Result<bool> {
    let (mut code, mut then) = kept_now(st, repo, v).await?;
    let rec = st.store.get_record(v.record_id).await?;
    let hashes: Vec<Option<String>> =
        serde_json::from_value(v.anchor_hashes.clone()).unwrap_or_default();
    // an older daemon kept none
    if hashes.len() == rec.anchors.len() {
        let anchors = st.pg.moved_since(repo, rec.created_at, rec.anchors);
        code.extend(anchors.await?);
        then.extend(hashes);
    }
    Ok(code.iter().any(|a| changed.contains(a.path.as_str()))
        && st.packer.anchor_hashes_on_main(repo, main, &code).await != then)
}
