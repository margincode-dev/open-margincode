use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use crate::common::*;
use margincode_bench::replay::{
    self, FileScore, ReplayArgs, ReplayMeta, ReplayRow, ReplayRun, ReplayTask, ReplayTaskArgs,
    SessionStatus, replay_tasks, score_files,
};
use margincode_bench::report::{Meta, Status, read_rows};
use margincode_bench::runner::{RunConfig, Vendor};
use tempfile::TempDir;

/// A commit with a fixed date, so `git log`'s newest-first order does not depend on the clock.
fn commit_at(dir: &Path, n: u32, msg: &str) -> String {
    let date = format!("2026-01-{:02}T12:00:00Z", n);
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", msg])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    git(dir, &["rev-parse", "HEAD"])
}

fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap();
    git(dir, &["add", "-A"]);
}

struct History {
    base: String,
    add: String,
    side: String,
    negative: String,
}

/// base, then: a source change with its test (kept), a test-only change, a change whose message
/// is too short, a side branch merged with a merge commit (the side commit is kept, the merge
/// is not), and a last source change (kept).
fn history(dir: &Path) -> History {
    git(dir, &["init", "-q", "-b", "main"]);
    write(dir, "calc.py", "def add(a, b):\n    return a - b\n");
    write(dir, "util.py", "def double(x):\n    return x\n");
    write(dir, "README.md", "# calc\n");
    let base = commit_at(dir, 1, "Start the calculator project");
    write(dir, "calc.py", "def add(a, b):\n    return a + b\n");
    write(
        dir,
        "test_calc.py",
        "from calc import add\nassert add(2, 3) == 5\n",
    );
    let add = commit_at(dir, 2, "add() subtracts instead of adding; make it add");
    write(
        dir,
        "test_calc.py",
        "from calc import add\nassert add(2, 3) == 5\nassert add(0, 0) == 0\n",
    );
    commit_at(dir, 3, "Cover adding zeros in the calculator tests");
    write(dir, "calc.py", "def add(a, b):\n    return b + a\n");
    commit_at(dir, 4, "fix");
    git(dir, &["checkout", "-q", "-b", "side"]);
    write(dir, "util.py", "def double(x):\n    return 2 * x\n");
    let side = commit_at(dir, 5, "double() returned its argument unchanged");
    git(dir, &["checkout", "-q", "main"]);
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", "2026-01-06T12:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-06T12:00:00Z")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args([
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Bring the doubling helper fix onto main",
        ])
        .arg("side")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    write(
        dir,
        "calc.py",
        "def add(a, b):\n    return b + a\n\n\ndef neg(a):\n    return -a\n",
    );
    let negative = commit_at(dir, 7, "Add neg() so callers can flip a number's sign");
    History {
        base,
        add,
        side,
        negative,
    }
}

fn task_args(n: usize) -> ReplayTaskArgs {
    ReplayTaskArgs {
        prefix: "My_Repo".into(),
        n,
        since: None,
        max_files: 3,
        max_lines: 200,
    }
}

#[test]
fn replay_tasks_are_newest_first_and_skip_merges_test_only_and_short_messages() {
    let d = TempDir::new().unwrap();
    let h = history(d.path());
    let tasks = replay_tasks(d.path(), &task_args(30)).unwrap();
    let commits: Vec<&str> = tasks.iter().map(|t| t.commit.as_str()).collect();
    assert_eq!(commits, [&h.negative, &h.side, &h.add], "{tasks:#?}");
    let add = &tasks[2];
    assert_eq!(add.name, format!("my-repo-{}", &h.add[..7]));
    assert_eq!(add.parent, h.base);
    assert_eq!(add.goal, "add() subtracts instead of adding; make it add");
    assert_eq!(add.source_files, ["calc.py"]);
    assert_eq!(add.test_files, ["test_calc.py"]);
    assert_eq!(add.changed_lines, 2);
    assert_eq!(
        add.repo_path,
        d.path().canonicalize().unwrap(),
        "an absolute path"
    );
    assert_eq!(
        replay_tasks(d.path(), &task_args(30)).unwrap(),
        tasks,
        "the same repo and arguments give the same tasks"
    );
    let two = replay_tasks(d.path(), &task_args(2)).unwrap();
    assert_eq!(two, tasks[..2]);
}

fn files(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn file_scores_handle_nothing_changed_extra_files_and_an_exact_match() {
    let real = files(&["calc.py", "util.py"]);
    assert_eq!(
        score_files(&real, &[]),
        FileScore {
            precision: None,
            recall: Some(0.0)
        },
        "nothing changed: no precision, nothing recalled"
    );
    assert_eq!(
        score_files(&real, &files(&["util.py", "calc.py"])),
        FileScore {
            precision: Some(1.0),
            recall: Some(1.0)
        }
    );
    assert_eq!(
        score_files(&real, &files(&["calc.py", "notes.txt", "other.py", "x.py"])),
        FileScore {
            precision: Some(0.25),
            recall: Some(0.5)
        }
    );
    assert_eq!(
        score_files(&[], &files(&["calc.py"])),
        FileScore {
            precision: Some(0.0),
            recall: None
        },
        "no real files: no recall"
    );
}

fn task(name: &str) -> ReplayTask {
    ReplayTask {
        name: name.into(),
        repo_path: "/r".into(),
        commit: "c".into(),
        parent: "p".into(),
        goal: "g".into(),
        source_files: files(&["calc.py"]),
        test_files: files(&["test_calc.py"]),
        changed_lines: 2,
    }
}

#[test]
fn a_row_splits_the_agents_files_into_source_and_tests() {
    let r = replay::score_row(
        &task("t"),
        Some(&files(&["calc.py", "test_calc.py", "tests/test_more.py", "x.py"])[..]),
    );
    assert_eq!(r.changed_any, Some(true));
    assert_eq!(r.precision, Some(0.5));
    assert_eq!(r.recall, Some(1.0));
    assert_eq!(r.test_recall, Some(1.0));
    assert_eq!(
        r.agent_test_files,
        files(&["test_calc.py", "tests/test_more.py"])
    );
    let none = replay::score_row(&task("t"), Some(&[]));
    assert_eq!(none.changed_any, Some(false));
    assert_eq!((none.precision, none.recall), (None, Some(0.0)));
    let unknown = replay::score_row(&task("t"), None);
    assert_eq!(unknown.changed_any, None, "files could not be listed");
    assert_eq!(unknown.recall, None);
}

fn rrow(task: &str, recall: f64, check: bool, cost: f64) -> ReplayRow {
    ReplayRow {
        task: task.into(),
        changed_any: Some(recall > 0.0),
        precision: (recall > 0.0).then_some(1.0),
        recall: Some(recall),
        test_recall: None,
        agent_files: vec![],
        agent_test_files: vec![],
        check_passed: Some(check),
        cost_usd: cost,
        turns: Some(4),
        wall_secs: 10.0,
        status: SessionStatus::Ok,
        reason: None,
    }
}

fn rrun(label: &str, sha: &str, rows: Vec<ReplayRow>) -> ReplayRun {
    ReplayRun {
        meta: ReplayMeta {
            label: label.into(),
            vendor: "claude".into(),
            model: format!("model-{label}"),
            tasks_sha256: sha.into(),
            check: Some("make test".into()),
            max_turns: 40,
            session_cap_usd: 1.0,
            prices: None,
        },
        rows,
    }
}

#[test]
fn the_report_has_a_row_per_label_and_pairs_labels_on_the_same_tasks() {
    let a: Vec<ReplayRow> = (0..12)
        .map(|i| rrow(&format!("t{i}"), 1.0, i < 9, 0.5))
        .collect();
    let b: Vec<ReplayRow> = (1..12)
        .map(|i| rrow(&format!("t{i}"), if i < 6 { 1.0 } else { 0.0 }, i < 3, 0.25))
        .collect();
    let other = vec![rrow("u1", 1.0, true, 1.0)];
    let s = replay::summarize(&[
        rrun("alpha", "s1", a),
        rrun("beta", "s1", b),
        rrun("gamma", "s2", other),
    ]);
    assert_eq!(s.labels.len(), 3);
    let alpha = &s.labels[0];
    assert_eq!(alpha.sessions, 12);
    assert_eq!(alpha.check_passed, Some(9));
    assert!((alpha.total_cost_usd - 6.0).abs() < 1e-9);
    assert!(!alpha.inconclusive);
    assert!(s.labels[2].inconclusive, "1 session is under 10");
    assert_eq!(s.pairs.len(), 1, "gamma ran another task file");
    let p = &s.pairs[0];
    assert_eq!((p.a.as_str(), p.b.as_str()), ("alpha", "beta"));
    assert_eq!(p.tasks, 11, "t0 only alpha ran");
    // alpha passes t1..t8, beta t1..t2
    assert_eq!((p.both_passed, p.only_a, p.only_b, p.neither), (2, 6, 0, 3));
    assert!(!p.inconclusive);
    let md = replay::render(&s);
    assert!(md.contains("| alpha |"), "{md}");
    assert!(md.contains("alpha vs beta"), "{md}");
    let json: serde_json::Value = serde_json::to_value(&s).unwrap();
    assert_eq!(json["pairs"][0]["tasks"], 11);

    let few = replay::summarize(&[
        rrun(
            "alpha",
            "s1",
            (0..4)
                .map(|i| rrow(&format!("t{i}"), 1.0, true, 0.1))
                .collect(),
        ),
        rrun(
            "beta",
            "s1",
            (0..4)
                .map(|i| rrow(&format!("t{i}"), 1.0, false, 0.1))
                .collect(),
        ),
    ]);
    assert!(few.pairs[0].inconclusive);
    assert!(replay::render(&few).contains("inconclusive"));
}

const FAKE_AGENT: &str = r#"#!/bin/sh
echo run >> "$FAKE_MARKER"
for c in $FAKE_FUTURE; do
  if git cat-file -e "$c" 2>/dev/null || grep -rqs "$c" .git; then echo "leak $c" >> "$FAKE_MARKER"; fi
done
git log --all --format=%H | wc -l | tr -d ' ' > "$FAKE_MARKER.commits"
printf 'def add(a, b):\n    return a + b\n' > calc.py
echo "{\"type\":\"system\",\"subtype\":\"init\",\"cwd\":\"$PWD\"}"
echo "{\"type\":\"result\",\"subtype\":\"success\",\"num_turns\":3,\"total_cost_usd\":0.4,\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}"
"#;

struct Setup {
    _dirs: Vec<TempDir>,
    tasks: Vec<ReplayTask>,
    tasks_path: std::path::PathBuf,
    cfg: RunConfig,
    out: std::path::PathBuf,
    marker: std::path::PathBuf,
    future: String,
}

fn config(claude: &Path, work: &Path) -> RunConfig {
    RunConfig {
        work_root: work.to_path_buf(),
        claude_bin: claude.to_string_lossy().into(),
        grok_bin: "grok".into(),
        vendor: Vendor::Claude,
        av_bin: "av".into(),
        av_url: None,
        av_token: None,
        import_dir: work.join("src"),
        import_mount: "/import".into(),
        allowed_tools: vec!["Read".into()],
        permission_mode: "acceptEdits".into(),
        session_cap_usd: 0.5,
        claude_home: None,
        hook_budget: 800,
        allow_no_semantic: true,
        index_wait_secs: 60,
        av_mcp: false,
        hook_code: None,
        hook_args: vec![],
        jit_hooks: false,
        prices: None,
        keep_work: false,
        agent_user: None,
        av_ws_root: None,
        wrong_reverted: false,
        dreamed: None,
        hard_cap_usd: Some(2.0),
    }
}

fn setup() -> Setup {
    let repo = TempDir::new().unwrap();
    let h = history(repo.path());
    let tasks: Vec<ReplayTask> = replay_tasks(repo.path(), &task_args(30))
        .unwrap()
        .into_iter()
        .filter(|t| t.commit == h.add || t.commit == h.side)
        .collect();
    let tools = TempDir::new().unwrap();
    let claude = tools.path().join("claude");
    std::fs::write(&claude, FAKE_AGENT).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let bench = TempDir::new().unwrap();
    let tasks_path = bench.path().join("tasks.jsonl");
    replay::write_tasks(&tasks_path, &tasks).unwrap();
    let work = TempDir::new().unwrap();
    let cfg = config(&claude, work.path());
    Setup {
        marker: tools.path().join("runs"),
        out: work.path().join("results"),
        _dirs: vec![repo, tools, work, bench],
        tasks,
        tasks_path,
        cfg,
        future: format!("{} {} {}", h.add, h.side, h.negative),
    }
}

fn run_args(s: &Setup, confirm: bool) -> ReplayArgs {
    ReplayArgs {
        label: "fake".into(),
        model: "fake-model".into(),
        check: Some("grep -q 'a + b' calc.py".into()),
        check_timeout_secs: 20,
        max_turns: 10,
        session_timeout_secs: 60,
        out: s.out.clone(),
        confirm,
        tasks_path: s.tasks_path.clone(),
        tasks_sha256: "abc".into(),
        meta: Meta {
            av_rev: "0123abc".into(),
            ..Meta::default()
        },
    }
}

#[test]
fn replay_plans_without_confirm_and_scores_a_confirmed_session() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_FUTURE", &s.future);
    }
    let plan = replay::run(&s.tasks, &run_args(&s, false), &s.cfg).unwrap();
    assert_eq!(plan.exit_code, 3);
    assert!(plan.plan_text.contains("2 sessions"), "{}", plan.plan_text);
    assert!(
        plan.plan_text.contains("worst case $1.00"),
        "{}",
        plan.plan_text
    );
    assert!(!s.marker.exists(), "no session without --confirm");
    assert!(!s.out.exists());

    let r = replay::run(&s.tasks, &run_args(&s, true), &s.cfg).unwrap();
    assert_eq!(r.exit_code, 0, "{}", r.plan_text);
    let marks = std::fs::read_to_string(&s.marker).unwrap();
    assert_eq!(
        marks, "run\nrun\n",
        "both sessions ran, neither saw the future"
    );
    assert_eq!(
        std::fs::read_to_string(format!("{}.commits", s.marker.display()))
            .unwrap()
            .trim(),
        "1",
        "the copy's history is one commit"
    );
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.status == Status::Ok));
    let run = replay::read_run(&s.out).unwrap();
    assert_eq!(run.meta.label, "fake");
    let by = |c: &str| {
        let t = s.tasks.iter().find(|t| t.commit.starts_with(c)).unwrap();
        run.rows.iter().find(|r| r.task == t.name).unwrap().clone()
    };
    let add_task = s
        .tasks
        .iter()
        .find(|t| t.source_files == ["calc.py"])
        .unwrap();
    let add = by(&add_task.commit);
    assert_eq!(add.agent_files, ["calc.py"]);
    assert_eq!((add.precision, add.recall), (Some(1.0), Some(1.0)));
    assert_eq!(add.check_passed, Some(true), "the check ran in the copy");
    assert_eq!(add.turns, Some(3));
    assert!((add.cost_usd - 0.4).abs() < 1e-9);
    let side_task = s
        .tasks
        .iter()
        .find(|t| t.source_files == ["util.py"])
        .unwrap();
    let side = by(&side_task.commit);
    assert_eq!(
        side.agent_files,
        ["calc.py"],
        "the fake edits calc.py in every task"
    );
    assert_eq!((side.precision, side.recall), (Some(0.0), Some(0.0)));
    assert_eq!(side.check_passed, Some(true));

    // resumed: nothing runs again
    let again = replay::run(&s.tasks, &run_args(&s, true), &s.cfg).unwrap();
    assert_eq!(again.exit_code, 0);
    assert_eq!(std::fs::read_to_string(&s.marker).unwrap(), "run\nrun\n");
    let mut other = run_args(&s, true);
    other.model = "another-model".into();
    let e = replay::run(&s.tasks, &other, &s.cfg).err().unwrap();
    assert!(e.contains("one --out per label"), "{e}");
}

#[test]
fn replay_needs_a_hard_cap_and_stops_at_it() {
    let _g = serial();
    let mut s = setup();
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_FUTURE", &s.future);
    }
    s.cfg.hard_cap_usd = None;
    let e = replay::run(&s.tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(e.contains("--hard-cap-usd"), "{e}");
    s.cfg.hard_cap_usd = Some(0.25);
    let e = replay::run(&s.tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(e.contains("above --hard-cap-usd"), "{e}");
    s.cfg.keep_work = true;
    s.cfg.hard_cap_usd = Some(2.0);
    let e = replay::run(&s.tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(e.contains("--keep-work"), "{e}");
    assert!(!s.marker.exists(), "nothing ran");

    s.cfg.keep_work = false;
    s.cfg.hard_cap_usd = Some(0.5);
    // the first session fits ($0 + $0.50); after it $0.40 + $0.50 does not
    let r = replay::run(&s.tasks, &run_args(&s, true), &s.cfg).unwrap();
    assert_eq!(r.exit_code, 2);
    assert_eq!(std::fs::read_to_string(&s.marker).unwrap(), "run\n");
    // the budget is the hard cap, and is checked first
    let skipped: Vec<_> = r
        .rows
        .iter()
        .filter(|r| r.status == Status::SkippedBudget)
        .collect();
    assert_eq!(skipped.len(), 1);
    let run = replay::read_run(&s.out).unwrap();
    assert_eq!(run.rows.len(), 2, "the task left is in the results");
    let summary = replay::summarize(&[run]);
    let l = &summary.labels[0];
    assert_eq!((l.sessions, l.skipped), (1, 1));
    let md = replay::render(&summary);
    assert!(md.contains("1 task not run"), "{md}");
}

#[test]
fn the_task_file_is_private_and_loads_oldest_first() {
    let d = TempDir::new().unwrap();
    let h = history(d.path());
    let tasks = replay_tasks(d.path(), &task_args(30)).unwrap();
    let path = d.path().join("tasks.jsonl");
    replay::write_tasks(&path, &tasks).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the task file is an answer key");
    let (loaded, _) = replay::load_tasks(&path).unwrap();
    let commits: Vec<&str> = loaded.iter().map(|t| t.commit.as_str()).collect();
    assert_eq!(
        commits,
        [&h.add, &h.side, &h.negative],
        "oldest first, whatever the file's order"
    );
}

#[test]
fn a_path_with_a_space_and_a_non_ascii_character_is_scored() {
    let d = TempDir::new().unwrap();
    git(d.path(), &["init", "-q", "-b", "main"]);
    write(d.path(), "café x.py", "def f():\n    return 1\n");
    commit_at(d.path(), 1, "Start the project with one function");
    write(d.path(), "café x.py", "def f():\n    return 2\n");
    let c = commit_at(d.path(), 2, "f() returns one where it must return two");
    let tasks = replay_tasks(d.path(), &task_args(30)).unwrap();
    assert_eq!(tasks.len(), 1, "{tasks:#?}");
    assert_eq!(tasks[0].commit, c);
    assert_eq!(tasks[0].source_files, ["café x.py"]);
    assert_eq!(tasks[0].changed_lines, 2);

    let copy = TempDir::new().unwrap();
    let ws = copy.path().join("ws");
    margincode_bench::runner::scrubbed_copy(d.path(), &tasks[0].parent, &ws).unwrap();
    std::fs::write(ws.join("café x.py"), "def f():\n    return 2\n").unwrap();
    let changed = margincode_bench::runner::changed_files(
        d.path(),
        &tasks[0].parent,
        &ws,
        &copy.path().join("scratch.git"),
    )
    .unwrap();
    let row = replay::score_row(&tasks[0], Some(&changed));
    assert_eq!(row.recall, Some(1.0), "{changed:?}");
}

#[test]
fn the_global_ignore_file_does_not_hide_the_agents_files() {
    let _g = serial();
    let d = TempDir::new().unwrap();
    let repo = d.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    let (base, _) = fixture_repo(&repo);
    let ws = d.path().join("ws");
    margincode_bench::runner::scrubbed_copy(&repo, &base, &ws).unwrap();
    std::fs::write(ws.join("helper.py"), "x = 1\n").unwrap();
    let ignore = d.path().join("ignore");
    std::fs::write(&ignore, "*.py\n").unwrap();
    let global = d.path().join("gitconfig");
    std::fs::write(
        &global,
        format!("[core]\n\texcludesFile = {}\n", ignore.display()),
    )
    .unwrap();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("GIT_CONFIG_GLOBAL", &global) };
    let changed =
        margincode_bench::runner::changed_files(&repo, &base, &ws, &d.path().join("s.git"));
    unsafe { std::env::remove_var("GIT_CONFIG_GLOBAL") };
    assert_eq!(changed.unwrap(), ["helper.py"]);
}

#[test]
fn a_copy_of_a_shared_clone_holds_no_later_commit() {
    let d = TempDir::new().unwrap();
    let full = d.path().join("full");
    std::fs::create_dir(&full).unwrap();
    let (base, fix) = fixture_repo(&full);
    let shared = d.path().join("shared");
    let out = Command::new("git")
        .args(["clone", "-q", "--shared"])
        .arg(&full)
        .arg(&shared)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(shared.join(".git/objects/info/alternates").exists());
    let ws = d.path().join("ws");
    margincode_bench::runner::scrubbed_copy(&shared, &base, &ws).unwrap();
    assert!(!ws.join(".git/objects/info/alternates").exists());
    let readable = Command::new("git")
        .current_dir(&ws)
        .args(["cat-file", "-e", &fix])
        .status()
        .unwrap();
    assert!(
        !readable.success(),
        "the later commit's object is not readable"
    );
    let all = git(&ws, &["rev-list", "--all"]);
    assert!(!all.contains(&fix), "{all}");
    assert_eq!(all.lines().count(), 1);
    git(&ws, &["cat-file", "-e", "HEAD^{tree}"]);
    git(&ws, &["status", "--porcelain"]);
    assert_eq!(
        std::fs::read_to_string(ws.join("calc.py")).unwrap(),
        "def add(a, b):\n    return a - b\n"
    );
}

#[test]
fn a_change_is_needed_for_a_check_pass_and_differing_checks_are_not_paired() {
    let mut rows: Vec<ReplayRow> = (0..12)
        .map(|i| rrow(&format!("t{i}"), 1.0, true, 0.1))
        .collect();
    for r in &mut rows[..3] {
        // nothing changed: the unmodified parent passed the team's tests
        r.changed_any = Some(false);
        r.recall = Some(0.0);
    }
    let s = replay::summarize(&[rrun("alpha", "s1", rows.clone())]);
    let a = &s.labels[0];
    assert_eq!(a.check_passed, Some(9), "passed with a change");
    assert_eq!(a.no_change, 3);
    assert_eq!(a.checked, 12);
    let md = replay::render(&s);
    assert!(md.contains("passed with a change"), "{md}");
    assert!(md.contains("9/12"), "{md}");

    let mut other = rrun("beta", "s1", rows.clone());
    other.meta.check = Some("pytest -q".into());
    let s = replay::summarize(&[rrun("alpha", "s1", rows), other]);
    let p = &s.pairs[0];
    assert!(!p.checks_compared);
    assert_eq!((p.both_passed, p.only_a, p.only_b, p.neither), (0, 0, 0, 0));
    let md = replay::render(&s);
    assert!(md.contains("different checks, not compared"), "{md}");
}

#[test]
fn the_check_interval_is_inconclusive_under_ten_checked_sessions() {
    let mut rows: Vec<ReplayRow> = (0..12)
        .map(|i| rrow(&format!("t{i}"), 1.0, true, 0.1))
        .collect();
    for r in &mut rows[..5] {
        r.check_passed = None;
    }
    let s = replay::summarize(&[rrun("alpha", "s1", rows)]);
    assert!(!s.labels[0].inconclusive, "12 sessions");
    assert!(s.labels[0].check_inconclusive, "7 checked");
    assert!(replay::render(&s).contains("inconclusive: under 10 checked"));
}

#[test]
fn the_meta_is_written_before_the_first_session_and_a_changed_resume_is_refused() {
    let _g = serial();
    let mut s = setup();
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_FUTURE", &s.future);
    }
    // sessions run oldest first: `add`, then `side`, whose parent no longer resolves
    let side = s.tasks.iter_mut().find(|t| t.source_files == ["util.py"]);
    side.unwrap().parent = "0".repeat(40);
    let e = replay::run(&s.tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(!e.is_empty());
    assert_eq!(std::fs::read_to_string(&s.marker).unwrap(), "run\n");
    let meta: ReplayMeta =
        serde_json::from_slice(&std::fs::read(s.out.join("replay-meta.json")).unwrap()).unwrap();
    assert_eq!(meta.model, "fake-model");
    assert_eq!(meta.max_turns, 10);
    assert_eq!(meta.session_cap_usd, 0.5);

    let mut other = run_args(&s, true);
    other.label = "another".into();
    let e = replay::run(&s.tasks, &other, &s.cfg).err().unwrap();
    assert!(e.contains("one --out per label"), "{e}");
    let mut turns = run_args(&s, true);
    turns.max_turns = 20;
    let e = replay::run(&s.tasks, &turns, &s.cfg).err().unwrap();
    assert!(e.contains("one --out per label"), "{e}");
    let mut cap = s.cfg.clone();
    cap.session_cap_usd = 0.25;
    let e = replay::run(&s.tasks, &run_args(&s, true), &cap)
        .err()
        .unwrap();
    assert!(e.contains("one --out per label"), "{e}");
    assert_eq!(std::fs::read_to_string(&s.marker).unwrap(), "run\n");
}

#[test]
fn without_an_agent_user_the_plan_says_the_agent_can_read_the_answers() {
    let s = setup();
    let plan = replay::run(&s.tasks, &run_args(&s, false), &s.cfg).unwrap();
    assert!(
        plan.plan_text.contains(replay::RUNS_AS_YOU),
        "{}",
        plan.plan_text
    );
}

#[test]
fn the_check_gets_no_credentials_and_its_log_is_capped() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_FUTURE", &s.future);
        std::env::set_var("ANTHROPIC_API_KEY", "sk-test");
        std::env::set_var("SOME_SERVICE_TOKEN", "tok");
        std::env::set_var("REPLAY_TEST_PLAIN", "dropped");
        std::env::set_var("DATABASE_URL", "postgres://x");
        std::env::set_var("SSH_AUTH_SOCK", "/tmp/agent.sock");
        std::env::set_var("LC_REPLAY_TEST", "kept");
    }
    let mut args = run_args(&s, true);
    args.check = Some(
        "head -c 3000000 /dev/zero; test -z \"$ANTHROPIC_API_KEY\" && \
         test -z \"$SOME_SERVICE_TOKEN\" && test -z \"$REPLAY_TEST_PLAIN\" && \
         test -z \"$DATABASE_URL\" && test -z \"$SSH_AUTH_SOCK\" && \
         test \"$LC_REPLAY_TEST\" = kept && test -n \"$PATH\" && test -n \"$HOME\""
            .into(),
    );
    let r = replay::run(&s.tasks, &args, &s.cfg);
    unsafe {
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::remove_var("SOME_SERVICE_TOKEN");
        std::env::remove_var("REPLAY_TEST_PLAIN");
        std::env::remove_var("DATABASE_URL");
        std::env::remove_var("SSH_AUTH_SOCK");
        std::env::remove_var("LC_REPLAY_TEST");
    }
    assert_eq!(r.unwrap().exit_code, 0);
    let run = replay::read_run(&s.out).unwrap();
    assert!(
        run.rows.iter().all(|r| r.check_passed == Some(true)),
        "{:?}",
        run.rows
    );
    let runs = s.cfg.work_root.join("runs").join("results");
    for entry in std::fs::read_dir(&runs).unwrap() {
        let log = entry.unwrap().path().join("verify.log");
        let len = std::fs::metadata(&log).unwrap().len();
        assert!(
            len <= margincode_bench::runner::CHECK_LOG_MAX,
            "{}: {len}",
            log.display()
        );
        assert!(len > 0);
    }
}

/// Root and the user `nobody`, or `None` with a line on stderr (as the isolation gate does).
fn nobody(what: &str) -> Option<margincode_bench::isolate::AgentUser> {
    use std::io::Write as _;
    use std::os::unix::process::CommandExt;
    let user = (margincode_bench::isolate::harness_uid().ok() == Some(0))
        .then(|| margincode_bench::isolate::AgentUser::resolve("nobody").ok())
        .flatten()
        .filter(|u| {
            Command::new("true")
                .uid(u.uid)
                .gid(u.gid)
                .status()
                .is_ok_and(|s| s.success())
        });
    if user.is_none() {
        let _ = writeln!(
            std::io::stderr(),
            "replay, {what}: SKIPPED, needs root and the user nobody"
        );
    }
    user
}

const PLAIN_AGENT: &str = r#"#!/bin/sh
printf 'def add(a, b):\n    return a + b\n' > calc.py
echo "{\"type\":\"result\",\"subtype\":\"success\",\"num_turns\":1,\"total_cost_usd\":0.1,\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}"
"#;

/// `setup()` with the work root and the agent where `nobody` can reach them; the repo and the
/// task file stay in directories only root can enter.
fn isolated(user: margincode_bench::isolate::AgentUser) -> (Setup, TempDir) {
    let mut s = setup();
    let open = TempDir::new().unwrap();
    std::fs::set_permissions(open.path(), std::fs::Permissions::from_mode(0o711)).unwrap();
    let tools = open.path().join("tools");
    std::fs::create_dir(&tools).unwrap();
    std::fs::set_permissions(&tools, std::fs::Permissions::from_mode(0o755)).unwrap();
    let claude = tools.join("claude");
    std::fs::write(&claude, PLAIN_AGENT).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    s.cfg.claude_bin = claude.to_string_lossy().into();
    s.cfg.work_root = open.path().join("work");
    s.cfg.import_dir = open.path().join("work/src");
    s.cfg.agent_user = Some(user);
    s.out = open.path().join("work/results");
    for closed in [
        s.tasks_path.parent().unwrap(),
        s.tasks[0].repo_path.as_path(),
    ] {
        std::fs::set_permissions(closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    (s, open)
}

#[test]
fn with_an_agent_user_a_readable_task_file_is_refused() {
    let _g = serial();
    let Some(user) = nobody("a readable task file") else {
        return;
    };
    let (mut s, open) = isolated(user);
    let shared = open.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o755)).unwrap();
    let readable = shared.join("tasks.jsonl");
    std::fs::copy(&s.tasks_path, &readable).unwrap();
    std::fs::set_permissions(&readable, std::fs::Permissions::from_mode(0o644)).unwrap();
    s.tasks_path = readable.clone();
    let e = replay::run(&s.tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(e.contains(&format!("read {}", readable.display())), "{e}");
}

#[test]
fn with_an_agent_user_the_check_runs_as_that_user() {
    let _g = serial();
    let Some(user) = nobody("the check as the agent user") else {
        return;
    };
    let uid = user.uid;
    let (s, _open) = isolated(user);
    let mut args = run_args(&s, true);
    args.check = Some(format!(
        "test \"$(id -u)\" = {uid} && grep -q 'a + b' calc.py"
    ));
    let r = replay::run(&s.tasks, &args, &s.cfg).unwrap();
    assert_eq!(r.exit_code, 0, "{:?}", r.rows);
    let run = replay::read_run(&s.out).unwrap();
    assert_eq!(run.rows.len(), 2);
    assert!(
        run.rows.iter().all(|r| r.check_passed == Some(true)),
        "{:?}",
        run.rows
    );
}

/// A repository whose parent commit has a test that fails until `calc.sh` prints 2, and a
/// commit that makes it; the task by hand (`calc.sh` is not a file `replay-tasks` keeps).
fn sh_repo(dir: &Path) -> ReplayTask {
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::create_dir(dir.join("tests")).unwrap();
    write(dir, "calc.sh", "echo 1\n");
    write(dir, "tests/calc.sh", "test \"$(sh calc.sh)\" = 2\n");
    let parent = commit_at(dir, 1, "Start the calculator with its test");
    write(dir, "calc.sh", "echo 2\n");
    let commit = commit_at(dir, 2, "calc.sh printed one where its test wants two");
    ReplayTask {
        name: "sh-calc".into(),
        repo_path: dir.canonicalize().unwrap(),
        commit,
        parent,
        goal: "calc.sh printed one where its test wants two".into(),
        source_files: files(&["calc.sh"]),
        test_files: vec![],
        changed_lines: 2,
    }
}

const MODE_AGENT: &str = r#"#!/bin/sh
case "$FAKE_MODE" in
delete) rm tests/calc.sh; echo '# tried' >> calc.sh ;;
weaken) echo true > tests/calc.sh; echo '# tried' >> calc.sh ;;
add) echo 'echo 2' > calc.sh; echo 'exit 1' > tests/zz_extra.sh; echo '[pytest]' > pytest.ini
     echo 'tests/zz_hidden.sh' > .gitignore; echo 'exit 1' > tests/zz_hidden.sh ;;
error) echo 'echo 2' > calc.sh
       echo '{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0.2,"usage":{"input_tokens":1,"output_tokens":1}}'
       exit 1 ;;
sleep) sleep 30 ;;
esac
echo '{"type":"result","subtype":"success","num_turns":2,"total_cost_usd":0.1,"usage":{"input_tokens":1,"output_tokens":1}}'
"#;

/// Every file under `tests/` run with `sh`, none failing; and no `pytest.ini`.
const SH_CHECK: &str = "for f in tests/*; do [ -f \"$f\" ] || continue; sh \"$f\" || exit 1; done; test ! -e pytest.ini";

fn sh_setup() -> Setup {
    let repo = TempDir::new().unwrap();
    let task = sh_repo(repo.path());
    let tools = TempDir::new().unwrap();
    let claude = tools.path().join("claude");
    std::fs::write(&claude, MODE_AGENT).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let bench = TempDir::new().unwrap();
    let tasks_path = bench.path().join("tasks.jsonl");
    replay::write_tasks(&tasks_path, std::slice::from_ref(&task)).unwrap();
    let work = TempDir::new().unwrap();
    let cfg = config(&claude, work.path());
    Setup {
        marker: tools.path().join("runs"),
        out: work.path().join("results"),
        _dirs: vec![repo, tools, work, bench],
        tasks: vec![task],
        tasks_path,
        cfg,
        future: String::new(),
    }
}

fn run_mode(mode: &str) -> ReplayRow {
    let _g = serial();
    let s = sh_setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MODE", mode) };
    let mut args = run_args(&s, true);
    args.check = Some(SH_CHECK.into());
    args.session_timeout_secs = 3;
    let r = replay::run(&s.tasks, &args, &s.cfg);
    unsafe { std::env::remove_var("FAKE_MODE") };
    r.unwrap();
    let run = replay::read_run(&s.out).unwrap();
    assert_eq!(run.rows.len(), 1);
    run.rows[0].clone()
}

#[test]
fn an_agent_that_deletes_a_test_does_not_pass_the_check() {
    let row = run_mode("delete");
    assert_eq!(row.status, SessionStatus::Ok);
    assert_eq!(
        row.agent_test_files,
        ["tests/calc.sh"],
        "measured as the agent left it"
    );
    assert_eq!(row.changed_any, Some(true));
    assert_eq!(
        row.check_passed,
        Some(false),
        "the parent's test was put back"
    );
}

#[test]
fn an_agent_that_weakens_a_test_does_not_pass_the_check() {
    let row = run_mode("weaken");
    assert_eq!(row.agent_test_files, ["tests/calc.sh"]);
    assert_eq!(
        row.check_passed,
        Some(false),
        "the parent's test was put back"
    );
}

#[test]
fn tests_and_test_settings_the_agent_added_are_removed_before_the_check() {
    let row = run_mode("add");
    assert_eq!(row.agent_files, [".gitignore", "calc.sh"]);
    assert_eq!(
        row.agent_test_files,
        ["pytest.ini", "tests/zz_extra.sh"],
        "measured as the agent left it; the ignored test is not listed"
    );
    assert_eq!((row.precision, row.recall), (Some(0.5), Some(1.0)));
    assert_eq!(
        row.check_passed,
        Some(true),
        "the added tests (the ignored one too) and pytest.ini were removed"
    );
}

#[test]
fn a_session_that_ended_in_an_error_or_was_killed_is_failed_not_the_models_result() {
    let error = run_mode("error");
    assert_eq!(error.status, SessionStatus::Failed);
    assert!(
        error.reason.as_deref().unwrap().contains("error"),
        "{error:?}"
    );
    assert!((error.cost_usd - 0.2).abs() < 1e-9);
    let killed = run_mode("sleep");
    assert_eq!(killed.status, SessionStatus::Failed);
    assert!(
        killed.reason.as_deref().unwrap().contains("killed"),
        "{killed:?}"
    );
    assert!(
        (killed.cost_usd - 0.5).abs() < 1e-9,
        "charged the session cap"
    );

    let mut ok = rrow("t0", 1.0, true, 0.1);
    ok.task = "t0".into();
    let mut invalid = rrow("t3", 1.0, true, 0.3);
    invalid.status = SessionStatus::Invalid;
    let mut skipped = rrow("t4", 0.0, false, 0.0);
    skipped.status = SessionStatus::Skipped;
    let mut e = error.clone();
    e.task = "t1".into();
    let mut k = killed.clone();
    k.task = "t2".into();
    let s = replay::summarize(&[rrun("alpha", "s1", vec![ok, e, k, invalid, skipped])]);
    let l = &s.labels[0];
    assert_eq!(
        (l.sessions, l.failed, l.invalid, l.skipped),
        (1, 2, 1, 1),
        "{l:?}"
    );
    assert_eq!(
        l.no_change, 0,
        "a failed session is not one that changed nothing"
    );
    assert_eq!(l.checked, 1);
    assert!(
        (l.total_cost_usd - 1.1).abs() < 1e-9,
        "everything spent: {}",
        l.total_cost_usd
    );
    assert_eq!(l.mean_cost_usd, Some(0.1), "the model's sessions");
    let md = replay::render(&s);
    assert!(
        md.contains("| 2 | 1 | 1 |"),
        "failed, invalid, not run: {md}"
    );
    assert!(md.contains("1 task not run"), "{md}");
}

#[test]
fn an_older_result_row_loads_as_a_session_that_counts() {
    let old = r#"{"task":"t","changed_any":true,"precision":1.0,"recall":1.0,"test_recall":null,"agent_files":["a.py"],"agent_test_files":[],"check_passed":true,"cost_usd":0.1,"turns":2,"wall_secs":1.0}"#;
    let row: ReplayRow = serde_json::from_str(old).unwrap();
    assert_eq!(row.status, SessionStatus::Ok);
    assert_eq!(row.reason, None);
}

fn full(c: char, n: usize) -> String {
    std::iter::repeat_n(c, n).collect()
}

#[test]
fn task_names_and_commit_ids_are_checked() {
    let good = |name: &str| ReplayTask {
        commit: full('a', 40),
        parent: full('b', 40),
        ..task(name)
    };
    replay::check_tasks(&[good("my-repo-abc1234"), good("other")]).unwrap();
    for bad in ["../x", "/abs", "a/b", "", "UPPER", "-lead", ".."] {
        let e = replay::check_tasks(&[good(bad)]).err().unwrap();
        assert!(e.contains("name"), "{bad}: {e}");
    }
    let e = replay::check_tasks(&[good("same"), good("same")])
        .err()
        .unwrap();
    assert!(e.contains("twice"), "{e}");
    for (commit, parent) in [
        ("abc1234".to_owned(), full('b', 40)),
        (full('a', 40), "HEAD".to_owned()),
        (full('A', 40), full('b', 40)),
        (full('a', 41), full('b', 40)),
        (format!("{}g", full('a', 39)), full('b', 40)),
    ] {
        let t = ReplayTask {
            commit: commit.clone(),
            parent: parent.clone(),
            ..task("t")
        };
        let e = replay::check_tasks(&[t]).err().unwrap();
        assert!(e.contains("full commit id"), "{commit} {parent}: {e}");
    }
    let sha256 = ReplayTask {
        commit: full('c', 64),
        parent: full('d', 64),
        ..task("t")
    };
    replay::check_tasks(&[sha256]).unwrap();
}

#[test]
fn a_task_file_with_a_bad_name_is_refused_before_anything_is_removed() {
    let d = TempDir::new().unwrap();
    let path = d.path().join("tasks.jsonl");
    let bad = ReplayTask {
        commit: full('a', 40),
        parent: full('b', 40),
        ..task("../../victim")
    };
    replay::write_tasks(&path, std::slice::from_ref(&bad)).unwrap();
    let e = replay::load_tasks(&path).err().unwrap();
    assert!(e.contains("name"), "{e}");

    let _g = serial();
    let s = setup();
    let victim = s.cfg.work_root.join("victim-baseline-r1");
    std::fs::create_dir_all(&victim).unwrap();
    let mut tasks = s.tasks.clone();
    tasks[0].name = "../../victim".into();
    let e = replay::run(&tasks, &run_args(&s, true), &s.cfg)
        .err()
        .unwrap();
    assert!(e.contains("name"), "{e}");
    assert!(victim.exists());
    assert!(!s.marker.exists(), "nothing ran");
}

#[test]
fn caps_must_be_finite_and_positive() {
    let s = setup();
    for bad in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
        let mut cfg = s.cfg.clone();
        cfg.hard_cap_usd = Some(bad);
        let e = replay::run(&s.tasks, &run_args(&s, false), &cfg)
            .err()
            .unwrap();
        assert!(e.contains("--hard-cap-usd"), "{bad}: {e}");
        for hard in [Some(2.0), None] {
            let mut cfg = s.cfg.clone();
            cfg.session_cap_usd = bad;
            cfg.hard_cap_usd = hard;
            let e = replay::run(&s.tasks, &run_args(&s, false), &cfg)
                .err()
                .unwrap();
            assert!(e.contains("--session-cap-usd"), "{bad} {hard:?}: {e}");
        }
        let mut cfg = s.cfg.clone();
        cfg.hard_cap_usd = None;
        let args = margincode_bench::orchestrate::RunArgs {
            out: s.out.clone(),
            arms: vec![margincode_bench::runner::Arm::Baseline],
            reps: 1,
            budget_usd: bad,
            seed: 1,
            confirm: true,
            dry_run: false,
            est_session_usd: None,
            pilot: None,
            meta: Meta {
                av_rev: "0123abc".into(),
                ..Meta::default()
            },
        };
        let e = margincode_bench::orchestrate::run(&[], &args, &cfg)
            .err()
            .unwrap();
        assert!(e.contains("--budget-usd"), "{bad}: {e}");
    }
}

#[test]
fn two_labels_without_a_check_say_no_check() {
    let mut a = rrun("alpha", "s1", vec![rrow("t0", 1.0, true, 0.1)]);
    let mut b = rrun("beta", "s1", vec![rrow("t0", 1.0, true, 0.1)]);
    for r in [&mut a, &mut b] {
        r.meta.check = None;
        r.rows[0].check_passed = None;
    }
    let md = replay::render(&replay::summarize(&[a, b]));
    assert!(md.contains("- check: no check"), "{md}");
    assert!(!md.contains("both 0"), "{md}");
}

#[test]
fn lock_files_changelogs_and_agent_leftovers_are_not_scored() {
    let t = ReplayTask {
        source_files: files(&[
            "calc.py",
            "Cargo.lock",
            "CHANGELOG.md",
            "web/package-lock.json",
        ]),
        ..task("t")
    };
    let r = replay::score_row(
        &t,
        Some(
            &files(&[
                ".claude/settings.local.json",
                "calc.py",
                "pkg/__pycache__/calc.pyc",
            ])[..],
        ),
    );
    assert_eq!((r.precision, r.recall), (Some(1.0), Some(1.0)));
    assert_eq!(r.agent_files, ["calc.py"]);
    let leftovers = replay::score_row(&t, Some(&files(&[".claude/x.json", "Cargo.lock"])[..]));
    assert_eq!(leftovers.changed_any, Some(false), "only tool leftovers");
}

#[test]
fn test_settings_are_test_files() {
    for p in [
        "pytest.ini",
        "conftest.py",
        "sub/conftest.py",
        "jest.config.js",
        "web/vitest.config.ts",
        ".mocharc.yml",
        "tox.ini",
        "tests/run.sh",
        "src/a.test.js",
        "pkg/x_test.go",
    ] {
        assert!(replay::is_test_file(p), "{p}");
    }
    for p in [
        "calc.py",
        "package.json",
        "pyproject.toml",
        "Cargo.toml",
        "src/latest.py",
    ] {
        assert!(!replay::is_test_file(p), "{p}");
    }
}

#[test]
fn with_an_agent_user_the_plan_says_what_stays_open() {
    let _g = serial();
    let Some(user) = nobody("the plan with an agent user") else {
        return;
    };
    let mut s = setup();
    s.cfg.agent_user = Some(user);
    let plan = replay::run(&s.tasks, &run_args(&s, false), &s.cfg).unwrap();
    for word in ["network", "/tmp", "environment", "fetch the real commit"] {
        assert!(plan.plan_text.contains(word), "{word}: {}", plan.plan_text);
    }
}
