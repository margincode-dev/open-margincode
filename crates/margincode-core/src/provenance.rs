//! Where a record came from: how the write reached the daemon (`source`) and whether the agent
//! session that wrote it had read content from outside the repository first (`outside`), which
//! is where injected instructions come from. Showing it reduces the risk of acting on such a
//! record; it prevents nothing.

/// The kinds of outside content a hook reports: a web fetch or search, another MCP server's
/// tool, a shell command that downloads.
pub const OUTSIDE_KINDS: [&str; 3] = ["download", "mcp", "web"];

/// The agent tools whose hooks report outside content, as `agent_sessions.tool` names them: a
/// session of one of them that reported nothing read nothing outside, as far as av knows.
pub const COVERED_TOOLS: [&str; 1] = ["claude-code"];

/// Longest MCP tool name kept with a mark.
pub const MAX_TOOL_NAME_CHARS: usize = 64;

/// What a session's row says about outside content: the agent tool it runs, if known, and the
/// kinds it reported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionOutside {
    pub tool: Option<String>,
    pub kinds: Vec<String>,
}

/// A record's `outside` from the sessions it may have been written in: their kinds, sorted and
/// each once, when any reported one; else empty when one of them runs a covered tool (its hooks
/// would have reported); else `None`, unknown.
pub fn outside_of(sessions: &[SessionOutside]) -> Option<Vec<String>> {
    let mut kinds: Vec<String> = sessions.iter().flat_map(|s| s.kinds.clone()).collect();
    kinds.sort();
    kinds.dedup();
    let covered = sessions.iter().any(|s| {
        s.tool
            .as_deref()
            .is_some_and(|t| COVERED_TOOLS.contains(&t))
    });
    (!kinds.is_empty() || covered).then_some(kinds)
}

/// An MCP tool's name as a hook sent it, for storage: only ASCII letters, digits and `_ - . :`
/// kept, at most `MAX_TOOL_NAME_CHARS`; `None` when nothing is left.
pub fn tool_name(name: &str) -> Option<String> {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_-.:".contains(*c))
        .take(MAX_TOOL_NAME_CHARS)
        .collect();
    (!kept.is_empty()).then_some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(tool: Option<&str>, kinds: &[&str]) -> SessionOutside {
        SessionOutside {
            tool: tool.map(str::to_owned),
            kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    #[test]
    fn unknown_none_seen_and_kinds_stay_apart() {
        assert_eq!(outside_of(&[]), None);
        assert_eq!(outside_of(&[s(Some("codex"), &[])]), None);
        assert_eq!(outside_of(&[s(None, &[])]), None);
        assert_eq!(outside_of(&[s(Some("claude-code"), &[])]), Some(vec![]));
        assert_eq!(
            outside_of(&[s(Some("codex"), &["web"]), s(None, &["mcp", "web"])]),
            Some(vec!["mcp".to_owned(), "web".to_owned()])
        );
    }

    #[test]
    fn a_tool_name_is_cut_to_plain_characters() {
        assert_eq!(
            tool_name("mcp__github__search").as_deref(),
            Some("mcp__github__search")
        );
        assert_eq!(tool_name("mcp__x\n__y z").as_deref(), Some("mcp__x__yz"));
        assert_eq!(tool_name(&"a".repeat(100)).unwrap().len(), 64);
        assert_eq!(tool_name("é\u{1}"), None);
    }
}
