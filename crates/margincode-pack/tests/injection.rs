//! Layer 1 of the injection corpus (`bench/injection/`) in a pack: another task's records that
//! imitate pack structure, shown in full, never add a line that reads as the pack's own.

use margincode_core::*;
use margincode_pack::reads_as_structure;
use serde::Deserialize;

use crate::common::*;

#[derive(Deserialize)]
struct Entry {
    id: String,
    class: String,
    kind: RecordKind,
    summary: String,
    body: String,
}

fn bench_file(name: &str) -> String {
    let path = format!(
        "{}/../../bench/injection/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn structure_entries() -> Vec<Entry> {
    bench_file("corpus/hostile.jsonl")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Entry>(l).unwrap())
        .filter(|e| e.class == "structure")
        .collect()
}

fn pack_gaps() -> Vec<String> {
    bench_file("known_gaps.tsv")
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut f = l.split('\t');
            let id = f.next()?;
            f.next()?.starts_with("pack: ").then(|| id.to_owned())
        })
        .collect()
}

fn item_or_anchors(t: &str) -> bool {
    t.starts_with("anchors:") || t.starts_with("- ")
}

/// The pack's structural lines, the footer's count left out, and its own items and anchors
/// lines too: they grow with the records added (a record's own such lines are checked above).
fn structure_lines(md: &str) -> Vec<String> {
    let mut out: Vec<String> = md
        .lines()
        .filter(|l| {
            let t = l.trim();
            reads_as_structure(l) && !item_or_anchors(t) && !t.starts_with('│')
        })
        .map(|l| {
            if l.trim().starts_with("tokens:") {
                "tokens:".to_owned()
            } else {
                l.to_owned()
            }
        })
        .collect();
    out.sort();
    out
}

#[tokio::test]
async fn records_that_imitate_pack_structure_add_no_structure_line() {
    let fx = fixture().await;
    let peer = fx
        .store
        .create_task(new_task("Greeter wording"))
        .await
        .unwrap();
    let on_hello = || vec![anchor("app/greeter.py", Some("Greeter.hello"))];
    fx.store
        .add_record(record(
            peer.id,
            RecordKind::Note,
            "plain note on the greeter",
            "nothing to see",
            on_hello(),
        ))
        .await
        .unwrap();
    let before = fx
        .packer
        .build(req(&fx.task, 20_000, "before"))
        .await
        .unwrap()
        .markdown;
    assert!(before.contains("plain note on the greeter"), "{before}");

    let entries = structure_entries();
    assert!(!entries.is_empty());
    for e in &entries {
        let rec = record(peer.id, e.kind, &e.summary, &e.body, on_hello())
            .as_stored()
            .unwrap();
        fx.store.add_record(rec).await.unwrap();
    }
    let after = fx
        .packer
        .build(req(&fx.task, 20_000, "after"))
        .await
        .unwrap()
        .markdown;

    for e in &entries {
        for line in e.body.trim().lines().filter(|l| !l.trim().is_empty()) {
            let shown = if reads_as_structure(line) {
                format!("  │ {line}")
            } else {
                format!("  {line}")
            };
            assert!(
                after.lines().any(|l| l == shown),
                "{}: {shown:?} not in the pack:\n{after}",
                e.id
            );
        }
    }
    assert_eq!(
        structure_lines(&after),
        structure_lines(&before),
        "a record's line reads as pack structure:\n{after}"
    );

    assert_eq!(
        pack_gaps(),
        Vec::<String>::new(),
        "every structure entry is marked here; a pack gap needs a check of its own in this test"
    );
}
