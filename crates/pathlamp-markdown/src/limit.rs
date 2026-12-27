//! The most blocks that a line can open or go on with.
//!
//! comrak takes any number of marks on a line, and layout draws all the
//! blocks around a line before it: 100 kB of `> - ` on one line were a
//! gigabyte. And what is deeper than [`MAX_DEPTH`](crate::MAX_DEPTH) is not in
//! the model at all. So the first mark of a line that is past [`MARKS`] or
//! [`LEVELS`] is text, and so is the rest of the line.
//!
//! [`past`] looks at the lines before comrak does, each by itself, as comrak
//! goes over the marks of a line. Of each mark past a limit it gives the place
//! of the last byte, without which it is none. comrak gets another
//! character there ([`hide`], see [`crate::stand_ins`]). What is behind the mark
//! starts no block then, since it is not at the start of its line.

use crate::stand_ins::{Free, StandIns};
use pathlamp_text::byte_order_mark_len;

/// The most marks of a line (`>`, `-`, `1.`, `[^a]:`) that open or go on with
/// a block, whatever the indent before them.
const MARKS: usize = 16;

/// The most levels of a line: its marks, and one for each two columns of
/// indent before one, as no list item takes fewer. A level of a list is two
/// blocks, so these are at most 96: below [`MAX_DEPTH`](crate::MAX_DEPTH), and
/// below the 100 past which comrak takes no mark of a list.
const LEVELS: usize = 48;

/// The last byte of each mark of `text` that is the first past a limit on its
/// line, from the byte `from` on: the end of the front matter, which has none.
pub(crate) fn past(text: &str, from: usize) -> Vec<usize> {
    let _ = (text, from, MARKS, LEVELS, byte_order_mark_len(text));
    Vec::new()
}

/// What stands for each byte of `text` at `places`, added to `stand_ins`.
/// `None` if the text has too many of the candidates itself.
pub(crate) fn hide(text: &str, places: &[usize], stand_ins: &mut StandIns) -> Option<()> {
    let _ = (text, places, stand_ins, Free::beside(text));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The place that is hidden in the only line of `line`.
    fn at(line: &str) -> Option<usize> {
        let places = past(line, 0);
        assert!(places.len() <= 1, "{places:?} in {line:?}");
        places.first().copied()
    }

    #[test]
    fn the_last_byte_of_the_first_mark_past_the_marks_is_hidden() {
        for (mark, last) in [
            (">", 0),
            ("> ", 0),
            ("- ", 0),
            ("+\t", 0),
            ("* ", 0),
            ("1. ", 1),
            ("123456789) ", 9),
            ("[^b]: ", 4),
            ("[^\u{e9}]:", 5),
        ] {
            let marks = mark.repeat(MARKS);
            assert_eq!(at(&format!("{marks}a")), None, "{mark:?}");
            let past = Some(marks.len() + last);
            assert_eq!(at(&format!("{marks}{mark}a")), past, "{mark:?}");
            assert_eq!(at(&format!("{marks}{mark}{mark}a\n")), past, "{mark:?}");
        }
    }

    #[test]
    fn two_columns_of_indent_are_a_level() {
        for (columns, room) in [
            (0, 16),
            (64, 16),
            (65, 16),
            (66, 15),
            (90, 3),
            (94, 1),
            (96, 0),
        ] {
            let start = " ".repeat(columns);
            assert_eq!(
                at(&format!("{start}{}a", "> ".repeat(room))),
                None,
                "{columns}"
            );
            let line = format!("{start}{}a", "> ".repeat(room + 1));
            assert_eq!(at(&line), Some(columns + 2 * room), "{columns}");
        }
        assert_eq!(at(&"\t".repeat(23)), None);
        assert_eq!(at(&format!("{}- a", "\t".repeat(23))), None);
        assert_eq!(at(&format!("{}- a", "\t".repeat(24))), Some(24));
    }

    /// A column after `>`, and all of up to four after a list mark, are its own.
    #[test]
    fn the_blanks_of_a_mark_are_no_indent() {
        // 33 levels, so that 15 are left.
        let start = " ".repeat(66);
        for (mark, room) in [
            (">", 15),
            ("> ", 15),
            (">  ", 15),
            (">   ", 8),
            // The tab goes on from the column after the mark's own.
            (">\t", 8),
            ("-    ", 15),
            ("-     ", 5),
            ("-\t", 15),
            ("[^a]:      ", 15),
        ] {
            let line = |marks: usize| format!("{start}{}a", mark.repeat(marks));
            assert_eq!(at(&line(room)), None, "{mark:?}");
            let last = mark.trim_end().len() - 1;
            let past = start.len() + room * mark.len() + last;
            assert_eq!(at(&line(room + 1)), Some(past), "{mark:?}");
        }
    }

    #[test]
    fn a_thematic_break_and_what_is_no_mark_end_the_marks() {
        let deep = "> ".repeat(MARKS);
        for rest in [
            "- - -",
            "***",
            "* * * *\t",
            "_ _ _",
            "a",
            "-a",
            "1.a",
            "1234567890. a",
            "1",
            "[^]: a",
            "[^a b]: c",
            "[^a]",
            "[a]: b",
            "[^a",
            "",
            "  ",
        ] {
            assert_eq!(at(&format!("{deep}{rest}")), None, "{rest:?}");
        }
        for rest in ["- -", "- - - a", "* * -", "-", "1.", "- - - > - - -"] {
            assert!(at(&format!("{deep}{rest}")).is_some(), "{rest:?}");
        }
    }

    #[test]
    fn every_line_is_looked_at_from_its_own_start() {
        let deep = ">".repeat(MARKS + 1);
        for end in ["\n", "\r", "\r\n"] {
            let text = format!("\u{feff}{deep}a{end}b{end}{deep}{end}{end}{deep}");
            let expected: Vec<usize> = text
                .match_indices(&deep)
                .map(|(at, _)| at + MARKS)
                .collect();
            assert_eq!(past(&text, 0), expected, "{end:?}");
            // Not in the front matter.
            let second = text.match_indices(&deep).nth(1).unwrap().0;
            assert_eq!(past(&text, second), expected[1..], "{end:?}");
        }
    }

    /// The text of `rest` behind as many `>` as there can be, as comrak has it
    /// and as it is.
    fn hidden(rest: &str) -> (String, String) {
        let text = format!("{}{rest}", ">".repeat(MARKS));
        let mut stand_ins = StandIns::default();
        let places = past(&text, 0);
        hide(&text, &places, &mut stand_ins).expect("a free character");
        let mut read = text.clone();
        stand_ins.put_in(&mut read, &places);
        assert_eq!(read.len(), text.len());
        let back = stand_ins.put_back(read.clone());
        assert_eq!(back, text);
        (read[MARKS..].to_string(), back)
    }

    #[test]
    fn a_stand_in_is_not_in_the_text_not_as_an_entity_either() {
        assert_eq!(hidden("> a").0, "{ a");
        for has_it in ["{", "&#123;", "&#x7b;", "&#x07B;", "&lcub;", "&lbrace;"] {
            assert_eq!(hidden(&format!("> {has_it}")).0, format!("}} {has_it}"));
        }
        let rest = "- {}%;, &#1;&#x2;\u{3}";
        assert_eq!(hidden(rest).0, rest.replace("- ", "\u{4} "));
    }

    #[test]
    fn different_marks_have_different_stand_ins() {
        let deep = ">".repeat(MARKS);
        let marks = [">", "- ", "+ ", "* ", "1. ", "2) ", "[^a]:", ">"];
        let lines: Vec<String> = marks
            .iter()
            .map(|mark| format!("{deep}{mark}a\n"))
            .collect();
        hidden(&format!("\n{}", lines.concat()));
    }

    /// What is drawn over a mark stays.
    #[test]
    fn only_a_byte_that_is_hidden_is_put_in() {
        let mut stand_ins = StandIns::default();
        let text = format!("{}> a", ">".repeat(MARKS));
        let places = past(&text, 0);
        hide(&text, &places, &mut stand_ins).unwrap();
        let mut drawn = text.replace("> a", "\u{1} a");
        let expected = drawn.clone();
        stand_ins.put_in(&mut drawn, &places);
        assert_eq!(drawn, expected);
    }

    #[test]
    fn there_can_be_no_stand_in() {
        let all: String = (1..=127)
            .filter(|b| !(b'0'..=b'z').contains(b))
            .map(char::from)
            .collect();
        let text = format!("{}> {all}", ">".repeat(MARKS));
        assert!(hide(&text, &past(&text, 0), &mut StandIns::default()).is_none());
    }
}
