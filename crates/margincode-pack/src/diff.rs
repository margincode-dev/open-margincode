//! Unified diffs, and a line-number-free patch signature that survives rebasing onto moved lines.

use similar::{ChangeTag, TextDiff};

const CONTEXT: usize = 3;

/// A unified diff of `old` → `new` with `a/<path>` and `b/<path>` headers; empty when equal.
pub fn unified_diff(path: &str, old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    TextDiff::from_lines(old, new)
        .unified_diff()
        .context_radius(CONTEXT)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string()
}

/// (removed, added) text per hunk, without line numbers or context: equal signatures make the same
/// edits wherever the edited lines sit.
pub fn patch_signature(base: &str, head: &str) -> Vec<(String, String)> {
    let diff = TextDiff::from_lines(base, head);
    diff.grouped_ops(0)
        .iter()
        .map(|group| {
            let (mut removed, mut added) = (String::new(), String::new());
            for op in group {
                for change in diff.iter_changes(op) {
                    match change.tag() {
                        ChangeTag::Delete => removed.push_str(change.value()),
                        ChangeTag::Insert => added.push_str(change.value()),
                        ChangeTag::Equal => {}
                    }
                }
            }
            (removed, added)
        })
        .collect()
}

/// The definitions (`margincode_core::definitions`) of `path` whose lines differ between `base`
/// and `head`, as `head` names them.
pub fn changed_definitions(path: &str, base: &str, head: &str) -> Vec<String> {
    let lines: Vec<_> = crate::assemble::line_ranges(base, head)
        .into_iter()
        .map(|(from, to)| from as usize..=to as usize)
        .collect();
    margincode_core::definitions::around(path, head, &lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_diff_has_headers_and_changed_lines() {
        let d = unified_diff("a.py", "x = 1\ny = 2\n", "x = 1\ny = 3\n");
        assert!(d.starts_with("--- a/a.py\n+++ b/a.py\n"), "{d}");
        assert!(d.contains("-y = 2\n+y = 3\n"), "{d}");
        assert_eq!(unified_diff("a.py", "same\n", "same\n"), "");
    }

    #[test]
    fn signature_ignores_where_the_edit_sits() {
        let edit = patch_signature("a\nb\nc\n", "a\nB\nc\n");
        let moved = patch_signature("new top\na\nb\nc\n", "new top\na\nB\nc\n");
        assert_eq!(edit, moved);
        assert_eq!(edit, vec![("b\n".into(), "B\n".into())]);
    }

    #[test]
    fn signature_tells_different_edits_and_hunk_counts_apart() {
        let one = patch_signature("a\nb\nc\nd\ne\nf\ng\n", "a\nB\nc\nd\ne\nf\ng\n");
        let two = patch_signature("a\nb\nc\nd\ne\nf\ng\n", "a\nB\nc\nd\ne\nF\ng\n");
        assert_ne!(one, two);
        assert_eq!(two.len(), 2);
        assert_ne!(one, patch_signature("a\nb\nc\n", "a\nX\nc\n"));
    }

    #[test]
    fn changed_definitions_names_what_was_edited_and_what_is_new() {
        let base = "def a():\n    return 1\n\n\ndef b():\n    return 2\n";
        let head = "def a():\n    return 3\n\n\ndef b():\n    return 2\n\n\ndef c():\n    pass\n";
        assert_eq!(changed_definitions("x.py", base, head), ["a", "c"]);
        assert!(changed_definitions("x.py", base, base).is_empty());
        assert_eq!(changed_definitions("x.py", "", base), ["a", "b"]);
    }
}
