//! What a verdict rests on: the `read` entries of its evidence, each kept with the hash of that
//! code, and the disputes taken back once it changes on `main`.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use margincode_core::{Anchor, ChangeId, Record, Result, Task, TaskStatus};
use margincode_index::{anchored_code, extract, is_indexable};
use margincode_pack::{code_hash, symbol_code, symbol_hashes};
use margincode_store::{CODE_CHANGED, DAEMON, VerdictRow};
use serde_json::{Value, json};

use crate::AppState;
use crate::dream::{quoted, retract_one, vd_handle};

/// At most so many `read` entries a verdict keeps, those the daemon adds for its quotes included.
pub(crate) const READS_MAX: usize = 20;

/// At most so many functions the daemon adds that the code a verdict rests on calls.
const CALLED_MAX: usize = 40;
/// A name more symbols share says too little about which of them is called.
const SHARED_BY: i64 = 3;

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

/// `evidence`, with an entry (`called`) for each function, method or type that the code the
/// verdict on `rec` rests on names, one level deep: what a function does changes with what it
/// calls, and a checker does not list all of that.
pub(crate) async fn with_called(
    st: &AppState,
    repo: &str,
    commit: &ChangeId,
    rec: &Record,
    mut evidence: Value,
) -> Result<Value> {
    let (mut from, _) = kept(&evidence);
    let anchors = rec.anchors.clone();
    from.extend(st.pg.moved_since(repo, rec.created_at, anchors).await?);
    let mut rests: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for a in from {
        rests.entry(a.path).or_default().extend(a.symbol);
    }
    let mut names = BTreeSet::new();
    for (path, symbols) in &rests {
        if symbols.is_empty() || !is_indexable(path) {
            continue;
        }
        let bytes = st.vcs.read_file(repo, commit, path).await;
        for s in extract(path, &bytes.unwrap_or_default()).unwrap_or_default() {
            if symbols.contains(&s.qname) {
                names.extend(s.refs);
            }
        }
    }
    let names: Vec<String> = names.into_iter().collect();
    let mut called: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, name) in st.index.defined_as(repo, &names, SHARED_BY).await? {
        if !rests.get(&path).is_some_and(|known| known.contains(&name)) {
            called.entry(path).or_default().push(name);
        }
    }
    let mut left = CALLED_MAX;
    for (path, symbols) in called {
        let bytes = st.vcs.read_file(repo, commit, &path).await;
        let hashes = symbol_hashes(&path, &bytes.unwrap_or_default());
        for name in symbols {
            // the index may be of a newer main
            if let (Some(hash), true, Some(all)) =
                (hashes.get(&name), left > 0, evidence.as_array_mut())
            {
                let read = format!("{path}:{name}");
                all.push(json!({"read": read, "hash": hash, "called": true}));
                left -= 1;
            }
        }
    }
    Ok(evidence)
}

/// The code `evidence` rests on that the open `task` itself changes: a quoted line it takes out,
/// or a `read` function that it writes differently. `main` cannot show that such a record is
/// wrong, for its own work is not there yet.
pub(crate) async fn changed_by_its_task(
    st: &AppState,
    task: &Task,
    evidence: &Value,
) -> Option<String> {
    if matches!(task.status, TaskStatus::Merged | TaskStatus::Abandoned) {
        return None;
    }
    let named = |e: &&Value| e["called"] != true;
    for e in evidence.as_array().into_iter().flatten().filter(named) {
        if let (Some(path), Some(quote)) = (e["code"].as_str(), e["quote"].as_str()) {
            let (base, head) = before_and_in(st, task, path).await;
            let has = |bytes: &[u8]| quoted(&String::from_utf8_lossy(bytes), quote);
            if has(&base) && !has(&head) {
                return Some(path.to_owned());
            }
        } else if let Some((path, name)) = e["read"].as_str().and_then(|r| r.rsplit_once(':')) {
            let (base, head) = before_and_in(st, task, path).await;
            let was = symbol_hashes(path, &base).remove(name);
            if was.is_some() && was != symbol_hashes(path, &head).remove(name) {
                return Some(format!("{path}:{name}"));
            }
        }
    }
    None
}

/// What the open `task` makes of `anchor`, a function it changes; none for any other.
pub(crate) async fn in_its_task(st: &AppState, task: &Task, anchor: &Anchor) -> Option<String> {
    let name = anchor.symbol.as_deref()?;
    if matches!(task.status, TaskStatus::Merged | TaskStatus::Abandoned) {
        return None;
    }
    let (base, head) = before_and_in(st, task, &anchor.path).await;
    let code = |bytes: &[u8]| {
        let mut all = symbol_code(&anchor.path, bytes).into_iter();
        all.find(|(n, _)| n == name).map(|(_, code)| code)
    };
    let (was, is) = (code(&base), code(&head)?);
    (was.as_ref() != Some(&is)).then(|| String::from_utf8_lossy(&is).into_owned())
}

/// A file before `task` and in it; empty where there is none.
async fn before_and_in(st: &AppState, task: &Task, path: &str) -> (Vec<u8>, Vec<u8>) {
    let at = |commit| st.vcs.read_file(&task.repo, commit, path);
    let (base, head) = tokio::join!(at(&task.base_change), at(&task.head_change));
    (base.unwrap_or_default(), head.unwrap_or_default())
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
