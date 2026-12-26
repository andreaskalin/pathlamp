//! What is markup or an escape in markdown is nothing special in a quoted
//! field of a delimited file: every character of it maps to itself.

mod csv_field_common;

use csv_field_common::*;

/// Every character of `value` as a piece of its own, written as it is drawn.
fn as_written(value: &'static str) -> Vec<Piece> {
    value
        .char_indices()
        .map(|(at, c)| {
            let c = &value[at..at + c.len_utf8()];
            Piece {
                written: c,
                shown: c,
            }
        })
        .collect()
}

#[test]
fn a_backslash_escapes_nothing() {
    for value in ["a\\\\b", "\\\\", "\\*a\\*", "a\\", "C:\\\\dir\\&amp;"] {
        assert_places(&as_written(value));
    }
}

#[test]
fn an_entity_is_the_characters_it_is_written_with() {
    for value in ["a&amp;b", "a &amp;amp;", "a &#38;#38;", "&lt;b&gt; &copy;"] {
        assert_places(&as_written(value));
    }
}

#[test]
fn markup_characters_are_themselves() {
    for value in [
        "`a` ``b`` ` c `",
        "**a** *b* __c__ ~~d~~",
        "[x](y) ![x](y) <z>",
        "> a | b",
    ] {
        assert_places(&as_written(value));
    }
}

#[test]
fn markup_is_itself_after_a_break_and_doubled_quotes() {
    for (before, value) in [
        ("a\n", "> \\\\b &amp; c"),
        ("\"a\"\r\n", "  > **b** [x](y)"),
        ("a\n\"", "&amp;&amp; `b`"),
    ] {
        let mut field = pieces(before);
        field.extend(as_written(value));
        assert_places(&field);
    }
}
