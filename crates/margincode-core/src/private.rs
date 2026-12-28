//! Text inside `<private>` ... `</private>` is never stored. Each span becomes `[private]`
//! before any check or write, so what is inside never reaches a row, an event or an embedding.

use std::borrow::Cow;

use crate::{AvError, Result};

pub const MARKER: &str = "[private]";
const OPEN: &str = "<private>";
const CLOSE: &str = "</private>";

/// `text` with each `<private>` ... `</private>` span replaced by `[private]`. Tag names are
/// ASCII case-insensitive, a span may cover lines, and the first `</private>` closes it (no
/// nesting). An opening tag without a closing one takes the rest of the text. A closing tag
/// alone is left as is. Borrowed when there is no opening tag.
pub fn strip(text: &str) -> Cow<'_, str> {
    let Some(mut at) = find(text, OPEN) else {
        return Cow::Borrowed(text);
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        out.push_str(&rest[..at]);
        out.push_str(MARKER);
        let inside = &rest[at + OPEN.len()..];
        let Some(end) = find(inside, CLOSE) else {
            return Cow::Owned(out);
        };
        rest = &inside[end + CLOSE.len()..];
        match find(rest, OPEN) {
            Some(next) => at = next,
            None => {
                out.push_str(rest);
                return Cow::Owned(out);
            }
        }
    }
}

/// The byte index of the first ASCII case-insensitive `needle`. Needles here are ASCII and start
/// with `<`, which is never a byte inside a multibyte character, so the index is a char boundary.
fn find(hay: &str, needle: &str) -> Option<usize> {
    hay.as_bytes()
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Whether `text` holds nothing but `[private]` markers and whitespace.
pub fn only_private(text: &str) -> bool {
    text.replace(MARKER, "").trim().is_empty()
}

/// `strip`, refusing with `Invalid` a text that stripping left with nothing but markers: `what`
/// (a summary, a goal) must say something that can be stored.
pub fn required<'a>(what: &str, text: &'a str) -> Result<Cow<'a, str>> {
    let out = strip(text);
    if matches!(out, Cow::Owned(_)) && only_private(&out) {
        return Err(AvError::Invalid(format!(
            "{what} is all inside <private>...</private>, and av stores none of that text; \
             write it with some text outside the tags"
        )));
    }
    Ok(out)
}

/// `strip` for a record's body. A body that holds a tag (any case) or a `\u` escape and parses
/// as JSON (an object, an array or a string; the bodies av writes for handoffs and questions are
/// objects) has each of its strings and keys stripped on its own, after decoding (so a tag
/// written with `\u` escapes counts), and is returned re-encoded from what was parsed, changed or
/// not: what is stored is what was checked (a repeated key keeps only its last value, very large
/// or very precise numbers may be rounded). A tag never removes JSON around it: a span must open
/// and close inside one string. Any other body is stripped as text. Borrowed, byte for byte, when
/// the body has neither a tag nor a `\u` escape.
pub fn strip_body(body: &str) -> Cow<'_, str> {
    strip_json(body, None)
}

/// `strip_body` for a validation's body: a program's captured output (each `output_tail`, the
/// validation's and its checks') is left whole, so an unclosed `<private>` a program printed
/// cannot hide the rest of a failure log; the other strings (the commands) are stripped.
pub fn strip_validation_body(body: &str) -> Cow<'_, str> {
    strip_json(body, Some("output_tail"))
}

fn strip_json<'a>(body: &'a str, keep: Option<&str>) -> Cow<'a, str> {
    // a JSON string can spell a tag with `\u` escapes (Go's encoder writes `<` as `\u003c`), so
    // a body with either is parsed
    if find(body, OPEN).is_none() && !body.contains("\\u") {
        return Cow::Borrowed(body);
    }
    match serde_json::from_str::<serde_json::Value>(body) {
        // the parsed value, not the body: a repeated key's earlier values were never checked
        Ok(mut v) if v.is_object() || v.is_array() || v.is_string() => {
            strip_strings(&mut v, keep);
            Cow::Owned(v.to_string())
        }
        _ => strip(body),
    }
}

/// Strips every string and key of `v` but the values under the key `keep`.
fn strip_strings(v: &mut serde_json::Value, keep: Option<&str>) {
    match v {
        serde_json::Value::String(s) => {
            if let Cow::Owned(t) = strip(s) {
                *s = t;
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|i| strip_strings(i, keep)),
        serde_json::Value::Object(map) => {
            let mut stripped = Vec::new();
            let mut out = serde_json::Map::new();
            for (k, mut val) in std::mem::take(map) {
                if Some(k.as_str()) != keep {
                    strip_strings(&mut val, keep);
                }
                match strip(&k) {
                    Cow::Owned(s) => stripped.push((s, val)),
                    Cow::Borrowed(_) => {
                        out.insert(k, val);
                    }
                }
            }
            // a stripped key that meets one already there gets ` (2)`, ` (3)`, ...: no value is
            // lost, and the keys that had no tag keep their names
            for (k, val) in stripped {
                let mut key = k.clone();
                let mut n = 2;
                while out.contains_key(&key) {
                    key = format!("{k} ({n})");
                    n += 1;
                }
                out.insert(key, val);
            }
            *map = out;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_to_strip_is_borrowed() {
        for text in ["", "plain text", "a </private> alone", "<privat>e"] {
            assert!(
                matches!(strip(text), Cow::Borrowed(t) if t == text),
                "{text}"
            );
        }
    }

    #[test]
    fn a_span_becomes_the_marker() {
        assert_eq!(
            strip("use the <private>staging password</private> here"),
            "use the [private] here"
        );
    }

    #[test]
    fn several_spans_each_become_a_marker() {
        assert_eq!(
            strip("<private>a</private> b <private>c</private>d"),
            "[private] b [private]d"
        );
    }

    #[test]
    fn tag_names_ignore_ascii_case() {
        assert_eq!(strip("x <PRIVATE>a</Private> y"), "x [private] y");
    }

    #[test]
    fn a_span_may_cover_lines() {
        assert_eq!(
            strip("one\n<private>two\nthree</private>\nfour"),
            "one\n[private]\nfour"
        );
    }

    #[test]
    fn the_first_closing_tag_closes() {
        assert_eq!(
            strip("<private>a <private>b</private> c</private> d"),
            "[private] c</private> d"
        );
    }

    #[test]
    fn an_unclosed_tag_takes_the_rest() {
        assert_eq!(strip("keep <private>gone\nand gone"), "keep [private]");
        assert_eq!(
            strip("<private>a</private> b <private>c"),
            "[private] b [private]"
        );
    }

    #[test]
    fn a_closing_tag_alone_stays() {
        assert_eq!(strip("a </private> b"), "a </private> b");
        assert_eq!(
            strip("a </private> <private>b</private>"),
            "a </private> [private]"
        );
    }

    #[test]
    fn multibyte_text_around_the_tags_is_kept() {
        assert_eq!(
            strip("héllo 日本<private>秘密 ✓</private>語 ü"),
            "héllo 日本[private]語 ü"
        );
        assert_eq!(strip("ß<private>é"), "ß[private]");
    }

    #[test]
    fn only_private_is_markers_and_whitespace() {
        assert!(only_private("[private]"));
        assert!(only_private(" [private]\n[private] "));
        assert!(!only_private("[private] and more"));
    }

    #[test]
    fn required_refuses_what_was_all_private() {
        let Err(AvError::Invalid(why)) = required("the summary", " <private>all of it</private> ")
        else {
            panic!("an all-private summary must be refused");
        };
        assert!(why.contains("the summary"), "{why}");
        assert!(why.contains("av"), "{why}");
        assert!(!why.contains("all of it"), "{why}");
        assert_eq!(
            required("s", "a <private>b</private>").unwrap(),
            "a [private]"
        );
        // empty or a literal marker was not private text: the other checks decide
        assert_eq!(required("s", "").unwrap(), "");
        assert_eq!(required("s", "[private]").unwrap(), "[private]");
    }

    #[test]
    fn a_json_body_has_each_string_stripped() {
        let body =
            r#"{"done":"a <private>x","remaining":"y</private> b","n":[1,"<private>z</private>"]}"#;
        let out: serde_json::Value = serde_json::from_str(&strip_body(body)).unwrap();
        assert_eq!(
            out,
            serde_json::json!({"done": "a [private]", "remaining": "y</private> b",
                               "n": [1, "[private]"]})
        );
    }

    #[test]
    fn a_json_key_is_stripped() {
        let body = r#"{"<private>Initech</private>":"uses OIDC","n":{"a <private>b</private>":1}}"#;
        let out: serde_json::Value = serde_json::from_str(&strip_body(body)).unwrap();
        assert_eq!(
            out,
            serde_json::json!({"[private]": "uses OIDC", "n": {"a [private]": 1}})
        );
    }

    #[test]
    fn json_keys_that_strip_to_the_same_text_keep_every_value() {
        let body = r#"{"<private>a</private>":1,"<private>b</private>":2,"[private]":3}"#;
        let out: serde_json::Value = serde_json::from_str(&strip_body(body)).unwrap();
        assert_eq!(
            out,
            serde_json::json!({"[private]": 3, "[private] (2)": 1, "[private] (3)": 2})
        );
    }

    #[test]
    fn an_escaped_tag_in_a_json_body_is_stripped() {
        let body = r#"{"note":"\u003cprivate\u003eInitech\u003c/private\u003e uses OIDC"}"#;
        let out: serde_json::Value = serde_json::from_str(&strip_body(body)).unwrap();
        assert_eq!(out, serde_json::json!({"note": "[private] uses OIDC"}));
        let body = r#"["\u003CPRIVATE>x</private>", "<\u0070rivate>y</private>"]"#;
        let out: serde_json::Value = serde_json::from_str(&strip_body(body)).unwrap();
        assert_eq!(out, serde_json::json!(["[private]", "[private]"]));
    }

    #[test]
    fn a_json_body_with_no_tag_and_no_escape_is_kept_byte_for_byte() {
        for body in [r#"{ "a" : "é \n", "b":[1, 2.50] }"#, r#"{"z":1,"a":"<b>"}"#] {
            assert!(
                matches!(strip_body(body), Cow::Borrowed(b) if b == body),
                "{body}"
            );
        }
    }

    #[test]
    fn a_json_body_with_an_escape_is_stored_as_parsed() {
        let body = r#"{ "a" : 1, "z":"\u003cb\u003e" }"#;
        assert_eq!(strip_body(body), r#"{"a":1,"z":"<b>"}"#);
    }

    #[test]
    fn a_repeated_json_key_keeps_no_private_text() {
        for body in [
            r#"{"note":"<private>Initech's SSO</private>","note":"uses OIDC"}"#,
            r#"{"note":"\u003cprivate\u003eInitech's SSO\u003c/private\u003e","note":"uses OIDC"}"#,
        ] {
            let out = strip_body(body);
            assert!(!out.contains("Initech"), "{out}");
            assert_eq!(out, r#"{"note":"uses OIDC"}"#);
        }
        let body = r#"{"n":[{"a":"<private>Initech</private>","a":"b"}]}"#;
        let out = strip_body(body);
        assert!(!out.contains("Initech"), "{out}");
        assert_eq!(out, r#"{"n":[{"a":"b"}]}"#);
    }

    #[test]
    fn a_top_level_json_string_is_stripped_after_decoding() {
        let body = r#""\u003cprivate\u003eInitech\u003c/private\u003e uses OIDC""#;
        assert_eq!(strip_body(body), r#""[private] uses OIDC""#);
    }

    #[test]
    fn a_validation_body_with_a_repeated_key_keeps_no_private_text() {
        let body =
            r#"{"command":"<private>Initech</private> test","command":"cargo test","exit_code":0}"#;
        let out = strip_validation_body(body);
        assert!(!out.contains("Initech"), "{out}");
        assert_eq!(out, r#"{"command":"cargo test","exit_code":0}"#);
    }

    #[test]
    fn a_text_body_is_stripped_as_text() {
        assert_eq!(strip_body("see <private>this</private>"), "see [private]");
        assert_eq!(strip_body("\"<private>q"), "\"[private]");
        // a JSON string is decoded first, and stays one
        assert_eq!(strip_body("\"<private>q\""), "\"[private]\"");
        assert!(matches!(strip_body(r#"{"a":"b"}"#), Cow::Borrowed(_)));
    }

    #[test]
    fn a_validation_body_keeps_its_captured_output_whole() {
        let body = r#"{"command":"run <private>x</private>","exit_code":1,"output_tail":"<html><private>a\nFAILED","checks":[{"command":"<private>y</private> z","output_tail":"<private>b"}]}"#;
        let out: serde_json::Value = serde_json::from_str(&strip_validation_body(body)).unwrap();
        assert_eq!(
            out,
            serde_json::json!({"command": "run [private]", "exit_code": 1,
                               "output_tail": "<html><private>a\nFAILED",
                               "checks": [{"command": "[private] z", "output_tail": "<private>b"}]})
        );
        assert_eq!(strip_validation_body("not <private>json"), "not [private]");
    }
}
