//! Trust on first use for check commands. A repository's check command and its rules' checks are
//! stored in the daemon, and any holder of the shared token can change them, an agent too; `av`
//! runs them on this machine (`av validate`, `av runner`, `av bisect`). So before it runs one, it
//! looks the command up in `$AV_HOME/trusted-checks`, one line per approval: the daemon's URL,
//! the repository and the SHA-256 of the command's exact text. A command not there runs only once
//! a person at a terminal says yes; with no terminal (an agent, a hook, CI) it does not run.
//! `AV_TRUST_CHECKS=1` runs whatever the daemon says, for a machine set up for that on purpose.
//! This reduces the risk; an agent with a real terminal, or one that edits the file, gets past it.

use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::client::{CliError, Result};

const FILE: &str = "trusted-checks";
/// `1`: this machine runs whatever the daemon's check commands are, without asking.
pub const TRUST_ALL: &str = "AV_TRUST_CHECKS";

/// A command the daemon gave `av` to run.
pub struct Check {
    /// `repo check` (the settings' command) or a rule's handle (`conv:3`, `art:1`).
    pub name: String,
    pub command: String,
    /// `by ana at 2026-…`, when the daemon knows.
    pub changed: Option<String>,
}

impl Check {
    /// A check whose `check_changed_at` and `check_changed_by` are in `v`, when it has them.
    pub fn new(name: impl Into<String>, command: &str, v: &Value) -> Check {
        let changed = v["check_changed_at"].as_str().map(|at| {
            match v["check_changed_by"].as_str().filter(|b| !b.is_empty()) {
                Some(by) => format!("by {by} at {at}"),
                None => format!("at {at}"),
            }
        });
        Check {
            name: name.into(),
            command: command.to_owned(),
            changed,
        }
    }
}

pub fn file() -> PathBuf {
    crate::local::av_home().join(FILE)
}

fn on_terminal() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// `Ok` when every one of `checks` may run on this machine: approved before, approved now by a
/// person at the terminal, or `AV_TRUST_CHECKS=1`. Every command `av` runs that came from the
/// daemon passes here first.
pub fn gate(url: &str, repo: &str, checks: &[Check]) -> Result<()> {
    let all = std::env::var(TRUST_ALL).is_ok_and(|v| v.trim() == "1");
    gate_in(&file(), url, repo, checks, all, on_terminal(), &mut ask)
}

/// `av repo trust`: asks about every command of `checks` not approved yet; a terminal is needed.
pub fn approve(url: &str, repo: &str, checks: &[Check]) -> Result<usize> {
    if !on_terminal() {
        return Err(CliError::Local(
            "av repo trust asks a person: run it in a terminal".into(),
        ));
    }
    let new = unapproved(&file(), url, repo, checks).len();
    gate_in(&file(), url, repo, checks, false, true, &mut ask)?;
    Ok(new)
}

fn gate_in(
    file: &Path,
    url: &str,
    repo: &str,
    checks: &[Check],
    all: bool,
    terminal: bool,
    ask: &mut dyn FnMut(&str) -> bool,
) -> Result<()> {
    if all {
        return Ok(());
    }
    let new = unapproved(file, url, repo, checks);
    if new.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = new.iter().map(|c| c.name.as_str()).collect();
    if !terminal {
        return Err(CliError::Local(format!(
            "not run: the check command of repo {repo} ({}) is new or changed on this machine, \
             and a person must approve it once: `av repo trust {repo}` in a terminal",
            names.join(", ")
        )));
    }
    if !ask(&prompt(repo, &new)) {
        return Err(CliError::Local(format!(
            "not run: the check command of repo {repo} ({}) was not approved",
            names.join(", ")
        )));
    }
    let lines: String = new
        .iter()
        .map(|c| key(url, repo, &c.command) + "\n")
        .collect();
    append(file, &lines).map_err(|e| CliError::Local(format!("{}: {e}", file.display())))
}

fn unapproved<'a>(file: &Path, url: &str, repo: &str, checks: &'a [Check]) -> Vec<&'a Check> {
    let approved = std::fs::read_to_string(file).unwrap_or_default();
    let approved: std::collections::HashSet<&str> = approved.lines().collect();
    let mut seen = std::collections::HashSet::new();
    checks
        .iter()
        .filter(|c| {
            let k = key(url, repo, &c.command);
            !approved.contains(k.as_str()) && seen.insert(k)
        })
        .collect()
}

fn prompt(repo: &str, new: &[&Check]) -> String {
    let mut out = format!("av: new or changed check commands of repo {repo} on this machine:\n");
    for c in new {
        let shown = margincode_core::hidden::strip(&c.command);
        out.push_str(&format!("  {}", c.name));
        if let Some(changed) = &c.changed {
            out.push_str(&format!(" (changed {changed})"));
        }
        if shown.len() != c.command.len() {
            out.push_str(" (hidden characters were removed from what is shown)");
        }
        out.push_str(":\n");
        for line in shown.lines() {
            out.push_str(&format!("    {line}\n"));
        }
    }
    out.push_str(if new.len() == 1 {
        "Run this command on this machine? [y/N] "
    } else {
        "Run these commands on this machine? [y/N] "
    });
    out
}

fn append(file: &Path, lines: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        options.mode(0o600);
        let mut f = options.open(file)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(lines.as_bytes())
    }
    #[cfg(not(unix))]
    options.open(file)?.write_all(lines.as_bytes())
}

fn ask(prompt: &str) -> bool {
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

fn key(url: &str, repo: &str, command: &str) -> String {
    let hash: String = Sha256::digest(command.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let clean = |s: &str| s.trim_end_matches('/').replace(['\t', '\n', '\r'], " ");
    format!("{}\t{}\t{hash}", clean(url), clean(repo))
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:7420";

    fn check(name: &str, command: &str) -> Check {
        Check {
            name: name.into(),
            command: command.into(),
            changed: Some("by ana at 2026-12-01T00:00:00Z".into()),
        }
    }

    fn run(
        file: &Path,
        checks: &[Check],
        all: bool,
        terminal: bool,
        yes: bool,
    ) -> (Result<()>, Vec<String>) {
        let mut asked = vec![];
        let r = gate_in(file, URL, "demo", checks, all, terminal, &mut |p: &str| {
            asked.push(p.to_owned());
            yes
        });
        (r, asked)
    }

    #[test]
    fn a_new_command_without_a_terminal_is_refused_with_what_to_do() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let (r, asked) = run(
            &file,
            &[check("repo check", "make test")],
            false,
            false,
            true,
        );
        let msg = r.unwrap_err().to_string();
        assert!(asked.is_empty());
        assert!(msg.contains("av repo trust demo"), "{msg}");
        assert!(msg.contains("new or changed on this machine"), "{msg}");
        assert!(msg.contains("terminal"), "{msg}");
        assert!(
            !msg.contains(TRUST_ALL),
            "an agent is not told how to skip the gate: {msg}"
        );
        assert!(!file.exists());
    }

    #[test]
    fn a_yes_at_the_terminal_is_kept_by_url_repo_and_hash_and_not_asked_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("home").join(FILE);
        let checks = [check("repo check", "make test")];
        let (r, asked) = run(&file, &checks, false, true, true);
        r.unwrap();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].contains("make test") && asked[0].contains("demo"),
            "{}",
            asked[0]
        );
        assert!(asked[0].contains("by ana at"), "{}", asked[0]);
        assert!(
            asked[0].contains("Run this command on this machine? [y/N]"),
            "{}",
            asked[0]
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, format!("{}\n", key(URL, "demo", "make test")));
        assert!(
            !text.contains("make test"),
            "the text is not stored: {text}"
        );
        assert!(text.starts_with(&format!("{URL}\tdemo\t")), "{text}");
        assert_eq!(text.trim().rsplit('\t').next().unwrap().len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let (r, asked) = run(&file, &checks, false, false, false);
        r.unwrap();
        assert!(asked.is_empty(), "approved: runs without a terminal");
    }

    #[test]
    fn a_changed_command_another_repo_or_daemon_is_asked_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        run(
            &file,
            &[check("repo check", "make test")],
            false,
            true,
            true,
        )
        .0
        .unwrap();
        let (r, _) = run(
            &file,
            &[check("repo check", "make test ")],
            false,
            false,
            true,
        );
        assert!(r.is_err(), "one more character is a new command");
        let other = gate_in(
            &file,
            URL,
            "other",
            &[check("repo check", "make test")],
            false,
            false,
            &mut |_| true,
        );
        assert!(other.is_err());
        let elsewhere = gate_in(
            &file,
            "http://elsewhere:7420",
            "demo",
            &[check("repo check", "make test")],
            false,
            false,
            &mut |_| true,
        );
        assert!(elsewhere.is_err());
        let slash = gate_in(
            &file,
            &format!("{URL}/"),
            "demo",
            &[check("repo check", "make test")],
            false,
            false,
            &mut |_| true,
        );
        assert!(slash.is_ok(), "a trailing slash is the same daemon");
    }

    #[test]
    fn a_no_runs_nothing_and_keeps_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let (r, asked) = run(
            &file,
            &[check("repo check", "make test")],
            false,
            true,
            false,
        );
        assert_eq!(asked.len(), 1);
        assert!(r.is_err());
        assert!(!file.exists());
    }

    #[test]
    fn trust_all_runs_without_asking_or_keeping() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let (r, asked) = run(
            &file,
            &[check("repo check", "make test")],
            true,
            false,
            false,
        );
        r.unwrap();
        assert!(asked.is_empty());
        assert!(!file.exists());
    }

    #[test]
    fn one_prompt_lists_every_new_command_and_says_when_hidden_text_was_removed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        run(&file, &[check("conv:1", "true")], false, true, true)
            .0
            .unwrap();
        let checks = [
            check("conv:1", "true"),
            check("conv:2", "make lint"),
            check("art:1", "make\u{200B} test\u{202E}"),
        ];
        let (r, asked) = run(&file, &checks, false, true, true);
        r.unwrap();
        assert_eq!(asked.len(), 1);
        let p = &asked[0];
        assert!(!p.contains("conv:1"), "approved before: {p}");
        assert!(p.contains("conv:2") && p.contains("make lint"), "{p}");
        assert!(p.contains("make test"), "{p}");
        assert!(!p.contains('\u{200B}') && !p.contains('\u{202E}'), "{p}");
        assert!(p.contains("hidden characters were removed"), "{p}");
        assert!(
            p.contains("Run these commands on this machine? [y/N]"),
            "{p}"
        );
        let lines = std::fs::read_to_string(&file).unwrap();
        assert_eq!(lines.lines().count(), 3);
        assert!(
            lines.contains(&key(URL, "demo", "make\u{200B} test\u{202E}")),
            "the exact text's hash"
        );
    }
}
