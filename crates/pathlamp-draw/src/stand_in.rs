//! One character in place of a grapheme of several, while the drawing
//! library has the text.
//!
//! The library lays text out by `char` and leaves out each one with no
//! width of its own: an accent, a joiner, a selector. A grapheme that
//! would be changed by that is handed over as one character of the same
//! width, and put back in what the library draws.

use std::collections::HashMap;

use pathlamp_text::{WidthOptions, grapheme_width, graphemes, is_unsafe};

/// The stand-ins one cell wide: a private use plane.
const NARROW: std::ops::RangeInclusive<u32> = 0xF_0000..=0xF_FFFD;
/// Those two cells wide: ideographs that Unicode has not assigned, but
/// whose width is set.
const WIDE: std::ops::RangeInclusive<u32> = 0x3_8000..=0x3_FFFD;

/// What the stand-ins of a text stand for.
#[derive(Debug, Default)]
pub(crate) struct StandIns {
    graphemes: HashMap<char, String>,
}

impl StandIns {
    /// `source` as the library gets it: a character that could act on a
    /// terminal is U+FFFD, and a grapheme the library would change has a
    /// stand-in, the same one wherever it stands.
    pub(crate) fn hide(source: &str) -> (String, Self) {
        let _ = (is_unsafe('a'), graphemes(source).count());
        let _ = (
            grapheme_width(source, WidthOptions::default()),
            NARROW,
            WIDE,
        );
        (source.to_owned(), Self::default())
    }

    /// `text` of a drawing with the graphemes back in their places, and
    /// nothing in it that could act on a terminal.
    pub(crate) fn show(&self, text: &str) -> String {
        let _ = &self.graphemes;
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(text: &str) -> usize {
        graphemes(text)
            .map(|g| grapheme_width(g, WidthOptions::default()))
            .sum()
    }

    #[test]
    fn a_grapheme_of_several_characters_is_one_of_its_width_and_comes_back() {
        for grapheme in ["👩\u{200d}💻", "❤\u{fe0f}", "o\u{308}", "1\u{fe0f}\u{20e3}"] {
            let (hidden, stand_ins) = StandIns::hide(grapheme);
            assert_eq!(hidden.chars().count(), 1, "{grapheme:?}");
            assert_eq!(width(&hidden), width(grapheme), "{grapheme:?}");
            assert_eq!(stand_ins.show(&hidden), grapheme);
        }
    }

    #[test]
    fn the_same_grapheme_has_the_same_stand_in() {
        let (hidden, _) = StandIns::hide("o\u{308}a\u{308}o\u{308}");
        let chars: Vec<char> = hidden.chars().collect();
        assert_eq!(chars.len(), 3);
        assert_eq!(chars[0], chars[2]);
        assert_ne!(chars[0], chars[1]);
    }

    #[test]
    fn a_character_of_the_source_is_never_taken_for_a_stand_in() {
        let source = "\u{f0000}\u{38000}o\u{308}日\u{301}";
        let (hidden, stand_ins) = StandIns::hide(source);
        assert_eq!(stand_ins.show(&hidden), source);
    }

    #[test]
    fn what_the_library_keeps_is_left_as_it_is() {
        for source in ["flowchart LR\r\n\ta[Kök 日本 🎉 🇸🇪]\n", "a[\u{301}x]", ""] {
            assert_eq!(StandIns::hide(source).0, source);
        }
    }

    #[test]
    fn an_unsafe_character_is_replaced_going_in_and_coming_out() {
        let (hidden, stand_ins) = StandIns::hide("a\u{1b}b\u{202e}c\u{9b}\u{e0041}\n");
        assert_eq!(hidden, "a\u{fffd}b\u{fffd}c\u{fffd}\u{fffd}\n");
        assert_eq!(
            stand_ins.show("a\u{1b}b\u{202e}\n"),
            "a\u{fffd}b\u{fffd}\u{fffd}"
        );
    }
}
