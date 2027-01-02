//! Checks a record that quotes a person: the words between double quotes count as said by them
//! when they stand, in a row, in one message a person typed to an agent in this repo. Of a message
//! only fingerprints of every `RUN` words in a row are kept, in memory, for `KEPT`: its words are
//! never stored.

use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::BuildHasher;
use std::time::{Duration, Instant};

/// Fewer words in a row than this stand in many messages by chance.
const RUN: usize = 4;
const KEPT: Duration = Duration::from_secs(24 * 3600);
/// Messages kept per repo, the newest.
const MESSAGES: usize = 200;
/// Longer quotes of one record are left out whole: a mark never shows half of what was said.
const SAID_CHARS: usize = 400;

struct Message {
    at: Instant,
    runs: HashSet<u64>,
}

#[derive(Default)]
pub(crate) struct Heard {
    keys: RandomState,
    repos: HashMap<String, VecDeque<Message>>,
}

impl Heard {
    pub(crate) fn hear(&mut self, repo: &str, text: &str) {
        let runs: HashSet<u64> = self.runs(text).into_iter().collect();
        let messages = self.repos.entry(repo.to_owned()).or_default();
        messages.retain(|m| m.at.elapsed() < KEPT);
        if runs.is_empty() {
            return;
        }
        messages.push_back(Message {
            at: Instant::now(),
            runs,
        });
        if messages.len() > MESSAGES {
            messages.pop_front();
        }
    }

    /// The quotes in `body` that a person typed, as the record has them.
    pub(crate) fn said(&self, repo: &str, body: &str) -> Option<String> {
        let messages = self.repos.get(repo)?;
        let mut said = String::new();
        for quote in quotes(body) {
            let runs = self.runs(quote);
            let typed = !runs.is_empty()
                && (messages.iter())
                    .filter(|m| m.at.elapsed() < KEPT)
                    .any(|m| runs.iter().all(|r| m.runs.contains(r)));
            let gap = if said.is_empty() { "" } else { " … " };
            if typed && said.chars().count() + quote.chars().count() <= SAID_CHARS {
                said.push_str(gap);
                said.push_str(quote);
            }
        }
        (!said.is_empty()).then_some(said)
    }

    fn runs(&self, text: &str) -> Vec<u64> {
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect();
        words.windows(RUN).map(|w| self.keys.hash_one(w)).collect()
    }
}

/// What stands between double quotes, straight or curly.
fn quotes(body: &str) -> Vec<&str> {
    let parts: Vec<&str> = body.split(['"', '“', '”']).collect();
    // the last part follows the last mark: it is no quote, whatever the count
    let closed = parts.len().saturating_sub(1);
    (parts[..closed].iter().skip(1).step_by(2))
        .map(|q| q.trim())
        .filter(|q| !q.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(messages: &[&str]) -> Heard {
        let mut h = Heard::default();
        for m in messages {
            h.hear("demo", m);
        }
        h
    }

    #[test]
    fn a_quote_counts_when_a_person_typed_those_words() {
        let h = heard(&["hm one thing, the end day has to count too, please"]);
        let body = "Both ends count. They wrote: \"The end day has to count, too\".";
        assert_eq!(
            h.said("demo", body).as_deref(),
            Some("The end day has to count, too")
        );
        let curly = "They wrote “the end day has to count too”.";
        assert!(h.said("demo", curly).is_some());
        assert_eq!(h.said("other", body), None, "another repo's message");
    }

    #[test]
    fn changed_or_made_up_or_short_quotes_do_not_count() {
        let h = heard(&["the end day has to count too", "never drop the order check"]);
        for body in [
            "They wrote \"the end day must not count too\".",
            "They wrote \"has to count too never drop the order\".",
            "They wrote \"the end day\".",
            "No quote: the end day has to count too.",
            "One mark \" the end day has to count too",
            "\"a\" the end day has to count too \"b\"",
        ] {
            assert_eq!(h.said("demo", body), None, "{body}");
        }
    }

    #[test]
    fn only_the_checked_quotes_of_a_record_are_kept() {
        let h = heard(&[
            "use semicolons please, excel needs them",
            "and no header row at all",
        ]);
        let body = "\"use semicolons please\"? \"use semicolons please, excel\" and \
                    \"drop the whole file now\" and \"no header row at all\"";
        assert_eq!(
            h.said("demo", body).as_deref(),
            Some("use semicolons please, excel … no header row at all")
        );
    }

    #[test]
    fn old_messages_give_way_to_new_ones() {
        let mut h = heard(&["the very first message here"]);
        for i in 0..MESSAGES {
            h.hear("demo", &format!("another message with number {i}"));
        }
        assert_eq!(h.said("demo", "\"the very first message here\""), None);
        assert_eq!(h.repos["demo"].len(), MESSAGES);
    }
}
