//! Which files are agent rule files: what `av init`'s seed reads and `av check-rules` checks.

/// Who writes the notes the seed makes of rule files; no agent should use the name.
pub const AUTHOR: &str = "rules";

const ROOT_FILES: [&str; 6] = [
    "CLAUDE.md",
    "AGENTS.md",
    "GEMINI.md",
    ".cursorrules",
    ".windsurfrules",
    ".github/copilot-instructions.md",
];

/// `path` is relative to the repository root, `/`-separated.
pub fn is_rule_file(path: &str) -> bool {
    if ROOT_FILES.contains(&path) {
        return true;
    }
    if let Some(rest) = path.strip_prefix(".cursor/rules/") {
        return rest.ends_with(".mdc") || rest.ends_with(".md");
    }
    matches!(path.rsplit('/').next(), Some("CLAUDE.md" | "AGENTS.md"))
}

#[cfg(test)]
mod tests {
    use super::is_rule_file;

    #[test]
    fn rule_files_are_known_names_only() {
        for p in [
            "CLAUDE.md",
            "AGENTS.md",
            "GEMINI.md",
            ".cursorrules",
            ".windsurfrules",
            ".github/copilot-instructions.md",
            ".cursor/rules/a/b.mdc",
            ".cursor/rules/x.md",
            "crates/x/AGENTS.md",
            "crates/x/CLAUDE.md",
        ] {
            assert!(is_rule_file(p), "{p}");
        }
        for p in [
            "README.md",
            "docs/GEMINI.md",
            "docs/.cursorrules",
            ".cursor/rules/x.txt",
            "MYCLAUDE.md",
        ] {
            assert!(!is_rule_file(p), "{p}");
        }
    }
}
