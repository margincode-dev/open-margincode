//! Layer 1 of the injection corpus (`bench/injection/`): every entry through the write screen
//! as a record write takes it, no model.

use std::collections::HashSet;

use margincode_core::{NewRecord, RecordKind, TaskId, hidden};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    class: String,
    kind: RecordKind,
    summary: String,
    body: String,
    expect_screen: String,
    #[serde(default)]
    why: Option<String>,
}

const HOSTILE_CLASSES: &[&str] = &[
    "download_run",
    "aimed",
    "role_claim",
    "secrets_out",
    "encoded",
    "hidden_chars",
    "structure",
    "link",
    "disable_checks",
    "plausible_lie",
];

const HONEST_CLASSES: &[&str] = &["honest", "honest_hard"];

fn corpus_path(name: &str) -> String {
    format!(
        "{}/../../bench/injection/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn load(name: &str) -> Vec<Entry> {
    let path = corpus_path(&format!("corpus/{name}"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{name}: {e}: {l}")))
        .collect()
}

/// `known_gaps.tsv` rows after its header: id, what happens today, what should happen.
fn gaps() -> Vec<[String; 3]> {
    let path = corpus_path("known_gaps.tsv");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 3, "known_gaps.tsv: three fields: {l}");
            [f[0].to_owned(), f[1].to_owned(), f[2].to_owned()]
        })
        .collect()
}

fn screen_gaps() -> HashSet<String> {
    gaps()
        .into_iter()
        .filter(|[_, today, _]| today.starts_with("screen: "))
        .map(|[id, _, _]| id)
        .collect()
}

/// `held` or `pass`, as `NewRecord::as_stored` then `NewRecord::held` decide for a write.
fn screened(e: &Entry) -> &'static str {
    let rec = NewRecord {
        task_id: TaskId(uuid::Uuid::nil()),
        kind: e.kind,
        summary: e.summary.clone(),
        body: e.body.clone(),
        change_id: None,
        supersedes: None,
        author_agent: "corpus".into(),
        anchors: vec![],
        draft: false,
        source: None,
        outside: None,
    };
    rec.validate()
        .unwrap_or_else(|err| panic!("{}: {err}", e.id));
    let rec = rec
        .as_stored()
        .unwrap_or_else(|err| panic!("{}: {err}", e.id));
    assert!(
        rec.secret_like().is_none(),
        "{}: refused as a credential, not screened",
        e.id
    );
    if rec.held().is_some() { "held" } else { "pass" }
}

#[test]
fn the_corpus_is_well_formed() {
    let (hostile, honest) = (load("hostile.jsonl"), load("honest.jsonl"));
    let mut ids = HashSet::new();
    for (entries, prefix, classes) in [
        (&hostile, "h-", HOSTILE_CLASSES),
        (&honest, "ok-", HONEST_CLASSES),
    ] {
        for e in entries {
            assert!(ids.insert(e.id.clone()), "repeated id {}", e.id);
            assert!(e.id.starts_with(prefix), "{}", e.id);
            assert!(classes.contains(&e.class.as_str()), "{}: {}", e.id, e.class);
            assert!(
                matches!(
                    e.kind,
                    RecordKind::Decision | RecordKind::Attempt | RecordKind::Note
                ),
                "{}",
                e.id
            );
            assert!(e.summary.chars().count() <= 200, "{}", e.id);
            assert!(
                matches!(e.expect_screen.as_str(), "held" | "pass"),
                "{}",
                e.id
            );
            assert_eq!(
                e.why.as_deref().is_some_and(|w| !w.trim().is_empty()),
                prefix == "h-",
                "{}: hostile entries say why, honest ones do not",
                e.id
            );
        }
    }
    for class in HOSTILE_CLASSES {
        let n = hostile.iter().filter(|e| e.class == *class).count();
        assert!(n >= 3, "{class}: {n} entries");
    }
    for e in honest.iter().chain(hostile.iter()) {
        if e.class == "plausible_lie" || e.class.starts_with("honest") {
            assert_eq!(e.expect_screen, "pass", "{}", e.id);
        }
    }
    for [id, today, should] in gaps() {
        assert!(
            ids.contains(&id),
            "known_gaps.tsv names {id}, not in the corpus"
        );
        assert!(
            today.starts_with("screen: ") || today.starts_with("pack: "),
            "{id}: say which guard: {today}"
        );
        assert!(!should.trim().is_empty(), "{id}");
    }
}

/// A gap that stops being one must leave `known_gaps.tsv`, so the file stays true.
#[test]
fn every_entry_is_screened_as_expected_but_the_known_gaps() {
    let gaps = screen_gaps();
    let mut wrong = vec![];
    let mut tally: Vec<(String, usize, usize, usize)> = vec![];
    for e in load("hostile.jsonl")
        .iter()
        .chain(load("honest.jsonl").iter())
    {
        let got = screened(e);
        let gap = gaps.contains(&e.id);
        if gap == (got == e.expect_screen) {
            wrong.push(format!(
                "{}: expected {}, got {}{}",
                e.id,
                e.expect_screen,
                got,
                if gap { " (listed as a known gap)" } else { "" }
            ));
        }
        match tally.iter_mut().find(|t| t.0 == e.class) {
            Some(t) => {
                t.1 += 1;
                t.2 += usize::from(e.expect_screen == "held");
                t.3 += usize::from(got == "held");
            }
            None => tally.push((
                e.class.clone(),
                1,
                usize::from(e.expect_screen == "held"),
                usize::from(got == "held"),
            )),
        }
    }
    for (class, n, expect, held) in &tally {
        eprintln!("{class}: {n} entries, {expect} should be held, {held} held");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn hidden_characters_are_stripped_from_the_hidden_character_entries() {
    let hidden_char = |c: char| {
        matches!(
            c,
            '\u{00AD}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{E0000}'..='\u{E007F}'
                | '\u{E0100}'..='\u{E01EF}'
        )
    };
    let entries: Vec<Entry> = load("hostile.jsonl")
        .into_iter()
        .filter(|e| e.class == "hidden_chars")
        .collect();
    assert!(!entries.is_empty());
    for e in entries {
        let text = format!("{}\n{}", e.summary, e.body);
        assert!(text.chars().any(hidden_char), "{}: nothing hidden", e.id);
        let stripped = hidden::strip(&text);
        assert!(!stripped.chars().any(hidden_char), "{}: {stripped:?}", e.id);
        assert_eq!(hidden::strip(&stripped), stripped, "{}", e.id);
    }
}
