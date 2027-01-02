//! `av pr-check`: what the repository's memory holds about the files a diff touches, as one
//! Markdown block for a pull request. Needs no task, so it works on anyone's branch. The CLI
//! reads the diff with git; the daemon only answers `records/at` for each file, with no session.

use std::path::Path;
use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::client::{CliError, Result};
use crate::notes::{clip, code, hide_homes, one_line};

pub const START: &str = "<!-- margincode:check v1 -->";
pub const END: &str = "<!-- /margincode:check -->";
/// Most characters of a record's author (an agent's name) in a line.
const MAX_AUTHOR_CHARS: usize = 64;
/// Anchor symbols named on a record's line; the rest are counted.
const MAX_SYMBOLS: usize = 3;
/// Most bytes of the block. GitHub refuses a comment over 65,536 characters; a UTF-8 byte count
/// is never below the character count (nor the UTF-16 one), and the rest is margin.
const MAX_COMMENT_BYTES: usize = 60_000;

/// A changed file: its path at the head (its old path when deleted), the path it was renamed
/// from, and whether the change deletes it.
#[derive(Debug, PartialEq)]
pub struct Changed {
    pub path: String,
    pub old: Option<String>,
    pub deleted: bool,
}

/// A `--base` or `--head` for git: not empty, and not read as an option (`--output=FILE`).
pub fn git_ref(raw: &str) -> std::result::Result<String, String> {
    if raw.trim().is_empty() {
        Err("a revision may not be empty".to_owned())
    } else if raw.starts_with('-') {
        Err(format!("{raw:?} is not a revision (it starts with '-')"))
    } else {
        Ok(raw.to_owned())
    }
}

/// `git diff --name-status -z` output: `STATUS\0PATH\0`, or `R…\0OLD\0NEW\0` for a rename
/// (`C…` for a copy, whose source is not this change's). Also how many entries were skipped
/// because a path is not UTF-8.
pub fn parse_name_status(out: &[u8]) -> (Vec<Changed>, usize) {
    let mut fields = out.split(|b| *b == 0).filter(|f| !f.is_empty());
    let (mut changed, mut unreadable) = (vec![], 0);
    while let Some(status) = fields.next() {
        let status = String::from_utf8_lossy(status);
        let two = status.starts_with('R') || status.starts_with('C');
        let first = fields.next();
        let (path, old) = if two {
            (fields.next(), first.filter(|_| status.starts_with('R')))
        } else {
            (first, None)
        };
        let Some(path) = path else { break };
        let old = old.map(std::str::from_utf8).transpose();
        match (std::str::from_utf8(path), old) {
            (Ok(path), Ok(old)) => changed.push(Changed {
                path: path.to_owned(),
                old: old.map(str::to_owned),
                deleted: status.starts_with('D'),
            }),
            _ => unreadable += 1,
        }
    }
    (changed, unreadable)
}

/// The files `base...head` adds, copies, deletes, modifies or renames, read in the git checkout
/// `dir`, and how many were skipped for a path that is not UTF-8.
pub fn changed_files(dir: &Path, base: &str, head: &str) -> Result<(Vec<Changed>, usize)> {
    let range = format!("{base}...{head}");
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "diff",
            "--name-status",
            "-z",
            "-M",
            "--diff-filter=ACDMR",
            &range,
            "--",
        ])
        .output()
        .map_err(|e| CliError::Local(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(CliError::Local(format!(
            "git diff {range} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(parse_name_status(&out.stdout))
}

/// What the daemon answered for one changed file (its path, and the path it was renamed from):
/// the answers' `items`, and how many records their token cap left out.
pub struct Found<'a> {
    pub file: &'a Changed,
    pub items: Vec<Value>,
    pub left_out: usize,
}

/// One record the block shows, under the first changed file it was found at.
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub author: String,
    pub file: String,
    /// The record's anchor symbols in that file.
    pub symbols: Vec<String>,
    pub draft: bool,
    /// Its writer had read outside content first.
    pub outside: bool,
    pub disputed: bool,
    /// Its dispute ended when the code it rested on changed.
    pub was_disputed: bool,
    pub stale: bool,
    pub changed: bool,
    pub overruled_by: Vec<String>,
    pub origin: Option<String>,
}

const KINDS: [(&str, &str); 3] = [
    ("attempt", "Dead ends recorded here"),
    ("decision", "Decisions"),
    ("note", "Notes"),
];

/// How many records of the kinds the block lists a `records/at` answer's cap left out (its
/// `left_out` counts every kind).
pub fn listed_left_out(at: &Value) -> usize {
    KINDS
        .iter()
        .map(|(k, _)| at["left_out"][k].as_u64().unwrap_or(0) as usize)
        .sum()
}

/// `message` as a GitHub Actions `::warning::` line (`%`, CR and LF escaped as the runner wants).
pub fn workflow_warning(message: &str) -> String {
    let escaped = message
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    format!("::warning::{escaped}")
}

/// The records to show, dead ends first, then decisions, then notes, each kind in the diff's file
/// order. A record anchored to several changed files is shown once, under the first.
pub fn collect(found: &[Found]) -> Vec<Shown> {
    let mut shown: Vec<Shown> = vec![];
    for Found { file, items, .. } in found {
        for item in items {
            let s = |k: &str| item[k].as_str().unwrap_or_default().to_owned();
            let flag = |k: &str| item[k].as_bool().unwrap_or(false);
            let kind = s("kind");
            if !KINDS.iter().any(|(k, _)| *k == kind) || shown.iter().any(|r| r.id == s("id")) {
                continue;
            }
            let here = |p: &str| p == file.path || file.old.as_deref() == Some(p);
            let symbols = item["anchors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| here(a["path"].as_str().unwrap_or_default()))
                .filter_map(|a| a["symbol"].as_str().filter(|x| !x.is_empty()))
                .map(str::to_owned)
                .collect();
            shown.push(Shown {
                id: s("id"),
                kind,
                summary: s("summary"),
                author: s("author"),
                file: file.path.clone(),
                symbols,
                draft: flag("draft"),
                outside: flag("outside"),
                disputed: flag("disputed"),
                was_disputed: flag("was_disputed"),
                stale: flag("stale"),
                changed: flag("changed"),
                overruled_by: item["overruled_by"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                origin: item["origin"].as_str().map(str::to_owned),
            });
        }
    }
    shown.sort_by_key(|r| KINDS.iter().position(|(k, _)| *k == r.kind));
    shown
}

/// The record's caveats, as the pack marks them: a reader should not take it at face value.
fn caveats(r: &Shown) -> String {
    let mut out = String::new();
    if r.draft {
        out.push_str(margincode_core::standing::DRAFT_MARK);
    }
    if r.outside {
        out.push_str(margincode_core::standing::OUTSIDE_MARK);
    }
    if r.disputed {
        out.push_str(" (disputed)");
    } else if r.was_disputed {
        out.push_str(&margincode_core::standing::was_disputed_mark(Some(Default::default())).0);
    }
    if r.stale {
        out.push_str(" (its anchor is gone)");
    } else if r.changed {
        out.push_str(" (code changed since recorded)");
    }
    if !r.overruled_by.is_empty() {
        out.push_str(&format!(
            " (overruled by {})",
            one_line(&r.overruled_by.join(", "))
        ));
    }
    match r.origin.as_deref() {
        Some(git) if git.starts_with("git ") => {
            out.push_str(&format!(" (mined from {})", one_line(git)))
        }
        Some("open") => out.push_str(" (task still open)"),
        Some(state) => out.push_str(&format!(" (task {})", one_line(state))),
        None => {}
    }
    out
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// How much of the change was read: `files` it touches, of which the first `looked_up` were
/// read and `unreadable` (counted in `files`) have a path that is not UTF-8.
pub struct Scope {
    pub files: usize,
    pub looked_up: usize,
    pub unreadable: usize,
}

/// The block for `shown`, from what was `found`, at most `MAX_COMMENT_BYTES`: records are
/// dropped from the end (notes first, dead ends last) until it fits, and it says how many.
/// Ends with a newline.
pub fn render(shown: &[Shown], found: &[Found], scope: &Scope) -> String {
    let mut n = shown.len();
    loop {
        let block = render_first(shown, n, found, scope);
        if block.len() <= MAX_COMMENT_BYTES || n == 0 {
            return block;
        }
        let over = block.len() - MAX_COMMENT_BYTES;
        let mut freed = 0;
        while n > 0 && freed < over {
            n -= 1;
            freed += record_line(&shown[n]).len() + 1;
        }
    }
}

fn record_line(r: &Shown) -> String {
    let symbols = if r.symbols.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = r
            .symbols
            .iter()
            .take(MAX_SYMBOLS)
            .map(|x| format!("`{}`", code(x)))
            .collect();
        let more = r.symbols.len().saturating_sub(MAX_SYMBOLS);
        let more = if more > 0 {
            format!(" +{more} more")
        } else {
            String::new()
        };
        format!(" · {}{more}", list.join(", "))
    };
    format!(
        "- {}{} (`{}`, {}){symbols}",
        one_line(&r.summary),
        caveats(r),
        code(&r.id),
        one_line(&clip(
            &margincode_core::hidden::strip(&r.author),
            MAX_AUTHOR_CHARS
        ))
    )
}

/// The block with the first `n` of `shown`.
fn render_first(all: &[Shown], n: usize, found: &[Found], scope: &Scope) -> String {
    let shown = &all[..n];
    let too_big = all.len() - n;
    let total = scope.files;
    let left_out = total.saturating_sub(scope.looked_up);
    let files = if left_out > 0 {
        format!("the first {} of the {total} files", scope.looked_up)
    } else if total == 1 {
        "the file".to_owned()
    } else {
        format!("the {total} files")
    };
    let mut out = vec![START.to_owned()];
    let cut: Vec<&Found> = found.iter().filter(|f| f.left_out > 0).collect();
    if total == 0 || (all.is_empty() && cut.is_empty()) {
        out.push(if total == 0 {
            "Margincode: this change touches no files.".to_owned()
        } else {
            format!("Margincode: memory has nothing recorded about {files} this change touches.")
        });
        if left_out > 0 {
            out.push(not_looked_up(left_out, scope.unreadable));
        }
        out.push(END.to_owned());
        return out.join("\n") + "\n";
    }
    let mut with: Vec<&str> = shown.iter().map(|r| r.file.as_str()).collect();
    with.sort_unstable();
    with.dedup();
    let of_kind = |k: &str| shown.iter().filter(|r| r.kind == k).count();
    let kinds: Vec<String> = [
        ("attempt", "dead end", "dead ends"),
        ("decision", "decision", "decisions"),
        ("note", "note", "notes"),
    ]
    .iter()
    .filter(|(k, _, _)| of_kind(k) > 0)
    .map(|(k, one, many)| count(of_kind(k), one, many))
    .collect();
    out.push("### Margincode: what memory says about these files".to_owned());
    if !shown.is_empty() {
        out.push(String::new());
        let about = if total == 1 {
            "the file this change touches".to_owned()
        } else {
            format!("{} of {files} this change touches", with.len())
        };
        out.push(format!(
            "Memory has {} about {about}: {}.",
            count(shown.len(), "record", "records"),
            kinds.join(", ")
        ));
    }
    let deleted = |path: &str| found.iter().any(|f| f.file.deleted && f.file.path == path);
    for (kind, heading) in KINDS {
        if of_kind(kind) == 0 {
            continue;
        }
        out.push(String::new());
        out.push(format!("**{heading}**"));
        let mut file = "";
        for r in shown.iter().filter(|r| r.kind == kind) {
            if r.file != file {
                file = &r.file;
                out.push(String::new());
                if deleted(file) {
                    out.push(format!("`{}` (deleted in this change)", code(file)));
                } else {
                    out.push(format!("`{}`", code(file)));
                }
            }
            out.push(record_line(r));
        }
    }
    if !cut.is_empty() || too_big > 0 {
        out.push(String::new());
    }
    if too_big > 0 {
        out.push(format!(
            "_{} not shown: the comment would be over GitHub's size limit._",
            count(too_big, "more record", "more records")
        ));
    }
    if !cut.is_empty() {
        for f in cut {
            out.push(format!(
                "_{} on `{}` not shown: each file's answer is capped._",
                count(f.left_out, "more record", "more records"),
                code(&f.file.path)
            ));
        }
    }
    if left_out > 0 {
        out.push(String::new());
        out.push(not_looked_up(left_out, scope.unreadable));
    }
    out.push(String::new());
    out.push(
        "<sub>Written by `av pr-check` from the repository's memory. If this change makes one \
         wrong, correct it: `av record --kind note --summary \"…\" --supersedes rec:…`; \
         `av expand rec:…` prints one in full.</sub>"
            .to_owned(),
    );
    out.push(END.to_owned());
    hide_homes(&out.join("\n")) + "\n"
}

fn not_looked_up(n: usize, unreadable: usize) -> String {
    let why = if unreadable > 0 {
        format!(
            " ({} not UTF-8)",
            count(unreadable, "has a path that is", "have a path that is")
        )
    } else {
        String::new()
    };
    format!(
        "_{} not looked up{why}._",
        count(n, "more changed file was", "more changed files were")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn changed(path: &str) -> Changed {
        Changed {
            path: path.into(),
            old: None,
            deleted: false,
        }
    }

    fn found<'a>(file: &'a Changed, items: Vec<Value>) -> Found<'a> {
        Found {
            file,
            items,
            left_out: 0,
        }
    }

    fn scope(files: usize, looked_up: usize) -> Scope {
        Scope {
            files,
            looked_up,
            unreadable: 0,
        }
    }

    fn item(id: &str, kind: &str, summary: &str, anchors: Value, draft: bool) -> Value {
        json!({"id": id, "kind": kind, "summary": summary, "author": "claude",
               "anchors": anchors, "draft": draft})
    }

    #[test]
    fn name_status_takes_the_new_path_and_a_renames_old_one() {
        let out = b"M\0app/a.py\0R087\0old/b.py\0app/b.py\0A\0new file.py\0C100\0x.py\0y.py\0D\0gone.py\0M\0bad\xff.py\0";
        assert_eq!(
            parse_name_status(out),
            (
                vec![
                    changed("app/a.py"),
                    Changed {
                        path: "app/b.py".into(),
                        old: Some("old/b.py".into()),
                        deleted: false,
                    },
                    changed("new file.py"),
                    changed("y.py"),
                    Changed {
                        path: "gone.py".into(),
                        old: None,
                        deleted: true,
                    },
                ],
                1
            )
        );
        assert_eq!(parse_name_status(b""), (vec![], 0));
    }

    #[test]
    fn render_puts_dead_ends_first_grouped_by_file_and_counts_once() {
        let store = changed("pantry/store.py");
        let cli = Changed {
            path: "pantry/cli.py".into(),
            old: Some("pantry/main.py".into()),
            deleted: false,
        };
        let shared = item(
            "rec:b2000000",
            "decision",
            "Write to a temp file, then os.replace",
            json!([{"path": "pantry/store.py", "symbol": "save"},
                   {"path": "pantry/cli.py", "symbol": null}]),
            false,
        );
        let found = vec![
            found(
                &store,
                vec![
                    shared.clone(),
                    {
                        let mut x = item(
                            "rec:d4000000",
                            "decision",
                            "fsync is not needed",
                            json!([{"path": "pantry/store.py", "symbol": null}]),
                            false,
                        );
                        x["disputed"] = json!(true);
                        x
                    },
                    item(
                        "rec:c3000000",
                        "attempt",
                        "tried os.rename; fails on Windows <!-- x --> ask @alice",
                        json!([{"path": "pantry/store.py", "symbol": null}]),
                        false,
                    ),
                    item(
                        "rec:f6000000",
                        "review",
                        "missing a test",
                        json!([{"path": "pantry/store.py"}]),
                        false,
                    ),
                ],
            ),
            found(
                &cli,
                vec![
                    shared,
                    item(
                        "rec:e5000000",
                        "note",
                        "made the CLI quieter",
                        json!([{"path": "pantry/main.py", "symbol": "main"}]),
                        true,
                    ),
                ],
            ),
        ];
        let shown = collect(&found);
        assert_eq!(shown.len(), 4, "{shown:?}");
        let got = render(&shown, &found, &scope(3, 3));
        let want = [
            START,
            "### Margincode: what memory says about these files",
            "",
            "Memory has 4 records about 2 of the 3 files this change touches: 1 dead end, 2 decisions, 1 note.",
            "",
            "**Dead ends recorded here**",
            "",
            "`pantry/store.py`",
            "- tried os.rename; fails on Windows &lt;!-- x --&gt; ask @\u{2060}alice (`rec:c3000000`, claude)",
            "",
            "**Decisions**",
            "",
            "`pantry/store.py`",
            "- Write to a temp file, then os.replace (`rec:b2000000`, claude) · `save`",
            "- fsync is not needed (disputed) (`rec:d4000000`, claude)",
            "",
            "**Notes**",
            "",
            "`pantry/cli.py`",
            "- made the CLI quieter (draft, unchecked) (`rec:e5000000`, claude) · `main`",
            "",
            "<sub>Written by `av pr-check` from the repository's memory. If this change makes one wrong, correct it: `av record --kind note --summary \"…\" --supersedes rec:…`; `av expand rec:…` prints one in full.</sub>",
            END,
        ]
        .join("\n")
            + "\n";
        assert_eq!(got, want, "{got}");
    }

    #[test]
    fn nothing_found_is_one_line_and_left_out_files_are_said() {
        assert_eq!(
            render(&[], &[], &scope(3, 3)),
            format!(
                "{START}\nMargincode: memory has nothing recorded about the 3 files this change touches.\n{END}\n"
            )
        );
        assert!(render(&[], &[], &scope(1, 1)).contains("about the file this change"));
        assert_eq!(
            render(&[], &[], &scope(0, 0)),
            format!("{START}\nMargincode: this change touches no files.\n{END}\n")
        );
        assert!(render(&[], &[], &scope(25, 20)).contains("about the first 20 of the 25 files"));
        let a = changed("a.py");
        let found = vec![found(
            &a,
            vec![item("rec:1", "note", "x", json!([{"path": "a.py"}]), false)],
        )];
        let got = render(&collect(&found), &found, &scope(25, 20));
        assert!(
            got.contains(
                "1 record about 1 of the first 20 of the 25 files this change touches: 1 note."
            ),
            "{got}"
        );
        assert!(
            got.contains("_5 more changed files were not looked up._"),
            "{got}"
        );
        assert!(
            render(&collect(&found), &found, &scope(21, 20))
                .contains("_1 more changed file was not")
        );
        let unreadable = Scope {
            files: 4,
            looked_up: 1,
            unreadable: 3,
        };
        let got = render(&collect(&found), &found, &unreadable);
        assert!(
            got.contains(
                "_3 more changed files were not looked up (3 have a path that is not UTF-8)._"
            ),
            "{got}"
        );
    }

    #[test]
    fn caveats_truncation_and_deleted_files_are_said() {
        let gone = Changed {
            path: "app/old.py".into(),
            old: None,
            deleted: true,
        };
        let mut rec = item(
            "rec:a1000000",
            "attempt",
            "a cache here served stale names",
            json!([{"path": "app/old.py", "symbol": "load"}]),
            false,
        );
        rec["stale"] = json!(true);
        rec["overruled_by"] = json!(["art:1"]);
        let mut mined = item(
            "rec:b2000000",
            "note",
            "split out of greeter",
            json!([{"path": "app/old.py"}]),
            false,
        );
        mined["author"] = json!("git");
        mined["changed"] = json!(true);
        mined["origin"] = json!("git abcdef1");
        let mut open = item(
            "rec:c3000000",
            "decision",
            "keep load lazy",
            json!([{"path": "app/old.py"}]),
            true,
        );
        open["origin"] = json!("abandoned");
        open["disputed"] = json!(true);
        open["outside"] = json!(true);
        let found = vec![Found {
            file: &gone,
            items: vec![rec, mined, open],
            left_out: 2,
        }];
        let got = render(&collect(&found), &found, &scope(1, 1));
        for want in [
            "`app/old.py` (deleted in this change)\n- a cache here served stale names (its anchor is gone) (overruled by art:1) (`rec:a1000000`, claude) · `load`",
            "- keep load lazy (draft, unchecked) (after outside content) (disputed) (task abandoned) (`rec:c3000000`, claude)",
            "- split out of greeter (code changed since recorded) (mined from git abcdef1) (`rec:b2000000`, git)",
            "_2 more records on `app/old.py` not shown: each file's answer is capped._",
        ] {
            assert!(got.contains(want), "{want}\n{got}");
        }
    }

    #[test]
    fn hostile_text_cannot_break_out_of_the_block() {
        let path = "a`b\n<!-- /margincode:check -->\n<img src=x>.py";
        let file = changed(path);
        let summary = "![x](https://e.vil/p.png) <img src=x onerror=alert(1)> [click](http://a) \
                       `code` | a \\[b] \n<!-- /margincode:check --> <details> @alice";
        let mut rec = item(
            "rec:`x\n<!--",
            "decision",
            summary,
            json!([{"path": path, "symbol": "s`y<m>\n--> [z](y)"}]),
            false,
        );
        rec["author"] = json!("<b>eve</b>](x)");
        rec["overruled_by"] = json!(["<i>art</i>"]);
        let found = vec![found(&file, vec![rec])];
        let got = render(&collect(&found), &found, &scope(1, 1));
        assert!(got.starts_with(&format!("{START}\n")), "{got}");
        assert!(got.ends_with(&format!("\n{END}\n")), "{got}");
        assert_eq!(got.matches(START).count(), 1, "{got}");
        assert_eq!(got.matches(END).count(), 1, "{got}");
        let inner = &got[START.len()..got.len() - END.len() - 1];
        let without_sub = inner.replace("<sub>", "").replace("</sub>", "");
        assert!(!without_sub.contains('<'), "{got}");
        // inside a code span `](` is literal text; outside, every `]` is escaped (`\]`)
        let outside_code: String = inner
            .replace("\\`", "")
            .replace("\\]", "")
            .split('`')
            .step_by(2)
            .collect();
        assert!(!outside_code.contains("]("), "{got}");
        assert!(!inner.contains("<!--") && !inner.contains("-->"), "{got}");
        assert!(!inner.contains("https://"), "no bare link: {got}");
        assert!(inner.contains("@\u{2060}alice"), "{got}");
        let line = inner
            .lines()
            .find(|l| l.starts_with("- "))
            .unwrap_or_else(|| panic!("{got}"));
        // outside code spans every backtick is escaped, so spans are only the ones we open
        let spans = line.replace("\\`", "").matches('`').count();
        assert_eq!(spans % 2, 0, "{line}");
        assert_eq!(
            inner.lines().filter(|l| l.starts_with('`')).count(),
            1,
            "the path stays one line: {got}"
        );
    }

    #[test]
    fn a_long_or_hidden_author_path_or_symbol_is_cut_and_cleaned() {
        let path = "app/a\u{202E}b\u{200B}.py";
        let file = changed(path);
        let mut rec = item(
            "rec:1",
            "note",
            "x",
            json!([{"path": path, "symbol": "lo\u{2066}ad"}]),
            false,
        );
        rec["author"] = json!(format!("ev\u{202E}e{}", "n".repeat(500)));
        let found = vec![found(&file, vec![rec])];
        let got = render(&collect(&found), &found, &scope(1, 1));
        let line = got.lines().find(|l| l.starts_with("- ")).unwrap();
        assert!(
            line.ends_with(&format!(
                "(`rec:1`, eve{}…) · `load`",
                "n".repeat(MAX_AUTHOR_CHARS - 3)
            )),
            "{line}"
        );
        assert!(got.contains("`app/ab.py`"), "{got}");
    }

    #[test]
    fn a_record_line_shows_the_first_symbols_and_counts_the_rest() {
        let file = changed("a.py");
        let anchors: Vec<Value> = (0..5)
            .map(|i| json!({"path": "a.py", "symbol": format!("f{i}")}))
            .collect();
        let found = vec![found(
            &file,
            vec![item("rec:1", "note", "x", json!(anchors), false)],
        )];
        let got = render(&collect(&found), &found, &scope(1, 1));
        let line = got.lines().find(|l| l.starts_with("- ")).unwrap();
        assert!(line.ends_with(" · `f0`, `f1`, `f2` +2 more"), "{line}");
    }

    #[test]
    fn a_block_over_the_size_limit_drops_records_from_the_end_and_says_so() {
        let file = changed("a.py");
        let long = format!("{} [x]", "<b>".repeat(60));
        let items: Vec<Value> = (0..400)
            .map(|i| {
                let kind = if i < 10 { "attempt" } else { "note" };
                let mut x = item(
                    &format!("rec:{i:08}"),
                    kind,
                    &long,
                    json!([{"path": "a.py"}]),
                    false,
                );
                x["author"] = json!("a".repeat(500));
                x
            })
            .collect();
        let found = vec![found(&file, items)];
        let shown = collect(&found);
        let got = render(&shown, &found, &scope(1, 1));
        assert!(got.len() <= MAX_COMMENT_BYTES, "{}", got.len());
        assert!(got.len() > MAX_COMMENT_BYTES - 2_000, "{}", got.len());
        let listed = got.lines().filter(|l| l.starts_with("- ")).count();
        assert!(listed > 10 && listed < 400, "{listed}");
        assert!(
            got.contains(&format!(
                "_{} not shown: the comment would be over GitHub's size limit._",
                count(400 - listed, "more record", "more records")
            )),
            "{got}"
        );
        assert_eq!(
            got.lines().filter(|l| l.contains("rec:0000000")).count(),
            10,
            "dead ends stay"
        );
        assert!(got.ends_with(&format!("\n{END}\n")));
    }

    #[test]
    fn a_file_whose_records_were_all_cut_still_says_so() {
        let file = changed("a.py");
        let found = vec![Found {
            file: &file,
            items: vec![],
            left_out: 3,
        }];
        let got = render(&collect(&found), &found, &scope(2, 2));
        assert!(
            got.contains("_3 more records on `a.py` not shown: each file's answer is capped._"),
            "{got}"
        );
        assert!(!got.contains("Memory has 0"), "{got}");
        assert!(!got.contains("nothing recorded"), "{got}");
    }

    #[test]
    fn only_the_kinds_the_block_lists_count_as_left_out() {
        let at = json!({"left_out": {"decision": 2, "note": 1, "review": 4, "handoff": 1}});
        assert_eq!(listed_left_out(&at), 3);
        assert_eq!(listed_left_out(&json!({})), 0);
    }

    #[test]
    fn a_warning_for_a_workflow_is_escaped() {
        assert_eq!(
            workflow_warning("100% down\r\nnext"),
            "::warning::100%25 down%0D%0Anext"
        );
    }

    #[test]
    fn a_revision_that_git_would_read_as_an_option_is_refused() {
        assert!(git_ref("--output=/tmp/x").is_err());
        assert!(git_ref("-p").is_err());
        assert!(git_ref("").is_err() && git_ref("  ").is_err());
        assert_eq!(git_ref("origin/main").unwrap(), "origin/main");
    }
}
