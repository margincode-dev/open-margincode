//! `av pr-check`: what the repository's memory holds about the files a diff touches, as one
//! Markdown block for a pull request. Needs no task, so it works on anyone's branch. The CLI
//! reads the diff with git; the daemon only answers `records/at` for each file, with no session.

use std::path::Path;
use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::client::{CliError, Result};
use crate::notes::{hide_homes, one_line};

pub const START: &str = "<!-- margincode:check v1 -->";
pub const END: &str = "<!-- /margincode:check -->";

/// A changed file: its path at the head, and the path it was renamed from.
#[derive(Debug, PartialEq)]
pub struct Changed {
    pub path: String,
    pub old: Option<String>,
}

/// `git diff --name-status -z` output: `STATUS\0PATH\0`, or `R…\0OLD\0NEW\0` for a rename
/// (`C…` for a copy, whose source is not this change's).
pub fn parse_name_status(out: &str) -> Vec<Changed> {
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    let mut changed = vec![];
    while let Some(status) = fields.next() {
        let two = status.starts_with('R') || status.starts_with('C');
        let first = fields.next();
        let (path, old) = if two {
            (fields.next(), first.filter(|_| status.starts_with('R')))
        } else {
            (first, None)
        };
        if let Some(path) = path {
            changed.push(Changed {
                path: path.to_owned(),
                old: old.map(str::to_owned),
            });
        }
    }
    changed
}

/// The files `base...head` adds, copies, modifies or renames, read in the git checkout `dir`.
pub fn changed_files(dir: &Path, base: &str, head: &str) -> Result<Vec<Changed>> {
    let range = format!("{base}...{head}");
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "diff",
            "--name-status",
            "-z",
            "-M",
            "--diff-filter=ACMR",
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
    Ok(parse_name_status(&String::from_utf8_lossy(&out.stdout)))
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
    pub disputed: bool,
}

const KINDS: [(&str, &str); 3] = [
    ("attempt", "Dead ends recorded here"),
    ("decision", "Decisions"),
    ("note", "Notes"),
];

/// The records to show, dead ends first, then decisions, then notes, each kind in the diff's file
/// order: `found` holds, per changed file, the `items` of each `records/at` answer for it (its
/// path, and the path it was renamed from). A record anchored to several changed files is shown
/// once, under the first.
pub fn collect(found: &[(&Changed, Vec<Value>)]) -> Vec<Shown> {
    let mut shown: Vec<Shown> = vec![];
    for (file, items) in found {
        for item in items {
            let s = |k: &str| item[k].as_str().unwrap_or_default().to_owned();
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
                draft: item["draft"].as_bool().unwrap_or(false),
                disputed: item["disputed"].as_bool().unwrap_or(false),
            });
        }
    }
    shown.sort_by_key(|r| KINDS.iter().position(|(k, _)| *k == r.kind));
    shown
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The block for `shown`, from a change of `total` files of which the first `looked_up` were
/// read. Ends with a newline.
pub fn render(shown: &[Shown], total: usize, looked_up: usize) -> String {
    let left_out = total.saturating_sub(looked_up);
    let files = if left_out > 0 {
        format!("the first {looked_up} of the {total} files")
    } else if total == 1 {
        "the file".to_owned()
    } else {
        format!("the {total} files")
    };
    let mut out = vec![START.to_owned()];
    if total == 0 {
        out.push("Margincode: this change touches no files.".to_owned());
        out.push(END.to_owned());
        return out.join("\n") + "\n";
    }
    if shown.is_empty() {
        out.push(format!(
            "Margincode: memory has nothing recorded about {files} this change touches."
        ));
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
                out.push(format!("`{file}`"));
            }
            let mut mark = String::new();
            if r.draft {
                mark.push_str(margincode_core::standing::DRAFT_MARK);
            }
            if r.disputed {
                mark.push_str(" (disputed)");
            }
            let symbols = if r.symbols.is_empty() {
                String::new()
            } else {
                let list: Vec<String> = r.symbols.iter().map(|x| format!("`{x}`")).collect();
                format!(" · {}", list.join(", "))
            };
            out.push(format!(
                "- {}{mark} (`{}`, {}){symbols}",
                one_line(&r.summary),
                r.id,
                one_line(&r.author)
            ));
        }
    }
    if left_out > 0 {
        out.push(String::new());
        out.push(format!(
            "_{} not looked up._",
            count(left_out, "more changed file was", "more changed files were")
        ));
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn changed(path: &str) -> Changed {
        Changed {
            path: path.into(),
            old: None,
        }
    }

    fn item(id: &str, kind: &str, summary: &str, anchors: Value, draft: bool) -> Value {
        json!({"id": id, "kind": kind, "summary": summary, "author": "claude",
               "anchors": anchors, "draft": draft})
    }

    #[test]
    fn name_status_takes_the_new_path_and_a_renames_old_one() {
        let out = "M\0app/a.py\0R087\0old/b.py\0app/b.py\0A\0new file.py\0C100\0x.py\0y.py\0";
        assert_eq!(
            parse_name_status(out),
            vec![
                changed("app/a.py"),
                Changed {
                    path: "app/b.py".into(),
                    old: Some("old/b.py".into())
                },
                changed("new file.py"),
                changed("y.py"),
            ]
        );
        assert!(parse_name_status("").is_empty());
    }

    #[test]
    fn render_puts_dead_ends_first_grouped_by_file_and_counts_once() {
        let store = changed("pantry/store.py");
        let cli = Changed {
            path: "pantry/cli.py".into(),
            old: Some("pantry/main.py".into()),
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
            (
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
            (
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
        let got = render(&shown, 3, 3);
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
            render(&[], 3, 3),
            format!(
                "{START}\nMargincode: memory has nothing recorded about the 3 files this change touches.\n{END}\n"
            )
        );
        assert!(render(&[], 1, 1).contains("about the file this change"));
        assert_eq!(
            render(&[], 0, 0),
            format!("{START}\nMargincode: this change touches no files.\n{END}\n")
        );
        assert!(render(&[], 25, 20).contains("about the first 20 of the 25 files"));
        let a = changed("a.py");
        let found = vec![(
            &a,
            vec![item("rec:1", "note", "x", json!([{"path": "a.py"}]), false)],
        )];
        let got = render(&collect(&found), 25, 20);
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
        assert!(render(&collect(&found), 21, 20).contains("_1 more changed file was not"));
    }
}
