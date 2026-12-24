//! `av prove`: a decision's test must pass on the code as it is and fail once the decision is
//! broken. A stand-in project: one file that states the decision, one script that checks it.

use super::*;

const NO_DAEMON: &str = "http://127.0.0.1:9";

const PLAN: &str = "name: team\nagents: any\nprice: 19\n";
const CHECK: &str = "#!/bin/sh\ngrep -q '^agents: any$' app/plan.txt || { echo 'FAILED agents_are_unlimited'; exit 1; }\n";
const BREAK: &str = "diff --git a/app/plan.txt b/app/plan.txt\n--- a/app/plan.txt\n+++ b/app/plan.txt\n\
                     @@ -1,3 +1,3 @@\n name: team\n-agents: any\n+agents: 10\n price: 19\n";
const FILE: &str = ".av/decision-tests/agents.patch";

fn header(test: &str, fails_with: &str) -> String {
    format!(
        "Decision: rec:1a2b3c4d A team can have any number of agents\nPaths: app/**\n\
         Test: {test}\nFails with: {fails_with}\n\n"
    )
}

fn proposal() -> String {
    header("sh tests/agents.sh", "FAILED agents_are_unlimited") + BREAK
}

fn write(root: &Path, path: &str, text: &str) {
    let p = root.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// The project, with `proposal` as its one decision test.
fn project(proposal: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "app/plan.txt", PLAN);
    write(dir.path(), "tests/agents.sh", CHECK);
    write(dir.path(), FILE, proposal);
    dir
}

fn prove(dir: &Path, args: &[&str]) -> Output {
    let mut all = vec!["prove"];
    all.extend_from_slice(args);
    av_with(NO_DAEMON, dir, &all)
}

/// `av prove FILE` on `proposal`: refused, with `why` in what it says.
fn refused(proposal: &str, why: &str) {
    let dir = project(proposal);
    let o = prove(dir.path(), &[FILE]);
    let text = out(&o) + &err(&o);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(text.contains(why), "wanted {why:?} in: {text}");
    assert!(text.starts_with("not proved: "), "{text}");
}

#[test]
fn prove_wants_the_test_to_pass_today_and_to_fail_on_the_break() {
    let dir = project(&proposal());
    let said = ok(prove(dir.path(), &[FILE]));
    assert!(
        said.contains("proved: rec:1a2b3c4d A team can have any number of agents"),
        "{said}"
    );
    let plan = std::fs::read_to_string(dir.path().join("app/plan.txt")).unwrap();
    assert_eq!(plan, PLAN, "the checkout itself is never broken");
}

#[test]
fn prove_refuses_a_test_that_does_not_notice_the_break() {
    refused(
        &(header("test -f app/plan.txt", "FAILED agents_are_unlimited") + BREAK),
        "still passes with the decision broken",
    );
}

/// A break that does not compile fails every test, whatever it checks.
#[test]
fn prove_refuses_a_failure_that_is_not_the_named_one() {
    refused(
        &(header("sh tests/agents.sh", "FAILED another_test") + BREAK),
        "without the words",
    );
}

#[test]
fn prove_refuses_a_test_that_fails_on_the_code_as_it_is() {
    refused(
        &(header("echo not today; exit 3", "FAILED agents_are_unlimited") + BREAK),
        "does not pass on the code as it is",
    );
    // words that a passing run prints too say nothing about the break
    refused(
        &(header("cat app/plan.txt; sh tests/agents.sh", "agents") + BREAK),
        "already prints",
    );
}

#[test]
fn prove_says_when_the_break_no_longer_fits_the_code() {
    refused(
        &(header("sh tests/agents.sh", "FAILED agents_are_unlimited")
            + &BREAK.replace("name: team", "name: crew")),
        "no longer applies",
    );
}

#[test]
fn prove_names_what_is_missing_from_the_file() {
    refused(
        &proposal().replace("Test: sh tests/agents.sh\n", ""),
        "`Test:`",
    );
    refused(&header("sh tests/agents.sh", "FAILED"), "no break");
}

/// Nothing is hidden from the person who approves it by its length.
#[test]
fn prove_refuses_a_file_too_long_to_read() {
    refused(&(proposal() + &" same\n".repeat(100)), "at most 100 lines");
    refused(
        &proposal().replace("Test: ", &format!("Test: true {}; ", "x".repeat(8000))),
        "8000 bytes",
    );
}

/// Agents write patches by hand and miscount the lines, and leave blank lines at the end.
#[test]
fn prove_does_not_mind_wrong_line_counts() {
    let dir = project(&(proposal().replace("@@ -1,3 +1,3 @@", "@@ -1,9 +1,2 @@") + "\n\n"));
    ok(prove(dir.path(), &[FILE]));
}

#[test]
fn a_break_cannot_reach_outside_the_copy() {
    let outside = "diff --git a/../out.txt b/../out.txt\nnew file mode 100644\n--- /dev/null\n\
                   +++ b/../out.txt\n@@ -0,0 +1 @@\n+x\n";
    refused(
        &(header("sh tests/agents.sh", "FAILED agents_are_unlimited") + outside),
        "no longer applies",
    );
}

/// With no file: every one of the checkout, from any directory in it, and all are tried.
#[test]
fn prove_without_a_file_proves_every_one() {
    let dir = project(&proposal());
    let bad = header("test -f app/plan.txt", "FAILED") + BREAK;
    write(
        dir.path(),
        ".av/decision-tests/a-first.patch",
        &bad.replace("1a2b3c4d", "99999999"),
    );
    let o = prove(&dir.path().join("app"), &[]);
    let text = out(&o) + &err(&o);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(text.contains("proved: rec:1a2b3c4d"), "{text}");
    assert!(text.contains("not proved: rec:99999999"), "{text}");
    assert!(text.contains("1 of 2"), "{text}");

    // one nobody filled in counts too, and stops no other
    write(
        dir.path(),
        ".av/decision-tests/a-first.patch",
        "Decision: \n",
    );
    let o = prove(dir.path(), &[]);
    let text = out(&o) + &err(&o);
    assert_eq!(o.status.code(), Some(1), "{text}");
    assert!(
        text.contains("a-first.patch\n  fill in `Decision:`") && text.contains("\nproved: rec:"),
        "{text}"
    );

    let none = tempfile::tempdir().unwrap();
    let said = ok(prove(none.path(), &[]));
    assert!(said.contains("no decision tests"), "{said}");
}

/// The copy of a cargo project is made in its `target/`, always at one path, and cargo builds
/// beside it: a second run finds the first one's build. The broken code is gone afterwards, or a
/// test that searches the checkout would find it there.
#[test]
fn a_cargo_project_keeps_the_build_and_not_the_broken_copy() {
    let seen = "echo $PWD $CARGO_TARGET_DIR >> $SEEN; test ! -e target && \
                test -e node_modules/dep/index.js && sh tests/agents.sh";
    let dir = project(&(header(seen, "FAILED agents_are_unlimited") + BREAK));
    write(dir.path(), "Cargo.toml", "[workspace]\n");
    write(dir.path(), "target/debug/big", "build output");
    write(dir.path(), "node_modules/dep/index.js", "");
    let log = tempfile::NamedTempFile::new().unwrap();
    for _ in 0..2 {
        ok(av_command(NO_DAEMON, dir.path())
            .env("SEEN", log.path())
            .env("CARGO_TARGET_DIR", "/elsewhere")
            .args(["prove", FILE])
            .output()
            .unwrap());
    }
    let ours = dir.path().canonicalize().unwrap().join("target/av-prove");
    let seen = std::fs::read_to_string(log.path()).unwrap();
    let line = format!("{0}/copy {0}/build", ours.display());
    assert_eq!(seen.lines().collect::<Vec<_>>(), [line.as_str(); 4]);
    assert!(!ours.join("copy").exists());
}

/// A decision, a note and a decision that another replaced, in repo `demo`: their handles.
fn records(d: &Daemon, ws: &Path) -> (String, String, String) {
    let record = |args: &[&str]| {
        let mut all = vec!["record", "--body", "why", "--anchor", "app/greeter.py"];
        all.extend_from_slice(args);
        let line = ok(av(d, ws, &all));
        let at = line.find("rec:").unwrap();
        line[at..at + 12].to_owned()
    };
    let old = record(&["--kind", "decision", "--summary", "Greet in capitals"]);
    let new = record(&[
        "--kind",
        "decision",
        "--summary",
        "Greet people by name",
        "--supersedes",
        &old,
    ]);
    let note = record(&["--kind", "note", "--summary", "The greeter is slow"]);
    (new, note, old)
}

#[test]
fn prove_new_starts_a_file_from_a_recorded_decision() {
    let (d, ws, _scratch) = started();
    let (decision, note, replaced) = records(&d, &ws);
    let said = ok(av(&d, &ws, &["prove", "--new", &decision]));
    let file = format!(".av/decision-tests/{}.patch", &decision[4..]);
    assert!(said.contains(&file), "{said}");
    let text = std::fs::read_to_string(ws.join(&file)).unwrap();
    assert!(
        text.starts_with(&format!("Decision: {decision} Greet people by name\n")),
        "{text}"
    );
    let again = av(&d, &ws, &["prove", "--new", &decision]);
    assert!(err(&again).contains("already"), "{}", err(&again));

    for (rec, why) in [(&note, "is a note"), (&replaced, "replaced by")] {
        let o = av(&d, &ws, &["prove", "--new", rec]);
        assert!(!o.status.success());
        assert!(err(&o).contains(why), "{}", err(&o));
    }
}

/// The greeter's decision test, in the task's workspace; a run of the test leaves `ran`.
fn proposed(ws: &Path, decision: &str, ran: &Path) -> String {
    let file = format!(".av/decision-tests/{}.patch", &decision[4..]);
    let text = format!(
        "Decision: {decision} whatever the file says\nPaths: app/**\n\
         Test: touch {}; grep -q 'return name' app/greeter.py || {{ echo FAILED by_name; exit 1; }}\n\
         Fails with: FAILED by_name\n\n\
         diff --git a/app/greeter.py b/app/greeter.py\n--- a/app/greeter.py\n+++ b/app/greeter.py\n\
         @@ -1,3 +1,3 @@\n class Greeter:\n     def hello(self, name):\n-        return name\n\
         +        return 'you'\n",
        ran.display()
    );
    write(ws, &file, &text);
    file
}

#[test]
fn only_a_person_at_a_terminal_approves_a_decision_test() {
    let (d, ws, scratch) = started();
    let (decision, ..) = records(&d, &ws);
    let ran = scratch.path().join("ran");
    let file = proposed(&ws, &decision, &ran);
    // AV_TRUST_CHECKS=1 is set here: it approves commands, never a decision's test
    let o = av(&d, &ws, &["prove", "--approve", &file]);
    assert!(!o.status.success());
    assert!(err(&o).contains("a person"), "{}", err(&o));
    assert!(!ran.exists(), "nothing ran");
    let list = ok(av(&d, &ws, &["convention", "list"]));
    assert!(list.trim().is_empty(), "{list}");
}

/// `av` with a terminal as its stdin and stderr, on which a person has typed `answer`.
#[cfg(unix)]
fn at_a_terminal(d: &Daemon, cwd: &Path, home: &Path, args: &[&str], answer: &str) -> Output {
    use std::io::{Read as _, Write as _};
    use std::os::fd::{FromRawFd as _, OwnedFd};
    let (mut person, mut term) = (0, 0);
    // SAFETY: openpty writes two open descriptors, each owned by one `OwnedFd` from here on
    let (person, term) = unsafe {
        let null = std::ptr::null_mut();
        assert_eq!(
            libc::openpty(&mut person, &mut term, null, null.cast(), null.cast()),
            0
        );
        (OwnedFd::from_raw_fd(person), OwnedFd::from_raw_fd(term))
    };
    let mut cmd = av_command(&d.url, cwd);
    cmd.env_remove("AV_TRUST_CHECKS")
        .env("AV_HOME", home)
        .args(args)
        .stdin(term.try_clone().unwrap())
        .stderr(term)
        .stdout(std::process::Stdio::piped());
    let child = cmd.spawn().unwrap();
    drop(cmd); // the test's own copies of the terminal, so reading it ends with the child
    let mut person = std::fs::File::from(person);
    person.write_all(answer.as_bytes()).unwrap();
    let mut asked = vec![];
    let mut buf = [0; 4096];
    // Linux ends a closed terminal with an error, not with 0
    while let Ok(n @ 1..) = person.read(&mut buf) {
        asked.extend_from_slice(&buf[..n]);
    }
    let mut o = child.wait_with_output().unwrap();
    o.stderr = asked;
    o
}

#[cfg(unix)]
#[test]
fn an_approved_decision_test_is_a_required_check_from_then_on() {
    let (d, ws, scratch) = started();
    let (decision, ..) = records(&d, &ws);
    let ran = scratch.path().join("ran");
    let home = scratch.path().join("av-home");
    let file = proposed(&ws, &decision, &ran);

    let no = at_a_terminal(&d, &ws, &home, &["prove", "--approve", &file], "n\n");
    assert!(!no.status.success());
    assert!(!ran.exists(), "nothing runs before the answer");
    let list = ok(av(&d, &ws, &["convention", "list"]));
    assert!(list.trim().is_empty(), "{list}");

    let yes = at_a_terminal(&d, &ws, &home, &["prove", "--approve", &file], "y\n");
    let asked = err(&yes);
    assert!(yes.status.success(), "{asked}{}", out(&yes));
    for part in [
        // the decision as recorded, not as the file tells it
        "Greet people by name",
        "-        return name",
        "+        return 'you'",
        "grep -q 'return name' app/greeter.py",
        "app/**",
    ] {
        assert!(asked.contains(part), "{part:?} is not in: {asked}");
    }
    assert!(!asked.contains("whatever the file says"), "{asked}");
    let list = ok(av(&d, &ws, &["convention", "list"]));
    assert!(
        list.contains("(required) [check: touch")
            && list.contains(&format!("Greet people by name ({decision})")),
        "{list}"
    );

    // the person's yes covers the command on this machine: no second question
    write(
        &ws,
        "app/greeter.py",
        "class Greeter:\n    def hello(self, name):\n        return 'you'\n",
    );
    let validate = ["validate", "--", "true"];
    let broken = av_untrusted(&d, &ws, &home, &validate);
    assert!(!broken.status.success());
    assert!(
        out(&broken).contains("check conv:1 FAILED"),
        "{}{}",
        out(&broken),
        err(&broken)
    );

    let twice = at_a_terminal(&d, &ws, &home, &["prove", "--approve", &file], "y\n");
    assert!(!twice.status.success());
    assert!(err(&twice).contains("conv:1"), "{}", err(&twice));
}

/// A yes to a test that does not catch the break adds nothing.
#[cfg(unix)]
#[test]
fn approving_a_test_that_proves_nothing_adds_nothing() {
    let (d, ws, scratch) = started();
    let (decision, ..) = records(&d, &ws);
    let file = proposed(&ws, &decision, &scratch.path().join("ran"));
    let text = std::fs::read_to_string(ws.join(&file)).unwrap();
    write(
        &ws,
        &file,
        &text.replace("grep -q 'return name'", "test -f"),
    );
    let home = scratch.path().join("av-home");
    let o = at_a_terminal(&d, &ws, &home, &["prove", "--approve", &file], "y\n");
    assert!(!o.status.success());
    assert!(err(&o).contains("still passes"), "{}", err(&o));
    let list = ok(av(&d, &ws, &["convention", "list"]));
    assert!(list.trim().is_empty(), "{list}");
    assert!(!home.join("trusted-checks").exists());
}
