//! `av import FILE`: reads what `av export` wrote back in, through the daemon.

use crate::client::{CliError, Client, Result};
use crate::{s, trust, urlencode};
use serde_json::Value;
use std::path::Path;

/// The largest file sent; the daemon takes no more (`MAX_REQUEST_BYTES` in its
/// `import_records.rs`).
const MAX_BYTES: u64 = 64 << 20;

/// The most left-out notes named one by one.
const MAX_LISTED: usize = 10;

pub struct Run<'a> {
    pub file: &'a Path,
    pub repo: &'a str,
    pub by: &'a str,
    pub dry_run: bool,
    pub anyway: bool,
}

fn notes(n: u64) -> String {
    format!("{n} note{}", if n == 1 { "" } else { "s" })
}

pub fn run(client: &Client, r: Run) -> Result<()> {
    let local = |e: std::io::Error| CliError::Local(format!("{}: {e}", r.file.display()));
    let text = std::fs::read(r.file).map_err(local)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(CliError::Local(format!(
            "{} is larger than the {} MB an import takes",
            r.file.display(),
            MAX_BYTES >> 20
        )));
    }
    let flag = |on: bool| if on { "true" } else { "false" };
    let a = client.post_bytes(
        &format!("/v1/repos/{}/import/records", urlencode(r.repo)),
        &[
            ("by", r.by),
            ("dry_run", flag(r.dry_run)),
            ("anyway", flag(r.anyway)),
        ],
        &text,
        None,
    )?;
    print!("{}", report(&a, r.repo));
    Ok(())
}

/// What the import did, for a person.
fn report(a: &Value, repo: &str) -> String {
    let n = |key: &str| a[key].as_u64().unwrap_or(0);
    let refused = a["refused"].as_array().map_or(&[][..], Vec::as_slice);
    let (added, already, held) = (n("added"), n("already"), n("held"));
    let dry = a["dry_run"] == true;
    let mut out = String::new();
    let mut say = |line: String| {
        out.push_str(&line);
        out.push('\n');
    };
    if added > 0 {
        let brought = if dry { "would bring" } else { "brought" };
        let here = match already {
            0 => String::new(),
            n => format!("; {n} of the file's notes were there already"),
        };
        say(format!("{brought} {} into {repo}{here}", notes(added)));
    } else if n("verdicts") + held > 0 {
        say(format!(
            "no new notes, but news about the {} {repo} had already",
            notes(already)
        ));
    } else if already > 0 {
        say(format!(
            "nothing new: {repo} has the {} of this file already",
            notes(already)
        ));
    } else {
        say("no note of this file came in".into());
    }
    if held > 0 {
        let (wait, them) = if held == 1 {
            ("waits", "it")
        } else {
            ("wait", "them")
        };
        say(format!(
            "{held} of the file's notes {wait} for a person: `av held --repo {repo}` shows {them}"
        ));
    }
    match n("removed") {
        0 => {}
        1 => say(format!(
            "1 of the file's notes was removed from {repo} by a person and stays out"
        )),
        n => say(format!(
            "{n} of the file's notes were removed from {repo} by a person and stay out"
        )),
    }
    match n("rules_waiting") {
        0 => {}
        1 => say(format!(
            "1 proposed rule waits for a person: `av verdict list --repo {repo} --state proposed`"
        )),
        n => say(format!(
            "{n} proposed rules wait for a person: `av verdict list --repo {repo} --state proposed`"
        )),
    }
    match n("both_stand") {
        0 => {}
        1 => say("1 note was corrected here and there: both corrections stand".into()),
        n => say(format!(
            "{n} notes were corrected here and there: both corrections stand"
        )),
    }
    if !refused.is_empty() {
        let were = if refused.len() == 1 { "was" } else { "were" };
        say(format!("{} {were} left out:", refused.len()));
        for r in refused.iter().take(MAX_LISTED) {
            say(format!(
                "  {}: {}",
                trust::line(s(&r["id"])),
                trust::line(s(&r["reason"]))
            ));
        }
        if refused.len() > MAX_LISTED {
            say(format!("  and {} more", refused.len() - MAX_LISTED));
        }
    }
    if dry {
        say("nothing was changed: that was a dry run".into());
    }
    out
}
