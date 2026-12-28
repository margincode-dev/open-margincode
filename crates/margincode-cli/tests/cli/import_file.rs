//! `av import FILE`: what `av export` wrote on one computer, read back in on another.

use super::*;

const DECISION: &str = "hello shouts, because the owner asked for it";

/// A computer with two notes, a task's goal and a decision, and its export in the folder given.
fn exported(to: &Path) -> (Daemon, PathBuf) {
    let (d, ws, _scratch) = started();
    let args = ["record", "--kind", "decision", "--summary", DECISION];
    ok(av(
        &d,
        &ws,
        &[&args[..], &["--anchor", "app/greeter.py"]].concat(),
    ));
    let file = to.join("memory.ndjson");
    ok(av(&d, &ws, &["export", "-o", file.to_str().unwrap()]));
    (d, file)
}

/// Another computer that has the same project.
fn other() -> (Daemon, TempDir) {
    let d = start_daemon();
    let scratch = TempDir::new().unwrap();
    let src = d.src.to_str().unwrap();
    ok(av(&d, scratch.path(), &["repo", "add", "demo", src]));
    (d, scratch)
}

fn summaries(d: &Daemon) -> Vec<String> {
    let text = ok(av(d, &d.src, &["export", "--repo", "demo"]));
    text.lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter_map(|r| Some(r["summary"].as_str()?.to_owned()))
        .collect()
}

#[test]
fn an_export_is_read_back_in_on_another_computer_and_a_second_time_adds_nothing() {
    let dir = TempDir::new().unwrap();
    let (_first, file) = exported(dir.path());
    let file = file.to_str().unwrap();
    let (d, scratch) = other();
    assert!(!summaries(&d).contains(&DECISION.to_owned()));

    let would = ok(av(
        &d,
        scratch.path(),
        &["import", file, "--repo", "demo", "--dry-run"],
    ));
    assert_eq!(
        would,
        "would bring 2 notes into demo\nnothing was changed: that was a dry run\n"
    );
    assert!(!summaries(&d).contains(&DECISION.to_owned()));

    // no --repo: the project of the folder it runs in
    let first = ok(av(&d, &d.src, &["import", file]));
    assert_eq!(first, "brought 2 notes into demo\n");
    assert!(summaries(&d).contains(&DECISION.to_owned()));

    let again = ok(av(&d, &d.src, &["import", file]));
    assert_eq!(
        again,
        "nothing new: demo has the 2 notes of this file already\n"
    );
}

#[test]
fn an_import_says_which_notes_wait_for_a_person_and_which_were_left_out() {
    let dir = TempDir::new().unwrap();
    let (_first, file) = exported(dir.path());
    let text = std::fs::read_to_string(&file).unwrap();
    let mut lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let decision = lines[2].clone();
    let mut held = decision.clone();
    held["id"] = "00000000-0000-4000-8000-000000000001".into();
    held["summary"] = "a note that was held".into();
    held["held"] = true.into();
    held["held_reason"] = "held by a person: not sure".into();
    let mut odd = decision;
    odd["id"] = "00000000-0000-4000-8000-000000000002".into();
    odd["summary"] = "long ".repeat(60).into();
    lines.insert(1, held);
    lines.insert(1, odd);
    lines[0]["records"] = 4.into();
    lines.last_mut().unwrap()["records"] = 4.into();
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&file, text).unwrap();

    let (d, _scratch) = other();
    let said = ok(av(&d, &d.src, &["import", file.to_str().unwrap()]));
    let mut said = said.lines();
    assert_eq!(said.next(), Some("brought 3 notes into demo"));
    assert_eq!(
        said.next(),
        Some("1 of the file's notes waits for a person: `av held --repo demo` shows it")
    );
    assert_eq!(said.next(), Some("1 was left out:"));
    let odd = said.next().unwrap();
    assert!(
        odd.starts_with("  00000000-0000-4000-8000-000000000002: ") && odd.contains("200"),
        "{odd}"
    );
    assert_eq!(said.next(), None);
    let listed = ok(av(&d, &d.src, &["held", "--repo", "demo"]));
    assert!(listed.contains("a note that was held"), "{listed}");
}

#[test]
fn a_file_that_cannot_be_read_in_says_why_and_changes_nothing() {
    let (d, scratch) = other();
    let file = scratch.path().join("list.txt");
    std::fs::write(&file, "milk\neggs\n").unwrap();
    let before = summaries(&d);
    for (path, why) in [
        (file.to_str().unwrap(), "av export"),
        ("nowhere.ndjson", "nowhere.ndjson: "),
    ] {
        let o = av(&d, scratch.path(), &["import", path, "--repo", "demo"]);
        assert!(!o.status.success(), "{}", out(&o));
        assert!(err(&o).contains(why), "{}", err(&o));
    }
    // a folder no project here comes from
    let o = av(&d, scratch.path(), &["import", file.to_str().unwrap()]);
    assert!(
        !o.status.success() && err(&o).contains("--repo"),
        "{}",
        err(&o)
    );
    let o = av(&d, scratch.path(), &["import"]);
    assert!(
        !o.status.success() && err(&o).contains("FILE"),
        "{}",
        err(&o)
    );
    assert_eq!(summaries(&d), before);
}

#[test]
fn notes_of_another_project_come_in_only_with_anyway() {
    let dir = TempDir::new().unwrap();
    let (_first, file) = exported(dir.path());
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("app/greeter.py", "lib/other.rb")).unwrap();
    let file = file.to_str().unwrap();
    let (d, _scratch) = other();
    let o = av(&d, &d.src, &["import", file]);
    assert!(
        !o.status.success() && err(&o).contains("another project"),
        "{}",
        err(&o)
    );
    let said = ok(av(&d, &d.src, &["import", file, "--anyway"]));
    assert_eq!(said, "brought 2 notes into demo\n");
}

#[test]
fn an_import_says_that_a_note_removed_here_stays_out() {
    let dir = TempDir::new().unwrap();
    let (d, file) = exported(dir.path());
    let text = std::fs::read_to_string(&file).unwrap();
    let decision = text.lines().find(|l| l.contains(DECISION)).unwrap();
    let decision: serde_json::Value = serde_json::from_str(decision).unwrap();
    let id = decision["id"].as_str().unwrap();
    ureq::post(&format!("{}/v1/records/{id}/remove", d.url))
        .send_json(serde_json::json!({"by": "ana"}))
        .unwrap();
    let said = ok(av(
        &d,
        &d.src,
        &["import", file.to_str().unwrap(), "--repo", "demo"],
    ));
    assert_eq!(
        said,
        "nothing new: demo has the 1 note of this file already\n\
         1 of the file's notes was removed from demo by a person and stays out\n"
    );
}
