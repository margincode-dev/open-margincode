//! Reading a repository's git history as knowledge: which commits say something worth keeping, and
//! the message as text an agent can use. Shared by the import's cold start (the daemon mines
//! commits into records, `av repo add --mine-history N`) and `margincode-bench mine` (commits as
//! retrieval tasks). Pure: callers walk the history their own way (jj-lib in the daemon, `git log`
//! in the bench) and ask these rules about each commit.

use std::sync::LazyLock;

use regex::Regex;

/// The author of every record mined from git history. Packs rank its records below what agents
/// wrote (`margincode-pack`'s `MINED_FACTOR`) and show their origin; no agent should use the name.
pub const MINED_AUTHOR: &str = "git";

pub fn is_mined(author_agent: &str) -> bool {
    author_agent == MINED_AUTHOR
}

/// A cleaned message shorter than this says too little to keep ("fix", "update tests").
pub const MIN_MESSAGE_CHARS: usize = 20;

static TRAILER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[A-Z][A-Za-z-]+: .*(@|https?://)|^(Co-Authored-By|Co-authored-by|Signed-off-by|Claude-Session|Change-Id|Reviewed-by|Acked-by|Reviewed-on|Tested-by|Av-Owner|Av-Reviewer|Av-Merged-By|Av-Head):",
    )
    .unwrap()
});
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").unwrap());
static HOUSEKEEPING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(merge|revert|bump|release|chore|docs?|style|ci|build|deps|format|fmt|lint|typo|wip)\b|^(update|upgrade) (dependency|dependencies|deps)|\b(typo|clippy|rustfmt|prettier|black|ruff|formatter|eslint)\b",
    )
    .unwrap()
});

/// The subject of a tidy-up that cannot have changed what the program does, alone or with the file
/// it was in. In doubt a commit keeps its note: "Drop unused columns from orders" may be a decision.
/// Kept out of `worth_mining`, whose commits are also the benchmark's tasks.
static TIDY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)^(
            (remove|delete|drop)\ ((an?|the|some|all)\ )?(
                unused\ (imports?|variables?) | dead\ code | commented.out\ code
              | stray\ (comments?|whitespace|prints?) | debug\ prints?
            )
          | (clean\ ?up|tidy(\ up)?)\ ((the|some|all)\ )?(code|notebooks?|imports?|whitespace)
          | fix\ (whitespace|indentation|(compiler|lint)\ warnings?)
          | (address|apply)\ ((the|some|all)\ )?((code\ )?review|pr)\ (comments|feedback|suggestions)
          | apply\ suggestions\ from\ code\ review
          | update\ (the\ )?(readme|changelog|\.gitignore|requirements\.txt)(\.\w+)?
        )(\ (in|from)\ \S*\w[./]\w\S*)?\.?$",
    )
    .unwrap()
});

/// Whether a commit tidied up and its message gives no more than that: no body (`text` is what
/// [`worth_mining`] kept) and a subject such as "Remove an unused import". No use to an agent.
pub fn only_tidied(text: &str) -> bool {
    !text.contains('\n') && TIDY.is_match(text)
}

/// A commit message as text: trailers, sign-offs and URLs dropped, blank runs collapsed, at most
/// `max_chars` bytes (cut at a character boundary).
pub fn clean_message(subject: &str, body: &str, max_chars: usize) -> String {
    let mut lines = vec![subject.trim().to_owned(), String::new()];
    for l in body.lines() {
        if TRAILER.is_match(l.trim()) {
            continue;
        }
        let l = URL.replace_all(l, "").trim_end().to_owned();
        if l.trim().is_empty() && lines.last().is_some_and(|p: &String| p.is_empty()) {
            continue;
        }
        lines.push(l);
    }
    let mut text = lines.join("\n").trim().to_owned();
    if text.len() > max_chars {
        let cut = text
            .char_indices()
            .map(|(i, c)| i + c.len_utf8())
            .take_while(|end| *end <= max_chars)
            .last()
            .unwrap_or(0);
        text.truncate(cut);
    }
    text
}

/// A commit that takes an earlier one back (`Revert "…"`): what was tried and did not stay.
pub fn undoes(subject: &str) -> bool {
    static UNDOES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^revert\b").unwrap());
    UNDOES.is_match(subject.trim())
}

/// The first sentence of a commit message's `body` that says why, by its words; English only.
pub fn reason(body: &str) -> Option<String> {
    static WHY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)\b(because|instead of|rather than|turned out|used to|broke|failed|regressed|to avoid|did not|didn['’]t)\b",
        )
        .unwrap()
    });
    static PARAGRAPH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\n\s*\n|\n\s*[-*] ").unwrap());
    static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?]\s+").unwrap());
    PARAGRAPH.split(body).find_map(|p| {
        let p = p.split_whitespace().collect::<Vec<_>>().join(" ");
        let p = p.trim_start_matches(['-', '*', ' ']);
        let mut from = 0;
        let ends = SENTENCE.find_iter(p).map(|m| (m.start() + 1, m.end()));
        ends.chain([(p.len(), p.len())]).find_map(|(end, next)| {
            let sentence = &p[from..end];
            from = next;
            WHY.is_match(sentence).then(|| sentence.to_owned())
        })
    })
}

/// Whether a subject looks like housekeeping (merges, reverts, version bumps, formatting, typos,
/// `wip`) rather than a change with a reason.
pub fn housekeeping(subject: &str) -> bool {
    HOUSEKEEPING.is_match(subject.trim())
}

pub fn split_message(description: &str) -> (&str, &str) {
    let d = description.trim_start();
    match d.split_once('\n') {
        Some((subject, body)) => (subject.trim_end(), body),
        None => (d.trim_end(), ""),
    }
}

/// `None` for a merge, a root commit, housekeeping, or a message too short to keep. A commit that
/// undoes another ([`undoes`]) is kept.
pub fn worth_mining(parents: usize, subject: &str, body: &str, max_chars: usize) -> Option<String> {
    if parents != 1 || (housekeeping(subject) && !undoes(subject)) {
        return None;
    }
    let text = clean_message(subject, body, max_chars);
    (text.chars().count() >= MIN_MESSAGE_CHARS).then_some(text)
}

pub fn clip_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_message_drops_trailers_and_links() {
        let g = clean_message(
            "Fix rounding in allocate",
            "\nCents were lost when splitting.\nSee https://example.com/issue/4\n\n\nCo-Authored-By: X <x@y>\nSigned-off-by: A <a@b>\nAv-Owner: claude\nAv-Merged-By: merger\nAv-Head: 5a5a\n",
            1500,
        );
        assert_eq!(
            g,
            "Fix rounding in allocate\n\nCents were lost when splitting.\nSee"
        );
    }

    #[test]
    fn clean_message_cuts_at_a_character_boundary() {
        let g = clean_message(&"é".repeat(30), "", 11);
        assert!(g.len() <= 11 && g.chars().all(|c| c == 'é'), "{g}");
    }

    #[test]
    fn housekeeping_subjects_are_recognized() {
        for s in [
            "Merge pull request #12 from x/y",
            "Bump serde from 1.0 to 1.1",
            "fix typo in README",
            "chore: tidy",
            "Run rustfmt",
            "wip",
            "docs: explain config",
        ] {
            assert!(housekeeping(s), "{s}");
        }
        for s in [
            "Cache parsed configs per process",
            "Fix rounding in allocate",
        ] {
            assert!(!housekeeping(s), "{s}");
        }
    }

    #[test]
    fn worth_mining_skips_merges_roots_housekeeping_and_short_messages() {
        let body = "\nWe parse TOML because the users already write it.";
        assert!(worth_mining(1, "Parse config files as TOML", body, 1500).is_some());
        assert!(worth_mining(2, "Parse config files as TOML", body, 1500).is_none());
        assert!(worth_mining(0, "Parse config files as TOML", body, 1500).is_none());
        assert!(worth_mining(1, "fmt", "", 1500).is_none());
        assert!(worth_mining(1, "Fix it", "", 1500).is_none(), "too short");
    }

    #[test]
    fn a_tidy_up_without_a_reason_says_nothing_an_agent_can_use() {
        for s in [
            "Remove an unused import",
            "remove unused variables in train.py",
            "Delete dead code",
            "Remove debug prints from src/train.py",
            "Clean up the notebook",
            "Fix compiler warnings",
            "Address review comments",
            "Apply suggestions from code review",
            "Update the README",
            "Update requirements.txt",
        ] {
            assert!(only_tidied(s), "{s}");
        }
        for s in [
            "Remove the cache: it served old prices",
            "Remove the unused index that slowed every write",
            "Clean up expired sessions at start-up",
            "Fix comments that vanish after a save",
            "Remove unused import\n\nIt pulled in 40 MB at start-up.",
            "Drop support for Python 3.8",
            "Fix formatting of prices",
            "Fix warnings for expired cards",
            "Fix lint warnings in the editor",
            "Drop unused columns from orders",
            "Delete dead accounts",
            "Remove debug endpoint",
            "Reformat prices on invoices",
            "Fix rounding in allocate",
            "Fix the import of old exports",
            "Sorting moved to the database",
            "Update prices once an hour, not on each visit",
        ] {
            assert!(!only_tidied(s), "{s}");
        }
    }

    #[test]
    fn a_commit_that_undoes_another_is_worth_mining() {
        let subject = "Revert \"Parse config files as YAML\"";
        assert!(undoes(subject) && housekeeping(subject));
        assert!(worth_mining(1, subject, "", 1500).is_some());
        assert!(worth_mining(2, subject, "", 1500).is_none(), "a merge");
        assert!(!undoes("Reverted charges show on the invoice"));
    }

    #[test]
    fn reason_is_the_first_sentence_that_says_why() {
        let body = "Configs are TOML now. We dropped YAML because\nanchors\nmade two files disagree. More.";
        assert_eq!(
            reason(body).as_deref(),
            Some("We dropped YAML because anchors made two files disagree.")
        );
        assert_eq!(
            reason("Two fixes:\n\n- Bump the limit\n- Retry twice instead of once\n").as_deref(),
            Some("Retry twice instead of once")
        );
        assert_eq!(
            reason("v1.2 failed to build.").as_deref(),
            Some("v1.2 failed to build.")
        );
        assert_eq!(reason("Add a button.\n\nMined from git commit abc."), None);
        assert_eq!(reason(""), None);
    }

    #[test]
    fn split_message_and_clip() {
        assert_eq!(split_message("subject\n\nbody\n"), ("subject", "\nbody\n"));
        assert_eq!(split_message("only\n"), ("only", ""));
        assert_eq!(clip_chars("abcdef", 4), "abc…");
        assert_eq!(clip_chars("abc", 4), "abc");
        assert!(is_mined(MINED_AUTHOR) && !is_mined("claude"));
    }
}
