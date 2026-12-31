//! `site/llms-full.txt`, every user guide in one Markdown file for AI agents, is built here from
//! the public docs, so it cannot go stale: after a change to one of them, rebuild it with
//! `AV_BLESS=1 cargo test -p margincode-core --test it llms_full`.

use std::path::Path;

const REPO: &str = "https://github.com/margincode-dev/open-margincode/blob/main/";

const HEADER: &str = "\
# Margincode: the full guide for AI agents

> One memory for all your coding agents. This file is the user guides of the open source project,
> one after another: what it is, install, every command and setting, the design, the record format,
> what it does on your computer. The short version is https://open.margincode.dev/llms.txt. What the
> benchmarks say, losses included:
> https://github.com/margincode-dev/open-margincode/blob/main/docs/trusted-memory-benchmark.md

It is built from the docs in https://github.com/margincode-dev/open-margincode. Do not edit it by hand.
";

/// Each source and the sections left out: test results (they belong next to their method, on the
/// benchmarks page), and what is only about this repository. A doc's text before its first `## `
/// heading is left out where `true`.
const SOURCES: &[(&str, bool, &[&str])] = &[
    (
        "README.md",
        true,
        &[
            "## Why not just a `NOTES.md`?",
            "## Does it help?",
            "## How it compares",
            "## Docs",
            "## About",
        ],
    ),
    ("docs/install.md", false, &[]),
    (
        "docs/reference.md",
        true,
        &[
            "## How it compares (full table)",
            "## How this was built",
            "### Status",
            "## Ideas borrowed from Scion",
        ],
    ),
    ("docs/record-format.md", false, &[]),
    ("docs/what-it-does-on-your-computer.md", false, &[]),
    ("docs/poisoned-note.md", false, &[]),
];

#[test]
fn llms_full_is_built_from_the_docs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path))
            .unwrap_or_else(|e| panic!("{path}: {e}"))
            .replace("\r\n", "\n")
    };

    let mut built = String::from(HEADER);
    for &(path, skip_intro, left_out) in SOURCES {
        built.push_str(&format!("\n---\n\nSource: {REPO}{path}\n\n"));
        built.push_str(&section(path, &read(path), skip_intro, left_out));
    }

    // Old results that no longer go into a pitch.
    for word in ["39.9", "30/30", "30 of 30"] {
        let line = built.lines().find(|l| l.to_lowercase().contains(word));
        assert_eq!(line, None, "{word:?} must not reach site/llms-full.txt");
    }

    if std::env::var_os("AV_BLESS").is_some() {
        std::fs::write(root.join("site/llms-full.txt"), &built).unwrap();
    }
    assert!(
        read("site/llms-full.txt") == built,
        "site/llms-full.txt is out of date: run \
         `AV_BLESS=1 cargo test -p margincode-core --test it llms_full`"
    );
}

/// One doc without its pictures and left-out sections, its relative links made absolute. A heading
/// that is left out takes everything up to the next heading of its level or higher with it.
fn section(path: &str, text: &str, skip_intro: bool, left_out: &[&str]) -> String {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut out = String::new();
    let mut fenced = false;
    let mut intro = skip_intro;
    let mut skipping = None;
    let mut found = 0;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let level = line.len() - line.trim_start_matches('#').len();
        if !fenced && level > 0 && line[level..].starts_with(' ') {
            intro &= level != 2;
            if skipping.is_some_and(|s| level <= s) {
                skipping = None;
            }
            if left_out.contains(&line) {
                skipping = Some(level);
                found += 1;
            }
        }
        let picture = line.starts_with("![") || line.starts_with("[![") || line.starts_with("<img");
        if intro || skipping.is_some() || (picture && !fenced) {
            continue;
        }
        if fenced {
            out.push_str(line);
        } else {
            out.push_str(&absolute_links(dir, line));
        }
        out.push('\n');
    }
    // a renamed heading must not bring its section back unseen
    assert_eq!(found, left_out.len(), "{path}: a left-out heading is gone");
    format!("{}\n", out.trim())
}

fn absolute_links(dir: &str, line: &str) -> String {
    let mut parts = line.split("](");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out.push_str("](");
        let target = part.split(')').next().unwrap_or_default();
        if ["http:", "https:", "mailto:", "#"]
            .iter()
            .any(|p| target.starts_with(p))
        {
            out.push_str(part);
            continue;
        }
        let (mut base, mut rest) = (dir, part);
        while let Some(up) = rest.strip_prefix("../") {
            base = base.rsplit_once('/').map_or("", |(parent, _)| parent);
            rest = up;
        }
        out.push_str(REPO);
        if !base.is_empty() {
            out.push_str(base);
            out.push('/');
        }
        out.push_str(rest);
    }
    out
}
