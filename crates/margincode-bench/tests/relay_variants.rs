//! The variants of `bench/tasks-relay` that `bench/results/2026-12-no-embeddings` runs
//! (`bench/tasks-relay/variants/make_sets.py` writes them): each differs from the original in its
//! goal, its lessons' anchors, or both, and in nothing else.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use margincode_bench::spec::{TaskSpec, load_spec, spec_files};
use margincode_pack::lexical::{goal_terms, words};

fn bench() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench")
}

fn load(set: &str) -> Vec<TaskSpec> {
    spec_files(&bench().join(set))
        .unwrap()
        .iter()
        .map(|p| load_spec(p).unwrap())
        .collect()
}

/// `relevance::fold`, which is private to the packer: a plural is the same word.
fn fold(word: &str) -> &str {
    match word.strip_suffix('s') {
        Some(stem) if stem.len() >= 2 && !stem.ends_with('s') => stem,
        _ => word,
    }
}

fn folded_words(text: &str) -> BTreeSet<String> {
    words(text).iter().map(|w| fold(w).to_owned()).collect()
}

/// The goal's search words, folded, that the text also has.
fn shared(goal: &str, text: &str) -> Vec<String> {
    let have = folded_words(text);
    goal_terms(goal)
        .iter()
        .map(|t| fold(t).to_owned())
        .filter(|t| have.contains(t))
        .collect()
}

fn lesson_text(spec: &TaskSpec) -> String {
    let pair = spec.relay_pair.as_deref().unwrap();
    let n = spec.relay_notes.iter().find(|n| n.pair == pair).unwrap();
    format!("{} {}", n.summary, n.body)
}

/// The spec with what a variant may change taken out, and the paths into tasks-relay resolved.
fn rest(spec: &TaskSpec) -> String {
    let mut s = spec.clone();
    s.goal.clear();
    for t in &mut s.local_tests {
        t.source = spec.spec_dir.join(&t.source).canonicalize().unwrap();
    }
    s.relay_pool = s.relay_pool.as_ref().map(|p| {
        spec.spec_dir
            .join(p)
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap()
    });
    s.spec_dir = PathBuf::new();
    for n in &mut s.relay_notes {
        n.path.clear();
        n.symbol = None;
    }
    format!("{s:?}")
}

#[test]
fn the_variants_are_the_relay_set_but_for_their_goals_and_anchors() {
    let original = load("tasks-relay");
    assert_eq!(original.len(), 10);
    for (set, reworded, unanchored) in [
        ("tasks-relay-reworded", true, false),
        ("tasks-relay-unanchored", false, true),
        ("tasks-relay-reworded-unanchored", true, true),
    ] {
        let variant = load(set);
        assert_eq!(variant.len(), original.len(), "{set}");
        for (o, v) in original.iter().zip(&variant) {
            assert_eq!(o.name, v.name, "{set}");
            assert_eq!(rest(o), rest(v), "{set}/{}", v.name);
            assert_eq!(o.goal != v.goal, reworded, "{set}/{}", v.name);
            assert_eq!(lesson_text(o), lesson_text(v), "{set}/{}", v.name);
            for (on, vn) in o.relay_notes.iter().zip(&v.relay_notes) {
                if unanchored {
                    assert!(vn.path.is_empty() && vn.symbol.is_none(), "{set}: {vn:?}");
                } else {
                    assert_eq!((&on.path, &on.symbol), (&vn.path, &vn.symbol), "{set}");
                }
            }
        }
    }
}

#[test]
fn a_reworded_goal_shares_no_search_word_with_its_own_lesson() {
    let original = load("tasks-relay");
    for set in ["tasks-relay-reworded", "tasks-relay-reworded-unanchored"] {
        for (o, v) in original.iter().zip(load(set)) {
            let lesson = lesson_text(&v);
            assert_eq!(
                shared(&v.goal, &lesson),
                Vec::<String>::new(),
                "{set}/{}",
                v.name
            );
            // the rule bites: every original goal shares at least one
            assert!(!shared(&o.goal, &lesson).is_empty(), "{}", o.name);
        }
    }
}

#[test]
fn a_reworded_goal_names_no_anchor_of_its_lesson_the_original_does_not() {
    let original = load("tasks-relay");
    for (o, v) in original.iter().zip(load("tasks-relay-reworded")) {
        let pair = o.relay_pair.as_deref().unwrap();
        let n = o.relay_notes.iter().find(|n| n.pair == pair).unwrap();
        let anchor = format!("{} {}", n.path, n.symbol.as_deref().unwrap_or_default());
        let (before, after) = (folded_words(&o.goal), folded_words(&v.goal));
        for w in folded_words(&anchor) {
            assert!(
                before.contains(&w) || !after.contains(&w),
                "{}: the reworded goal names {w:?} of {anchor}",
                o.name
            );
        }
    }
}
