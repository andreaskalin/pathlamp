//! Byte order marks and blank lines before the first record of a delimited
//! file: the characters of its first field map to where they are written.
//!
//! A mark at the start of the text and one more before the first record are
//! no part of the first field. Any other is a character of its value.

mod csv_field_common;

use csv_field_common::*;
use pathlamp_layout::Cell;
use proptest::prelude::*;

const MARK: &str = "\u{feff}";

/// The offsets of what layout line `line` of `text` draws, each of which is
/// also shown there.
fn drawn(path: &str, text: &str, line: usize) -> Vec<usize> {
    let layout = laid_out(path, text, 1_000_000);
    let units: Vec<_> = layout.map.units(line).collect();
    for unit in units.iter().filter(|unit| unit.width > 0) {
        let cell = Cell {
            line,
            col: unit.col,
        };
        assert_eq!(layout.map.to_cell(unit.offset), Some(cell), "{text:?}");
    }
    units.into_iter().map(|unit| unit.offset).collect()
}

/// `text`, and with tabs for its commas as a `.tsv` file, draws in line
/// `line` the characters at `places`.
#[track_caller]
fn assert_drawn(text: &str, line: usize, places: &[usize]) {
    assert_eq!(drawn("t.csv", text, line), places, "{text:?}");
    let tabs = text.replace(',', "\t");
    assert_eq!(drawn("t.tsv", &tabs, line), places, "{tabs:?}");
}

#[test]
fn a_second_mark_is_no_part_of_the_first_field() {
    assert_drawn(&format!("{MARK}{MARK}abc,d\n"), 0, &[6, 7, 8, 10]);
    assert_drawn(&format!("{MARK}{MARK}\"a\"\"b\",d\n"), 0, &[7, 8, 10, 13]);
    assert_drawn(&format!("{MARK}{MARK}\"a\nb\",d\n"), 0, &[7, 8, 9, 12]);
}

#[test]
fn a_mark_after_blank_lines_is_no_part_of_the_first_field() {
    assert_drawn(&format!("\n{MARK}\"a b\",c\n"), 0, &[5, 6, 7, 10]);
    assert_drawn(&format!("\r\n{MARK}\"a b\",c\r\n"), 0, &[6, 7, 8, 11]);
    assert_drawn(&format!("\n\r\n{MARK}ab,c\n"), 0, &[6, 7, 9]);
    assert_drawn(&format!("{MARK}\n{MARK}ab,c\n"), 0, &[7, 8, 10]);
}

#[test]
fn blank_lines_after_a_second_mark_are_no_part_of_the_first_field() {
    assert_drawn(&format!("{MARK}{MARK}\n\"a b\",c\n"), 0, &[8, 9, 10, 13]);
    assert_drawn(&format!("\n{MARK}\r\n\nab,c\n"), 0, &[7, 8, 10]);
}

#[test]
fn a_third_mark_is_a_character_of_the_first_field() {
    assert_drawn(&format!("{MARK}{MARK}{MARK}ab,c\n"), 0, &[6, 9, 10, 12]);
    assert_drawn(&format!("\n{MARK}{MARK}ab,c\n"), 0, &[4, 7, 8, 10]);
    // The quote is not at the start of the field: it is one of its own.
    let text = format!("{MARK}{MARK}{MARK}\"a\",c\n");
    assert_drawn(&text, 0, &[6, 9, 10, 11, 13]);
}

#[test]
fn a_mark_in_a_later_field_is_a_character_of_it() {
    assert_drawn(&format!("h,i\n{MARK}ab,c\n"), 2, &[4, 7, 8, 10]);
    assert_drawn(&format!("h,i\n\n{MARK}\"a\",c\n"), 2, &[5, 8, 9, 10, 12]);
    assert_drawn(&format!("h,{MARK}i\n"), 0, &[0, 2, 5]);
}

fn blank_lines() -> impl Strategy<Value = String> {
    "(\n|\r\n|\r){0,3}"
}

proptest! {
    #[test]
    fn a_quoted_first_field_is_where_it_is_written_after_marks_and_blank_lines(
        first in any::<bool>(),
        above in blank_lines(),
        second in any::<bool>(),
        below in blank_lines(),
        field in prop::collection::vec(
            prop::sample::select([&PLAIN[..], &[TAB, LF, CRLF, QUOTE]].concat()),
            1..12,
        ),
    ) {
        let mark = |there| if there { MARK } else { "" };
        let mut text = format!("{}{above}{}{below}\"", mark(first), mark(second));
        let mut places = Vec::new();
        for piece in &field {
            places.push(text.len());
            text.push_str(piece.written);
        }
        text.push_str("\",");
        places.push(text.len());
        text.push_str("z\n");
        let layout = laid_out("t.csv", &text, 1_000_000);
        let drawn: Vec<_> = layout.map.units(0).map(|unit| unit.offset).collect();
        prop_assert_eq!(drawn, places, "{:?}", text);
    }
}
