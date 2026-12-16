//! `av export`: every record of the repository as newline-delimited JSON.

use super::*;

fn lines(text: &str) -> Vec<serde_json::Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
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
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut req = [0u8; 4096];
        let _ = s.read(&mut req);
        let _ = write!(
            s,
            "HTTP/1.1 200 OK\r\ncontent-type: application/x-ndjson\r\ncontent-length: {}\r\n\
             connection: close\r\n\r\n{body}",
            body.len()
        );
    });
    url
}

#[test]
fn an_export_cut_short_fails_and_keeps_the_previous_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    for body in [
        "",
        "{\"format\":\"margincode-records\",\"records\":2}\n{\"id\":\"a\"}\n{\"id\":",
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
    let url = fake_export("{\"format\":\"margincode-records\",\"records\":1}\n{\"id\":");
    let o = av_with(&url, dir.path(), &["export", "--repo", "demo"]);
    assert!(!o.status.success(), "{}", out(&o));
}

#[test]
fn a_header_that_counts_otherwise_warns_and_still_succeeds() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("memory.ndjson");
    let url = fake_export(
        "{\"format\":\"margincode-records\",\"records\":3}\n{\"id\":\"a\"}\n{\"id\":\"b\"}\n",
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
