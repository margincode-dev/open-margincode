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
