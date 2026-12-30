//! Notes a task's change leaves behind: another agent's record names code the change removed from
//! the whole project. Its agent is told right after the edit (`live.rs`'s notices), while it knows
//! why, so that the next one does not follow a note about code that is gone.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use margincode_core::standing::hides_record;
use margincode_core::{ChangeId, Record, RecordKind, Result, Task, TaskId, history};
use margincode_pack::lexical::named_identifiers;

use crate::AppState;

/// The most files one check reads the old and the new text of.
const MAX_PATHS: usize = 50;
/// A project with more files is not searched for a name, and then nothing is said.
const MAX_FILES: usize = 20_000;
/// Files read at a time in that search.
const BATCH: usize = 500;
/// A name in more files than this counts as used, whatever the task changes.
const MAX_HOLDERS: usize = 50;
/// How long a task's searches are kept after its last one.
const KEEP: Duration = Duration::from_secs(12 * 60 * 60);
/// Files that only tell about code: they still name what is gone, as notes do.
const PROSE: &[&str] = &["md", "mdx", "markdown", "txt", "rst", "adoc", "org"];

/// A record, and the names in it that the task's change took out of the project's code.
pub(crate) struct Outdated {
    pub record: Record,
    pub names: Vec<String>,
}

/// The code files of a task's base that have each name looked for so far: `None` for a name in too
/// many, or in a project too large to search. A file the task did not change is as in its base, so
/// one search per name answers every later checkpoint.
#[derive(Default)]
pub(crate) struct Searched(HashMap<TaskId, (Instant, ChangeId, Holders)>);
type Holders = HashMap<String, Option<Vec<String>>>;

impl Searched {
    /// What is known of `task`'s names; nothing once its base moved.
    fn of(&mut self, task: &Task) -> &mut Holders {
        let now = Instant::now();
        self.0.retain(|_, (at, ..)| now - *at < KEEP);
        let kept = self
            .0
            .entry(task.id)
            .or_insert_with(|| (now, task.base_change.clone(), Holders::new()));
        if kept.1 != task.base_change {
            *kept = (now, task.base_change.clone(), Holders::new());
        }
        kept.0 = now;
        &mut kept.2
    }
}

/// The records of other tasks on the `changed` paths that name code `head` no longer has and the
/// task's base had.
pub(crate) async fn outdated(
    st: &AppState,
    task: &Task,
    head: &ChangeId,
    changed: &[String],
) -> Result<Vec<Outdated>> {
    let mut found = naming(st, task, changed).await?;
    let mut paths: Vec<String> = found
        .iter()
        .flat_map(|o| o.record.anchors.iter().map(|a| a.path.clone()))
        .filter(|p| changed.contains(p))
        .collect();
    paths.sort();
    paths.dedup();
    paths.truncate(MAX_PATHS);
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let (before, after) = futures::try_join!(
        texts(st, &task.repo, &task.base_change, &paths),
        texts(st, &task.repo, head, changed)
    )?;
    let mut gone: Vec<String> = found.iter().flat_map(|o| o.names.clone()).collect();
    gone.sort();
    gone.dedup();
    gone.retain(|n| in_any(&before, n) && !in_any(&after, n));
    drop_used(st, task, changed, &mut gone).await?;
    for o in &mut found {
        o.names.retain(|n| gone.contains(n));
    }
    found.retain(|o| !o.names.is_empty());
    Ok(found)
}

/// Other tasks' decisions, dead ends and notes on `changed` that name code, with those names. A
/// commit's message says what was true of that commit, so it is no claim about the code now.
async fn naming(st: &AppState, task: &Task, changed: &[String]) -> Result<Vec<Outdated>> {
    let mut records = st
        .store
        .records_anchored_to(&task.repo, changed, &[])
        .await?;
    records.retain(|r| {
        r.task_id != task.id
            && matches!(
                r.kind,
                RecordKind::Decision | RecordKind::Attempt | RecordKind::Note
            )
            && !history::is_mined(&r.author_agent)
    });
    let ids: Vec<_> = records.iter().map(|r| r.id).collect();
    let origins = st.store.record_origins(&ids).await?;
    records.retain(|r| {
        let verdict = origins.get(&r.id).and_then(|o| o.verdict.as_ref());
        !hides_record(verdict, r.draft)
    });
    Ok(records
        .into_iter()
        .map(|record| Outdated {
            names: last_names(&format!("{}\n{}", record.summary, record.body)),
            record,
        })
        .filter(|o| !o.names.is_empty())
        .collect())
}

/// The names of code in `text`, without what qualifies them: `Money.allocate` is `allocate`.
fn last_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = named_identifiers(text)
        .into_iter()
        .filter_map(|n| n.rsplit('.').next().map(str::to_owned))
        .filter(|n| n.len() >= 4)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Takes out of `names` those that code outside the task's `changed` files still has; all of them
/// when the project is too large to look.
async fn drop_used(
    st: &AppState,
    task: &Task,
    changed: &[String],
    names: &mut Vec<String>,
) -> Result<()> {
    let mut holders = crate::live::live(st).searched.of(task).clone();
    let missing: Vec<String> = names
        .iter()
        .filter(|n| !holders.contains_key(*n))
        .cloned()
        .collect();
    if !missing.is_empty() {
        let found = search(st, task, &missing).await?;
        holders.extend(found.clone());
        crate::live::live(st).searched.of(task).extend(found);
    }
    names.retain(
        |n| matches!(holders.get(n), Some(Some(at)) if at.iter().all(|p| changed.contains(p))),
    );
    Ok(())
}

/// The code files of the task's base that have each of `names`.
async fn search(st: &AppState, task: &Task, names: &[String]) -> Result<Holders> {
    let mut files = st.vcs.list_files(&task.repo, &task.base_change).await?;
    files.retain(|p| !is_prose(p));
    if files.len() > MAX_FILES {
        return Ok(names.iter().map(|n| (n.clone(), None)).collect());
    }
    let mut found: BTreeMap<&String, Vec<String>> = names.iter().map(|n| (n, vec![])).collect();
    for batch in files.chunks(BATCH) {
        for (path, text) in texts(st, &task.repo, &task.base_change, batch).await? {
            for (name, at) in &mut found {
                if at.len() <= MAX_HOLDERS && has_word(&text, name) {
                    at.push(path.clone());
                }
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|(n, at)| (n.clone(), (at.len() <= MAX_HOLDERS).then_some(at)))
        .collect())
}

/// The files of `paths` that `change` has and their text, prose left out.
async fn texts(
    st: &AppState,
    repo: &str,
    change: &ChangeId,
    paths: &[String],
) -> Result<Vec<(String, String)>> {
    let code: Vec<String> = paths.iter().filter(|p| !is_prose(p)).cloned().collect();
    Ok(st
        .vcs
        .read_files(repo, change, &code)
        .await?
        .into_iter()
        .filter_map(|(path, bytes)| {
            Some((path, String::from_utf8_lossy(&bytes.ok()?).into_owned()))
        })
        .collect())
}

fn is_prose(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| PROSE.contains(&ext.to_ascii_lowercase().as_str()))
}

fn in_any(texts: &[(String, String)], name: &str) -> bool {
    texts.iter().any(|(_, t)| has_word(t, name))
}

/// Whether `text` has `name` as a whole identifier.
fn has_word(text: &str, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(part)
            && !text[at + name.len()..].chars().next().is_some_and(part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_as_a_whole_word_only() {
        assert!(has_word("x = rebuild_edges(1)", "rebuild_edges"));
        assert!(!has_word("rebuild_edges_now()", "rebuild_edges"));
        assert!(!has_word("érebuild_edges", "rebuild_edges"));
        assert!(has_word(
            "rebuild_edges_now(rebuild_edges)",
            "rebuild_edges"
        ));
    }

    #[test]
    fn a_notes_names_lose_what_qualifies_them_and_short_ones_say_nothing() {
        assert_eq!(
            last_names("Use `Money.allocate`, never split_evenly or `Cart.add`, for payers"),
            ["allocate", "split_evenly"]
        );
    }

    #[test]
    fn prose_is_told_by_its_ending() {
        assert!(is_prose("docs/Guide.MD") && is_prose("notes.txt"));
        assert!(!is_prose("app/greeter.py") && !is_prose("Dockerfile"));
    }
}
