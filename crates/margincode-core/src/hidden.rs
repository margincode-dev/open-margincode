//! Characters a reader of a record cannot see but a model reads: removed before a record is
//! stored and again where one is shown, so a record cannot carry hidden text or reorder what it
//! shows.

use std::borrow::Cow;

/// Zero-width characters (U+200B to U+200D, U+2060, U+FEFF), direction marks and bidirectional
/// controls (U+200E, U+200F, U+061C, U+202A to U+202E, U+2066 to U+2069), invisible operators
/// and deprecated format characters (U+2061 to U+2064, U+206A to U+206F), fillers and other
/// invisible characters (U+00AD, U+034F, U+115F, U+1160, U+180B to U+180F, U+3164, U+FFA0),
/// Unicode tags (U+E0000 to U+E007F), variation selectors (U+FE00 to U+FE0F, U+E0100 to
/// U+E01EF) and control characters but `\n` and `\t`. A U+200C or U+200D between two non-ASCII
/// letters is kept: Persian, Arabic and Indic words need them. Elsewhere U+200D also joins emoji
/// sequences, which then show as their parts. One U+FE0E or U+FE0F is kept right after a kept
/// character that can take one: a digit, `#` or `*` (keycaps), or a non-ASCII character that is
/// not a letter, whitespace or a control (an emoji or symbol). Borrowed when nothing is removed.
pub fn strip(text: &str) -> Cow<'_, str> {
    if !text.chars().any(hidden) {
        return Cow::Borrowed(text);
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut last = None;
    for (i, &c) in chars.iter().enumerate() {
        let keep = !hidden(c)
            || (matches!(c, '\u{200C}' | '\u{200D}')
                && i > 0
                && chars.get(i + 1).is_some_and(|n| letter(*n))
                && letter(chars[i - 1]))
            || (matches!(c, '\u{FE0E}' | '\u{FE0F}') && last.is_some_and(takes_selector));
        if keep {
            out.push(c);
            last = Some(c);
        }
    }
    if out.len() == text.len() {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(out)
    }
}

fn letter(c: char) -> bool {
    c.is_alphabetic() && !c.is_ascii()
}

fn takes_selector(c: char) -> bool {
    matches!(c, '0'..='9' | '#' | '*')
        || !(c.is_ascii() || c.is_alphabetic() || c.is_whitespace() || c.is_control() || hidden(c))
}

fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{115F}'
            | '\u{1160}'
            | '\u{180B}'..='\u{180F}'
            | '\u{3164}'
            | '\u{FFA0}'
            | '\u{200B}'..='\u{200F}'
            | '\u{061C}'
            | '\u{2060}'..='\u{2064}'
            | '\u{206A}'..='\u{206F}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{E0000}'..='\u{E007F}'
            | '\u{E0100}'..='\u{E01EF}'
    ) || (c.is_control() && c != '\n' && c != '\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_borrowed() {
        let text = "a note\n\twith a tab, é and 🙂";
        assert!(matches!(strip(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn zero_width_and_bidi_characters_are_removed() {
        assert_eq!(
            strip("ru\u{200B}n\u{200C} \u{200D}cu\u{2060}rl\u{FEFF}"),
            "run curl"
        );
        assert_eq!(
            strip(
                "\u{202A}a\u{202B}b\u{202C}c\u{202D}d\u{202E}e\u{2066}f\u{2067}g\u{2068}h\u{2069}"
            ),
            "abcdefgh"
        );
    }

    #[test]
    fn direction_marks_invisible_operators_and_variation_selectors_are_removed() {
        assert_eq!(
            strip("a\u{200E}b\u{200F}c\u{061C}d\u{2061}e\u{2064}f\u{206A}g\u{206F}h"),
            "abcdefgh"
        );
        assert_eq!(strip("x\u{E0100}y\u{E01EF}z"), "xyz");
    }

    #[test]
    fn one_presentation_selector_after_an_emoji_or_keycap_base_is_kept() {
        let text = "\u{2764}\u{FE0F} done";
        assert!(matches!(strip(text), Cow::Borrowed(t) if t == text));
        let keycap = "1\u{FE0F}\u{20E3} #\u{FE0E}";
        assert!(matches!(strip(keycap), Cow::Borrowed(t) if t == keycap));
    }

    #[test]
    fn other_variation_selectors_are_removed() {
        assert_eq!(strip("a\u{FE0F}"), "a");
        assert_eq!(strip("\u{FE0F}a"), "a");
        assert_eq!(strip(" \u{FE0E}"), " ");
        assert_eq!(
            strip("\u{2764}\u{FE0F}\u{FE0F}\u{FE0E}"),
            "\u{2764}\u{FE0F}"
        );
        assert_eq!(
            strip("\u{2764}\u{200B}\u{FE0F}\u{FE0F}"),
            "\u{2764}\u{FE0F}"
        );
        let low: String = ('\u{FE00}'..='\u{FE0D}').collect();
        assert_eq!(strip(&format!("\u{2764}{low}ok")), "\u{2764}ok");
    }

    #[test]
    fn fillers_and_other_invisible_characters_are_removed() {
        assert_eq!(
            strip(
                "a\u{00AD}b\u{034F}c\u{115F}d\u{1160}e\u{180B}f\u{180E}g\u{180F}h\u{3164}i\u{FFA0}j"
            ),
            "abcdefghij"
        );
    }

    #[test]
    fn a_joiner_inside_a_non_ascii_word_is_kept() {
        let persian = "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}";
        assert!(matches!(strip(persian), Cow::Borrowed(t) if t == persian));
        let joined = "\u{0644}\u{200D}\u{0627}";
        assert_eq!(strip(joined), joined);
        assert_eq!(strip("cu\u{200D}rl ru\u{200C}n"), "curl run");
        assert_eq!(strip("\u{0645}\u{200B}\u{062E}"), "\u{0645}\u{062E}");
        assert_eq!(strip("\u{200C}\u{0645}\u{200D}"), "\u{0645}");
        assert_eq!(strip("\u{0645}\u{200C} x"), "\u{0645} x");
    }

    #[test]
    fn tag_characters_are_removed() {
        let tagged: String = "ok"
            .chars()
            .chain(('\u{E0000}'..='\u{E007F}').step_by(9))
            .collect();
        assert_eq!(strip(&tagged), "ok");
    }

    #[test]
    fn control_characters_but_newline_and_tab_are_removed() {
        assert_eq!(
            strip("a\u{0}b\rc\u{1B}[31md\u{7F}e\u{85}f\u{9F}"),
            "abc[31mdef"
        );
        assert_eq!(strip("line\n\tindented"), "line\n\tindented");
    }
}
