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

/// What a session's row of a task says about outside content: its handle (`mcp-…` for an MCP
/// session), the agent tool it runs if known, the kinds it reported, and whether its
/// session-start hook said the outside hook is installed beside it (`outside_hook`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionOutside {
    pub session: String,
    pub tool: Option<String>,
    pub kinds: Vec<String>,
    pub outside_hook: bool,
}

impl SessionOutside {
    fn mcp(&self) -> bool {
        self.session.starts_with("mcp-")
    }

    fn covered_tool(&self) -> bool {
        self.tool
            .as_deref()
            .is_some_and(|t| COVERED_TOOLS.contains(&t))
    }

    /// A hook session whose outside hook is known to report.
    fn hook_covered(&self) -> bool {
        !self.mcp() && self.covered_tool() && self.outside_hook
    }
}

/// Who wrote a record to a task, as far as `outside` goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrittenBy<'a> {
    /// A hook-keyed session (`.av-task`'s): `av record`, `submit`, `handoff`, the Stop draft.
    Session(&'a str),
    /// An MCP session; `claude_code` when its client named itself Claude Code.
    Mcp { claude_code: bool },
    /// No session av can tie to the task: a person, a reviewer of another task, raw HTTP.
    Unknown,
}

/// A record's `outside` from every session of its task and its writer; `lost` when the writer
/// said a hook's report did not reach av.
///
/// - the kinds any session of the task reported, sorted and each once, when there are any;
/// - else `Some([])` (nothing outside read) only when no report was lost, the writer is
///   covered (its own hook session runs a covered tool with the outside hook installed; an MCP
///   writer is Claude Code and the task has such a hook session), and so is every other session
///   of the task (an MCP one counts when it is Claude Code's);
/// - else `None`, unknown. A wrong `[]` is the failure this guards against.
pub fn outside_of(
    sessions: &[SessionOutside],
    writer: WrittenBy,
    lost: bool,
) -> Option<Vec<String>> {
    let mut kinds: Vec<String> = sessions.iter().flat_map(|s| s.kinds.clone()).collect();
    kinds.sort();
    kinds.dedup();
    if !kinds.is_empty() {
        return Some(kinds);
    }
    if lost {
        return None;
    }
    let any_hook = sessions.iter().any(SessionOutside::hook_covered);
    let covered = |s: &SessionOutside| match s.mcp() {
        true => s.covered_tool() && any_hook,
        false => s.hook_covered(),
    };
    let writer_covered = match writer {
        WrittenBy::Session(id) => sessions.iter().any(|s| s.session == id && s.hook_covered()),
        WrittenBy::Mcp { claude_code } => claude_code && any_hook,
        WrittenBy::Unknown => false,
    };
    (writer_covered && sessions.iter().all(covered)).then(Vec::new)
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

    fn s(session: &str, tool: Option<&str>, kinds: &[&str], hook: bool) -> SessionOutside {
        SessionOutside {
            session: session.to_owned(),
            tool: tool.map(str::to_owned),
            kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
            outside_hook: hook,
        }
    }

    const CC: Option<&str> = Some("claude-code");

    #[test]
    fn kinds_from_any_session_of_the_task_win() {
        let after_compaction = [s("old", CC, &["web"], true), s("new", CC, &[], true)];
        assert_eq!(
            outside_of(&after_compaction, WrittenBy::Session("new"), false),
            Some(vec!["web".to_owned()])
        );
        let mixed = [
            s("a", Some("codex"), &["download"], false),
            s("b", None, &["mcp", "download"], false),
        ];
        assert_eq!(
            outside_of(&mixed, WrittenBy::Unknown, true),
            Some(vec!["download".to_owned(), "mcp".to_owned()])
        );
    }

    #[test]
    fn none_seen_needs_a_covered_writer_and_covered_sessions_and_nothing_lost() {
        let one = [s("s-1", CC, &[], true)];
        assert_eq!(
            outside_of(&one, WrittenBy::Session("s-1"), false),
            Some(vec![])
        );
        assert_eq!(
            outside_of(&one, WrittenBy::Session("s-1"), true),
            None,
            "a report was lost"
        );
        assert_eq!(
            outside_of(&one, WrittenBy::Session("s-9"), false),
            None,
            "unheard of"
        );
        assert_eq!(outside_of(&one, WrittenBy::Unknown, false), None);
        assert_eq!(outside_of(&[], WrittenBy::Session("s-1"), false), None);
        let old_install = [s("s-1", CC, &[], false)];
        assert_eq!(
            outside_of(&old_install, WrittenBy::Session("s-1"), false),
            None
        );
        let codex = [s("s-1", Some("codex"), &[], true)];
        assert_eq!(outside_of(&codex, WrittenBy::Session("s-1"), false), None);
        let mixed = [
            s("s-1", CC, &[], true),
            s("s-2", Some("cursor"), &[], false),
        ];
        assert_eq!(outside_of(&mixed, WrittenBy::Session("s-1"), false), None);
    }

    #[test]
    fn an_mcp_writer_is_covered_only_as_claude_code_beside_a_covered_hook_session() {
        let task = [s("s-1", CC, &[], true), s("mcp-0123", CC, &[], false)];
        assert_eq!(
            outside_of(&task, WrittenBy::Mcp { claude_code: true }, false),
            Some(vec![])
        );
        assert_eq!(
            outside_of(&task, WrittenBy::Mcp { claude_code: false }, false),
            None
        );
        let codex_over_mcp = [
            s("s-1", CC, &[], true),
            s("mcp-4567", Some("codex"), &[], false),
        ];
        assert_eq!(
            outside_of(&codex_over_mcp, WrittenBy::Session("s-1"), false),
            None
        );
        assert_eq!(
            outside_of(&codex_over_mcp, WrittenBy::Mcp { claude_code: true }, false),
            None
        );
        let mcp_only = [s("mcp-0123", CC, &[], false)];
        assert_eq!(
            outside_of(&mcp_only, WrittenBy::Mcp { claude_code: true }, false),
            None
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
