//! Lexical signals from the goal text (Plan 6): search words for full-text code search, and the
//! identifiers a goal names outright (`human_readable_name`, `Packer::expand`, `readUrl()`),
//! which seed the pack like a focus does. Both work without the semantic layer.

use std::collections::BTreeSet;

const STOP: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "when", "should", "must", "not",
    "are", "was", "but", "its", "can", "has", "have", "will", "all", "any", "each", "use", "uses",
    "used", "add", "make", "fix", "new", "now", "also", "only", "than", "then", "there", "their",
    "them", "they", "what", "which", "who", "how", "out", "one", "two", "via", "per", "def",
    "self", "return", "none", "true", "false", "let", "mut", "pub", "const", "function", "import",
    "class", "str", "int", "bool", "string", "default", "instead", "still", "without", "keep",
    "while", "does", "doesn", "don", "get", "set", "test", "tests",
];

/// At most this many search words, in goal order; the store weighs each by IDF.
pub const MAX_TERMS: usize = 16;
pub const MAX_NAMED: usize = 8;

const FILE_EXTS: &[&str] = &[
    "py", "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "md", "toml", "json", "yaml", "yml",
];

/// Identifier-aware words: each alphanumeric run lowercased, plus its camelCase parts.
pub fn words(text: &str) -> Vec<String> {
    let mut out = vec![];
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        if raw.len() < 2 {
            continue;
        }
        let whole = raw.to_lowercase();
        let chars: Vec<char> = raw.chars().collect();
        let mut parts = vec![];
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let boundary = i > 0
                && c.is_uppercase()
                && (chars[i - 1].is_lowercase()
                    || chars.get(i + 1).is_some_and(|n| n.is_lowercase()));
            if boundary && !cur.is_empty() {
                parts.push(std::mem::take(&mut cur).to_lowercase());
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            parts.push(cur.to_lowercase());
        }
        out.push(whole.clone());
        if parts.len() > 1 {
            out.extend(parts.into_iter().filter(|p| p.len() >= 2 && *p != whole));
        }
    }
    out
}

/// The goal's search words: three letters or more, no stop words or bare numbers, each once.
pub fn goal_terms(goal: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    words(goal)
        .into_iter()
        .filter(|w| w.len() >= 3 && !STOP.contains(&w.as_str()) && !w.chars().all(char::is_numeric))
        .filter(|w| seen.insert(w.clone()))
        .collect()
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Identifiers the goal names: in backticks, or code-only shapes (snake_case, camelCase, `.`/`::` paths, `name(`).
/// Paths use `.` (the index's qname separator); file names (`core.py`) are left to full-text search.
pub fn named_identifiers(goal: &str) -> Vec<String> {
    let mut found: Vec<(String, bool)> = vec![];
    for (i, span) in goal.split('`').enumerate() {
        let quoted = i % 2 == 1;
        let chars: Vec<char> = span.chars().collect();
        let mut j = 0;
        while j < chars.len() {
            if !(chars[j].is_alphabetic() || chars[j] == '_') {
                j += 1;
                continue;
            }
            let start = j;
            loop {
                while j < chars.len() && ident_char(chars[j]) {
                    j += 1;
                }
                let sep = if chars.get(j) == Some(&'.') {
                    1
                } else if chars.get(j) == Some(&':') && chars.get(j + 1) == Some(&':') {
                    2
                } else {
                    0
                };
                if sep > 0
                    && chars
                        .get(j + sep)
                        .is_some_and(|c| c.is_alphabetic() || *c == '_')
                {
                    j += sep;
                    continue;
                }
                break;
            }
            // `margincode-store`, `bench/results/`, `--max-depth`: a word of a path, a crate or a
            // flag is not an identifier, and as one it seeds every symbol that shares the word.
            let fragment = |c: Option<&char>| matches!(c, Some('-' | '/'));
            if fragment(start.checked_sub(1).and_then(|s| chars.get(s))) || fragment(chars.get(j)) {
                continue;
            }
            let token: String = chars[start..j]
                .iter()
                .collect::<String>()
                .replace("::", ".");
            let call = chars.get(j) == Some(&'(');
            found.push((token, quoted || call));
        }
    }
    let mut seen = BTreeSet::new();
    found
        .into_iter()
        .filter(|(t, strong)| {
            let last = t.rsplit('.').next().unwrap_or(t);
            let file = FILE_EXTS.contains(&last);
            let camel = t
                .chars()
                .zip(t.chars().skip(1))
                .any(|(a, b)| a.is_lowercase() && b.is_uppercase());
            t.len() >= 4 && !file && (*strong || t.contains('_') || t.contains('.') || camel)
        })
        .map(|(t, _)| t)
        .filter(|t| seen.insert(t.to_lowercase()))
        .take(MAX_NAMED)
        .collect()
}

/// Files the goal names, by path or by file name alone (`pg.rs`, `crates/x/src/pg.rs`), quoted or not.
pub fn named_files(goal: &str) -> Vec<String> {
    path_like(goal)
        .into_iter()
        .filter(|t| {
            let last = t.rsplit('/').next().unwrap_or(t);
            last.rsplit_once('.')
                .is_some_and(|(stem, ext)| !stem.is_empty() && FILE_EXTS.contains(&ext))
        })
        .collect()
}

/// Words of the goal that could be a file, in any language (`src/Cart.java`, `Dockerfile` in
/// `deploy/Dockerfile`): only the project's own files tell which are.
pub fn path_like(goal: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    goal.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')))
        .map(|t| {
            t.trim_end_matches('.')
                .trim_start_matches("./")
                .trim_start_matches('/')
        })
        .filter(|t| t.contains(['.', '/']))
        .filter(|t| seen.insert(t.to_string()))
        .map(str::to_owned)
        .collect()
}

/// Whether `path` is the file `named` names: the same path, or one that ends with it.
pub fn names_file(named: &str, path: &str) -> bool {
    path == named || path.ends_with(&format!("/{named}"))
}

/// Whether a symbol is what a named identifier refers to: the whole qname, or its last segment
/// (or segments, for a dotted name), compared without case.
pub fn names_symbol(ident: &str, qname: &str) -> bool {
    let (i, q) = (ident.to_lowercase(), qname.to_lowercase());
    q == i || q.ends_with(&format!(".{i}"))
}

/// `names_symbol`, or `module.symbol` where the module part matches whole trailing segments of the file's
/// module path (qnames omit the module); `crate`, `self` and `super` are ignored.
pub fn names_symbol_at(ident: &str, qname: &str, path: &str) -> bool {
    if names_symbol(ident, qname) {
        return true;
    }
    let module = module_path(path);
    let (ident, qname) = (ident.to_lowercase(), qname.to_lowercase());
    ident.match_indices('.').any(|(i, _)| {
        let (prefix, rest) = (&ident[..i], &ident[i + 1..]);
        let prefix = prefix
            .trim_start_matches("crate.")
            .trim_start_matches("self.")
            .trim_start_matches("super.");
        rest == qname
            && !matches!(prefix, "crate" | "self" | "super")
            && (module == prefix || module.ends_with(&format!(".{prefix}")))
    })
}

/// `shop/pricing.py` → `shop.pricing`; a package's `__init__.py`, `mod.rs` or `index.ts` is the
/// package itself.
fn module_path(path: &str) -> String {
    let stem = path.rsplit_once('.').map_or(path, |(s, _)| s);
    let stem = ["/__init__", "/mod", "/index"]
        .iter()
        .find_map(|tail| stem.strip_suffix(tail))
        .unwrap_or(stem);
    stem.replace('/', ".").to_lowercase()
}

/// The name itself and, for a dotted name, what follows each dot (the module part is in no qname).
pub fn symbol_queries(ident: &str) -> Vec<&str> {
    std::iter::once(ident)
        .chain(ident.match_indices('.').map(|(i, _)| &ident[i + 1..]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_identifiers() {
        let w = words("parseHTTPRequest snake_case");
        for want in [
            "parsehttprequest",
            "parse",
            "http",
            "request",
            "snake",
            "case",
        ] {
            assert!(w.contains(&want.to_owned()), "{want} missing from {w:?}");
        }
    }

    #[test]
    fn goal_terms_drop_stop_words_and_repeats() {
        assert_eq!(
            goal_terms("Make the greeter add an exclamation mark, the greeter! 42"),
            vec!["greeter", "exclamation", "mark"]
        );
    }

    #[test]
    fn named_identifiers_are_what_only_code_would_say() {
        assert_eq!(
            named_identifiers(
                "Add `Parameter.spec` and deprecate human_readable_name; Packer::expand and \
                 readUrl() break, see core.py. Plain words like Parameter or e.g. stay out."
            ),
            vec![
                "Parameter.spec",
                "human_readable_name",
                "Packer.expand",
                "readUrl"
            ]
        );
        assert_eq!(
            named_identifiers("`spec`, `run`"),
            vec!["spec"],
            "short names are noise"
        );
        assert!(named_identifiers("Fix the bug when the path is empty").is_empty());
    }

    #[test]
    fn a_module_qualified_name_matches_the_symbol_in_that_module() {
        assert!(names_symbol_at(
            "pricing.line_total",
            "line_total",
            "shop/pricing.py"
        ));
        assert!(names_symbol_at(
            "shop.pricing.Cart.add",
            "Cart.add",
            "shop/pricing.py"
        ));
        assert!(names_symbol_at(
            "crate.pricing.line_total",
            "line_total",
            "src/pricing.rs"
        ));
        assert!(names_symbol_at(
            "pricing.line_total",
            "line_total",
            "pricing/__init__.py"
        ));
        assert!(names_symbol_at(
            "pricing.line_total",
            "line_total",
            "src/pricing/mod.rs"
        ));
        assert!(
            !names_symbol_at("billing.line_total", "line_total", "shop/pricing.py"),
            "another module's line_total"
        );
        assert!(
            !names_symbol_at("ricing.line_total", "line_total", "shop/pricing.py"),
            "whole path segments only"
        );
        assert!(
            !names_symbol_at("pricing.line_total", "Cart.line_total", "shop/pricing.py"),
            "the rest must be the whole qname"
        );
        assert!(
            names_symbol_at("Cart.add", "Cart.add", "x/anything.py"),
            "as before"
        );
    }

    #[test]
    fn a_dotted_name_also_searches_for_what_follows_each_dot() {
        assert_eq!(
            symbol_queries("shop.pricing.line_total"),
            vec![
                "shop.pricing.line_total",
                "pricing.line_total",
                "line_total"
            ]
        );
        assert_eq!(symbol_queries("format_name"), vec!["format_name"]);
    }

    /// The goal of the first pack filled with `main` functions (`docs/backlog.md`, 2026-11-24):
    /// the words of `margincode-store`, `main-task` and the paths took name slots, and the last
    /// two names it gave were cut.
    const SLUG_GOAL: &str = "A task's slug names its jj workspace. A title 'Main' or 'Default' \
        gives the slug `main` or `default`, which belong to the repo's own workspace, so the \
        start fails; a long title in a three-byte script such as Chinese gives a slug over the \
        100 bytes `margincode-vcs` allows a workspace name. Fix it in `margincode-store` \
        `pg.rs`: `create_task` takes its base slug from a new `task_slug` that wraps `slugify` \
        (unchanged, targets use it), cuts it to 89 bytes on a character boundary (the suffix \
        `-N` adds up to 11), trims a trailing `-`, and turns `main`/`default` into \
        `main-task`/`default-task`. ASCII titles keep their slugs. Tests in \
        `crates/margincode-store/tests/store.rs` and `crates/margincode-daemon/tests/api.rs`; \
        entries in `CHANGELOG.md` and `docs/backlog.md`. Workspace name rules: \
        `valid_component` and `task_workspace` in `crates/margincode-vcs/src/jj.rs`.";

    #[test]
    fn a_word_of_a_path_a_crate_or_a_flag_is_not_a_name() {
        assert_eq!(
            named_identifiers(SLUG_GOAL),
            vec![
                "main",
                "default",
                "create_task",
                "task_slug",
                "slugify",
                "valid_component",
                "task_workspace"
            ]
        );
        assert_eq!(
            named_identifiers(
                "a `margincode-bench` command beside `dream-freeze` in \
                 `crates/margincode-bench/src/dreamed.rs`, with and without `--conflicts`"
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn named_files_are_the_paths_and_file_names_the_goal_gives() {
        assert_eq!(
            named_files(SLUG_GOAL),
            vec![
                "pg.rs",
                "crates/margincode-store/tests/store.rs",
                "crates/margincode-daemon/tests/api.rs",
                "CHANGELOG.md",
                "docs/backlog.md",
                "crates/margincode-vcs/src/jj.rs"
            ]
        );
        assert_eq!(
            named_files("VERDICT_STATE in margincode-store dreams.rs (pg.rs), e.g. 9.0."),
            vec!["dreams.rs", "pg.rs"]
        );
        assert!(names_file("pg.rs", "crates/margincode-store/src/pg.rs"));
        assert!(names_file("src/pg.rs", "crates/margincode-store/src/pg.rs"));
        assert!(!names_file("g.rs", "crates/margincode-store/src/pg.rs"));
    }

    #[test]
    fn a_file_in_any_language_could_be_named() {
        let goal =
            "Fix the limits in `gson/src/NumberLimits.java`, version.rb and deploy/Dockerfile.";
        assert_eq!(
            path_like(goal),
            vec![
                "gson/src/NumberLimits.java",
                "version.rb",
                "deploy/Dockerfile"
            ]
        );
        assert!(named_files(goal).is_empty());
    }

    #[test]
    fn names_symbol_matches_whole_or_trailing_segments() {
        assert!(names_symbol(
            "human_readable_name",
            "Parameter.human_readable_name"
        ));
        assert!(names_symbol("Packer.expand", "Packer.expand"));
        assert!(names_symbol("parameter.SPEC", "Parameter.spec"));
        assert!(!names_symbol("name", "Parameter.human_readable_name"));
        assert!(!names_symbol("expand", "expander"));
    }
}
