//! `av clerk`, with a shell script in the clerk's place.

use super::*;

const NOTE: &str = "refund totals round half up to whole cents";

/// Checks that it was handed the note, the request and the checkout, then leaves its result.
const FAKE_CLERK: &str = r#"
grep -q 'refund totals round half up' CLERK.md || exit 7
grep -q 'Add a CSV of refunds' CLERK.md || exit 8
test -f "$(grep -o 'THE PROJECT is in [^ ]*' CLERK.md | sed 's/.* in //;s/\.$//')/app/greeter.py" || exit 9
echo noise
printf '%s' "$0" > result.md
pwd > "$SEEN"
"#;

fn clerk(d: &Daemon, home: &Path, result: &str, script: &str) -> Output {
    let seen = home.join("seen");
    av_env(
        &d.url,
        &d.src.join("app"),
        &[
            ("AV_HOME", home.to_str().unwrap()),
            ("SEEN", seen.to_str().unwrap()),
        ],
        &[
            "clerk",
            "Add a CSV of refunds",
            "--",
            "sh",
            "-c",
            script,
            result,
        ],
    )
}

#[test]
fn clerk_hands_over_what_it_found_and_leaves_no_files() {
    let (d, _scratch) = memory_only();
    let home = TempDir::new().unwrap();
    let none = ok(clerk(&d, home.path(), "x", "touch $SEEN"));
    assert!(none.contains("no notes about demo"), "{none}");
    assert!(!home.path().join("seen").exists());

    ok(av(
        &d,
        &d.src,
        &[
            "record",
            "--kind",
            "decision",
            "--summary",
            NOTE,
            "--anchor",
            "app/greeter.py",
        ],
    ));
    let found = ok(clerk(&d, home.path(), "- **Round half up.**", FAKE_CLERK));
    assert!(found.contains("- **Round half up.**"), "{found}");
    assert!(found.contains("name each earlier decision"), "{found}");
    assert!(!found.contains("noise"), "{found}");
    let ran_in = std::fs::read_to_string(home.path().join("seen")).unwrap();
    assert!(!Path::new(ran_in.trim()).exists(), "{ran_in}");

    let nothing = ok(clerk(&d, home.path(), "nothing", FAKE_CLERK));
    assert!(nothing.contains("No earlier decision"), "{nothing}");

    let failed = clerk(&d, home.path(), "x", "exit 3");
    assert!(!failed.status.success());
    assert!(
        err(&failed).contains("go on without it"),
        "{}",
        err(&failed)
    );
}

#[test]
fn hook_prompt_names_the_clerk_only_when_switched_on() {
    let (d, _scratch) = memory_only();
    let input = serde_json::json!({
        "session_id": "ck-1", "hook_event_name": "UserPromptSubmit",
        "prompt": "Add a CSV of refunds", "cwd": d.src,
    })
    .to_string();
    assert_eq!(ok(av_stdin(&d, &d.src, &["hook", "prompt"], &input)), "");
    let input = input.replace("ck-1", "ck-2");
    let on = ok(av_stdin_env(
        &d.url,
        &d.src,
        &[("AV_CLERK", "1")],
        &["hook", "prompt"],
        &input,
    ));
    let v: serde_json::Value = serde_json::from_str(&on).unwrap();
    let said = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(said.contains("av clerk"), "{said}");
}
