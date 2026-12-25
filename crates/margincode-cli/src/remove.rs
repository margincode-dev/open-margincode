//! `av remove`: a person takes a record's words out for good. Like `av repo trust`, it asks at a
//! terminal, so that no agent's shell does it by the way.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use crate::client::{CliError, Client, Result};
use crate::{trust, urlencode};

/// What a person types: a whole word, since nothing brings the record back.
const WORD: &str = "remove";

pub fn run(client: &Client, id: &str, by: &str) -> Result<()> {
    if !trust::on_terminal() {
        return Err(CliError::Local(
            "av remove asks a person: run it in a terminal".into(),
        ));
    }
    let path = format!("/v1/records/{}/remove", urlencode(id));
    let seen = client.post(&path, &json!({"by": by, "dry_run": true}))?;
    let handle = trust::line(seen["handle"].as_str().unwrap_or_default());
    if seen["remove"] == "already removed" {
        println!("{handle} was removed already{}", stays(&seen));
        return Ok(());
    }
    let stdin = std::io::stdin();
    let sure = confirm(&question(&seen), &mut stdin.lock(), &mut std::io::stderr())
        .map_err(|e| CliError::Local(format!("the answer could not be read: {e}")))?;
    if !sure {
        return Err(CliError::Local(format!("nothing was removed: {handle}")));
    }
    let done = client.post(&path, &json!({"by": by}))?;
    println!("removed {handle} for good{}", stays(&done));
    Ok(())
}

fn question(seen: &Value) -> String {
    let r = &seen["record"];
    let text = |v: &Value| trust::clean(v.as_str().unwrap_or_default(), true);
    let mut out = format!(
        "{} ({}, by {}):\n  {}\n",
        trust::line(seen["handle"].as_str().unwrap_or_default()),
        trust::line(r["kind"].as_str().unwrap_or_default()),
        trust::line(r["author_agent"].as_str().unwrap_or_default()),
        text(&r["summary"]),
    );
    for l in text(&r["body"]).lines() {
        out.push_str(&format!("  {l}\n"));
    }
    out.push_str(
        "\nIts words go from av for good: from search, from packs and from what dreams said of \
         it.\nThey stay in git, in backups and exports made before, and with every agent that \
         read them.\nIf it holds a password or a key, change that first.\n",
    );
    let left = stays(seen);
    if !left.is_empty() {
        out.push_str(&format!("\n{}\n", left.trim_start_matches("; ")));
    }
    out.push_str(&format!("\nType {WORD} to remove it for good: "));
    out
}

/// What may hold the same words and stays, as a clause; empty when there is nothing.
fn stays(answer: &Value) -> String {
    let line = |v: &Value| trust::line(v.as_str().unwrap_or_default());
    let mut out = String::new();
    let related = answer["related"].as_array().into_iter().flatten();
    let related: Vec<String> = related
        .map(|r| {
            format!(
                "  {} ({}): {}",
                line(&r["handle"]),
                line(&r["why"]),
                line(&r["summary"])
            )
        })
        .collect();
    if !related.is_empty() {
        let related = related.join("\n");
        out.push_str(&format!(
            "; these may hold the same words, and stay:\n{related}"
        ));
    }
    let rules = answer["rules"].as_array().into_iter().flatten();
    let rules: Vec<String> = rules
        .map(|r| format!("  {}: {}", line(&r["handle"]), line(&r["text"])))
        .collect();
    if !rules.is_empty() {
        let rules = rules.join("\n");
        out.push_str(&format!("; the rules made from it stay:\n{rules}"));
    }
    out
}

fn confirm(
    question: &str,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> std::io::Result<bool> {
    output.write_all(question.as_bytes())?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case(WORD))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Value {
        json!({"handle": "rec:1234abcd", "remove": "would be removed",
               "record": {"kind": "note", "author_agent": "claude",
                          "summary": "login \u{1b}[2Jon staging", "body": "one\ntwo"},
               "related": [{"handle": "rec:5678abcd", "why": "says the same",
                            "summary": "login as on staging"}],
               "rules": [{"handle": "art:3", "text": "Log in on staging."}]})
    }

    #[test]
    fn the_question_shows_the_words_what_stays_and_a_leaked_password_first() {
        let q = question(&seen());
        assert!(
            q.starts_with(
                "rec:1234abcd (note, by claude):\n  login \\x1b[2Jon staging\n  one\n  two\n"
            ),
            "{q}"
        );
        assert!(
            q.contains("If it holds a password or a key, change that first."),
            "{q}"
        );
        assert!(q.contains("\nthese may hold the same words, and stay:\n  rec:5678abcd (says the same): login as on staging"), "{q}");
        assert!(
            q.contains("; the rules made from it stay:\n  art:3: Log in on staging."),
            "{q}"
        );
        assert!(q.ends_with("Type remove to remove it for good: "), "{q}");
        let alone = json!({"handle": "rec:1234abcd", "record": {}, "related": [], "rules": []});
        assert_eq!(stays(&alone), "");
    }

    #[test]
    fn only_the_whole_word_removes() {
        for (typed, sure) in [
            ("remove\n", true),
            (" Remove \n", true),
            ("y\n", false),
            ("yes\n", false),
            ("\n", false),
            ("", false),
        ] {
            let mut asked = vec![];
            let got = confirm("sure? ", &mut typed.as_bytes(), &mut asked).unwrap();
            assert_eq!(got, sure, "{typed:?}");
            assert_eq!(asked, b"sure? ");
        }
    }
}
