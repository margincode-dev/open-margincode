//! What an agent leaves in `target/av-show`: `av submit` sends it to a server that shows it to
//! people, and says nothing to one that does not.

use std::sync::Mutex;

use axum::body::Bytes;
use axum::extract::{Path as Param, RawQuery};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0";

/// (seat and query, claim generation, body) of each file sent.
pub(super) type Got = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

/// What a server that takes files answers, but none with `bad` in its name; with `asks` it says so
/// when asked.
pub(super) fn takes(asks: bool) -> (axum::Router, Got) {
    let got = Got::default();
    let keep = got.clone();
    let take = async move |Param((_, seat)): Param<(String, String)>,
                           RawQuery(q): RawQuery,
                           h: HeaderMap,
                           body: Bytes| {
        let q = q.unwrap_or_default();
        if q.contains("bad") {
            return (StatusCode::BAD_REQUEST, "not a whole picture");
        }
        let claim = h.get("x-av-generation").map(|v| v.to_str().unwrap());
        keep.lock().unwrap().push((
            format!("{seat}?{q}"),
            claim.unwrap_or_default().to_owned(),
            body.to_vec(),
        ));
        (StatusCode::OK, "{}")
    };
    let mut more = axum::Router::new().route("/v1/tasks/{id}/show/{seat}", post(take));
    if asks {
        let say = get(async || r#"{"say": "Leave pictures in target/av-show."}"#);
        more = more.route("/v1/tasks/{id}/show", say);
    }
    (more, got)
}

fn server(asks: bool) -> (Daemon, Got) {
    let (more, got) = takes(asks);
    (start_daemon_serving("127.0.0.1", None, more), got)
}

/// A task checked out in `scratch`, and what `av` said about it.
fn checkout(d: &Daemon, scratch: &Path) -> (PathBuf, String) {
    ok(av(
        d,
        scratch,
        &["repo", "add", "demo", d.src.to_str().unwrap()],
    ));
    let dir = scratch.join("work");
    let mut args = vec!["task", "start", "--repo", "demo", "--title", "Louder"];
    args.extend(["--goal", "shout", "--checkout", dir.to_str().unwrap()]);
    let said = ok(av(d, scratch, &args));
    std::fs::write(dir.join("README.md"), "# demo!\n").unwrap();
    (dir, said)
}

fn leave(dir: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(dir.join("target/av-show")).unwrap();
    std::fs::write(dir.join("target/av-show").join(name), bytes).unwrap();
}

fn submit(d: &Daemon, from: &Path) -> String {
    ok(av(
        d,
        from,
        &["submit", "--record", "decision: shout in the title"],
    ))
}

#[test]
fn submit_sends_what_the_agent_left_to_show_once() {
    let (d, got) = server(true);
    let scratch = TempDir::new().unwrap();
    let (dir, said) = checkout(&d, scratch.path());
    assert!(said.contains("Leave pictures in target/av-show."), "{said}");

    leave(
        &dir,
        "02-tests.txt",
        "3 passed\nkey ghp_0123456789abcdefghijABCDEFGHIJ012345\n",
    );
    leave(&dir, "01 new&page.png", PNG);
    leave(&dir, "03-bad.png", PNG);
    leave(&dir, "04-key.png", "not a picture at all");
    leave(&dir, "page.html", "<p>");
    std::fs::create_dir_all(dir.join("app")).unwrap();
    let said = submit(&d, &dir.join("app"));
    assert!(said.contains("submitted (in_review)"), "{said}");
    for line in [
        format!(
            "sent to {} for people to see with this work: 01 new&page.png, 02-tests.txt",
            d.url
        ),
        "did not take 03-bad.png: not a whole picture".to_owned(),
        "not sent: 04-key.png: not a PNG or a JPEG".to_owned(),
        "not sent: page.html: neither".to_owned(),
    ] {
        assert!(said.contains(&line), "{line}: {said}");
    }

    let sent = std::mem::take(&mut *got.lock().unwrap());
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].0, "0?name=01+new%26page.png");
    assert!(!sent[0].1.is_empty(), "under the task's claim");
    assert_eq!(sent[0].2, PNG);
    let text = String::from_utf8(sent[1].2.clone()).unwrap();
    assert!(text.starts_with("3 passed\n"), "{text}");
    assert!(
        !text.contains("0123456789abcdef"),
        "a key stays here: {text}"
    );

    let left = |name: &str| dir.join("target/av-show").join(name).exists();
    assert!(!left("01 new&page.png") && !left("02-tests.txt"));
    assert!(left("03-bad.png") && left("page.html"));
    let id = "00000000-0000-4000-8000-000000000001";
    leave(&dir, "other.txt", "of another task");
    av(&d, &dir, &["--task", id, "submit"]);
    assert!(got.lock().unwrap().is_empty(), "this task's files only");
    std::fs::remove_file(dir.join("target/av-show/other.txt")).unwrap();
    av(&d, &dir, &["submit"]);
    assert!(got.lock().unwrap().is_empty(), "nothing old is shown again");
    // the task is in review already, so the submit is refused; what left is said all the same
    leave(&dir, "05-late.txt", "4 passed");
    let refused = av(&d, &dir, &["submit"]);
    assert!(!refused.status.success());
    assert!(
        out(&refused).contains("this work: 05-late.txt"),
        "{}",
        out(&refused)
    );
}

#[test]
fn a_long_text_keeps_its_end_and_the_first_four_files_go() {
    let (d, got) = server(true);
    let scratch = TempDir::new().unwrap();
    let (dir, _) = checkout(&d, scratch.path());
    let long: String = (0..9000).map(|n| format!("line {n}\n")).collect();
    leave(&dir, "a.txt", long);
    leave(&dir, "b.png", vec![0; (2 << 20) + 1]);
    leave(&dir, "c.txt", " \n");
    for n in 0..4 {
        leave(&dir, &format!("d{n}.txt"), "ok");
    }
    let said = submit(&d, &dir);
    for why in [
        "b.png: larger than 2 MB",
        "c.txt: empty",
        "only the first 4",
    ] {
        assert!(said.contains(why), "{why}: {said}");
    }
    let sent = got.lock().unwrap();
    let names: Vec<&str> = sent.iter().map(|s| s.0.as_str()).collect();
    let want = [
        "0?name=a.txt",
        "1?name=d0.txt",
        "2?name=d1.txt",
        "3?name=d2.txt",
    ];
    assert_eq!(names, want);
    let text = String::from_utf8(sent[0].2.clone()).unwrap();
    assert!(text.len() <= 16 << 10 && text.ends_with("line 8999\n"));
    assert!(text.starts_with("line "), "whole lines only");
}

/// A repository can hold a link to a file outside it.
#[cfg(unix)]
#[test]
fn no_link_is_followed() {
    use std::os::unix::fs::symlink;
    let (d, got) = server(true);
    let scratch = TempDir::new().unwrap();
    let (dir, _) = checkout(&d, scratch.path());
    let theirs = scratch.path().join("theirs");
    leave(&theirs, "secret.txt", "not the agent's");
    let theirs = theirs.join("target");

    leave(&dir, "ok.txt", "3 passed");
    let shown = dir.join("target/av-show");
    symlink(theirs.join("av-show/secret.txt"), shown.join("a.txt")).unwrap();
    let said = submit(&d, &dir);
    assert!(said.contains("a.txt: not a file of its own"), "{said}");
    assert_eq!(got.lock().unwrap().len(), 1);

    for (link, to) in [
        ("target/av-show", theirs.join("av-show")),
        ("target", theirs.clone()),
    ] {
        std::fs::remove_dir_all(dir.join(link)).unwrap();
        symlink(to, dir.join(link)).unwrap();
        av(&d, &dir, &["submit"]);
        std::fs::remove_file(dir.join(link)).unwrap();
        std::fs::create_dir_all(dir.join("target/av-show")).unwrap();
    }
    assert_eq!(got.lock().unwrap().len(), 1, "only the agent's own file");
    assert!(theirs.join("av-show/secret.txt").exists());
}

#[test]
fn nothing_is_sent_to_a_server_that_shows_none() {
    let (d, got) = server(false);
    let scratch = TempDir::new().unwrap();
    let (dir, said) = checkout(&d, scratch.path());
    assert!(!said.contains("av-show"), "{said}");
    leave(&dir, "a.txt", "3 passed");
    let said = submit(&d, &dir);
    assert!(said.starts_with("submitted (in_review)"), "{said}");
    assert!(!said.contains("a.txt"), "{said}");
    assert!(got.lock().unwrap().is_empty());
    assert!(dir.join("target/av-show/a.txt").exists());
}

#[test]
fn one_setting_turns_it_off() {
    let (d, got) = server(true);
    let scratch = TempDir::new().unwrap();
    let (dir, _) = checkout(&d, scratch.path());
    leave(&dir, "a.txt", "3 passed");
    let off = |args: &[&str], cwd: &Path| {
        let mut c = av_command(&d.url, cwd);
        ok(c.env("AV_SHOW", "off").args(args).output().unwrap())
    };
    let said = off(&["submit", "--record", "decision: shout"], &dir);
    assert!(!said.contains("a.txt"), "{said}");
    assert!(got.lock().unwrap().is_empty());
    let more = scratch.path().join("more");
    let mut args = vec!["task", "start", "--repo", "demo", "--title", "More"];
    args.extend(["--goal", "g", "--checkout", more.to_str().unwrap()]);
    assert!(!off(&args, scratch.path()).contains("av-show"));
}

/// Nobody named a folder: `av` made the checkout by itself, and it says the same.
#[test]
fn a_checkout_av_makes_by_itself_is_told_too() {
    const ASKED: &str = "\nLeave pictures in target/av-show.\n";
    let (d, project) = project_elsewhere_serving(takes(true).0);
    let here = project.path().join("demo");
    let next = ok(av(&d, &here, &["next"]));
    assert!(next.ends_with(ASKED), "{next}");
    let off = av_command(&d.url, &here)
        .args(["task", "start", "--repo", "demo", "--title", "Quiet"])
        .args(["--goal", "g"])
        .env("AV_SHOW", "off")
        .output()
        .unwrap();
    assert!(!ok(off).contains("av-show"));
    let start = ["task", "start", "--repo", "demo", "--title", "Two"];
    let started = ok(av(&d, &here, &[&start[..], &["--goal", "g"]].concat()));
    assert!(started.ends_with(ASKED), "{started}");

    let dir = here.join(".av/tasks/two");
    let note = ["record", "--kind", "note", "--summary", "half of it"];
    ok(av(&d, &dir, &note));
    ok(av(
        &d,
        &dir,
        &["handoff", "--done", "half", "--remaining", "rest"],
    ));
    let id = started.split("task: ").nth(1).unwrap();
    let id = id.split(' ').next().unwrap();
    let claimed = ok(av(&d, &here, &["--agent", "other", "claim", id]));
    assert!(claimed.ends_with(ASKED), "{claimed}");
}
