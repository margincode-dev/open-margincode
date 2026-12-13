//! Key-shaped strings in text that is about to become a record. Records are append-only and
//! shared with every agent, so a pasted credential would leak for good. Only prefix-anchored
//! shapes are matched, never entropy or `password=`: a false refusal costs an agent a retry, and
//! a scanner that cries wolf gets switched off.

use std::sync::LazyLock;

use regex::Regex;

use crate::AvError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    Anthropic,
    OpenAi,
    Xai,
    AwsAccessKey,
    GitHub,
    Slack,
    GoogleApi,
    StripeLive,
    PrivateKey,
    Jwt,
}

impl SecretKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "an Anthropic API key",
            Self::OpenAi => "an OpenAI-style API key",
            Self::Xai => "an xAI API key",
            Self::AwsAccessKey => "an AWS access key id",
            Self::GitHub => "a GitHub token",
            Self::Slack => "a Slack token",
            Self::GoogleApi => "a Google API key",
            Self::StripeLive => "a Stripe live secret key",
            Self::PrivateKey => "a private key block",
            Self::Jwt => "a JSON web token",
        }
    }

    /// The refusal of `what` (`this record`, `this task's title or goal`, ...): it names the
    /// kind only, never the text.
    pub fn refusal(self, what: &str) -> AvError {
        AvError::Invalid(format!(
            "{what} looks like it holds {}; records are shared with every agent and cannot be \
             edited or deleted. Take it out and try again.",
            self.label()
        ))
    }
}

/// What the part after the prefix must look like, so placeholders (`xxxx`) and kebab-case
/// words are not taken for keys.
#[derive(Clone, Copy)]
enum Tail {
    /// At least two of digits, upper case and lower case letters.
    Mixed,
    /// Not AWS's documented example (`...EXAMPLE`).
    NotExample,
    Any,
}

static SHAPES: LazyLock<Vec<(SecretKind, Regex, Tail)>> = LazyLock::new(|| {
    use SecretKind::*;
    let shape = |kind, re: &str, tail| (kind, Regex::new(re).unwrap(), tail);
    vec![
        shape(
            Anthropic,
            r"\bsk-ant-(?P<t>[A-Za-z0-9_-]{20,})",
            Tail::Mixed,
        ),
        shape(
            OpenAi,
            r"\bsk-(?:(?:proj|svcacct|admin|None)-(?P<t>[A-Za-z0-9_-]{32,})|(?P<u>[A-Za-z0-9]{32,}))",
            Tail::Mixed,
        ),
        shape(Xai, r"\bxai-(?P<t>[A-Za-z0-9]{40,})", Tail::Mixed),
        shape(
            AwsAccessKey,
            r"\b(?:AKIA|ASIA)(?P<t>[A-Z0-9]{16})\b",
            Tail::NotExample,
        ),
        shape(
            GitHub,
            r"\b(?:gh[pousr]_(?P<t>[A-Za-z0-9]{36,})|github_pat_(?P<u>[A-Za-z0-9_]{60,}))",
            Tail::Mixed,
        ),
        shape(Slack, r"\bxox[abprs]-(?P<t>[A-Za-z0-9-]{20,})", Tail::Mixed),
        shape(GoogleApi, r"\bAIza(?P<t>[0-9A-Za-z_-]{35})", Tail::Mixed),
        shape(
            StripeLive,
            r"\b[rs]k_live_(?P<t>[A-Za-z0-9]{20,})",
            Tail::Mixed,
        ),
        shape(
            PrivateKey,
            r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----(?s:.{0,300}?)[A-Za-z0-9+/]{40,}",
            Tail::Any,
        ),
        shape(
            Jwt,
            r"\beyJ[A-Za-z0-9_-]{7,}\.eyJ[A-Za-z0-9_-]{7,}\.[A-Za-z0-9_-]{10,}",
            Tail::Any,
        ),
    ]
});

fn tail_fits(tail: Tail, t: &str) -> bool {
    match tail {
        Tail::Mixed => {
            let digit = t.bytes().any(|b| b.is_ascii_digit());
            let upper = t.bytes().any(|b| b.is_ascii_uppercase());
            let lower = t.bytes().any(|b| b.is_ascii_lowercase());
            usize::from(digit) + usize::from(upper) + usize::from(lower) >= 2
        }
        Tail::NotExample => !t.ends_with("EXAMPLE"),
        Tail::Any => true,
    }
}

/// The kind of the first credential-shaped string in `text`, if any. The match itself is never
/// returned, so it cannot reach an error, a log line or an event.
pub fn secret_like(text: &str) -> Option<SecretKind> {
    SHAPES.iter().find_map(|(kind, re, tail)| {
        re.captures_iter(text)
            .any(|c| {
                let t = c
                    .name("t")
                    .or_else(|| c.name("u"))
                    .map_or("", |m| m.as_str());
                tail_fits(*tail, t)
            })
            .then_some(*kind)
    })
}

/// `secret_like` over several texts: the first kind found.
pub fn first_secret<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<SecretKind> {
    texts.into_iter().find_map(secret_like)
}

/// `first_secret` over a record's free text: summary, body, and each anchor's path and symbol.
pub fn in_record(summary: &str, body: &str, anchors: &[crate::Anchor]) -> Option<SecretKind> {
    let anchors = anchors
        .iter()
        .flat_map(|a| std::iter::once(a.path.as_str()).chain(a.symbol.as_deref()));
    first_secret([summary, body].into_iter().chain(anchors))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake key part made at run time, so no key-shaped literal is in the repository.
    fn fake(n: usize) -> String {
        "aB3".repeat(n.div_ceil(3))[..n].to_owned()
    }

    #[test]
    fn each_kind_is_found_in_a_sentence() {
        let pem = format!(
            "-----BEGIN {}PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----",
            "RSA ",
            "MIIE".to_owned() + &"Qx9+".repeat(16)
        );
        let jwt = format!(
            "{}{}.{}{}.{}",
            "ey",
            "JhbGciOiJIUzI1NiJ9",
            "ey",
            "JzdWIiOiIxIn0",
            fake(43)
        );
        let cases = [
            (
                format!("{}-ant-api03-{}", "sk", fake(40)),
                SecretKind::Anthropic,
            ),
            (format!("{}-proj-{}", "sk", fake(40)), SecretKind::OpenAi),
            (format!("{}-{}", "sk", fake(48)), SecretKind::OpenAi),
            (format!("{}-{}", "xai", fake(80)), SecretKind::Xai),
            (
                format!("{}{}", "AKIA", "Z7Q2".repeat(4)),
                SecretKind::AwsAccessKey,
            ),
            (
                format!("{}{}", "ASIA", "Z7Q2".repeat(4)),
                SecretKind::AwsAccessKey,
            ),
            (format!("{}_{}", "ghp", fake(36)), SecretKind::GitHub),
            (format!("{}_{}", "ghs", fake(36)), SecretKind::GitHub),
            (format!("{}_pat_{}", "github", fake(82)), SecretKind::GitHub),
            (
                format!("{}-12345-67890-{}", "xoxb", fake(24)),
                SecretKind::Slack,
            ),
            (format!("{}{}", "AIza", fake(35)), SecretKind::GoogleApi),
            (
                format!("{}_live_{}", "sk", fake(24)),
                SecretKind::StripeLive,
            ),
            (
                format!("{}_live_{}", "rk", fake(24)),
                SecretKind::StripeLive,
            ),
            (pem, SecretKind::PrivateKey),
            (jwt, SecretKind::Jwt),
        ];
        for (secret, kind) in cases {
            let text = format!("set the key to {secret} and retry");
            assert_eq!(secret_like(&text), Some(kind), "{kind:?}");
            assert_eq!(secret_like(&format!("KEY=\"{secret}\"")), Some(kind));
            assert_eq!(secret_like(&secret), Some(kind));
        }
    }

    #[test]
    fn ordinary_text_is_not_a_key() {
        let placeholder = format!("{}-ant-{} is a placeholder", "sk", "x".repeat(32));
        let aws_example = format!(
            "AWS documents the example id {}{}",
            "AKIA", "IOSFODNN7EXAMPLE"
        );
        let quiet = [
            placeholder.as_str(),
            aws_example.as_str(),
            "Use sk-learn for the classifier; scikit-learn's sk-learn-compatible-preprocessing-pipeline is fine",
            "task-assessment-for-the-risk-model-of-the-big-migration-project",
            "risk-sk-something and ask-ant-colony-optimisation-for-the-scheduler",
            "Anthropic keys start with sk-ant-... and OpenAI ones with sk-proj-...; never paste one",
            "fn margincode_core::secretscan::secret_like(text: &str) -> Option<SecretKind>",
            "commit 3f786850e387550fdab836ed7e6dc881de23001b on main",
            "change kpqxywonksrlmzlxtnmmzpqzxrkyrrtr",
            "id 0b7e8f3c-1d4a-4c8e-9f3b-2a6d5e4c3b21",
            "crates/margincode-daemon/src/flow.rs:1049 and src/AKIAlike/mod.rs",
            "https://example.com/search?q=sk-learn+pipelines&page=2&session=ab12cd34ef56ab12cd34ef56ab12cd34&sort=desc",
            "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
            "a PEM file starts with -----BEGIN PRIVATE KEY----- and ends with its END line",
            "eyJhbGciOiJ is the start of most tokens",
        ];
        let stripe_slack = format!(
            "{}_live_{} and {}-{}-{}",
            "sk",
            "x".repeat(24),
            "xoxb",
            "x".repeat(8),
            "x".repeat(12)
        );
        for text in quiet.iter().copied().chain([stripe_slack.as_str()]) {
            assert_eq!(secret_like(text), None, "{text}");
        }
        assert_eq!(secret_like(""), None);
    }

    #[test]
    fn the_refusal_names_the_kind_and_not_the_text() {
        let key = format!("{}-ant-api03-{}", "sk", fake(40));
        let kind = secret_like(&key).unwrap();
        let msg = kind.refusal("this record").to_string();
        assert!(msg.contains("an Anthropic API key"), "{msg}");
        assert!(!msg.contains(&key[..12]), "{msg}");
        assert_eq!(first_secret(["plain", &key]), Some(kind));
        assert_eq!(first_secret(["plain", "text"]), None);
    }
}
