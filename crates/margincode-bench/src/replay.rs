//! Replay: an agent and model on a repository's own past changes. `replay-tasks` takes small real
//! commits (`mine`'s selection) as tasks; `replay` runs one `baseline` session per task through
//! `orchestrate` at the commit's parent, with the cleaned message as the goal; the score is the
//! overlap of the files the agent changed with the files the commit changed, and an optional
//! check command (`verify_cmd`). No memory arm: a store written later could hold the answer.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Result;
use crate::metrics::Prices;
use crate::mine::{MineArgs, mined_commits};
use crate::orchestrate::{RunArgs, RunReport, write_result};
use crate::report::{Meta, Row, Status};
use crate::retrieval::is_test_path;
use crate::runner::{Arm, RunConfig, changed_files};
use crate::spec::{TaskSpec, git_in, resolve_rev, safe_name};
use crate::stats::wilson_interval;

/// The line put before every goal: the goal is a commit message, so it says what was done.
pub const INSTRUCTION: &str = "Make the change this commit message describes, in this working copy. Edit the files; do not commit.";

/// In the plan, and on stderr at `--confirm`, when the agent runs as the harness's user.
pub const RUNS_AS_YOU: &str = "agent isolation: none. The agent runs as you and can read the \
     task file and the source repository, the real change included: numbers that matter need \
     --agent-user";

/// In the plan with `--agent-user`: what that user can still reach.
pub const AGENT_USER_OPEN: &str = "--agent-user leaves open: the network, /tmp, and the \
     environment the harness passes on; for a public repository the agent could fetch the real \
     commit";

/// Below this many sessions (or paired tasks) a result is `inconclusive`, as in `routing_profile`.
const MIN_TASKS: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayTask {
    pub name: String,
    pub repo_path: PathBuf,
    pub commit: String,
    pub parent: String,
    /// The commit message without trailers and links.
    pub goal: String,
    /// Every non-test path the commit changed (added, modified or removed), sorted.
    pub source_files: Vec<String>,
    /// The test paths it changed ([`is_test_file`]), sorted.
    pub test_files: Vec<String>,
    /// Lines added and removed in non-test source files (what `mine` limits).
    pub changed_lines: usize,
}

pub struct ReplayTaskArgs {
    pub prefix: String,
    pub n: usize,
    pub since: Option<String>,
    pub max_files: usize,
    pub max_lines: usize,
}

fn name_prefix(prefix: &str) -> String {
    let p: String = prefix
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(32)
        .collect();
    match p.trim_matches('-') {
        "" => "repo".into(),
        p => p.into(),
    }
}

/// The newest `n` commits `mine` keeps, newest first: merges, root commits, housekeeping,
/// messages under 20 characters and commits that change no non-test source file are skipped.
pub fn replay_tasks(repo: &Path, args: &ReplayTaskArgs) -> Result<Vec<ReplayTask>> {
    let repo_path = repo
        .canonicalize()
        .map_err(|e| format!("{}: {e}", repo.display()))?;
    let mined = mined_commits(
        repo,
        &MineArgs {
            repo_path: String::new(),
            prefix: String::new(),
            since: args.since.clone(),
            max_files: args.max_files,
            max_lines: args.max_lines,
            limit: args.n,
        },
        true,
    )?;
    let prefix = name_prefix(&args.prefix);
    mined
        .into_iter()
        .map(|c| {
            let (tests, source): (Vec<_>, Vec<_>) = c
                .changed
                .into_iter()
                .map(|(_, p)| p)
                .partition(|p| is_test_file(p));
            let mut source = source;
            let mut tests = tests;
            source.sort();
            tests.sort();
            Ok(ReplayTask {
                name: format!("{prefix}-{}", &c.sha[..7.min(c.sha.len())]),
                parent: resolve_rev(repo, &format!("{}^", c.sha))?,
                repo_path: repo_path.clone(),
                commit: c.sha,
                goal: c.goal,
                source_files: source,
                test_files: tests,
                changed_lines: c.lines,
            })
        })
        .collect()
}

/// Test runner settings: put back as the parent had them before the check, like test files.
fn is_test_setting(file: &str) -> bool {
    matches!(
        file,
        "pytest.ini"
            | "tox.ini"
            | "noxfile.py"
            | "phpunit.xml"
            | "phpunit.xml.dist"
            | ".rspec"
            | "nextest.toml"
    ) || [
        "jest.config.",
        "vitest.config.",
        "vitest.workspace.",
        "karma.conf.",
        ".mocharc",
        "playwright.config.",
        "cypress.config.",
    ]
    .iter()
    .any(|p| file.starts_with(p))
}

/// A test file or a test runner's settings: `is_test_path` (which counts `conftest.py`), the
/// JavaScript and Go test suffixes, and [`is_test_setting`].
pub fn is_test_file(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    is_test_path(path)
        || [".test.js", ".test.jsx", ".spec.js", ".spec.jsx", "_test.go"]
            .iter()
            .any(|s| file.ends_with(s))
        || is_test_setting(file)
}

/// Lock files and changelogs (the real change's or the agent's) and what agent tools leave
/// behind are not scored: they say nothing about where the change belongs.
fn scored(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let lower = file.to_ascii_lowercase();
    let lock = matches!(
        file,
        "Cargo.lock"
            | "package-lock.json"
            | "npm-shrinkwrap.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "bun.lockb"
            | "poetry.lock"
            | "Pipfile.lock"
            | "uv.lock"
            | "Gemfile.lock"
            | "composer.lock"
            | "go.sum"
            | "flake.lock"
    );
    let changelog =
        lower.starts_with("changelog") || matches!(lower.as_str(), "changes.md" | "news.md");
    let leftover = path.starts_with(".claude/")
        || path
            .split('/')
            .any(|d| matches!(d, "__pycache__" | ".pytest_cache"));
    !(lock || changelog || leftover)
}

/// Before the check: every test file ([`is_test_file`]) the agent changed, removed or added is
/// put back as `base` has it, or removed when `base` has none. A `.gitignore` the agent changed
/// is put back first and the changes listed again, so a new test cannot hide behind a new
/// ignore rule. `changed` is the list the session was scored on, taken before this. No symlink
/// the agent left on the way is followed (`isolate::fresh_dest`).
pub fn restore_tests(
    repo: &Path,
    base: &str,
    workspace: &Path,
    changed: &[String],
    scratch: &Path,
) -> Result<()> {
    let is_ignore = |p: &String| p.rsplit('/').next() == Some(".gitignore");
    let mut changed = changed.to_vec();
    if changed.iter().any(is_ignore) {
        for p in changed.iter().filter(|p| is_ignore(p)) {
            restore_path(repo, base, workspace, p)?;
        }
        changed = changed_files(repo, base, workspace, scratch)?;
    }
    for p in changed.iter().filter(|p| is_test_file(p)) {
        restore_path(repo, base, workspace, p)?;
    }
    Ok(())
}

fn restore_path(repo: &Path, base: &str, workspace: &Path, rel: &str) -> Result<()> {
    let dest = crate::isolate::fresh_dest(workspace, rel)?;
    let listed = git_in(
        repo,
        &[
            "--literal-pathspecs",
            "ls-tree",
            "-z",
            "--end-of-options",
            base,
            "--",
            rel,
        ],
    )?;
    let listed = String::from_utf8_lossy(&listed);
    let Some(mode) = listed
        .split_once('\t')
        .and_then(|(info, _)| info.split(' ').next())
    else {
        return Ok(());
    };
    if mode == "040000" {
        // a directory at the base: its files are in `changed` too, each put back in turn
        return Ok(());
    }
    let bytes = git_in(
        repo,
        &["show", "--end-of-options", &format!("{base}:{rel}")],
    )?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    if mode == "120000" {
        use std::os::unix::ffi::OsStrExt;
        return std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(&bytes), &dest)
            .map_err(|e| format!("{}: {e}", dest.display()));
    }
    std::fs::write(&dest, bytes).map_err(|e| format!("{}: {e}", dest.display()))?;
    if mode == "100755" {
        crate::isolate::set_mode(&dest, 0o755)?;
    }
    Ok(())
}

/// Writes a task file only the harness's user can read: it names each real change.
pub fn write_tasks(path: &Path, tasks: &[ReplayTask]) -> Result<()> {
    let text: String = tasks
        .iter()
        .map(|t| serde_json::to_string(t).expect("json") + "\n")
        .collect();
    write_result(path, text, true)
}

fn commit_time(task: &ReplayTask) -> Result<i64> {
    let out = git_in(
        &task.repo_path,
        &[
            "show",
            "-s",
            "--format=%ct",
            "--end-of-options",
            &task.commit,
        ],
    )
    .map_err(|e| format!("task {}: {e}", task.name))?;
    String::from_utf8_lossy(&out)
        .trim()
        .parse()
        .map_err(|e| format!("task {}: commit time: {e}", task.name))
}

fn is_ancestor(a: &ReplayTask, b: &ReplayTask) -> bool {
    a.repo_path == b.repo_path
        && std::process::Command::new("git")
            .current_dir(&a.repo_path)
            .args(["merge-base", "--is-ancestor", &a.commit, &b.commit])
            .output()
            .is_ok_and(|o| o.status.success())
}

/// Oldest commit first (an ancestor before its descendant at the same time), whatever order
/// the task file has: no session's copy may hold a task that runs after it.
pub fn oldest_first(tasks: Vec<ReplayTask>) -> Result<Vec<ReplayTask>> {
    let mut timed = tasks
        .into_iter()
        .map(|t| Ok((commit_time(&t)?, t)))
        .collect::<Result<Vec<_>>>()?;
    timed.sort_by(|(ta, a), (tb, b)| {
        ta.cmp(tb).then_with(|| {
            if is_ancestor(a, b) {
                std::cmp::Ordering::Less
            } else if is_ancestor(b, a) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    Ok(timed.into_iter().map(|(_, t)| t).collect())
}

fn full_commit_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Names a session directory can be made of, each used once, and full commit ids (40 hex
/// digits, or 64 in a sha256 repository): a task file is read from disk, so it is not trusted.
pub fn check_tasks(tasks: &[ReplayTask]) -> Result<()> {
    let mut names = BTreeSet::new();
    for t in tasks {
        if !safe_name(&t.name) {
            return Err(format!(
                "task name {:?}: lowercase letters, digits and '-', at most 40",
                t.name
            ));
        }
        if !names.insert(&t.name) {
            return Err(format!("task name {} is in the task file twice", t.name));
        }
        for (what, id) in [("commit", &t.commit), ("parent", &t.parent)] {
            if !full_commit_id(id) {
                return Err(format!(
                    "task {}: {what} {id:?} is not a full commit id (40 or 64 of 0-9a-f)",
                    t.name
                ));
            }
        }
    }
    Ok(())
}

/// A task file's tasks, oldest first, and the sha256 of its bytes (labels are paired on the
/// same file).
pub fn load_tasks(path: &Path) -> Result<(Vec<ReplayTask>, String)> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let tasks = String::from_utf8_lossy(&bytes)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
        .collect::<Result<Vec<ReplayTask>>>()?;
    check_tasks(&tasks).map_err(|e| format!("{}: {e}", path.display()))?;
    let sha: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok((oldest_first(tasks)?, sha))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileScore {
    /// Share of the files the agent changed that the real change also changed; `None` when the
    /// agent changed none.
    pub precision: Option<f64>,
    /// Share of the real change's files the agent changed too; `None` when there are none.
    pub recall: Option<f64>,
}

pub fn score_files(real: &[String], changed: &[String]) -> FileScore {
    let real: BTreeSet<&String> = real.iter().collect();
    let changed: BTreeSet<&String> = changed.iter().collect();
    let hits = real.intersection(&changed).count() as f64;
    FileScore {
        precision: (!changed.is_empty()).then(|| hits / changed.len() as f64),
        recall: (!real.is_empty()).then(|| hits / real.len() as f64),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayRow {
    pub task: String,
    /// `None` when the changed files could not be listed.
    pub changed_any: Option<bool>,
    /// Source files only; see [`FileScore`].
    pub precision: Option<f64>,
    pub recall: Option<f64>,
    /// Recall of the real change's test files; `None` when it changed none.
    pub test_recall: Option<f64>,
    /// The non-test files the agent changed.
    pub agent_files: Vec<String>,
    pub agent_test_files: Vec<String>,
    /// The check command's exit was 0; `None` without `--check`. A pass counts in the report
    /// only with a change ([`passed_with_change`]).
    pub check_passed: Option<bool>,
    pub cost_usd: f64,
    pub turns: Option<u32>,
    pub wall_secs: f64,
    /// Only `ok` sessions are the model's results; older rows were all `ok`.
    #[serde(default)]
    pub status: SessionStatus,
    /// Why a session is not `ok`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    #[default]
    Ok,
    /// Killed (the session timeout), no result event, or an error result that is not a turn or
    /// budget limit (an API error): not the model's result, but its cost counts.
    Failed,
    /// Ran but does not count (`Status::Invalid`): the check could not run, for example.
    Invalid,
    /// Not run: the budget or the hard cap stopped the run first.
    Skipped,
}

/// The file scores of one session; the rest of the row is left empty. Paths that are not
/// [`scored`] are left out on both sides, and the real change's files are split again with
/// [`is_test_file`], so an older task file is scored the same way.
pub fn score_row(task: &ReplayTask, changed: Option<&[String]>) -> ReplayRow {
    let (tests, source): (Vec<String>, Vec<String>) = changed
        .unwrap_or_default()
        .iter()
        .filter(|p| scored(p))
        .cloned()
        .partition(|p| is_test_file(p));
    let (real_tests, real_source): (Vec<String>, Vec<String>) = task
        .source_files
        .iter()
        .chain(&task.test_files)
        .filter(|p| scored(p))
        .cloned()
        .partition(|p| is_test_file(p));
    let (source_score, test_score) = match changed {
        Some(_) => (
            score_files(&real_source, &source),
            score_files(&real_tests, &tests),
        ),
        None => {
            let none = FileScore {
                precision: None,
                recall: None,
            };
            (none.clone(), none)
        }
    };
    ReplayRow {
        task: task.name.clone(),
        changed_any: changed.map(|_| !source.is_empty() || !tests.is_empty()),
        precision: source_score.precision,
        recall: source_score.recall,
        test_recall: test_score.recall,
        agent_files: source,
        agent_test_files: tests,
        check_passed: None,
        cost_usd: 0.0,
        turns: None,
        wall_secs: 0.0,
        status: SessionStatus::Ok,
        reason: None,
    }
}

fn row_of(task: &ReplayTask, row: &Row, checked: bool) -> ReplayRow {
    let status = match (row.status, &row.failure) {
        (Status::SkippedBudget, _) => SessionStatus::Skipped,
        (Status::Invalid, _) => SessionStatus::Invalid,
        (Status::Ok, Some(_)) => SessionStatus::Failed,
        (Status::Ok, None) => SessionStatus::Ok,
    };
    ReplayRow {
        check_passed: checked.then_some(row.success),
        cost_usd: row.cost_usd,
        turns: row.metrics.as_ref().map(|m| m.turns),
        wall_secs: row.wall_secs,
        status,
        reason: row.failure.clone().or_else(|| row.reason.clone()),
        ..score_row(task, row.changed_files.as_deref())
    }
}

/// The check passed and the agent changed something: the unmodified parent usually passes the
/// team's tests, so a session that changed nothing never counts as a pass.
pub fn passed_with_change(r: &ReplayRow) -> Option<bool> {
    r.check_passed.map(|p| p && r.changed_any == Some(true))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayMeta {
    pub label: String,
    pub vendor: String,
    pub model: String,
    pub tasks_sha256: String,
    pub check: Option<String>,
    pub max_turns: u32,
    pub session_cap_usd: f64,
    /// `--price-per-mtok`; `None`: Claude Code's own cost.
    pub prices: Option<Prices>,
}

pub struct ReplayArgs {
    pub label: String,
    pub model: String,
    pub check: Option<String>,
    pub check_timeout_secs: u64,
    pub max_turns: u32,
    pub session_timeout_secs: u64,
    pub out: PathBuf,
    pub confirm: bool,
    /// The task file: with an agent user, the preflight refuses to run while that user can
    /// read it or enter its directory.
    pub tasks_path: PathBuf,
    pub tasks_sha256: String,
    pub meta: Meta,
}

fn spec(task: &ReplayTask, args: &ReplayArgs) -> TaskSpec {
    TaskSpec {
        name: task.name.clone(),
        repo_path: task.repo_path.clone(),
        base_rev: task.parent.clone(),
        fix_rev: Some(task.commit.clone()),
        goal: format!("{INSTRUCTION}\n\n{}", task.goal),
        relevant_files: task.source_files.clone(),
        created_files: vec![],
        hidden_tests: vec![],
        local_tests: vec![],
        verify_cmd: args.check.clone().unwrap_or_else(|| "true".into()),
        verify_timeout_secs: args.check_timeout_secs,
        max_turns: args.max_turns,
        model: args.model.clone(),
        setup_cmd: String::new(),
        path_prepend: vec![],
        session_timeout_secs: args.session_timeout_secs,
        dead_ends: vec![],
        relay_pool: None,
        relay_pair: None,
        relay_rev: None,
        relay_notes: vec![],
        spec_dir: args
            .tasks_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
        private_files: vec![args.tasks_path.clone()],
        verify_untrusted: true,
    }
}

/// One results directory holds one label, model, task file, check, turn limit, session cap and
/// price setting.
fn check_meta(out: &Path, meta: &ReplayMeta) -> Result<()> {
    let Ok(bytes) = std::fs::read(out.join("replay-meta.json")) else {
        return Ok(());
    };
    let old: ReplayMeta = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if old == *meta || !out.join("rows.jsonl").exists() {
        return Ok(());
    }
    Err(format!(
        "{} holds the replay {old:?}, this run is {meta:?}: use one --out per label",
        out.display()
    ))
}

/// Without `confirm`, the plan only. Sessions run oldest task first, so a copy left behind is
/// never of a tree that holds a later session's answer.
pub fn run(tasks: &[ReplayTask], args: &ReplayArgs, cfg: &RunConfig) -> Result<RunReport> {
    if cfg.keep_work {
        return Err(
            "replay refuses --keep-work: a kept copy of a newer commit's parent holds the real \
             change of every older task"
                .into(),
        );
    }
    if args.confirm && cfg.hard_cap_usd.is_none() {
        return Err("replay --confirm needs --hard-cap-usd".into());
    }
    if tasks.is_empty() {
        return Err("no replay tasks".into());
    }
    check_tasks(tasks)?;
    let tasks = oldest_first(tasks.to_vec())?;
    let meta = ReplayMeta {
        label: args.label.clone(),
        vendor: cfg.vendor.as_str().into(),
        model: args.model.clone(),
        tasks_sha256: args.tasks_sha256.clone(),
        check: args.check.clone(),
        max_turns: args.max_turns,
        session_cap_usd: cfg.session_cap_usd,
        prices: cfg.prices,
    };
    let private = cfg.agent_user.is_some();
    if args.confirm {
        check_meta(&args.out, &meta)?;
        if cfg.agent_user.is_none() {
            eprintln!("margincode-bench: {RUNS_AS_YOU}");
        }
        // before the first session, so an interrupted run is resumed only with the same setup
        match private {
            true => crate::isolate::private_dir(&args.out)?,
            false => std::fs::create_dir_all(&args.out)
                .map_err(|e| format!("{}: {e}", args.out.display()))?,
        }
        write_result(
            &args.out.join("replay-meta.json"),
            serde_json::to_vec_pretty(&meta).expect("json"),
            private,
        )?;
    }
    let specs: Vec<TaskSpec> = tasks.iter().map(|t| spec(t, args)).collect();
    let run_args = RunArgs {
        out: args.out.clone(),
        arms: vec![Arm::Baseline],
        reps: 1,
        budget_usd: cfg
            .hard_cap_usd
            .unwrap_or(cfg.session_cap_usd * specs.len() as f64),
        seed: 1,
        confirm: args.confirm,
        dry_run: false,
        est_session_usd: None,
        pilot: None,
        meta: Meta {
            models: vec![args.model.clone()],
            ..args.meta.clone()
        },
    };
    let mut report = crate::orchestrate::run(&specs, &run_args, cfg)?;
    let isolation = match cfg.agent_user {
        Some(_) => format!("{AGENT_USER_OPEN}\n"),
        None => format!("{RUNS_AS_YOU}\n"),
    };
    report.plan_text = format!(
        "replay: label {}, {} {}, {} tasks, oldest first; check: {}\n{isolation}{}",
        args.label,
        meta.vendor,
        args.model,
        tasks.len(),
        args.check.as_deref().unwrap_or("none"),
        report.plan_text
    );
    if report.exit_code == 3 {
        return Ok(report);
    }
    let rows: Vec<ReplayRow> = report
        .rows
        .iter()
        .filter_map(|r| {
            let t = tasks.iter().find(|t| t.name == r.task)?;
            Some(row_of(t, r, args.check.is_some()))
        })
        .collect();
    let lines: String = rows
        .iter()
        .map(|r| serde_json::to_string(r).expect("json") + "\n")
        .collect();
    write_result(
        &args.out.join("replay-meta.json"),
        serde_json::to_vec_pretty(&meta).expect("json"),
        private,
    )?;
    write_result(&args.out.join("replay.jsonl"), lines, private)?;
    let summary = summarize(&[ReplayRun { meta, rows }]);
    write_result(&args.out.join("replay.md"), render(&summary), private)?;
    Ok(report)
}

#[derive(Debug, Clone)]
pub struct ReplayRun {
    pub meta: ReplayMeta,
    pub rows: Vec<ReplayRow>,
}

pub fn read_run(dir: &Path) -> Result<ReplayRun> {
    let meta_path = dir.join("replay-meta.json");
    let bytes = std::fs::read(&meta_path).map_err(|e| format!("{}: {e}", meta_path.display()))?;
    let meta =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", meta_path.display()))?;
    let rows_path = dir.join("replay.jsonl");
    let text =
        std::fs::read_to_string(&rows_path).map_err(|e| format!("{}: {e}", rows_path.display()))?;
    let rows = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", rows_path.display())))
        .collect::<Result<_>>()?;
    Ok(ReplayRun { meta, rows })
}

#[derive(Debug, Clone, Serialize)]
pub struct LabelSummary {
    pub label: String,
    pub vendor: String,
    pub model: String,
    pub tasks_sha256: String,
    /// `ok` sessions: the model's results. Every rate and mean below is over these.
    pub sessions: usize,
    /// Sessions killed or ended in an error ([`SessionStatus::Failed`]).
    pub failed: usize,
    pub invalid: usize,
    /// Tasks not run: the budget or the hard cap stopped the run.
    pub skipped: usize,
    pub changed_any_rate: Option<f64>,
    pub mean_recall: Option<f64>,
    pub mean_precision: Option<f64>,
    /// Sessions whose check passed with a change ([`passed_with_change`]), of `checked`;
    /// `None` without `--check`.
    pub check_passed: Option<usize>,
    pub checked: usize,
    /// 95% Wilson interval of `check_passed` of `checked`.
    pub check_interval: Option<(f64, f64)>,
    /// Fewer than 10 sessions checked.
    pub check_inconclusive: bool,
    /// Sessions that changed nothing.
    pub no_change: usize,
    pub mean_cost_usd: Option<f64>,
    /// Everything spent: failed and invalid sessions too.
    pub total_cost_usd: f64,
    pub mean_turns: Option<f64>,
    /// Fewer than 10 sessions.
    pub inconclusive: bool,
}

/// Two labels over the same task file, on the tasks both ran.
#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub tasks: usize,
    pub mean_recall_a: Option<f64>,
    pub mean_recall_b: Option<f64>,
    pub mean_cost_a: Option<f64>,
    pub mean_cost_b: Option<f64>,
    /// Both labels ran the same check command; the counts below are zero when not.
    pub checks_compared: bool,
    /// Neither label ran a check.
    pub no_check: bool,
    /// Check outcomes (passed with a change) on the tasks both checked.
    pub both_passed: usize,
    pub only_a: usize,
    pub only_b: usize,
    pub neither: usize,
    /// Fewer than 10 tasks both ran.
    pub inconclusive: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub labels: Vec<LabelSummary>,
    pub pairs: Vec<Pair>,
}

fn mean(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let v: Vec<f64> = values.into_iter().collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn ok_rows(run: &ReplayRun) -> Vec<&ReplayRow> {
    run.rows
        .iter()
        .filter(|r| r.status == SessionStatus::Ok)
        .collect()
}

fn label_summary(run: &ReplayRun) -> LabelSummary {
    let count = |s: SessionStatus| run.rows.iter().filter(|r| r.status == s).count();
    let rows = ok_rows(run);
    let checks: Vec<bool> = rows
        .iter()
        .copied()
        .filter_map(passed_with_change)
        .collect();
    let passed = checks.iter().filter(|c| **c).count();
    LabelSummary {
        label: run.meta.label.clone(),
        vendor: run.meta.vendor.clone(),
        model: run.meta.model.clone(),
        tasks_sha256: run.meta.tasks_sha256.clone(),
        sessions: rows.len(),
        failed: count(SessionStatus::Failed),
        invalid: count(SessionStatus::Invalid),
        skipped: count(SessionStatus::Skipped),
        changed_any_rate: mean(
            rows.iter()
                .filter_map(|r| r.changed_any)
                .map(|c| f64::from(u8::from(c))),
        ),
        mean_recall: mean(rows.iter().filter_map(|r| r.recall)),
        mean_precision: mean(rows.iter().filter_map(|r| r.precision)),
        check_passed: (!checks.is_empty()).then_some(passed),
        checked: checks.len(),
        check_interval: wilson_interval(passed as u64, checks.len() as u64),
        check_inconclusive: checks.len() < MIN_TASKS,
        no_change: rows.iter().filter(|r| r.changed_any == Some(false)).count(),
        mean_cost_usd: mean(rows.iter().map(|r| r.cost_usd)),
        total_cost_usd: run.rows.iter().map(|r| r.cost_usd).sum(),
        mean_turns: mean(rows.iter().filter_map(|r| r.turns.map(f64::from))),
        inconclusive: rows.len() < MIN_TASKS,
    }
}

fn pair(a: &ReplayRun, b: &ReplayRun) -> Pair {
    let b_rows = ok_rows(b);
    let both: Vec<(&ReplayRow, &ReplayRow)> = ok_rows(a)
        .into_iter()
        .filter_map(|ra| Some((ra, *b_rows.iter().find(|rb| rb.task == ra.task)?)))
        .collect();
    let mut p = Pair {
        a: a.meta.label.clone(),
        b: b.meta.label.clone(),
        tasks: both.len(),
        mean_recall_a: mean(both.iter().filter_map(|(x, _)| x.recall)),
        mean_recall_b: mean(both.iter().filter_map(|(_, y)| y.recall)),
        mean_cost_a: mean(both.iter().map(|(x, _)| x.cost_usd)),
        mean_cost_b: mean(both.iter().map(|(_, y)| y.cost_usd)),
        checks_compared: a.meta.check.is_some() && a.meta.check == b.meta.check,
        no_check: a.meta.check.is_none() && b.meta.check.is_none(),
        both_passed: 0,
        only_a: 0,
        only_b: 0,
        neither: 0,
        inconclusive: both.len() < MIN_TASKS,
    };
    if !p.checks_compared {
        return p;
    }
    for (x, y) in &both {
        match (passed_with_change(x), passed_with_change(y)) {
            (Some(true), Some(true)) => p.both_passed += 1,
            (Some(true), Some(false)) => p.only_a += 1,
            (Some(false), Some(true)) => p.only_b += 1,
            (Some(false), Some(false)) => p.neither += 1,
            _ => {}
        }
    }
    p
}

pub fn summarize(runs: &[ReplayRun]) -> Summary {
    let mut pairs = vec![];
    for (i, a) in runs.iter().enumerate() {
        for b in &runs[i + 1..] {
            if a.meta.tasks_sha256 == b.meta.tasks_sha256 {
                pairs.push(pair(a, b));
            }
        }
    }
    Summary {
        labels: runs.iter().map(label_summary).collect(),
        pairs,
    }
}

fn share(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("{:.0}%", v * 100.0))
}

fn frac(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("{v:.2}"))
}

fn usd(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("${v:.3}"))
}

pub fn render(s: &Summary) -> String {
    let mut t = String::from("# Replay\n\n");
    t.push_str(
        "| label | vendor · model | sessions | failed (error or killed) | invalid | not run | \
         changed anything | no change | file recall | file precision | check passed with a \
         change (95% Wilson) | mean cost | total cost (all sessions) | mean turns |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for l in &s.labels {
        let check = match (l.check_passed, l.check_interval) {
            (Some(p), Some((lo, hi))) => format!(
                "{p}/{} [{:.0}%, {:.0}%]{}",
                l.checked,
                lo * 100.0,
                hi * 100.0,
                if l.check_inconclusive {
                    " (inconclusive: under 10 checked)"
                } else {
                    ""
                }
            ),
            _ => "no check".into(),
        };
        let _ = writeln!(
            t,
            "| {} | {} · {} | {}{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | ${:.2} | {} |",
            l.label,
            l.vendor,
            l.model,
            l.sessions,
            if l.inconclusive {
                " (inconclusive: under 10)"
            } else {
                ""
            },
            l.failed,
            l.invalid,
            l.skipped,
            share(l.changed_any_rate),
            l.no_change,
            frac(l.mean_recall),
            frac(l.mean_precision),
            check,
            usd(l.mean_cost_usd),
            l.total_cost_usd,
            l.mean_turns.map_or("n/a".into(), |v| format!("{v:.1}")),
        );
    }
    for l in s.labels.iter().filter(|l| l.skipped > 0) {
        let _ = writeln!(
            t,
            "\n{}: {} task{} not run: the budget or the hard cap stopped the run; rerun it with a \
             higher cap to resume.",
            l.label,
            l.skipped,
            if l.skipped == 1 { "" } else { "s" }
        );
    }
    for p in &s.pairs {
        let _ = writeln!(t, "\n## {} vs {} ({} tasks both ran)\n", p.a, p.b, p.tasks);
        if p.inconclusive {
            t.push_str("- inconclusive: fewer than 10 tasks both ran\n");
        }
        let _ = writeln!(
            t,
            "- file recall: {} vs {}\n- mean cost: {} vs {}",
            frac(p.mean_recall_a),
            frac(p.mean_recall_b),
            usd(p.mean_cost_a),
            usd(p.mean_cost_b),
        );
        if p.no_check {
            t.push_str("- check: no check\n");
        } else if p.checks_compared {
            let _ = writeln!(
                t,
                "- check, passed with a change: both {}, only {} {}, only {} {}, neither {}",
                p.both_passed, p.a, p.only_a, p.b, p.only_b, p.neither
            );
        } else {
            t.push_str("- check: different checks, not compared\n");
        }
    }
    t.push_str(
        "\nFile overlap with the real change is not correctness: the check command is the only \
         correctness signal, and a session that changed nothing never counts as a pass. Failed, \
         invalid and not-run sessions are counted apart and left out of every rate and mean; \
         the total cost holds everything spent. A public repository's history may be in the \
         model's training data.\n",
    );
    t
}

/// The revision a task's working copy starts from must still be the commit's parent.
pub fn check_task(task: &ReplayTask) -> Result<()> {
    let parent = resolve_rev(&task.repo_path, &format!("{}^", task.commit))
        .map_err(|e| format!("task {}: {e}", task.name))?;
    if parent != task.parent {
        return Err(format!(
            "task {}: the parent of {} is {parent}, not {}",
            task.name, task.commit, task.parent
        ));
    }
    Ok(())
}
