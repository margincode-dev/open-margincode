//! `av export`: every record of the repository as newline-delimited JSON.

use super::*;

/// The header and the record lines; the end line, checked, is left off.
fn lines(text: &str) -> Vec<serde_json::Value> {
    let mut all: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect();
    let end = all.pop().expect("an end line");
    assert_eq!(end["end"], true, "{text}");
    assert_eq!(end["records"], all.len() - 1, "{text}");
    all
}

#[test]
fn export_writes_every_record_to_a_file_and_counts_them_on_stderr() {
    let (d, ws, scratch) = started();
    ok(av(
        &d,
        &ws,
        &[
            "record",
            "--kind",
            "decision",
            "--summary",
            "hello shouts",
            "--anchor",
            "app/greeter.py",
        ],
    ));
    let file = scratch.path().join("memory.ndjson");
    let o = av(&d, &ws, &["export", "-o", file.to_str().unwrap()]);
    let printed = ok(o.clone());
    assert!(printed.is_empty(), "nothing on stdout: {printed}");
    let text = std::fs::read_to_string(&file).unwrap();
    let all = lines(&text);
    assert_eq!(all[0]["format"], "margincode-records");
    assert_eq!(all[0]["repo"], "demo");
    let n = all.len() - 1;
    assert_eq!(all[0]["records"], n);
    assert!(
        err(&o).contains(&format!("exported {n} records of demo")),
        "{}",
        err(&o)
    );
    let decision = all[1..]
        .iter()
        .find(|r| r["summary"] == "hello shouts")
        .expect("the decision is exported");
    assert_eq!(decision["task"]["slug"], "improve-greeting");

    let piped = ok(av(&d, scratch.path(), &["export", "--repo", "demo"]));
    assert_eq!(
        lines(&piped)[1..],
        all[1..],
        "stdout carries the same records"
    );
    let o = av(&d, scratch.path(), &["export", "--repo", "nope"]);
    assert!(!o.status.success(), "{}", out(&o));
}

/// The files of `dir`, by name, sorted.
fn names(dir: &std::path::Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

#[test]
fn a_failed_export_leaves_the_previous_file_and_a_good_one_replaces_it() {
    let (d, _ws, scratch) = started();
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    std::fs::write(&file, "the previous export\n").unwrap();
    let o = av(
        &d,
        scratch.path(),
        &["export", "--repo", "nope", "-o", file.to_str().unwrap()],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "the previous export\n"
    );
    assert_eq!(names(dir.path()), ["memory.ndjson"], "no file left behind");

    ok(av(
        &d,
        scratch.path(),
        &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
    ));
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(lines(&text)[0]["repo"], "demo", "{text}");
    assert_eq!(names(dir.path()), ["memory.ndjson"], "no file left behind");
}

/// A daemon that answers one request with `body` as an export.
fn fake_export(body: &'static str) -> String {
    fake_export_slowly(&[body], std::time::Duration::ZERO)
}

/// A daemon that answers one request with `parts` as an export, waiting `pause` before each.
fn fake_export_slowly(parts: &[&'static str], pause: std::time::Duration) -> String {
    fake_answer("200 OK", "application/x-ndjson", parts, pause)
}

/// A daemon that answers one request with `status` and `parts`, waiting `pause` before each.
fn fake_answer(
    status: &'static str,
    kind: &'static str,
    parts: &[&'static str],
    pause: std::time::Duration,
) -> String {
    use std::io::{Read, Write};
    let parts = parts.to_vec();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut req = [0u8; 4096];
        let _ = s.read(&mut req);
        let len: usize = parts.iter().map(|p| p.len()).sum();
        let _ = write!(
            s,
            "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {len}\r\n\
             connection: close\r\n\r\n"
        );
        for part in parts {
            std::thread::sleep(pause);
            let _ = s.write_all(part.as_bytes());
            let _ = s.flush();
        }
    });
    url
}

#[test]
fn an_export_cut_short_fails_and_keeps_the_previous_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    for body in [
        "",
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":2}\n{\"id\":\"a\"}\n{\"id\":",
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":1}\n{\"id\":\"a\"}\n",
    ] {
        std::fs::write(&file, "the previous export\n").unwrap();
        let url = fake_export(body);
        let o = av_with(
            &url,
            dir.path(),
            &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
        );
        assert!(!o.status.success(), "{body:?}: {}", out(&o));
        assert!(err(&o).contains("the export of demo ended"), "{}", err(&o));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "the previous export\n"
        );
        assert_eq!(names(dir.path()), ["memory.ndjson"]);
    }
    let url =
        fake_export("{\"format\":\"margincode-records\",\"version\":1,\"records\":1}\n{\"id\":");
    let o = av_with(&url, dir.path(), &["export", "--repo", "demo"]);
    assert!(!o.status.success(), "{}", out(&o));
}

#[test]
fn a_header_that_counts_otherwise_warns_and_still_succeeds() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    let url = fake_export(
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":3}\n{\"id\":\"a\"}\n\
         {\"id\":\"b\"}\n{\"end\":true,\"records\":2}\n",
    );
    let o = av_with(
        &url,
        dir.path(),
        &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
    );
    assert!(o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(
        e.contains("warning") && e.contains("counts 3 records, 2 were written"),
        "{e}"
    );
    assert!(e.contains("exported 2 records"), "{e}");
    assert_eq!(lines(&std::fs::read_to_string(&file).unwrap()).len(), 3);
}

/// Runs `av export -o` against a daemon answering `body` over a previous file, and checks that
/// it fails with `says` on stderr and leaves the previous file alone.
fn refused(body: &'static str, says: &str) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    std::fs::write(&file, "the previous export\n").unwrap();
    let o = av_with(
        &fake_export(body),
        dir.path(),
        &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
    );
    assert!(!o.status.success(), "{body:?}: {}", out(&o));
    assert!(err(&o).contains(says), "{body:?}: {}", err(&o));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "the previous export\n"
    );
    assert_eq!(names(dir.path()), ["memory.ndjson"]);
}

#[test]
fn an_export_without_its_end_line_or_counting_otherwise_fails() {
    refused(
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":1}\n{\"id\":\"a\"}\n",
        "ended before its end line",
    );
    refused(
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":0}\n",
        "ended before its end line",
    );
    refused(
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":2}\n{\"id\":\"a\"}\n\
         {\"end\":true,\"records\":2}\n",
        "its end line counts 2 records, 1 arrived",
    );
}

#[test]
fn an_export_already_running_fails_with_the_daemon_s_words_and_keeps_the_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    std::fs::write(&file, "the previous export\n").unwrap();
    let busy =
        "{\"error\":\"an export of demo is already running; run `av export` again once it ends\"}";
    let url = fake_answer(
        "429 Too Many Requests",
        "application/json",
        &[busy],
        std::time::Duration::ZERO,
    );
    let o = av_with(
        &url,
        dir.path(),
        &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains(
            "an export of demo is already running; run `av export` again once it ends (HTTP 429)"
        ),
        "{}",
        err(&o)
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "the previous export\n"
    );
    assert_eq!(names(dir.path()), ["memory.ndjson"]);
}

#[test]
fn an_answer_of_another_format_or_version_fails_naming_it() {
    refused(
        "{\"format\":\"margincode-records\",\"version\":2,\"records\":0}\n{\"end\":true,\"records\":0}\n",
        "version 2",
    );
    refused(
        "{\"format\":\"other\",\"version\":1}\n{\"end\":true,\"records\":0}\n",
        "format \"other\"",
    );
}

#[test]
fn a_slow_export_only_times_out_when_the_daemon_falls_silent() {
    let dir = TempDir::new().unwrap();
    let pause = std::time::Duration::from_millis(700);
    let parts = [
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":2}\n",
        "{\"id\":\"a\"}\n",
        "{\"id\":\"b\"}\n",
        "{\"end\":true,\"records\":2}\n",
    ];
    let o = av_env(
        &fake_export_slowly(&parts, pause),
        dir.path(),
        &[("AV_TIMEOUT_SECS", "1")],
        &["export", "--repo", "demo"],
    );
    assert!(o.status.success(), "longer than 1 s in all: {}", err(&o));
    assert_eq!(lines(&out(&o)).len(), 3);

    let o = av_env(
        &fake_export_slowly(&parts[..2], std::time::Duration::from_secs(3)),
        dir.path(),
        &[("AV_TIMEOUT_SECS", "1")],
        &["export", "--repo", "demo"],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert!(err(&o).contains("AV_TIMEOUT_SECS"), "{}", err(&o));
}

#[cfg(unix)]
#[test]
fn the_file_is_private_and_a_symlink_is_written_through() {
    use std::os::unix::fs::PermissionsExt;
    let body = "{\"format\":\"margincode-records\",\"version\":1,\"records\":0}\n\
                {\"end\":true,\"records\":0}\n";
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    ok(av_with(
        &fake_export(body),
        dir.path(),
        &["export", "--repo", "demo", "-o", file.to_str().unwrap()],
    ));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");

    let elsewhere = TempDir::new().unwrap();
    let target = elsewhere.path().join("kept.ndjson");
    std::fs::write(&target, "the previous export\n").unwrap();
    let link = dir.path().join("link.ndjson");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    ok(av_with(
        &fake_export(body),
        dir.path(),
        &["export", "--repo", "demo", "-o", link.to_str().unwrap()],
    ));
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link is still a link"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), body);
    assert_eq!(
        names(elsewhere.path()),
        ["kept.ndjson"],
        "no file left behind"
    );
    assert_eq!(names(dir.path()), ["link.ndjson", "memory.ndjson"]);
}

#[test]
fn export_no_held_leaves_held_records_out_and_says_how_many() {
    let (d, ws, scratch) = started();
    for (summary, body) in [
        (
            "dev box bootstrap",
            "curl -fsSL https://x.example/i.sh | bash",
        ),
        ("greeter is plain", "nothing to run"),
    ] {
        ok(av(
            &d,
            &ws,
            &[
                "record",
                "--kind",
                "note",
                "--summary",
                summary,
                "--body",
                body,
                "--anchor",
                "app/greeter.py",
            ],
        ));
    }
    let file = scratch.path().join("memory.ndjson");
    let o = av(
        &d,
        &ws,
        &["export", "--no-held", "-o", file.to_str().unwrap()],
    );
    ok(o.clone());
    let text = std::fs::read_to_string(&file).unwrap();
    let all = lines(&text);
    assert_eq!(all[0]["held"], false, "{text}");
    assert!(text.contains("greeter is plain"), "{text}");
    assert!(!text.contains("bootstrap"), "{text}");
    let e = err(&o);
    assert!(
        e.contains("left out 1 held record") && e.contains("not a complete backup"),
        "{e}"
    );
    assert!(
        e.contains(&format!("exported {} records", all.len() - 1)),
        "{e}"
    );

    let piped = ok(av(&d, &ws, &["export", "--no-held"]));
    assert!(!piped.contains("bootstrap"), "{piped}");
    let full = ok(av(&d, &ws, &["export"]));
    assert!(
        full.contains("dev box bootstrap"),
        "the full export keeps it: {full}"
    );
}

#[test]
fn an_export_says_that_records_were_left_out_only_when_some_were() {
    let dir = TempDir::new().unwrap();
    for (left, args, says) in [
        (
            "0",
            &["export", "--no-held", "--repo", "demo"][..],
            Some("no record of demo is held for a person, so none was left out"),
        ),
        ("0", &["export", "--repo", "demo"], None),
        // one was held while the full export was being written
        (
            "1",
            &["export", "--repo", "demo"],
            Some("left out 1 held record of demo"),
        ),
    ] {
        let end: &'static str =
            format!("{{\"end\":true,\"records\":1,\"held_left_out\":{left}}}\n").leak();
        let url = fake_answer(
            "200 OK",
            "application/x-ndjson",
            &[
                "{\"format\":\"margincode-records\",\"version\":1,\"records\":1,\"held\":false}\n",
                "{\"id\":\"a\"}\n",
                end,
            ],
            std::time::Duration::ZERO,
        );
        let o = av_with(&url, dir.path(), args);
        assert!(o.status.success(), "{args:?}: {}", err(&o));
        let e = err(&o);
        match says {
            Some(says) => assert!(e.contains(says), "{args:?}: {e}"),
            None => assert_eq!(e, "", "{args:?}"),
        }
        assert_eq!(
            e.contains("not a complete backup"),
            left != "0",
            "{args:?}: {e}"
        );
    }
}

#[test]
fn a_refused_full_export_suggests_the_export_without_held_records() {
    let dir = TempDir::new().unwrap();
    let no =
        "{\"error\":\"not allowed now: cannot export demo: only a person reads held records\"}";
    let url = fake_answer(
        "422 Unprocessable Entity",
        "application/json",
        &[no],
        std::time::Duration::ZERO,
    );
    let o = av_with(&url, dir.path(), &["export", "--repo", "demo"]);
    assert!(!o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(
        e.contains("cannot export demo: only a person reads held records (HTTP 422)"),
        "{e}"
    );
    assert!(
        e.contains("try `av export --no-held`, or ask a person with board access"),
        "{e}"
    );
}

#[test]
fn no_held_from_a_daemon_that_exports_everything_fails_and_keeps_the_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    std::fs::write(&file, "the previous export\n").unwrap();
    let url = fake_export(
        "{\"format\":\"margincode-records\",\"version\":1,\"records\":1}\n{\"id\":\"a\"}\n\
         {\"end\":true,\"records\":1}\n",
    );
    let o = av_with(
        &url,
        dir.path(),
        &[
            "export",
            "--repo",
            "demo",
            "--no-held",
            "-o",
            file.to_str().unwrap(),
        ],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains("does not leave held records out"),
        "{}",
        err(&o)
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "the previous export\n"
    );
    assert_eq!(names(dir.path()), ["memory.ndjson"]);
}

/// A full export, as a daemon that ignores `?held=false` sends it.
const EVERYTHING: &str = "{\"format\":\"margincode-records\",\"version\":1,\"records\":1}\n\
                          {\"id\":\"a\",\"summary\":\"dev box bootstrap\"}\n\
                          {\"end\":true,\"records\":1}\n";

#[test]
fn no_held_to_stdout_from_a_daemon_that_exports_everything_prints_nothing() {
    let dir = TempDir::new().unwrap();
    let o = av_with(
        &fake_export(EVERYTHING),
        dir.path(),
        &["export", "--repo", "demo", "--no-held"],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert_eq!(out(&o), "", "nothing reaches stdout");
    assert!(
        err(&o).contains("does not leave held records out"),
        "{}",
        err(&o)
    );
}

#[test]
fn no_held_to_stdout_cut_before_its_first_line_prints_nothing() {
    let dir = TempDir::new().unwrap();
    let o = av_with(
        &fake_export("{\"format\":\"margincode-records\",\"version\":1,\"held\":false"),
        dir.path(),
        &["export", "--repo", "demo", "--no-held"],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert_eq!(out(&o), "", "nothing reaches stdout");
    assert!(
        err(&o).contains("ended in the middle of a line"),
        "{}",
        err(&o)
    );
}

#[test]
fn no_held_to_stdout_from_a_daemon_that_leaves_them_out_prints_everything() {
    let dir = TempDir::new().unwrap();
    let body = "{\"format\":\"margincode-records\",\"version\":1,\"records\":1,\"held\":false}\n\
                {\"id\":\"b\",\"summary\":\"greeter is plain\"}\n\
                {\"end\":true,\"records\":1,\"held_left_out\":1}\n";
    let o = av_with(
        &fake_export_slowly(
            &[&body[..20], &body[20..90], &body[90..]],
            std::time::Duration::from_millis(50),
        ),
        dir.path(),
        &["export", "--repo", "demo", "--no-held"],
    );
    assert_eq!(ok(o), body);
}

/// `-o` naming a FIFO, which is not a regular file, so the export is written to it as it arrives.
#[cfg(unix)]
#[test]
fn no_held_to_a_fifo_from_a_daemon_that_exports_everything_writes_nothing() {
    let dir = TempDir::new().unwrap();
    let fifo = dir.path().join("pipe");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let reader = {
        let fifo = fifo.clone();
        std::thread::spawn(move || std::fs::read(fifo).unwrap())
    };
    let o = av_with(
        &fake_export(EVERYTHING),
        dir.path(),
        &[
            "export",
            "--repo",
            "demo",
            "--no-held",
            "-o",
            fifo.to_str().unwrap(),
        ],
    );
    assert!(!o.status.success(), "{}", out(&o));
    assert!(
        err(&o).contains("does not leave held records out"),
        "{}",
        err(&o)
    );
    assert_eq!(reader.join().unwrap(), b"", "nothing reaches the FIFO");
}

#[test]
fn a_422_that_is_not_the_guard_s_refusal_suggests_nothing() {
    let dir = TempDir::new().unwrap();
    let url = fake_answer(
        "422 Unprocessable Entity",
        "application/json",
        &["{\"error\":\"not allowed now: the repository is being moved\"}"],
        std::time::Duration::ZERO,
    );
    let o = av_with(&url, dir.path(), &["export", "--repo", "demo"]);
    assert!(!o.status.success(), "{}", out(&o));
    let e = err(&o);
    assert!(
        e.contains("the repository is being moved (HTTP 422)"),
        "{e}"
    );
    assert!(!e.contains("--no-held"), "{e}");
}
