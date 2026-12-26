//! One character in place of a grapheme of several, while the drawing
//! library has the text.
//!
//! The library lays text out by `char` and leaves out each one with no
//! width of its own: an accent, a joiner, a selector. A grapheme that
//! would be changed by that is handed over as one character of the same
//! width, and put back in what the library draws. So is the caret form of
//! a control character, whose `[` is a bracket to a mermaid reader.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use pathlamp_text::{WidthOptions, grapheme_width, graphemes, is_unsafe, sanitise, width_of};

/// The stand-ins one cell wide: a private use plane.
const NARROW: RangeInclusive<u32> = 0xF_0000..=0xF_FFFD;
/// Those two cells wide: ideographs that Unicode has not assigned, but
/// whose width is set.
const WIDE: RangeInclusive<u32> = 0x3_8000..=0x3_FFFD;

/// What the stand-ins of a text stand for.
#[derive(Debug, Default)]
pub(crate) struct StandIns {
    graphemes: HashMap<char, String>,
}

impl StandIns {
    /// `source` as the library gets it: a grapheme the library would
    /// change has a stand-in, the same one wherever it stands. So has a
    /// control character, for its caret form; any other character that
    /// could act on a terminal is U+FFFD.
    pub(crate) fn hide(source: &str) -> (String, Self) {
        let safe: String = source
            .chars()
            .map(|c| match c {
                c if c.is_ascii() => c,
                c => made_safe(c),
            })
            .collect();
        let mut hidden = String::with_capacity(safe.len());
        let mut given: HashMap<Cow<'_, str>, char> = HashMap::new();
        let (mut narrow, mut wide) = (chars(NARROW), chars(WIDE));
        for grapheme in graphemes(&safe) {
            // A line end, a tab and all that is printed stay as they are.
            let caret = !matches!(grapheme, "\n" | "\r" | "\r\n" | "\t");
            let shown = if caret {
                sanitise(grapheme)
            } else {
                grapheme.into()
            };
            if matches!(shown, Cow::Borrowed(_)) && !is_changed(grapheme) {
                hidden.push_str(grapheme);
                continue;
            }
            let free = match width_of(&shown, WidthOptions::default()) {
                1 => &mut narrow,
                _ => &mut wide,
            };
            let stand_in = given.get(&shown).copied().or_else(|| free.next());
            // A source within the limit has too few graphemes to use up
            // the stand-ins.
            let Some(stand_in) = stand_in else { continue };
            given.insert(shown, stand_in);
            hidden.push(stand_in);
        }
        let graphemes = given
            .into_iter()
            .map(|(g, c)| (c, g.into_owned()))
            .collect();
        (hidden, Self { graphemes })
    }

    /// `text` of a drawing with the graphemes back in their places, and
    /// nothing in it that could act on a terminal. The library turns
    /// entities into characters, so what comes out is looked at too; each
    /// character has a cell, and so has the one put in its place.
    pub(crate) fn show(&self, text: &str) -> String {
        let mut shown = String::with_capacity(text.len());
        for c in text.chars() {
            match self.graphemes.get(&c) {
                Some(grapheme) => shown.push_str(grapheme),
                None => shown.push(made_safe(c)),
            }
        }
        shown
    }
}

/// `c`, or U+FFFD for one that could act on a terminal.
fn made_safe(c: char) -> char {
    if is_unsafe(c) { '\u{fffd}' } else { c }
}

/// Whether the library would change `grapheme`, or take it for a
/// stand-in. One that starts with a mark of mermaid's own is left to be
/// read as that mark, and one with no width would have no cell.
fn is_changed(grapheme: &str) -> bool {
    let Some(first) = grapheme.chars().next() else {
        return false;
    };
    if first.is_ascii() && !first.is_ascii_alphanumeric() || width(grapheme) == 0 {
        return false;
    }
    let is_stand_in = |c| NARROW.contains(&u32::from(c)) || WIDE.contains(&u32::from(c));
    let widths = || grapheme.chars().map(|c| width(c.encode_utf8(&mut [0; 4])));
    grapheme.chars().any(is_stand_in)
        || widths().any(|w| w == 0)
        || widths().sum::<usize>() != width(grapheme)
}

fn chars(range: RangeInclusive<u32>) -> impl Iterator<Item = char> {
    range.filter_map(char::from_u32)
}

/// The width of one grapheme in cells.
fn width(grapheme: &str) -> usize {
    grapheme_width(grapheme, WidthOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// As everywhere in pathlamp. The library has it as one character: the
    /// bracket of an escape's `^[` would end or open a label.
    #[test]
    fn a_control_character_shows_as_its_caret_form() {
        let (hidden, stand_ins) = StandIns::hide("a\u{1b}b\u{0}c\u{7f}\n");
        assert_eq!(hidden.chars().count(), 7);
        assert!(!hidden.contains(['[', '\u{1b}']));
        assert_eq!(width_of(&hidden, WidthOptions::default()), 9);
        assert_eq!(stand_ins.show(hidden.trim_end()), "a^[b^@c^?");
    }

    #[test]
    fn any_other_unsafe_character_is_replaced_going_in_and_coming_out() {
        let (hidden, stand_ins) = StandIns::hide("b\u{202e}c\u{9b}\u{e0041}\n");
        assert_eq!(hidden, "b\u{fffd}c\u{fffd}\u{fffd}\n");
        assert_eq!(
            stand_ins.show("a\u{1b}b\u{202e}\n"),
            "a\u{fffd}b\u{fffd}\u{fffd}"
        );
    }
}
