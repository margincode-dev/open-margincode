//! `av clerk`: a second agent reads every note against one request before the first one writes
//! code. Agents given the notes themselves pass over a note about another function, or obey a
//! wrong one; the clerk does nothing but that comparison and hands over at most four points.
//! It runs in a folder of its own (so none of av's hooks run there), may only read the project and
//! write its two files, and is the person's own agent CLI: the daemon starts no process.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::client::{CliError, Client, Result};

const INSTRUCTIONS: &str = include_str!("../../../integrations/clerk/CLERK.md");

/// Most characters of notes handed over, newest first: about 50,000 tokens.
const MAX_NOTES_CHARS: usize = 200_000;

/// What `av hook prompt` says with `AV_CLERK=1`.
pub const ASK: &str = "If this message asks you to change code: before you edit, run `av clerk \
    \"<the request, word for word>\"` once, with a timeout of 5 minutes. It checks every note of \
    this project against the request and prints what bears on it.";

pub struct Clerk<'a> {
    pub repo: &'a str,
    pub request: &'a str,
    /// The checkout the clerk reads.
    pub checkout: &'a Path,
    pub timeout: Duration,
    pub model: &'a str,
    /// The person's own command; empty for Claude Code.
    pub cmd: &'a [String],
    pub clerk_dir: PathBuf,
}

fn local(e: impl std::fmt::Display) -> CliError {
    CliError::Local(e.to_string())
}

/// Whether a record of the export is one to follow or to learn from now.
fn stands(r: &Value) -> bool {
    let kind = r["kind"].as_str().unwrap_or_default();
    let abandoned = r["task"]["status"] == "abandoned" || !r["task"]["reverted_at"].is_null();
    let overruled = r["verdicts"].as_array().into_iter().flatten().any(|v| {
        v["state"] == "effective"
            && matches!(
                v["verdict"].as_str(),
                Some("outdated" | "duplicate" | "disputed" | "suspect" | "conflict")
            )
    });
    matches!(kind, "decision" | "attempt" | "note")
        && r["superseded_by"].is_null()
        && !overruled
        && !(kind == "decision" && abandoned)
}

/// The notes as the clerk reads them, numbered from 1, newest first, and how many did not fit.
fn numbered(records: &[Value], max: usize) -> (String, usize, usize) {
    let mut out = String::new();
    let standing: Vec<&Value> = records.iter().rev().filter(|r| stands(r)).collect();
    let mut given = 0;
    for r in &standing {
        let kind = r["kind"].as_str().unwrap_or_default();
        let at = &r["anchors"][0];
        let path = at["path"].as_str().unwrap_or_default();
        let place = match at["symbol"].as_str() {
            Some(symbol) => format!("{path}:{symbol}"),
            None => path.to_owned(),
        };
        let summary = r["summary"].as_str().unwrap_or_default();
        let mut note = format!("\n## {}. {kind} ({place})\n\n{summary}\n", given + 1);
        let body = r["body"].as_str().unwrap_or_default().trim();
        if !body.is_empty() {
            note.push_str(&format!("\n{body}\n"));
        }
        if out.len() + note.len() > max {
            break;
        }
        out.push_str(&note);
        given += 1;
    }
    (
        margincode_core::hidden::strip(&out).into_owned(),
        given,
        standing.len() - given,
    )
}

/// Fills `{name}` marks in one pass, so a mark inside a note or the request stays as it is.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match values.iter().find(|(name, _)| rest.starts_with(name)) {
            Some((name, value)) => {
                out.push_str(value);
                rest = &rest[name.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// What the coding agent reads, `None` when no note bears on the request.
fn handed_over(result: &str) -> Option<String> {
    let result = result.trim();
    if result.is_empty() || result.to_lowercase().starts_with("nothing") {
        return None;
    }
    Some(format!(
        "A colleague who knows this project read its earlier decisions against this request and \
         checked them in the code just now. What they found:\n\n{result}\n\nBuild it this way, \
         unless the request itself says otherwise. In your last message, name each earlier \
         decision you followed, so that the developer can say no."
    ))
}

fn records(client: &Client, repo: &str) -> Result<Vec<Value>> {
    let mut text = vec![];
    client.get_to(
        &format!("/v1/repos/{}/export?held=false", crate::urlencode(repo)),
        &mut text,
    )?;
    let lines: Vec<Value> = String::from_utf8_lossy(&text)
        .lines()
        .map(|l| serde_json::from_str(l).map_err(local))
        .collect::<Result<_>>()?;
    match lines.split_last() {
        Some((end, rest)) if end["end"] == true => Ok(rest.iter().skip(1).cloned().collect()),
        _ => Err(local("the daemon's answer was cut short; try again")),
    }
}

/// Claude Code with read tools and its two files only. Flags: code.claude.com/docs/en/cli-reference.
fn claude(c: &Clerk) -> Command {
    let mut cmd = Command::new("claude");
    cmd.args(["-p", "Read CLERK.md and do what it says", "--model"])
        .arg(c.model)
        .arg("--add-dir")
        .arg(c.checkout)
        .args(["--tools", "Read,Grep,Glob,Write", "--allowedTools"])
        .args(["Edit(./worksheet.md)", "Edit(./result.md)"])
        .args(["--permission-mode", "dontAsk", "--strict-mcp-config"]);
    cmd
}

/// Runs the clerk and prints what it hands over.
pub fn run(client: &Client, c: &Clerk) -> Result<()> {
    let (notes, given, left) = numbered(&records(client, c.repo)?, MAX_NOTES_CHARS);
    if given == 0 {
        println!("av has no notes about {} yet.", c.repo);
        return Ok(());
    }
    if left > 0 {
        eprintln!("av: clerk: the newest {given} notes are read, {left} older ones are not");
    }
    let dir = c.clerk_dir.join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&dir).map_err(|e| local(format!("{}: {e}", dir.display())))?;
    let result = ask(c, &dir, &notes);
    let _ = std::fs::remove_dir_all(&dir);
    match handed_over(&result?) {
        Some(text) => println!("{text}"),
        None => println!("No earlier decision of this project bears on this request."),
    }
    Ok(())
}

fn ask(c: &Clerk, dir: &Path, notes: &str) -> Result<String> {
    let out = dir.join("result.md");
    let text = fill(
        INSTRUCTIONS,
        &[
            ("{goal}", c.request),
            ("{repo}", &c.checkout.to_string_lossy()),
            ("{sheet}", &dir.join("worksheet.md").to_string_lossy()),
            ("{out}", &out.to_string_lossy()),
            ("{notes}", notes),
        ],
    );
    std::fs::write(dir.join("CLERK.md"), text).map_err(local)?;
    let mut cmd = match c.cmd.split_first() {
        Some((program, args)) => {
            let mut cmd = Command::new(program);
            cmd.args(args);
            cmd
        }
        None => claude(c),
    };
    // what the clerk prints is not for the agent that reads this command's output
    cmd.current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .env("AV_REPO", c.repo)
        .env_remove("AV_TASK")
        .env_remove("AV_SESSION")
        .env_remove("AV_GENERATION");
    let shown = cmd.get_program().to_string_lossy().into_owned();
    if !crate::dream::run_to_end("clerk", &shown, cmd, c.timeout)? {
        return Err(local(
            "the clerk did not finish; go on without it, and read `av search WORDS` for the notes",
        ));
    }
    std::fs::read_to_string(&out).map_err(|_| local("the clerk left no result; go on without it"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn note(kind: &str, summary: &str) -> Value {
        json!({"kind": kind, "summary": summary, "body": "", "superseded_by": null,
               "anchors": [{"path": "a.py", "symbol": "f"}], "verdicts": [],
               "task": {"status": "merged", "reverted_at": null}})
    }

    #[test]
    fn only_notes_that_stand_are_read_newest_first() {
        let mut old = note("decision", "replaced");
        old["superseded_by"] = json!("x");
        let mut wrong = note("note", "disputed");
        wrong["verdicts"] = json!([{"verdict": "disputed", "state": "effective"}]);
        let mut waiting = note("note", "only proposed");
        waiting["verdicts"] = json!([{"verdict": "disputed", "state": "proposed"}]);
        let mut dropped = note("decision", "abandoned choice");
        dropped["task"]["status"] = json!("abandoned");
        let mut tried = note("attempt", "abandoned dead end");
        tried["task"]["status"] = json!("abandoned");
        let all = [
            note("decision", "round half up"),
            old,
            wrong,
            waiting,
            dropped,
            tried,
            note("intent", "make it"),
        ];
        let (text, given, left) = numbered(&all, 10_000);
        assert_eq!(
            text,
            "\n## 1. attempt (a.py:f)\n\nabandoned dead end\n\
             \n## 2. note (a.py:f)\n\nonly proposed\n\
             \n## 3. decision (a.py:f)\n\nround half up\n"
        );
        assert_eq!((given, left), (3, 0));
        let (_, given, left) = numbered(&all, 50);
        assert_eq!((given, left), (1, 2));
    }

    #[test]
    fn a_mark_inside_a_note_is_not_filled() {
        let out = fill(
            "{goal} {x} {notes}",
            &[("{goal}", "say {notes}"), ("{notes}", "{goal}")],
        );
        assert_eq!(out, "say {notes} {x} {goal}");
        for mark in ["{goal}", "{repo}", "{sheet}", "{out}", "{notes}"] {
            assert_eq!(INSTRUCTIONS.matches(mark).count(), 1, "{mark}");
        }
    }

    #[test]
    fn nothing_found_hands_nothing_over() {
        assert_eq!(handed_over("nothing\n"), None);
        assert_eq!(handed_over(""), None);
        assert!(
            handed_over("- **Round up.**")
                .unwrap()
                .contains("- **Round up.**")
        );
    }
}
