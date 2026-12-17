//! `av check-rules`: local only. Every command here names a daemon address where nothing
//! listens, so a run that tried to reach one would fail.

use super::*;

const NO_DAEMON: &str = "http://127.0.0.1:9";

fn checkout(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let p = dir.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn stale() -> TempDir {
    checkout(&[
        ("src/lib.rs", ""),
        ("package.json", r#"{"scripts": {"build": "tsc"}}"#),
        (
            "AGENTS.md",
            "# Layout\n\nThe store is `src/store.rs`.\nBuild with `npm run build`, lint with `npm run lint`.\n",
        ),
        ("CLAUDE.md", "See `src/lib.rs`.\n"),
    ])
}

#[test]
fn check_rules_names_each_stale_reference_and_exits_1() {
    let dir = stale();
    let o = av_with(NO_DAEMON, dir.path(), &["check-rules"]);
    assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(
        text.contains(
            "AGENTS.md:3  missing path  `src/store.rs`  no such file or directory in this checkout"
        ),
        "{text}"
    );
    assert!(
        text.contains("AGENTS.md:4  missing script  `lint`"),
        "{text}"
    );
    assert!(
        text.contains("2 rule files, 4 references checked, 2 not supported by the code"),
        "{text}"
    );
    assert!(!text.contains("nothing wrong found"), "{text}");
    assert_eq!(
        text.lines().filter(|l| l.contains("av dream")).count(),
        1,
        "{text}"
    );
}

#[test]
fn check_rules_json_lists_every_rule_file_and_exit_zero_passes() {
    let dir = stale();
    let path = dir.path().to_str().unwrap();
    let o = av_with(NO_DAEMON, Path::new("/"), &["check-rules", "--json", path]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    let v: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    assert_eq!(
        (
            v["rule_files"].as_u64(),
            v["checked"].as_u64(),
            v["findings"].as_u64()
        ),
        (Some(2), Some(4), Some(2))
    );
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["path"], "AGENTS.md");
    assert_eq!(files[0]["findings"][0]["kind"], "missing_path");
    assert_eq!(files[0]["findings"][1]["kind"], "missing_script");
    assert_eq!(files[1]["findings"].as_array().unwrap().len(), 0);

    let o = av_with(
        NO_DAEMON,
        Path::new("/"),
        &["check-rules", "--json", "--exit-zero", path],
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

#[test]
fn check_rules_on_a_clean_checkout_or_one_without_rule_files_exits_0() {
    let dir = checkout(&[("src/lib.rs", ""), ("CLAUDE.md", "See `src/lib.rs`.\n")]);
    let text = ok(av_with(NO_DAEMON, dir.path(), &["check-rules"]));
    assert!(
        text.contains("1 rule file, 1 reference checked, 0 not supported by the code"),
        "{text}"
    );
    assert!(text.contains("nothing wrong found"), "{text}");

    let dir = checkout(&[("README.md", "`src/gone.rs`\n")]);
    let text = ok(av_with(NO_DAEMON, dir.path(), &["check-rules"]));
    assert!(text.starts_with("no agent rule file"), "{text}");
}

#[test]
fn check_rules_needs_no_token_or_login_and_fails_plainly_on_a_missing_directory() {
    let dir = stale();
    let o = Command::new(env!("CARGO_BIN_EXE_av"))
        .current_dir(dir.path())
        .env("AV_URL", NO_DAEMON)
        .env("AV_TOKEN", "not\u{1}ascii")
        .env("AV_HOME", dir.path().join("no-home"))
        .args(["check-rules", "--exit-zero"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));

    let o = av_with(NO_DAEMON, dir.path(), &["check-rules", "no/such/dir"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).is_empty());
    assert!(err(&o).starts_with("av: "), "{}", err(&o));
}
