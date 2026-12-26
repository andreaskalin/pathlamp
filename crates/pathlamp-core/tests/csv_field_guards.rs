//! What is right already in the places of a delimited file's fields, and
//! has to stay so: doubled quotes that stand apart, after the first
//! character and without a line break; unquoted fields; a quote that is
//! never closed.

mod csv_field_common;

use csv_field_common::*;
use pathlamp_layout::Cell;
use proptest::prelude::*;

#[test]
fn doubled_quotes_apart_without_a_break_are_where_they_are_written() {
    for value in [
        "ab \"cd\" ef",
        "a\"b",
        "ab \"",
        "a\"b\"c\" d",
        "中\"中 e\u{301}\t\"b",
    ] {
        assert_places(&pieces(value));
    }
}

#[test]
fn a_line_break_at_the_end_of_a_value_loses_nothing_before_it() {
    for value in ["ab\n", "ab cd\r\n", "a \"b\n"] {
        assert_places(&pieces(value));
    }
}

/// The offsets of what the first cell of the last line of `text` draws.
fn last_line(path: &str, text: &str) -> Vec<usize> {
    let layout = laid_out(path, text, 80);
    layout
        .map
        .units(layout.lines.len() - 1)
        .map(|unit| unit.offset)
        .collect()
}

#[test]
fn an_unquoted_field_is_where_it_is_written() {
    // Quotes, backslashes and entities mean nothing in it.
    for field in ["ab cd", "a\"\"b c", "a\\\\b", "&amp;amp; \\*x*"] {
        let text = format!("h\n{field}\n");
        let places: Vec<usize> = field.char_indices().map(|(i, _)| 2 + i).collect();
        assert_eq!(last_line("t.csv", &text), places, "{field:?}");
    }
}

#[test]
fn a_quote_that_is_never_closed_takes_the_rest_of_the_file() {
    let text = "h\n\"ab \"\"cd ef";
    assert_eq!(
        last_line("t.csv", text),
        [3, 4, 5, 6, 8, 9, 10, 11, 12],
        "{text:?}"
    );
    let layout = laid_out("t.csv", text, 80);
    let line = layout.lines.len() - 1;
    assert_eq!(layout.map.to_cell(11), Some(Cell { line, col: 8 }));
}

fn a_piece_without_a_break() -> impl Strategy<Value = Piece> {
    prop_oneof![
        6 => prop::sample::select(PLAIN.to_vec()),
        1 => Just(TAB),
        2 => Just(QUOTE),
    ]
}

proptest! {
    /// Without a break, not starting with a quote, and no quote beside
    /// another.
    #[test]
    fn quotes_after_the_first_character_are_where_they_are_written(
        rest in prop::collection::vec(a_piece_without_a_break(), 0..30),
    ) {
        let mut field = pieces("a");
        field.extend(rest);
        field.dedup_by(|a, b| *a == QUOTE && *b == QUOTE);
        prop_assert_eq!(table("t.csv", &field).wrong(), None);
    }
}
