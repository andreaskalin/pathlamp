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
use std::ops::RangeInclusive;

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
    let mut start = from.max(byte_order_mark_len(text));
    let mut places = Vec::new();
    for line in text[start..].split_inclusive(['\n', '\r']) {
        let marks = line.trim_end_matches(['\n', '\r']);
        places.extend(past_in(marks).map(|at| start + at));
        start += line.len();
    }
    places
}

/// The last byte of the first mark past a limit in `line`.
fn past_in(line: &str) -> Option<usize> {
    let (mut marks, mut levels) = (0, 0);
    let mut place = Place { at: 0, column: 0 };
    // No thematic break starts before this byte.
    let mut no_break = 0;
    loop {
        let text = place.after_blanks(line);
        let rest = &line[text.at..];
        if text.at >= no_break {
            let (len, is_break) = thematic_break(rest);
            if is_break {
                return None;
            }
            no_break = text.at + len;
        }
        let len = mark(rest)?;
        marks += 1;
        levels += 1 + (text.column - place.column) / 2;
        if marks > MARKS || levels > LEVELS {
            return Some(text.at + len - 1);
        }
        let after = Place {
            at: text.at + len,
            column: text.column + rest[..len].chars().count(),
        };
        let next = after.after_blanks(line);
        let blanks = next.column - after.column;
        // Those that are the mark's own.
        let own = match rest.as_bytes()[0] {
            b'>' => blanks.min(1),
            b'[' => blanks,
            _ if next.at == line.len() || blanks > 4 => blanks.min(1),
            _ => blanks,
        };
        place = after.on(line, own);
    }
}

/// A place in a line.
#[derive(Clone, Copy)]
struct Place {
    at: usize,
    /// Within the tab at `at`, if a part of that is passed over.
    column: usize,
}

impl Place {
    fn after_blanks(self, line: &str) -> Place {
        self.on(line, usize::MAX)
    }

    /// After as many `columns` of the blanks that are here.
    fn on(mut self, line: &str, columns: usize) -> Place {
        let to = self.column.saturating_add(columns);
        while self.column < to
            && let Some(blank @ (b' ' | b'\t')) = line.as_bytes().get(self.at)
        {
            let next = match blank {
                b'\t' => (self.column / 4 + 1) * 4,
                _ => self.column + 1,
            };
            self.column = next.min(to);
            self.at += usize::from(next <= to);
        }
        self
    }
}

/// The length of the mark that `rest`, a part of a line up to its end, starts
/// with.
fn mark(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    let is_blank = |at: usize| matches!(bytes.get(at), None | Some(b' ' | b'\t'));
    match bytes.first()? {
        b'>' => Some(1),
        b'-' | b'+' | b'*' => is_blank(1).then_some(1),
        b'0'..=b'9' => {
            let digits = bytes.iter().take(10).take_while(|b| b.is_ascii_digit());
            let digits = digits.count();
            let is_mark = digits < 10
                && matches!(bytes.get(digits), Some(b'.' | b')'))
                && is_blank(digits + 1);
            is_mark.then_some(digits + 1)
        }
        b'[' => {
            let label = rest.strip_prefix("[^")?;
            let end = label.find([']', ' ', '\t'])?;
            (end > 0 && label[end..].starts_with("]:")).then_some(end + 4)
        }
        _ => None,
    }
}

/// How many bytes at the start of `rest`, a part of a line up to its end,
/// could be of one thematic break, and whether they are one. If not, none
/// starts in them.
fn thematic_break(rest: &str) -> (usize, bool) {
    let Some(&first @ (b'-' | b'*' | b'_')) = rest.as_bytes().first() else {
        return (0, false);
    };
    let own = [char::from(first), ' ', '\t'];
    let len = rest.len() - rest.trim_start_matches(own).len();
    let count = rest[..len].bytes().filter(|&b| b == first).count();
    (len, len == rest.len() && count >= 3)
}

/// The last bytes of marks. The first two can have text right behind them, which
/// can be markup or not by what is before it, so they get punctuation first.
const LAST_BYTES: [u8; 7] = *b">:-+*.)";

/// The punctuation that means nothing in markdown at the start of a line, with
/// the names of the entities that show it. It is taken first: what is beside
/// a mark is then emphasis or not as beside the mark itself.
const PUNCTUATION: [(char, &[&str]); 7] = [
    ('{', &["&lcub;", "&lbrace;"]),
    ('}', &["&rcub;", "&rbrace;"]),
    ('%', &["&percnt;"]),
    (';', &["&semi;"]),
    (',', &["&comma;"]),
    ('^', &["&Hat;"]),
    ('@', &["&commat;"]),
];

/// The control characters that are no white space.
const CONTROLS: [RangeInclusive<char>; 3] =
    ['\u{1}'..='\u{8}', '\u{e}'..='\u{1f}', '\u{7f}'..='\u{7f}'];

/// Finds what stands for each byte of `text` at `places`, for
/// [`StandIns::put_in`]. `None` if the text has too many of the candidates
/// itself.
pub(crate) fn hide(text: &str, places: &[usize], stand_ins: &mut StandIns) -> Option<()> {
    let mut free = Free::beside(text);
    let is_named = |names: &[&str]| names.iter().any(|name| text.contains(name));
    let punctuation = PUNCTUATION.iter().filter(|(_, names)| !is_named(names));
    let candidates: Vec<char> = punctuation
        .map(|&(c, _)| c)
        .chain(CONTROLS.into_iter().flatten())
        .collect();
    for last in LAST_BYTES {
        if places.iter().any(|&at| text.as_bytes()[at] == last) {
            stand_ins.of(char::from(last), candidates.iter().copied(), &mut free)?;
        }
    }
    Some(())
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
        let rest = "- {}%;,^@ &#1;&#x2;\u{3}";
        assert_eq!(hidden(rest).0, rest.replace("- ", "\u{4} "));
    }

    /// Punctuation is for the marks that can have text right behind them.
    #[test]
    fn a_quote_mark_has_punctuation_before_a_list_mark_has() {
        let deep = ">".repeat(MARKS);
        let (read, _) = hidden(&format!("- {{}}%;,@\n{deep}>_a_"));
        assert_eq!(read, format!("\u{1} {{}}%;,@\n{deep}^_a_"));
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
        let is_other = |b: &u8| !b.is_ascii_alphanumeric();
        let all: String = (1..=127).filter(is_other).map(char::from).collect();
        let text = format!("{}> {all}", ">".repeat(MARKS));
        assert!(hide(&text, &past(&text, 0), &mut StandIns::default()).is_none());
    }
}
