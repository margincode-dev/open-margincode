use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::common::*;
use margincode_bench::metrics::SessionMetrics;
use margincode_bench::orchestrate::{RunArgs, plan, run};
use margincode_bench::report::{Meta, Row, Status, read_rows, render_report};
use margincode_bench::runner::{Arm, RunConfig};
use margincode_bench::spec::{TaskSpec, load_spec};
use tempfile::TempDir;

fn m(first: Option<u64>, total: u64, cost: f64, dead: u32) -> SessionMetrics {
    SessionMetrics {
        tokens_to_first_edit: first,
        tokens_total: total,
        cost_usd: cost,
        turns: 5,
        tool_calls: 9,
        repeated_dead_ends: dead,
        truncated: false,
        input_tokens: total * 4,
    }
}

fn row(task: &str, arm: &str, rep: u32, success: bool, metrics: SessionMetrics) -> Row {
    let metrics_cost = metrics.cost_usd;
    Row {
        task: task.into(),
        arm: arm.into(),
        rep,
        status: Status::Ok,
        reason: None,
        success,
        cost_usd: metrics.cost_usd,
        wall_secs: 60.0 * rep as f64,
        metrics: Some(metrics),
        memory_tokens: None,
        claude_cost_usd: Some(metrics_cost),
        changed_files: None,
        failure: None,
    }
}

fn fixture_rows() -> Vec<Row> {
    let mut rows = vec![
        row("alpha", "baseline", 1, true, m(Some(9000), 40000, 0.80, 1)),
        row("alpha", "baseline", 2, false, m(None, 52000, 1.10, 2)),
        row(
            "alpha",
            "av_no_packs",
            1,
            true,
            m(Some(7000), 36000, 0.70, 0),
        ),
        row(
            "alpha",
            "av_no_packs",
            2,
            true,
            m(Some(7600), 38000, 0.75, 1),
        ),
        row("alpha", "av", 1, true, m(Some(3000), 25000, 0.50, 0)),
        row("alpha", "av", 2, true, m(Some(3400), 27000, 0.55, 0)),
        row("beta", "baseline", 1, true, m(Some(12000), 61000, 1.20, 0)),
        row(
            "beta",
            "av_no_packs",
            1,
            false,
            m(Some(11000), 60000, 1.15, 0),
        ),
        row("beta", "av", 1, true, m(Some(5000), 41000, 0.90, 0)),
    ];
    rows.push(Row {
        status: Status::Invalid,
        reason: Some("the av hooks never fired".into()),
        ..row("beta", "av", 2, false, m(None, 1000, 0.10, 0))
    });
    rows.push(Row {
        status: Status::SkippedBudget,
        metrics: None,
        cost_usd: 0.0,
        wall_secs: 0.0,
        ..row("beta", "baseline", 2, false, m(None, 0, 0.0, 0))
    });
    rows
}

fn meta() -> Meta {
    Meta {
        date: "2026-10-22 20:00 UTC".into(),
        claude_version: "2.1.308 (Claude Code)".into(),
        av_rev: "abc1234".into(),
        models: vec!["claude-sonnet-5-5".into()],
        seed: 1,
        av_mcp: Some(true),
        hook_args: vec![],
        noise: None,
        noise_seed: None,
        agent_isolation: None,
        memory: None,
        plain_records: None,
        hard_cap_usd: None,
    }
}

#[test]
fn report_names_the_session_start_hook_arguments() {
    let lean = Meta {
        hook_args: vec!["--no-map".into(), "--max-code=3".into()],
        ..meta()
    };
    assert!(
        render_report(&fixture_rows(), &lean).contains(" · hook: --no-map --max-code=3 · "),
        "{}",
        render_report(&fixture_rows(), &lean)
    );
    assert!(!render_report(&fixture_rows(), &meta()).contains("hook:"));
}

#[test]
fn report_says_whether_the_av_arms_had_the_mcp_server() {
    let hooks_only = Meta {
        av_mcp: Some(false),
        ..meta()
    };
    assert!(render_report(&fixture_rows(), &hooks_only).contains("av arms: hooks only"));
    assert!(render_report(&fixture_rows(), &meta()).contains("av arms: hooks + MCP"));
    let older = Meta {
        av_mcp: None,
        ..meta()
    };
    assert!(!render_report(&fixture_rows(), &older).contains("av arms:"));
}

#[test]
fn report_matches_golden_for_fixture_rows() {
    let md = render_report(&fixture_rows(), &meta());
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/report.md");
    if std::env::var_os("AV_BLESS").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &md).unwrap();
    }
    let want = std::fs::read_to_string(&golden).expect("run with AV_BLESS=1 to create the golden");
    assert_eq!(md, want);
}

#[test]
fn median_skips_none_and_prints_none_count() {
    let md = render_report(&fixture_rows(), &meta());
    // baseline: first edits 9000 and 12000 (one session without) -> median 10500, 1 none
    let line = md.lines().find(|l| l.starts_with("| baseline |")).unwrap();
    assert!(line.contains("| 10500 (1) |"), "{line}");
    assert!(md.contains("**No significance claim**"));
    assert!(md.contains("- beta · av · rep 2: the av hooks never fired"));
    assert!(md.contains("## Skipped (budget)\n\n- beta · baseline · rep 2"));
}

#[test]
fn relative_change_is_na_without_a_baseline() {
    let rows: Vec<Row> = fixture_rows()
        .into_iter()
        .filter(|r| r.arm == "av")
        .collect();
    let md = render_report(&rows, &meta());
    assert!(!md.contains("## Attribution"), "{md}");
    let mut rows = fixture_rows();
    for r in rows.iter_mut().filter(|r| r.arm == "baseline") {
        r.success = false;
    }
    let md = render_report(&rows, &meta());
    let line = md
        .lines()
        .find(|l| l.starts_with("| total: av vs baseline"))
        .unwrap();
    assert!(
        line.starts_with("| total: av vs baseline | n/a |"),
        "{line}"
    );
}

#[test]
fn plan_is_rep_major_with_seeded_arm_order() {
    let p = plan(2, &Arm::ALL, 2, 5);
    assert_eq!(p.len(), 12);
    assert!(p[..6].iter().all(|x| x.rep == 1) && p[6..].iter().all(|x| x.rep == 2));
    assert!(p[..3].iter().all(|x| x.task == 0) && p[3..6].iter().all(|x| x.task == 1));
    let mut arms: Vec<&str> = p[..3].iter().map(|x| x.arm.as_str()).collect();
    arms.sort();
    assert_eq!(arms, ["av", "av_no_packs", "baseline"]);
    assert_eq!(plan(2, &Arm::ALL, 2, 5), p, "same seed, same order");
}

const FAKE_CLAUDE: &str = r#"#!/bin/sh
echo run >> "$FAKE_MARKER"
[ -n "$FAKE_RUN_ARGS" ] && echo "$@" >> "$FAKE_RUN_ARGS"
printf 'def add(a, b):\n    return a + b\n' > calc.py
echo "{\"type\":\"system\",\"subtype\":\"init\",\"cwd\":\"$PWD\"}"
[ -n "$FAKE_RUN_NO_RESULT" ] && exit 1
[ -n "$FAKE_RUN_NO_COST" ] && echo '{"type":"result","subtype":"success","num_turns":1,"usage":{"input_tokens":1,"output_tokens":1}}' && exit 0
echo "{\"type\":\"result\",\"subtype\":\"success\",\"num_turns\":1,\"total_cost_usd\":${FAKE_RUN_COST:-0.4},\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}"
"#;

struct Setup {
    _dirs: Vec<TempDir>,
    specs: Vec<TaskSpec>,
    cfg: RunConfig,
    out: PathBuf,
    marker: PathBuf,
}

fn setup() -> Setup {
    // SAFETY: every caller holds SERIAL; a test that panicked must not leave its fake's mode behind.
    unsafe {
        for v in [
            "FAKE_RUN_ARGS",
            "FAKE_RUN_NO_RESULT",
            "FAKE_RUN_COST",
            "FAKE_RUN_NO_COST",
        ] {
            std::env::remove_var(v);
        }
    }
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let specs_dir = TempDir::new().unwrap();
    let p = specs_dir.path().join("calc.toml");
    std::fs::write(&p, spec_toml(repo.path(), &base, &fix)).unwrap();
    let spec = load_spec(&p).unwrap();
    let mut spec2 = spec.clone();
    spec2.name = "calc-again".into();
    let tools = TempDir::new().unwrap();
    let claude = tools.path().join("claude");
    std::fs::write(&claude, FAKE_CLAUDE).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let marker = tools.path().join("runs");
    let work = TempDir::new().unwrap();
    let cfg = RunConfig {
        work_root: work.path().to_path_buf(),
        claude_bin: claude.to_string_lossy().into(),
        grok_bin: "grok".into(),
        vendor: margincode_bench::runner::Vendor::Claude,
        av_bin: "av".into(),
        av_url: None,
        av_token: None,
        import_dir: work.path().join("src"),
        import_mount: "/import".into(),
        allowed_tools: vec!["Read".into()],
        permission_mode: "acceptEdits".into(),
        session_cap_usd: 0.5,
        claude_home: None,
        hook_budget: 800,
        allow_no_semantic: true,
        index_wait_secs: 60,
        av_mcp: true,
        hook_code: None,
        hook_args: vec![],
        jit_hooks: false,
        prices: None,
        keep_work: true,
        agent_user: None,
        av_ws_root: None,
        wrong_reverted: false,
        dreamed: None,
        hard_cap_usd: None,
    };
    let out = work.path().join("results");
    Setup {
        _dirs: vec![repo, specs_dir, tools, work],
        specs: vec![spec, spec2],
        cfg,
        out,
        marker,
    }
}

fn args(s: &Setup, budget: f64, confirm: bool) -> RunArgs {
    RunArgs {
        out: s.out.clone(),
        arms: vec![Arm::Baseline],
        reps: 2,
        budget_usd: budget,
        seed: 1,
        confirm,
        dry_run: false,
        est_session_usd: Some(0.3),
        pilot: None,
        meta: meta(),
    }
}

#[test]
fn budget_cap_skips_remaining_sessions_and_exits_nonzero() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    // 4 sessions at $0.40 each, cap $0.50: 0+.5, .4+.5 fit in $1.00; .8+.5 does not
    let r = run(&s.specs, &args(&s, 1.0, true), &s.cfg).unwrap();
    assert_eq!(r.exit_code, 2);
    let launched = std::fs::read_to_string(&s.marker).unwrap().lines().count();
    assert_eq!(launched, 2);
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rows.iter()
            .filter(|r| r.status == Status::SkippedBudget)
            .count(),
        2
    );
    assert!(
        rows.iter()
            .filter(|r| r.status == Status::Ok)
            .all(|r| r.success)
    );
    let report = std::fs::read_to_string(s.out.join("report.md")).unwrap();
    assert!(report.contains("## Skipped (budget)"), "{report}");

    // a rerun with more budget resumes: only the two skipped sessions launch
    let r = run(&s.specs, &args(&s, 5.0, true), &s.cfg).unwrap();
    assert_eq!(r.exit_code, 0);
    let launched = std::fs::read_to_string(&s.marker).unwrap().lines().count();
    assert_eq!(launched, 4);
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.status == Status::Ok), "{rows:?}");
}

#[test]
fn dry_run_prints_plan_with_session_count_and_estimated_cost_without_running() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    for a in [
        RunArgs {
            dry_run: true,
            ..args(&s, 10.0, true)
        },
        args(&s, 10.0, false),
    ] {
        let r = run(&s.specs, &a, &s.cfg).unwrap();
        assert_eq!(r.exit_code, 3);
        assert!(
            r.plan_text
                .contains("2 tasks × 1 arms × 2 reps = 4 sessions"),
            "{}",
            r.plan_text
        );
        assert!(
            r.plan_text.contains("estimated cost: $1.20"),
            "{}",
            r.plan_text
        );
        assert!(r.plan_text.contains("worst case $2.00"), "{}", r.plan_text);
        assert!(r.plan_text.contains("below 30"), "{}", r.plan_text);
    }
    assert!(!s.marker.exists(), "nothing launched");
    assert!(!s.out.exists());
}

#[test]
fn a_paid_run_does_not_start_without_the_builds_commit() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    // `<commit>` is PILOT.md's placeholder left unsubstituted
    for rev in [
        "unknown", "", "<commit>", " abc1234", "ABC1234", "abc123", "test",
    ] {
        let a = RunArgs {
            meta: Meta {
                av_rev: rev.into(),
                ..meta()
            },
            ..args(&s, 10.0, true)
        };
        let err = run(&s.specs, &a, &s.cfg).err().expect("refused");
        assert!(err.contains("--av-rev"), "{err}");
        assert!(
            err.contains(&format!("{rev:?}")),
            "names what it got: {err}"
        );
        assert!(err.contains("7 to 40"), "{err}");
        let plan = RunArgs {
            confirm: false,
            ..a
        };
        assert_eq!(run(&s.specs, &plan, &s.cfg).unwrap().exit_code, 3);
    }
    assert!(!s.marker.exists(), "nothing launched");
    assert!(!s.out.exists());
}

#[test]
fn a_builds_commit_is_7_to_40_lowercase_hex() {
    let known = |rev: &str| {
        Meta {
            av_rev: rev.into(),
            ..meta()
        }
        .rev_known()
    };
    assert!(known("e0504ce"));
    assert!(known("0123456789abcdef0123456789abcdef01234567"));
    for rev in [
        "<commit>",
        "unknown",
        "",
        "e0504c",
        "0123456789abcdef0123456789abcdef012345678",
        "E0504CE",
        "e0504cg",
        "test",
    ] {
        assert!(!known(rev), "{rev:?}");
    }
}

#[test]
fn av_arms_check_the_daemon_before_the_first_session() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    s.cfg.av_url = Some("http://127.0.0.1:9".into());
    let a = RunArgs {
        arms: vec![Arm::Baseline, Arm::Av],
        ..args(&s, 10.0, true)
    };
    let err = run(&s.specs, &a, &s.cfg).err().unwrap();
    assert!(err.contains("not up"), "{err}");
    assert!(!s.marker.exists(), "not even the baseline sessions ran");
}

#[test]
fn a_relay_report_with_a_cold_arm_compares_every_channel_with_it() {
    let rows = vec![
        row("relay-a", "cold", 1, false, m(Some(9000), 40000, 0.02, 1)),
        row(
            "relay-a",
            "baseline",
            1,
            true,
            m(Some(9000), 40000, 0.02, 1),
        ),
        row("relay-a", "notes", 1, true, m(Some(8000), 38000, 0.02, 1)),
        row("relay-a", "av", 1, true, m(Some(7000), 36000, 0.02, 0)),
    ];
    let md = render_report(&rows, &meta());
    assert!(md.contains("| cold | 0/1 |"), "{md}");
    for label in [
        "relay: baseline vs cold",
        "relay: notes vs cold",
        "relay: av vs cold",
    ] {
        assert!(md.contains(&format!("| {label} |")), "{label}: {md}");
    }
    assert!(md.contains("`cold`"), "explains the cold arm: {md}");
    let cold = md.find("| cold |").unwrap();
    assert!(cold < md.find("| baseline |").unwrap(), "cold first: {md}");
}

#[test]
fn a_relay_report_compares_av_with_notes_and_says_how_the_notes_arrived() {
    let rows = vec![
        row(
            "relay-a",
            "baseline",
            1,
            false,
            m(Some(9000), 40000, 0.02, 1),
        ),
        row("relay-a", "notes", 1, true, m(Some(8000), 38000, 0.02, 1)),
        row("relay-a", "av", 1, true, m(Some(7000), 36000, 0.02, 0)),
    ];
    let md = render_report(&rows, &meta());
    assert!(md.contains("| notes | 1/1 |"), "{md}");
    assert!(md.contains("| relay: av vs notes |"), "{md}");
    assert!(md.contains("| relay: notes vs baseline |"), "{md}");
    assert!(md.contains("NOTES.md"), "explains the channels: {md}");
    assert!(
        !md.contains("single-commit tree"),
        "the E3 note does not apply: {md}"
    );
}

fn noisy_rows() -> Vec<Row> {
    let mut rows = vec![];
    for rep in 1..=3 {
        rows.push(Row {
            memory_tokens: Some(30000),
            ..row(
                "relay-a",
                "notes",
                rep,
                rep != 2,
                m(Some(9000), 40000, 0.02, 0),
            )
        });
        rows.push(Row {
            memory_tokens: Some(700),
            ..row("relay-a", "av", rep, true, m(Some(7000), 30000, 0.01, 0))
        });
    }
    rows
}

#[test]
fn a_noise_run_names_its_level_and_reports_memory_size_per_arm() {
    let at_200 = Meta {
        noise: Some(200),
        ..meta()
    };
    let md = render_report(&noisy_rows(), &at_200);
    assert!(md.contains(" · noise 200 · "), "{md}");
    assert!(md.contains("## Memory at scale (noise 200)"), "{md}");
    let notes = md
        .lines()
        .find(|l| l.starts_with("| notes | 3 | 2/3 |"))
        .unwrap_or_else(|| panic!("{md}"));
    // input tokens are 4 × tokens_total in the fixture; memory is NOTES.md's size
    assert!(notes.contains("| 160000 | 30000 |"), "{notes}");
    let av = md
        .lines()
        .find(|l| l.starts_with("| av | 3 | 3/3 |"))
        .unwrap();
    assert!(av.contains("| 120000 | 700 |"), "{av}");

    let plain = render_report(&noisy_rows(), &meta());
    assert!(
        !plain.contains(" · noise ") && !plain.contains("Memory at scale"),
        "{plain}"
    );
}

#[test]
fn a_run_refuses_to_resume_into_results_of_another_noise_level() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    let mut a = args(&s, 5.0, true);
    a.meta.noise = Some(50);
    run(&s.specs, &a, &s.cfg).unwrap();
    a.meta.noise = Some(200);
    let err = run(&s.specs, &a, &s.cfg).err().unwrap();
    assert!(err.contains("noise"), "{err}");
    a.meta.noise = None;
    assert!(run(&s.specs, &a, &s.cfg).is_err(), "nor without noise");
    a.meta.noise = Some(50);
    run(&s.specs, &a, &s.cfg).expect("the same level resumes");
}

#[test]
fn report_says_whether_the_agent_was_isolated() {
    let isolated = Meta {
        agent_isolation: Some("nobody".into()),
        ..meta()
    };
    assert!(
        render_report(&fixture_rows(), &isolated).contains(" · agent isolation: user nobody · ")
    );
    let not = Meta {
        agent_isolation: Some("none".into()),
        ..meta()
    };
    assert!(render_report(&fixture_rows(), &not).contains(" · agent isolation: none · "));
    assert!(!render_report(&fixture_rows(), &meta()).contains("agent isolation"));
    let old: Meta = serde_json::from_str(
        r#"{"date":"d","claude_version":"c","av_rev":"r","models":[],"seed":1}"#,
    )
    .unwrap();
    assert_eq!(
        (old.agent_isolation.as_deref(), old.isolation()),
        (None, "none")
    );
}

/// Plan 16: rows do not say which store the av arms started from, so `meta.json` does
/// (`raw`, `wrong-reverted`, `dreamed sha256:…`), the report prints it when it is not `raw`, and
/// a results directory holds one.
#[test]
fn a_run_writes_its_memory_and_refuses_to_resume_into_results_of_another() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    let a = args(&s, 5.0, true);
    run(&s.specs, &a, &s.cfg).unwrap();
    let meta_path = s.out.join("meta.json");
    let written: Meta = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(written.memory.as_deref(), Some("raw"));
    let report = std::fs::read_to_string(s.out.join("report.md")).unwrap();
    assert!(!report.contains("memory:"), "{report}");

    let reverted = RunConfig {
        wrong_reverted: true,
        ..s.cfg.clone()
    };
    let err = run(&s.specs, &a, &reverted).err().unwrap();
    assert!(
        err.contains("started from `raw`") && err.contains("this run's from `wrong-reverted`"),
        "{err}"
    );

    let old = Meta {
        memory: None,
        ..written.clone()
    };
    std::fs::write(&meta_path, serde_json::to_vec(&old).unwrap()).unwrap();
    run(&s.specs, &a, &s.cfg).expect("resumes");

    let dreamed = Meta {
        memory: Some("wrong-reverted, dreamed sha256:00ff".into()),
        ..written
    };
    let text = margincode_bench::report::render_report(&[], &dreamed);
    assert!(
        text.contains(" · memory: wrong-reverted, dreamed sha256:00ff · "),
        "{text}"
    );
}

/// Rows do not say whether the daemon served plain records (`AV_PLAIN_RECORDS`), so `meta.json`
/// does, from the daemon, and a results directory holds one setting; older results read as off.
#[test]
fn a_results_directory_of_plain_records_is_not_resumed_by_a_run_without_them() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    let a = args(&s, 5.0, true);
    run(&s.specs, &a, &s.cfg).unwrap();
    let meta_path = s.out.join("meta.json");
    let written: Meta = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(written.plain_records, None, "no av arm, no daemon asked");
    assert!(!written.plain());

    let plain = Meta {
        plain_records: Some(true),
        ..written.clone()
    };
    std::fs::write(&meta_path, serde_json::to_vec(&plain).unwrap()).unwrap();
    let err = run(&s.specs, &a, &s.cfg).err().unwrap();
    assert!(err.contains("plain records"), "{err}");
    let text = margincode_bench::report::render_report(&[], &plain);
    assert!(text.contains(" · plain records · "), "{text}");
    let text = margincode_bench::report::render_report(&[], &written);
    assert!(!text.contains("plain records"), "{text}");

    let off = Meta {
        plain_records: Some(false),
        ..written
    };
    std::fs::write(&meta_path, serde_json::to_vec(&off).unwrap()).unwrap();
    run(&s.specs, &a, &s.cfg).expect("off and absent are the same setting");
}

#[test]
fn a_run_writes_its_isolation_and_refuses_to_resume_into_results_of_another() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    let a = args(&s, 5.0, true);
    run(&s.specs, &a, &s.cfg).unwrap();
    let meta_path = s.out.join("meta.json");
    let written: Meta = serde_json::from_slice(&std::fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(written.agent_isolation.as_deref(), Some("none"));
    assert!(
        std::fs::read_to_string(s.out.join("report.md"))
            .unwrap()
            .contains(" · agent isolation: none · ")
    );

    let isolated = Meta {
        agent_isolation: Some("nobody".into()),
        ..written.clone()
    };
    std::fs::write(&meta_path, serde_json::to_vec(&isolated).unwrap()).unwrap();
    let err = run(&s.specs, &a, &s.cfg).err().unwrap();
    assert!(
        err.contains("agent isolation `nobody`") && err.contains("this run is `none`"),
        "{err}"
    );

    let old = Meta {
        agent_isolation: None,
        memory: None,
        ..written
    };
    std::fs::write(&meta_path, serde_json::to_vec(&old).unwrap()).unwrap();
    run(&s.specs, &a, &s.cfg).expect("resumes");
}

fn priced(s: &Setup, hard_cap: Option<f64>) -> RunConfig {
    RunConfig {
        // two tokens a session: the estimate is all but nothing
        prices: Some(margincode_bench::metrics::Prices::parse("0.1,0.125,0.01,0.5").unwrap()),
        hard_cap_usd: hard_cap,
        ..s.cfg.clone()
    }
}

fn launched(s: &Setup) -> usize {
    std::fs::read_to_string(&s.marker)
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

fn hard_capped(rows: &[Row]) -> usize {
    rows.iter()
        .filter(|r| {
            r.status == Status::SkippedBudget
                && r.reason
                    .as_deref()
                    .is_some_and(|w| w.starts_with("hard cap"))
        })
        .count()
}

#[test]
fn the_hard_cap_counts_claudes_reported_cost_when_above_the_estimate_and_resumes_without_launching()
{
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    // Claude Code reports $0.40 a session, the estimate is ~$0: worst case .4 + .5 fits in $1.00,
    // .8 + .5 does not; the soft budget alone (estimates) would have launched all four
    let cfg = priced(&s, Some(1.0));
    let r = run(&s.specs, &args(&s, 1.0, true), &cfg).unwrap();
    assert_eq!(r.exit_code, 2);
    assert_eq!(launched(&s), 2);
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(hard_capped(&rows), 2, "{rows:?}");
    let ran: Vec<&Row> = rows.iter().filter(|r| r.status == Status::Ok).collect();
    assert!(ran.iter().all(|r| r.cost_usd < 0.01), "{ran:?}");
    assert!(
        ran.iter().all(|r| r.claude_cost_usd == Some(0.4)),
        "{ran:?}"
    );
    let stop = r.hard_cap_stop.expect("the hard cap stopped it");
    assert_eq!(stop.not_started, 2);
    assert!((stop.worst_case_usd - 0.8).abs() < 1e-9, "{stop:?}");
    let line = stop.line();
    assert!(
        line.contains("hard cap of $1.00 stopped the run")
            && line.contains("2 sessions not started")
            && line.contains("$0.80"),
        "{line}"
    );
    let report = std::fs::read_to_string(s.out.join("report.md")).unwrap();
    assert!(report.contains("rep 2: hard cap"), "{report}");
    let meta: Meta =
        serde_json::from_slice(&std::fs::read(s.out.join("meta.json")).unwrap()).unwrap();
    assert_eq!(meta.hard_cap_usd, Some(1.0));

    // resumed with the same cap: the kept rows rebuild the worst case, nothing more launches
    let r = run(&s.specs, &args(&s, 1.0, true), &cfg).unwrap();
    assert_eq!(r.exit_code, 2);
    assert_eq!(launched(&s), 2);
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert_eq!((rows.len(), hard_capped(&rows)), (4, 2), "{rows:?}");
}

#[test]
fn a_session_without_a_result_counts_as_the_session_cap_toward_the_hard_cap() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_RUN_NO_RESULT", "1");
    }
    // each session counts as its $0.50 cap: .5 + .5 fits in $1.20, 1.0 + .5 does not
    let r = run(&s.specs, &args(&s, 1.2, true), &priced(&s, Some(1.2))).unwrap();
    unsafe { std::env::remove_var("FAKE_RUN_NO_RESULT") };
    assert_eq!(r.exit_code, 2);
    assert_eq!(launched(&s), 2);
    let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
    assert!(
        rows.iter()
            .filter(|r| r.status != Status::SkippedBudget)
            .all(|r| r.claude_cost_usd.is_none()),
        "{rows:?}"
    );
    assert_eq!(hard_capped(&rows), 2);
    assert!((r.hard_cap_stop.unwrap().worst_case_usd - 1.0).abs() < 1e-9);
}

#[test]
fn a_result_without_a_usable_cost_counts_as_the_session_cap_toward_the_hard_cap() {
    let _g = serial();
    // (the fake's cost field, what the row keeps)
    let cases: [(Option<&str>, Option<f64>); 4] = [
        (None, None),
        (Some(r#""0.4""#), None),
        (Some("0"), Some(0.0)),
        (Some("-0.3"), Some(-0.3)),
    ];
    for (cost, kept) in cases {
        let s = setup();
        // SAFETY: SERIAL is held.
        unsafe {
            std::env::set_var("FAKE_MARKER", &s.marker);
            match cost {
                None => std::env::set_var("FAKE_RUN_NO_COST", "1"),
                Some(c) => std::env::set_var("FAKE_RUN_COST", c),
            }
        }
        // each session counts as its $0.50 cap, not the ~$0 estimate: .5 + .5 fits in $1.20,
        // 1.0 + .5 does not
        let cfg = priced(&s, Some(1.2));
        let r = run(&s.specs, &args(&s, 1.2, true), &cfg).unwrap();
        assert_eq!(launched(&s), 2, "{cost:?}");
        let rows = read_rows(&s.out.join("rows.jsonl")).unwrap();
        assert!(
            rows.iter()
                .filter(|r| r.status != Status::SkippedBudget)
                .all(|r| r.claude_cost_usd == kept),
            "{cost:?}: {rows:?}"
        );
        assert_eq!(hard_capped(&rows), 2, "{cost:?}");
        let stop = r.hard_cap_stop.expect("the hard cap stopped it");
        assert!(
            (stop.worst_case_usd - 1.0).abs() < 1e-9,
            "{cost:?}: {stop:?}"
        );

        // resumed: the kept rows count the same, nothing more launches
        let r = run(&s.specs, &args(&s, 1.2, true), &cfg).unwrap();
        assert_eq!(launched(&s), 2, "{cost:?}");
        assert!((r.hard_cap_stop.unwrap().worst_case_usd - 1.0).abs() < 1e-9);
        unsafe {
            std::env::remove_var("FAKE_RUN_NO_COST");
            std::env::remove_var("FAKE_RUN_COST");
        }
    }
}

#[test]
fn the_hard_cap_counts_the_estimate_when_above_claudes_reported_cost() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    std::fs::create_dir_all(&s.out).unwrap();
    // a kept row estimated at $0.30 that Claude Code reported at $0.10: it counts $0.30
    let kept = r#"{"task":"calc-add","arm":"baseline","rep":1,"status":"ok","success":true,"wall_secs":1.0,"cost_usd":0.3,"claude_cost_usd":0.1}"#;
    std::fs::write(s.out.join("rows.jsonl"), format!("{kept}\n")).unwrap();
    // .3 + .5 fits in $1.00; then .7 + .5 does not (.1 would have let a second one in)
    let r = run(&s.specs, &args(&s, 1.0, true), &priced(&s, Some(1.0))).unwrap();
    assert_eq!(launched(&s), 1);
    let stop = r.hard_cap_stop.unwrap();
    assert!((stop.worst_case_usd - 0.7).abs() < 1e-9, "{stop:?}");
}

#[test]
fn a_row_from_before_claudes_cost_was_kept_counts_as_at_least_the_session_cap() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    std::fs::create_dir_all(&s.out).unwrap();
    // an older harness's row: an estimate of $0.01 and no `claude_cost_usd`
    let old = r#"{"task":"calc-add","arm":"baseline","rep":1,"status":"ok","success":true,"wall_secs":1.0,"cost_usd":0.01}"#;
    std::fs::write(s.out.join("rows.jsonl"), format!("{old}\n")).unwrap();
    // .5 (the old row) + .5 fits in $1.00; then .9 + .5 does not: one of the three launches
    let r = run(&s.specs, &args(&s, 1.0, true), &priced(&s, Some(1.0))).unwrap();
    assert_eq!(r.exit_code, 2);
    assert_eq!(launched(&s), 1);
    let stop = r.hard_cap_stop.unwrap();
    assert_eq!(stop.not_started, 2);
    assert!((stop.worst_case_usd - 0.9).abs() < 1e-9, "{stop:?}");
}

#[test]
fn the_hard_cap_gives_claude_its_session_cap_with_prices_and_shows_in_the_plan() {
    let _g = serial();
    let s = setup();
    let argv = s.marker.with_extension("args");
    // SAFETY: SERIAL is held.
    unsafe {
        std::env::set_var("FAKE_MARKER", &s.marker);
        std::env::set_var("FAKE_RUN_ARGS", &argv);
    }
    let a = RunArgs {
        reps: 1,
        ..args(&s, 5.0, true)
    };
    run(&s.specs, &a, &priced(&s, Some(5.0))).unwrap();
    let with = std::fs::read_to_string(&argv).unwrap();
    assert_eq!(with.matches("--max-budget-usd 0.50").count(), 2, "{with}");

    // without the flag, a priced run is as before: no Claude Code budget, nothing in the plan
    std::fs::remove_dir_all(&s.out).unwrap();
    std::fs::remove_file(&argv).unwrap();
    let r = run(&s.specs, &a, &priced(&s, None)).unwrap();
    unsafe { std::env::remove_var("FAKE_RUN_ARGS") };
    assert_eq!(r.exit_code, 0);
    assert!(r.hard_cap_stop.is_none());
    let without = std::fs::read_to_string(&argv).unwrap();
    assert!(!without.contains("--max-budget-usd"), "{without}");
    assert!(!r.plan_text.contains("hard cap"), "{}", r.plan_text);
    let meta = std::fs::read_to_string(s.out.join("meta.json")).unwrap();
    assert!(!meta.contains("hard_cap"), "{meta}");

    let plan = run(
        &s.specs,
        &RunArgs {
            confirm: false,
            ..args(&s, 1.0, false)
        },
        &priced(&s, Some(2.0)),
    )
    .unwrap();
    assert_eq!(plan.exit_code, 3);
    assert!(
        plan.plan_text.contains("hard cap: $2.00"),
        "{}",
        plan.plan_text
    );
}

#[test]
fn the_hard_cap_refuses_a_larger_session_cap_or_budget_at_start_up() {
    let _g = serial();
    let s = setup();
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_MARKER", &s.marker) };
    for confirm in [true, false] {
        // the session cap is $0.50
        let err = run(&s.specs, &args(&s, 0.4, confirm), &priced(&s, Some(0.4)))
            .err()
            .expect("refused");
        assert!(
            err.contains("--session-cap-usd") && err.contains("--hard-cap-usd"),
            "{err}"
        );
        let err = run(&s.specs, &args(&s, 2.5, confirm), &priced(&s, Some(2.0)))
            .err()
            .expect("refused");
        assert!(
            err.contains("--budget-usd") && err.contains("--hard-cap-usd"),
            "{err}"
        );
        let err = run(&s.specs, &args(&s, 1.0, confirm), &priced(&s, Some(0.0)))
            .err()
            .expect("refused");
        assert!(err.contains("--hard-cap-usd"), "{err}");
        let grok = RunConfig {
            vendor: margincode_bench::runner::Vendor::Grok,
            ..priced(&s, Some(2.0))
        };
        let err = run(&s.specs, &args(&s, 1.0, confirm), &grok)
            .err()
            .expect("refused");
        assert!(
            err.contains("--hard-cap-usd") && err.contains("grok"),
            "{err}"
        );
    }
    // equal is allowed
    let r = run(&s.specs, &args(&s, 0.5, false), &priced(&s, Some(0.5))).unwrap();
    assert_eq!(r.exit_code, 3);
    assert_eq!(launched(&s), 0);
    assert!(!s.out.exists());
}
