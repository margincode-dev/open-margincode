//! Queued work that would change what live work is changing (`live.rs`): `next` gives it out last
//! within its priority, and holds it back for a caller that asks for that (`overlap_wait_secs`).
//! What an item will change is read from its goal: the functions it names, or, when it names
//! none the index knows, the files. A goal that names neither overlaps nothing.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use margincode_core::{Result, Task, screen};
use margincode_index::ScopeView;
use margincode_pack::lexical;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::routing_api::Choice;

/// Queued items held back, by id: since when, and for which task. In memory only: a restart
/// starts their wait again.
pub(crate) type Waiting = Arc<Mutex<HashMap<Uuid, (Instant, String)>>>;

/// The most queued items one look compares, best first.
const MAX_ITEMS: usize = 20;
const MAX_SYMBOLS: usize = 10;
/// An item taken or dropped is not looked at again, and is forgotten after this.
const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// `choices` with each overlapping backlog item behind the others of its priority, or, with
/// `wait`, out of the list until it waited that long. Also what waits now, for the caller:
/// `[{backlog_id, title, task}]`.
pub(crate) async fn order(
    st: &AppState,
    choices: Vec<Choice>,
    wait: Option<Duration>,
) -> Result<(Vec<Choice>, Vec<Value>)> {
    let mut live: HashMap<String, Vec<(Task, Vec<String>)>> = HashMap::new();
    let mut overlapping: HashMap<Uuid, String> = HashMap::new();
    let mut looked = HashSet::new();
    for choice in &choices {
        let Choice::Backlog(item) = choice else {
            continue;
        };
        if looked.len() == MAX_ITEMS {
            break;
        }
        looked.insert(item.id);
        let goal = Named::of(&format!("{}\n{}", item.title, item.goal));
        if goal.is_empty() {
            continue;
        }
        if !live.contains_key(&item.repo) {
            let mut tasks = st.store.live_tasks(&item.repo).await?;
            tasks.retain(|(t, _)| !crate::live::quiet(t));
            live.insert(item.repo.clone(), tasks);
        }
        if let Some(task) = overlap(st, &item.repo, &goal, &live[&item.repo]).await? {
            let task = screen::shown_task(&*st.store, task.clone()).await?;
            overlapping.insert(item.id, task.slug);
        }
    }

    let mut waits = vec![];
    let mut kept = vec![];
    let mut group = 0;
    let mut priority = None;
    {
        let mut waiting = st.overlaps.lock().unwrap_or_else(|e| e.into_inner());
        waiting.retain(|id, (since, _)| {
            since.elapsed() < KEPT_FOR && (!looked.contains(id) || overlapping.contains_key(id))
        });
        for choice in choices {
            let at = choice.priority();
            if priority.replace(at).is_some_and(|before| before != at) {
                group += 1;
            }
            let Choice::Backlog(item) = &choice else {
                kept.push(((group, false), choice));
                continue;
            };
            let task = overlapping.get(&item.id);
            if let (Some(wait), Some(task)) = (wait, task) {
                let since = waiting
                    .entry(item.id)
                    .or_insert_with(|| (Instant::now(), task.clone()));
                since.1.clone_from(task);
                if since.0.elapsed() < wait {
                    waits.push(json!({"backlog_id": item.id, "title": item.title, "task": task}));
                    continue;
                }
            }
            kept.push(((group, task.is_some()), choice));
        }
    }
    kept.sort_by_key(|(place, _)| *place);
    Ok((kept.into_iter().map(|(_, c)| c).collect(), waits))
}

/// What a goal says it is about.
struct Named {
    files: Vec<String>,
    identifiers: Vec<String>,
}

impl Named {
    fn of(goal: &str) -> Self {
        Named {
            files: lexical::named_files(goal),
            identifiers: lexical::named_identifiers(goal),
        }
    }

    fn is_empty(&self) -> bool {
        self.files.is_empty() && self.identifiers.is_empty()
    }
}

/// The first task that changes, or whose goal names, a function `goal` names; when the index
/// knows none of its names, a file `goal` names.
async fn overlap<'a>(
    st: &AppState,
    repo: &str,
    goal: &Named,
    live: &'a [(Task, Vec<String>)],
) -> Result<Option<&'a Task>> {
    if live.is_empty() {
        return Ok(None);
    }
    let main = ScopeView::new(repo, "main");
    let mut functions: Vec<(String, String)> = vec![];
    for ident in &goal.identifiers {
        for query in lexical::symbol_queries(ident) {
            let found = st.index.search_symbols(&main, query, MAX_SYMBOLS).await?;
            functions.extend(
                found
                    .into_iter()
                    .map(|s| (s.symbol.path, s.symbol.qname))
                    .filter(|(path, qname)| lexical::names_symbol_at(ident, qname, path)),
            );
        }
    }
    for (task, touched) in live {
        let theirs = Named::of(&format!("{}\n{}", task.title, task.goal));
        let same_file = |f: &String| {
            let is =
                |other: &String| lexical::names_file(f, other) || lexical::names_file(other, f);
            touched.iter().any(is) || theirs.files.iter().any(is)
        };
        if functions.is_empty() {
            if goal.files.iter().any(same_file) {
                return Ok(Some(task));
            }
            continue;
        }
        for (path, qname) in &functions {
            let named = theirs
                .identifiers
                .iter()
                .any(|i| lexical::names_symbol_at(i, qname, path));
            if named
                || touched.contains(path)
                    && crate::live::changes(st, task, path)
                        .await?
                        .iter()
                        .any(|f| lexical::names_symbol(f, qname) || lexical::names_symbol(qname, f))
            {
                return Ok(Some(task));
            }
        }
    }
    Ok(None)
}
