//! A quoted field of a delimited file with line breaks and doubled quotes:
//! every character drawn maps to where it is written and back.

mod csv_field_common;

use csv_field_common::*;

#[test]
fn the_words_after_a_line_break_are_where_they_are_written() {
    for value in [
        "ab\ncd",
        "ab\ncd ef",
        "a b\nc d e",
        "ab\r\ncd ef",
        "\nab",
        "a\n\nb c",
        "a\r\n\r\nb c",
        " a \n b ",
        "a\tb\nc\td",
        "中\n中",
    ] {
        assert_places(&pieces(value));
    }
}
