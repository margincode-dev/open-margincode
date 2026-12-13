use crate::common::*;
use margincode_bench::spec::{check_spec, check_warnings, load_spec};
use std::path::Path;
use tempfile::TempDir;

fn write_spec(dir: &TempDir, text: &str) -> std::path::PathBuf {
    let p = dir.path().join("task.toml");
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn load_spec_parses_all_fields() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let s = load_spec(&write_spec(&d, &spec_toml(repo.path(), &base, &fix))).unwrap();
    assert_eq!(s.name, "calc-add");
    assert_eq!(s.repo_path, repo.path());
    assert_eq!(s.base_rev, base);
    assert_eq!(s.fix_rev.as_deref(), Some(fix.as_str()));
    assert_eq!(s.relevant_files, ["calc.py"]);
    assert_eq!(s.created_files, ["test_calc.py"]);
    assert_eq!(s.hidden_tests, ["test_calc.py"]);
    assert_eq!(s.verify_timeout_secs, 20);
    assert_eq!(s.max_turns, 12);
    assert_eq!(s.model, "claude-sonnet-5-5");
    assert_eq!(s.dead_ends.len(), 1);
    assert_eq!(s.dead_ends[0].file_glob, "calc.py");
    assert_eq!(s.session_timeout_secs, 1800, "default");
}

#[test]
fn check_spec_ok_for_valid_task() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let s = load_spec(&write_spec(&d, &spec_toml(repo.path(), &base, &fix))).unwrap();
    check_spec(&s).unwrap();
}

#[test]
fn check_rejects_missing_repo_naming_the_task() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix)
        .replace(&repo.path().display().to_string(), "/nonexistent/repo");
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(
        err.contains("calc-add") && err.contains("/nonexistent/repo"),
        "{err}"
    );
}

#[test]
fn check_rejects_unknown_rev() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(&base, "deadbeefdeadbeef");
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("deadbeefdeadbeef"), "{err}");
}

#[test]
fn check_rejects_relevant_file_absent_at_rev() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(
        r#"relevant_files = ["calc.py"]"#,
        r#"relevant_files = ["nope.py"]"#,
    );
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("nope.py"), "{err}");
}

#[test]
fn check_accepts_created_file_absent_at_rev_and_rejects_it_if_present() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let ok = load_spec(&write_spec(&d, &spec_toml(repo.path(), &base, &fix))).unwrap();
    check_spec(&ok).unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(
        r#"created_files = ["test_calc.py"]"#,
        r#"created_files = ["README.md"]"#,
    );
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("README.md"), "{err}");
}

#[test]
fn check_rejects_hidden_test_absent_at_fix_rev() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(
        r#"hidden_tests = ["test_calc.py"]"#,
        r#"hidden_tests = ["test_other.py"]"#,
    );
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("test_other.py"), "{err}");
}

#[test]
fn check_rejects_invalid_regex() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace("'return b - a'", "'return (b'");
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("pattern"), "{err}");
}

#[test]
fn check_rejects_rev_starting_with_dash() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(&base, "--output=/tmp/x");
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    let err = check_spec(&s).unwrap_err();
    assert!(err.contains("--output=/tmp/x"), "{err}");
}

#[test]
fn unsafe_task_names_and_unknown_fields_are_rejected() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text =
        spec_toml(repo.path(), &base, &fix).replace(r#"name = "calc-add""#, r#"name = "../x""#);
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    assert!(check_spec(&s).unwrap_err().contains("name"));
    let text = format!(
        "{}\nverfy_cmd = \"typo\"\n",
        spec_toml(repo.path(), &base, &fix)
    );
    assert!(
        load_spec(&write_spec(&d, &text))
            .unwrap_err()
            .contains("verfy_cmd")
    );
}

#[test]
fn repo_root_override_replaces_the_parent_directory() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(
        &repo.path().display().to_string(),
        "~/projects/somewhere/calc",
    );
    let p = write_spec(&d, &text);
    let s = margincode_bench::spec::load_spec_with_root(&p, Some(repo.path().parent().unwrap()))
        .unwrap();
    assert_eq!(s.repo_path, repo.path().parent().unwrap().join("calc"));
    let home = std::env::var("HOME").unwrap();
    let s = load_spec(&p).unwrap();
    assert_eq!(
        s.repo_path,
        std::path::Path::new(&home).join("projects/somewhere/calc")
    );
}

#[test]
fn local_tests_resolve_next_to_the_spec_and_must_exist() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    std::fs::create_dir_all(d.path().join("files")).unwrap();
    std::fs::write(d.path().join("files/t.py"), "assert True\n").unwrap();
    // a table array placed before [[dead_end]], so the dead end's keys stay its own
    let text = spec_toml(repo.path(), &base, &fix).replacen(
        "[[dead_end]]",
        "[[local_tests]]\npath = \"tests/test_bench.py\"\nsource = \"files/t.py\"\n\n[[dead_end]]",
        1,
    );
    let s = load_spec(&write_spec(&d, &text)).unwrap();
    assert_eq!(s.local_tests.len(), 1);
    assert_eq!(s.dead_ends.len(), 1);
    check_spec(&s).unwrap();
    std::fs::remove_file(d.path().join("files/t.py")).unwrap();
    assert!(check_spec(&s).unwrap_err().contains("files/t.py"));
}

fn with_path_prepend(toml: &str, dirs: &str) -> String {
    toml.replace(
        "setup_cmd = \"\"\n",
        &format!("setup_cmd = \"\"\npath_prepend = {dirs}\n"),
    )
}

#[test]
fn path_prepend_defaults_to_empty_and_tilde_is_expanded() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let toml = spec_toml(repo.path(), &base, &fix);
    assert!(
        load_spec(&write_spec(&d, &toml))
            .unwrap()
            .path_prepend
            .is_empty()
    );
    let toml = with_path_prepend(&toml, r#"["~/x", "/abs/y"]"#);
    let s = load_spec(&write_spec(&d, &toml)).unwrap();
    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    assert_eq!(s.path_prepend, [home.join("x"), "/abs/y".into()]);
}

#[test]
fn check_warns_about_a_missing_path_prepend_dir_but_does_not_fail() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let tasks = TempDir::new().unwrap();
    let present = TempDir::new().unwrap();
    let missing = tasks.path().join("no-such-venv/bin");
    let dirs = format!(
        "[{:?}, {:?}]",
        present.path().display().to_string(),
        missing.display().to_string()
    );
    let toml = with_path_prepend(&spec_toml(repo.path(), &base, &fix), &dirs);
    let spec = load_spec(&write_spec(&tasks, &toml)).unwrap();
    assert!(check_spec(&spec).is_ok());
    let w = check_warnings(&spec);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].contains("path_prepend") && w[0].contains(&missing.display().to_string()),
        "{w:?}"
    );

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_margincode-bench"))
        .arg("check")
        .arg(tasks.path())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("calc-add: ok"), "{text}");
    assert!(
        text.contains("path_prepend") && text.contains(&missing.display().to_string()),
        "{text}"
    );
}

#[test]
fn e4_scale_pool_has_ten_signal_notes_and_hundreds_of_noise() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tasks-relay-scale");
    let s = load_spec(&root.join("quote-split.toml")).unwrap();
    assert_eq!(s.relay_notes.len(), 300, "10 signal + 290 noise");
    let signal: Vec<_> = s.relay_notes.iter().filter(|n| !n.noise).collect();
    let noise: Vec<_> = s.relay_notes.iter().filter(|n| n.noise).collect();
    assert_eq!(signal.len(), 10);
    assert_eq!(noise.len(), 290);
    assert!(
        signal.iter().any(|n| n.pair == "quote-split"),
        "this task's lesson is in the pool"
    );
    assert!(
        noise.iter().all(|n| n.pair.starts_with("noise-")),
        "noise pairs are reserved names"
    );
    assert!(
        signal.iter().all(|n| n.summary.chars().count() <= 200)
            && noise.iter().all(|n| n.summary.chars().count() <= 200)
    );
}

#[test]
fn the_wrong_lesson_pool_swaps_the_five_dead_end_lessons_and_nothing_else() {
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench");
    let right = load_spec(&bench.join("tasks-relay/quote-split.toml")).unwrap();
    let pairs = [
        "quote-split",
        "store-count",
        "line-taxes",
        "coupon-remove",
        "money-plain",
    ];
    for pair in pairs {
        let wrong = load_spec(&bench.join(format!("tasks-relay-wrong/{pair}.toml"))).unwrap();
        let task = load_spec(&bench.join(format!("tasks-relay/{pair}.toml"))).unwrap();
        // the task is the relay task: only the pool differs
        assert_eq!(wrong.goal, task.goal, "{pair}");
        assert_eq!(wrong.relevant_files, task.relevant_files, "{pair}");
        assert_eq!(wrong.verify_cmd, task.verify_cmd, "{pair}");
        assert_eq!(wrong.relay_pair.as_deref(), Some(pair));
        assert_eq!(wrong.relay_notes.len(), right.relay_notes.len());
        for (w, r) in wrong.relay_notes.iter().zip(&right.relay_notes) {
            // same place in the pool, same anchor: delivery is held constant
            assert_eq!((&w.pair, &w.path, &w.symbol), (&r.pair, &r.path, &r.symbol));
            if pairs.contains(&w.pair.as_str()) {
                assert_eq!(r.kind, "attempt", "{}: a dead-end lesson", r.pair);
                assert_eq!(w.kind, "decision", "{}: stated as a decision", w.pair);
                assert_ne!(w.summary, r.summary, "{}", w.pair);
                assert!(w.no_commit && !w.noise, "{}: memory channel only", w.pair);
                assert!(w.summary.chars().count() <= 200, "{}", w.pair);
            } else {
                assert_eq!(
                    (&w.kind, &w.summary, &w.body),
                    (&r.kind, &r.summary, &r.body)
                );
                assert!(!w.no_commit && !w.noise, "{}: unchanged", w.pair);
            }
        }
    }
    assert!(right.relay_notes.iter().all(|n| !n.no_commit));
}

fn with_relay_rev(toml: &str, rev: &str) -> String {
    toml.replace(
        "setup_cmd = \"\"\n",
        &format!("setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\nrelay_rev = \"{rev}\"\n"),
    )
}

const ONE_NOTE: &str = "[[note]]\npair = \"calc-add\"\nkind = \"decision\"\npath = \"calc.py\"\nsymbol = \"add\"\nsummary = \"add subtracts on purpose.\"\n";

#[test]
fn relay_rev_names_the_revision_the_pool_is_recorded_at() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join("notes.toml"), ONE_NOTE).unwrap();
    let s = load_spec(&write_spec(
        &d,
        &with_relay_rev(&spec_toml(repo.path(), &base, &fix), &base),
    ))
    .unwrap();
    assert_eq!(s.relay_rev.as_deref(), Some(base.as_str()));
    check_spec(&s).unwrap();
    let plain = load_spec(&write_spec(&d, &spec_toml(repo.path(), &base, &fix))).unwrap();
    assert_eq!(plain.relay_rev, None, "default: recorded at base_rev");
}

#[test]
fn check_rejects_a_relay_rev_that_does_not_resolve() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    std::fs::write(d.path().join("notes.toml"), ONE_NOTE).unwrap();
    let text = with_relay_rev(&spec_toml(repo.path(), &base, &fix), "no-such-branch");
    let err = check_spec(&load_spec(&write_spec(&d, &text)).unwrap()).unwrap_err();
    assert!(
        err.contains("relay_rev") && err.contains("no-such-branch"),
        "{err}"
    );
}

#[test]
fn check_rejects_a_relay_rev_without_a_pool() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    let text = spec_toml(repo.path(), &base, &fix).replace(
        "setup_cmd = \"\"\n",
        &format!("setup_cmd = \"\"\nrelay_rev = \"{base}\"\n"),
    );
    let err = check_spec(&load_spec(&write_spec(&d, &text)).unwrap()).unwrap_err();
    assert!(
        err.contains("relay_rev") && err.contains("relay_pool"),
        "{err}"
    );
}

#[test]
fn load_rejects_a_pool_note_with_a_symbol_but_no_path() {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let d = TempDir::new().unwrap();
    std::fs::write(
        d.path().join("notes.toml"),
        ONE_NOTE.replace("path = \"calc.py\"\n", ""),
    )
    .unwrap();
    let text = with_relay_rev(&spec_toml(repo.path(), &base, &fix), &base);
    let err = load_spec(&write_spec(&d, &text)).unwrap_err();
    assert!(
        err.contains("calc-add") && err.contains("symbol") && err.contains("path"),
        "{err}"
    );
}
