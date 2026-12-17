//! Characters a reader of a record cannot see but a model reads: removed before a record is
//! stored, so a record cannot carry hidden text or reorder what it shows.

use std::borrow::Cow;

/// Zero-width characters (U+200B to U+200D, U+2060, U+FEFF), bidirectional controls (U+202A to
/// U+202E, U+2066 to U+2069), Unicode tags (U+E0000 to U+E007F) and control characters but `\n`
/// and `\t`. U+200D also joins emoji sequences, which then show as their parts. Borrowed when
/// there is none.
pub fn strip(text: &str) -> Cow<'_, str> {
    if !text.chars().any(hidden) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.chars().filter(|c| !hidden(*c)).collect())
}

fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200D}'
            | '\u{2060}'
            | '\u{FEFF}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{E0000}'..='\u{E007F}'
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
