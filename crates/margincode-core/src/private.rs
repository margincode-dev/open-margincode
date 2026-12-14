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

/// `strip` for a record's body. A JSON object or array (the bodies av writes for handoffs and
/// questions) has each of its strings stripped on its own, so a tag never
/// removes JSON around it; any other body is stripped as text.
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
    if find(body, OPEN).is_none() {
        return Cow::Borrowed(body);
    }
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(mut v) if v.is_object() || v.is_array() => {
            strip_strings(&mut v, keep);
            Cow::Owned(v.to_string())
        }
        _ => strip(body),
    }
}

/// Strips every string of `v` but those under the key `keep`.
fn strip_strings(v: &mut serde_json::Value, keep: Option<&str>) {
    match v {
        serde_json::Value::String(s) => {
            if let Cow::Owned(t) = strip(s) {
                *s = t;
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|i| strip_strings(i, keep)),
        serde_json::Value::Object(map) => {
            for (k, val) in map.iter_mut() {
                if Some(k.as_str()) != keep {
                    strip_strings(val, keep);
                }
            }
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
    fn a_text_body_is_stripped_as_text() {
        assert_eq!(strip_body("see <private>this</private>"), "see [private]");
        assert_eq!(strip_body("\"<private>q\""), "\"[private]");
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
