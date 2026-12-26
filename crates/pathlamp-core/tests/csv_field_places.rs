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

#[test]
fn the_words_after_a_line_break_and_doubled_quotes_are_where_they_are_written() {
    for value in [
        "ab\ncd \"ef\" gh",
        "ab \"cd\"\nef gh",
        "ab\n\"cd\" gh",
        "ab\"\ncd ef",
        "ab\r\n\"cd ef",
        "ab\"\r\ncd ef",
        "a\"\nb",
        "a\n\"b",
    ] {
        assert_places(&pieces(value));
    }
}

#[test]
fn doubled_quotes_beside_each_other_are_each_from_their_own_pair() {
    for value in ["a\"\"b c", "ab\"\"\" cd", "a \"\"\"\""] {
        assert_places(&pieces(value));
    }
}

#[test]
fn a_quote_at_the_start_of_a_value_is_from_its_own_pair() {
    for value in ["\"a\"", "\"", "\"\"a b", "\"ab\" cd", "\"\ncd ef"] {
        assert_places(&pieces(value));
    }
}
