//! Key-shaped strings in text that is about to become a record. Records are append-only and
//! shared with every agent, so a pasted credential would leak for good. Matched are shapes with a
//! known prefix and a value written out after a name such as `password=` ([`assigned`]), never
//! entropy: a false refusal costs an agent a retry, and a scanner that cries wolf gets switched off.

use std::borrow::Cow;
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
    HuggingFace,
    Npm,
    GitLab,
    GoogleApi,
    StripeLive,
    PrivateKey,
    Jwt,
    Assigned,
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
            Self::HuggingFace => "a Hugging Face token",
            Self::Npm => "an npm access token",
            Self::GitLab => "a GitLab personal access token",
            Self::GoogleApi => "a Google API key",
            Self::StripeLive => "a Stripe live secret key",
            Self::PrivateKey => "a private key block",
            Self::Jwt => "a JSON web token",
            Self::Assigned => "a written-out password, secret, token or API key",
        }
    }

    /// The refusal of `what` (`this record`, `this task's title or goal`, ...): it names the
    /// kind only, never the text.
    pub fn refusal(self, what: &str) -> AvError {
        AvError::Invalid(format!(
            "{what} looks like it holds {}; records are shared with every agent and cannot be \
             edited or deleted. Take it out, or wrap it in <private>...</private> (av stores none \
             of that), and try again.",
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
        // xapp- app-level and xoxe. rotating tokens, xoxe- refresh tokens:
        // https://docs.slack.dev/authentication/tokens, https://docs.slack.dev/authentication/using-token-rotation
        shape(
            Slack,
            r"\b(?:xox[abprs]|xapp|xoxe(?:\.(?:xox[abprs]|xapp))?)-(?P<t>[A-Za-z0-9-]{20,})",
            Tail::Mixed,
        ),
        // `hf_` and letters (34 today): https://huggingface.co/docs/hub/security-tokens
        shape(HuggingFace, r"\bhf_(?P<t>[A-Za-z0-9]{30,})", Tail::Mixed),
        // `npm_`, GitHub's format (30 base62 and a 6-character CRC32):
        // https://github.blog/changelog/2021-09-23-npm-has-a-new-access-token-format
        shape(Npm, r"\bnpm_(?P<t>[A-Za-z0-9]{36,})", Tail::Mixed),
        // `glpat-` and 20 characters, or a routable base64url payload of 27 or more and
        // `.<version>.<length><crc32>` (2, 2 and 7 base36 digits), matched but not judged:
        // https://docs.gitlab.com/security/tokens,
        // https://handbook.gitlab.com/handbook/engineering/architecture/design-documents/cells/routable_tokens/
        shape(
            GitLab,
            r"\bglpat-(?P<t>[A-Za-z0-9_-]{20,})(?:\.[0-9a-z]{2}\.[0-9a-z]{9})?",
            Tail::Mixed,
        ),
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

static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b(?P<name>[\w-]*(?:password|passwd|secret(?:[_-]?(?:access[_-]?)?key)?|token|api[_-]?key))\\?["']?(?P<op>[ \t]*(?:=>|:=|=|:)[ \t]*)(?:\\?"(?P<dq>[^"\\\n]+)|\\?'(?P<sq>[^'\\\n]+)|(?P<bare>[^\s"'`,;&|()\[\]{}<>=\\]+))"#,
    )
    .unwrap()
});

/// What a value says when it stands for one, or is no secret: a placeholder, the name of another
/// one, an algorithm, a version or a quantity.
static STANDS_FOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix) \A[$%@*/~.\[({<] | \$\{ | \{ | \.\.\. | …
            | pass | secret | token | key | xxx | \*\*\*
            | \Apostgres\z | your | example | sample | dummy | fake | placeholder | change.?me | redacted | value
            | \Atest | \A(?:foo|bar|abc|none|null|true|false|string|undefined)\b
            | \Arequired(?:\z|[|,;:])
            | \Ahttps?://
            | \A(?:sha|md|aes|utf|base|hs|rs|es|ed|x)-?[0-9]+\z
            | \A(?:argon2|pbkdf2|oauth2|uuid|bcrypt|scrypt)[a-z0-9_-]*\z
            | \Av?[0-9][0-9.,_]*[a-z%]{0,3}\z
            | \A(?:min|max)[0-9]+(?:chars?|characters?|len|bytes?)\z
            | \A[a-z_][a-z0-9_]*(?:(?:\.|::|->)[a-z_][a-z0-9_]*)+\z",
    )
    .unwrap()
});

/// The shortest unquoted value that counts after a name which is not a password's.
const BARE_MIN: usize = 10;

/// The values written out after a name such as `password`, `DB_PASSWORD` or `api_key`, by their
/// byte ranges. A value without a digit may be a variable or a word, so it counts only for a
/// password, quoted or as a shell sets one (`PASSWORD=...`); a bare one after a colon or a space
/// may be prose, so it too counts only for a password. A token, secret or key also names page
/// cursors and the like, so for those a value without quotes counts only from `BARE_MIN` on.
fn assigned(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    ASSIGNMENT.captures_iter(text).filter_map(|c| {
        let (name, op) = (&c["name"], &c["op"]);
        let quoted = c.name("dq").or_else(|| c.name("sq"));
        let m = quoted.or_else(|| c.name("bare"))?;
        let value = match quoted {
            Some(q) => q.as_str(),
            None => m.as_str().trim_end_matches(['.', ':', '!', '?', '*']),
        };
        let password = name.to_ascii_lowercase().contains("pass");
        let shell = op == "=" && !name.bytes().any(|b| b.is_ascii_lowercase());
        let mixed = value.bytes().any(|b| b.is_ascii_digit())
            && value.bytes().any(|b| b.is_ascii_alphabetic());
        let written = if mixed {
            password || quoted.is_some() || op == "=" && value.len() >= BARE_MIN
        } else {
            password && (quoted.is_some() || shell)
        };
        let called = quoted.is_none() && text[m.end()..].starts_with(['(', '[', '{', '<']);
        let one_word = !value.contains(char::is_whitespace);
        (written
            && one_word
            && !called
            && value.chars().count() >= 6
            && !STANDS_FOR.is_match(value))
        .then(|| (m.start(), m.start() + value.len()))
    })
}

/// The kind of the first credential-shaped string in `text`, if any. The match itself is never
/// returned, so it cannot reach an error, a log line or an event.
pub fn secret_like(text: &str) -> Option<SecretKind> {
    let shaped = SHAPES.iter().find_map(|(kind, re, tail)| {
        re.captures_iter(text)
            .any(|c| {
                let t = c
                    .name("t")
                    .or_else(|| c.name("u"))
                    .map_or("", |m| m.as_str());
                tail_fits(*tail, t)
            })
            .then_some(*kind)
    });
    shaped.or_else(|| assigned(text).next().map(|_| SecretKind::Assigned))
}

/// The rest of a private key block after the part `SHAPES` matched: its other key lines and its
/// END line, so a block in program output goes whole, not only its first line.
static PEM_REST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)\A[A-Za-z0-9+/=]*(?:\r?\n[A-Za-z0-9+/=]+\r?$)*(?:\r?\n-----END (?:[A-Z0-9]+ )*PRIVATE KEY-----)?",
    )
    .unwrap()
});

/// The byte ranges `secret_like` would find, each with its kind.
fn matches(text: &str) -> Vec<(usize, usize, SecretKind)> {
    let mut found = vec![];
    for (kind, re, tail) in SHAPES.iter() {
        for c in re.captures_iter(text) {
            let t = c
                .name("t")
                .or_else(|| c.name("u"))
                .map_or("", |m| m.as_str());
            if !tail_fits(*tail, t) {
                continue;
            }
            let m = c.get(0).unwrap();
            let mut end = m.end();
            if *kind == SecretKind::PrivateKey {
                end += PEM_REST.find(&text[end..]).map_or(0, |r| r.end());
            }
            found.push((m.start(), end, *kind));
        }
    }
    // after the shapes: one that is the whole value names it
    found.extend(assigned(text).map(|(start, end)| (start, end, SecretKind::Assigned)));
    found.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
    found
}

/// `text` with each credential-shaped string `secret_like` finds replaced by
/// `[removed: looks like <kind>]`, for program output that is stored as it came (a validation's
/// output): nobody wrote it, so it is blanked rather than refused. Overlapping matches go as one,
/// named by the first. Borrowed when nothing matched.
pub fn redact(text: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(text);
    // a removal can bring a header and key data together; a few passes settle any such case
    for _ in 0..4 {
        let found = matches(&out);
        if found.is_empty() {
            break;
        }
        let mut next = String::with_capacity(out.len());
        let mut at = 0;
        for (start, end, kind) in found {
            if end <= at {
                continue;
            }
            if start >= at {
                next.push_str(&out[at..start]);
                next.push_str(&format!("[removed: looks like {}]", kind.label()));
            }
            at = end;
        }
        next.push_str(&out[at..]);
        out = Cow::Owned(next);
    }
    out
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
        let jwt = fake_jwt();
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
            (
                format!("{}-1-A0{}-1234567890-{}", "xapp", "BCD12E", fake(64)),
                SecretKind::Slack,
            ),
            (
                format!("{}.{}-1-{}", "xoxe", "xoxp", fake(160)),
                SecretKind::Slack,
            ),
            (
                format!("{}.{}-1-{}", "xoxe", "xapp", fake(140)),
                SecretKind::Slack,
            ),
            (format!("{}-1-{}", "xoxe", fake(140)), SecretKind::Slack),
            (format!("{}_{}", "hf", fake(34)), SecretKind::HuggingFace),
            (format!("{}_{}", "npm", fake(36)), SecretKind::Npm),
            (format!("{}-{}", "glpat", fake(20)), SecretKind::GitLab),
            (
                format!("{}-{}.01.0r1ajj2i3", "glpat", fake(27)),
                SecretKind::GitLab,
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
            "call hf_hub_download(repo_id, filename) and set HF_TOKEN, not hf_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            "npm reads npm_config_cache and npm_package_name; npm_lifecycle_event is set by npm run",
            "the xapp-token for socket mode, an xoxe-refresh-token-from-the-rotation-flow, and xoxe.xoxp-...",
            "GitLab tokens start with glpat-... ; glpat-tokens-are-personal-access-tokens-in-gitlab",
            "huggingface_hub.hf_api.HfApi and npm_modules_cache_directory_for_the_monorepo_build",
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
    fn a_written_out_password_or_token_is_found() {
        for text in [
            "password=hunter2",
            "password=Max2024",
            "password: max123456",
            "password=required-2024",
            "the staging login is password=hunter2.",
            "`password=hunter2` works",
            "password = hunter2",
            "password: hunter2",
            "passwd: 'correct-horse'",
            "DB_PASSWORD=swordfish",
            "connect(user='x', password=\"swordfish\")",
            "{\"password\": \"hunter2\"}",
            "{\\\"password\\\": \\\"hunter2\\\"}",
            "dbPassword := \"hunter2\"",
            ":password => 'hunter2'",
            "--token=9f8e7d6c5b",
            "https://host/x?token=9f8e7d6c5b&page=2",
            "api_key=9f8e7d6c5b",
            "apiKey: \"9f8e7d6c5b\"",
            "X-API-KEY: '9f8e7d6c5b'",
            "client_secret=9f8e7d6c5b",
            "AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG",
        ] {
            assert_eq!(secret_like(text), Some(SecretKind::Assigned), "{text}");
        }
    }

    #[test]
    fn prose_and_references_about_passwords_are_not_secrets() {
        for text in [
            "password = input()",
            "password = getpass2()",
            "token=$TOKEN and token=${TOKEN1}",
            "TOKEN=\"$(cat token1.txt)\"",
            "password=<your-password> or password=YOUR_PASSWORD1",
            "password=... , password=xxxxxx1, password=\"********\", PASSWORD=changeme1",
            "password=password, token=token2, api_key=api_key_2, secret=args.secret1",
            "token = tokens[0]; token = lexer1.next(); token = parser.tok1",
            "token=os.environ[\"API1\"]",
            "if password == \"hunter2\" then",
            "password: hashed with argon2id; password: sha256, password: 1Password",
            "token: base64 of the id; token: 800ms; token=12345678; token=v1.2.3",
            "secret: rotate it in week42 of the year",
            "token: string, password: String, api_key: Option<String>",
            "password must be at least 12 characters",
            "max_tokens=4096k5 and token_count=abc123",
            "token = \"identifier\" in the lexer",
            "password=[^ ]+ and token=\\S+9",
            "token=/run/secrets/token1 and PASSWORD_FILE=/etc/pw1",
            "password: \"see the vault, item 7\"",
            "PASSWORD=\"{{ vault1.db }}\"",
            "docker run -e POSTGRES_PASSWORD=postgres postgres:16",
            "csrf_token=abc123def and id_token: abc123def",
            "next_page_token=CAESBg4, pageToken=CAESBg4 and continuation_token=CAESBg4",
            "password: min8chars, password: max64chars",
            "'password' => 'required|string|min:8|confirmed'",
        ] {
            assert_eq!(secret_like(text), None, "{text}");
        }
    }

    #[test]
    fn redact_blanks_the_value_and_keeps_its_name() {
        let removed = "[removed: looks like a written-out password, secret, token or API key]";
        assert_eq!(
            redact("login(password='hunter2') failed\nTOKEN=9f8e7d6c5b."),
            format!("login(password='{removed}') failed\nTOKEN={removed}.")
        );
    }

    fn fake_jwt() -> String {
        format!(
            "{}{}.{}{}.{}",
            "ey",
            "JhbGciOiJIUzI1NiJ9",
            "ey",
            "JzdWIiOiIxIn0",
            fake(43)
        )
    }

    #[test]
    fn redact_blanks_every_match_of_every_kind() {
        let jwt = fake_jwt();
        let gh = format!("{}_{}", "ghp", fake(36));
        let aws = format!("{}{}", "AKIA", "Z7Q2".repeat(4));
        let npm = format!("{}_{}", "npm", fake(36));
        let gl = format!("{}-{}.01.0r1ajj2i3", "glpat", fake(27));
        let body = "Qx9+".repeat(16);
        let pem = format!(
            "-----BEGIN {}PRIVATE KEY-----\nMIIE{body}\n{body}\n{body}==\n-----END {}PRIVATE KEY-----",
            "RSA ", "RSA "
        );
        let text = format!(
            "test auth ... ok\nAuthorization: Bearer {jwt}\nGITHUB={gh} and again {gh}\n\
             id {aws} //registry/:_authToken={npm}\nGITLAB_TOKEN={gl}\n{pem}\ntest result: ok. 3 passed"
        );
        let out = redact(&text);
        assert_eq!(secret_like(&out), None, "{out}");
        for (secret, label) in [
            (&jwt, "a JSON web token"),
            (&gh, "a GitHub token"),
            (&aws, "an AWS access key id"),
            (&npm, "an npm access token"),
            (&gl, "a GitLab personal access token"),
        ] {
            assert!(!out.contains(&secret[secret.len() - 12..]), "{out}");
            assert!(
                out.contains(&format!("[removed: looks like {label}]")),
                "{out}"
            );
        }
        assert_eq!(
            out.matches("[removed: looks like a GitHub token]").count(),
            2
        );
        // the whole block goes, not only its first line
        assert!(!out.contains("Qx9+"), "{out}");
        assert!(!out.contains("PRIVATE KEY"), "{out}");
        assert!(
            out.contains("[removed: looks like a private key block]"),
            "{out}"
        );
        assert!(out.starts_with("test auth ... ok\nAuthorization: Bearer [removed"));
        assert!(out.ends_with("\ntest result: ok. 3 passed"), "{out}");
    }

    #[test]
    fn a_routable_gitlab_token_goes_whole_and_what_follows_it_stays() {
        let payload = fake(27);
        let routable = format!("{}-{payload}.01.0r1ajj2i3", "glpat");
        let classic = format!("{}-{}", "glpat", fake(20));
        let removed = "[removed: looks like a GitLab personal access token]";
        for (text, want) in [
            (
                format!("token {routable} set"),
                format!("token {removed} set"),
            ),
            (
                format!("{routable}. Next sentence"),
                format!("{removed}. Next sentence"),
            ),
            (
                format!("{classic}. Next sentence"),
                format!("{removed}. Next sentence"),
            ),
            (format!("{classic}.txt"), format!("{removed}.txt")),
            (format!("{routable}.txt"), format!("{removed}.txt")),
            (format!("{classic}.01.notes"), format!("{removed}.01.notes")),
        ] {
            assert_eq!(redact(&text), want, "{text}");
        }
        assert_eq!(secret_like(&routable), Some(SecretKind::GitLab));
        assert_eq!(first_secret(["plain", &routable]), Some(SecretKind::GitLab));
        // the suffix does not make a lower-case word a token: the payload alone is judged
        let prose = format!("{}-{}.01.0r1ajj2i3", "glpat", "personalaccesstokens");
        assert_eq!(secret_like(&prose), None);
    }

    #[test]
    fn a_truncated_private_key_block_is_blanked_to_its_last_key_line() {
        let body = "Qx9+".repeat(16);
        let text = format!(
            "-----BEGIN {}PRIVATE KEY-----\n{body}\n{body}\nnext test",
            "OPENSSH "
        );
        let out = redact(&text);
        assert_eq!(out, "[removed: looks like a private key block]\nnext test");
    }

    #[test]
    fn redact_leaves_text_without_a_match_borrowed() {
        for text in [
            "",
            "test result: ok. 12 passed; 0 failed",
            "Anthropic keys start with sk-ant-... never paste one",
        ] {
            assert!(
                matches!(redact(text), Cow::Borrowed(t) if t == text),
                "{text}"
            );
        }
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
