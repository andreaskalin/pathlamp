//! A quoted field of a delimited file with line breaks and doubled quotes:
//! every character drawn maps to where it is written and back.

mod csv_field_common;

use csv_field_common::*;
use proptest::prelude::*;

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

fn any_piece() -> impl Strategy<Value = Piece> {
    prop_oneof![
        8 => prop::sample::select(PLAIN.to_vec()),
        1 => Just(TAB),
        1 => Just(LF),
        1 => Just(CRLF),
        3 => Just(QUOTE),
    ]
}

/// Fields of pieces, some of them with a break right beside a doubled
/// quote, or an empty line, more often than pieces drawn one by one.
fn any_field() -> impl Strategy<Value = Vec<Piece>> {
    let part = prop_oneof![
        8 => any_piece().prop_map(|p| vec![p]),
        1 => Just(vec![QUOTE, LF]),
        1 => Just(vec![CRLF, QUOTE]),
        1 => Just(vec![LF, CRLF]),
    ];
    prop::collection::vec(part, 1..30).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn every_character_of_a_quoted_field_maps_to_where_it_is_written_and_back(
        field in any_field(),
        path in prop::sample::select(vec!["t.csv", "t.tsv"]),
    ) {
        prop_assert_eq!(table(path, &field).wrong(), None);
    }
}
