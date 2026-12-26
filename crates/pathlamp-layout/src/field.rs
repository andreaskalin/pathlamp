//! The fields of a delimited file: where each character of a value is
//! written.
//!
//! The cell of a [`table`](pathlamp_model::DocumentKind::Table) document is
//! a span over its field as written, whose text is the field's value. The
//! two differ by the rules of delimited files alone, not by those of
//! markdown (see the `inline` module): a backslash, an entity and markup
//! are the characters they are written with. Each character of the value
//! is one piece of the field, in order:
//!
//! * in quotes, a doubled quote is one quote;
//! * a line break is the space it is shown as, a CR LF one space;
//! * any other character is itself, also a quote where the field is not
//!   in quotes, or no longer: after `"ab"` the field `"ab"c"d` goes on
//!   without them.
//!
//! The quotes around the value render nothing. A grapheme is from the
//! start of its first character's piece to the end of its last one's.

use pathlamp_text::graphemes;
use std::ops::Range;

/// Each grapheme of `value` with the range of `text` it is written at, in
/// the field at `source`; see the module docs.
pub(crate) fn align<'v>(
    value: &'v str,
    text: &str,
    source: Range<usize>,
) -> Vec<(&'v str, Range<usize>)> {
    let end = source.end;
    let mut pieces = Pieces {
        text: &text[..end],
        at: source.start,
        quoted: false,
    };
    pieces.quoted = pieces.skip_quote();
    graphemes(value)
        .map(|g| {
            let whole = g
                .chars()
                .map(|_| pieces.next().unwrap_or(end..end))
                .reduce(|whole, piece| whole.start..piece.end);
            (g, whole.unwrap_or(end..end))
        })
        .collect()
}

/// The pieces of a field not read yet, one for each character of its
/// value.
struct Pieces<'t> {
    /// The document text up to the field's end.
    text: &'t str,
    at: usize,
    /// Whether that is between the quotes around the value.
    quoted: bool,
}

impl Pieces<'_> {
    /// Go past a quote that renders nothing, if one is next.
    fn skip_quote(&mut self) -> bool {
        let quote = self.text[self.at..].starts_with('"');
        self.at += usize::from(quote);
        quote
    }
}

impl Iterator for Pieces<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let doubled = self.quoted && self.text[self.at..].starts_with("\"\"");
        if self.quoted && !doubled {
            self.quoted = !self.skip_quote();
        }
        let rest = &self.text[self.at..];
        let len = if doubled || rest.starts_with("\r\n") {
            2
        } else {
            rest.chars().next()?.len_utf8()
        };
        self.at += len;
        Some(self.at - len..self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each grapheme of `value` with the slice of `field` it is written as,
    /// `field` being after other text.
    #[track_caller]
    fn assert_aligned(value: &str, field: &str, expected: &[(&str, Range<usize>)]) {
        let text = format!("é,{field},\"");
        let aligned: Vec<_> = align(value, &text, 3..3 + field.len())
            .into_iter()
            .map(|(g, range)| (g, range.start - 3..range.end - 3))
            .collect();
        assert_eq!(aligned, expected, "{field:?}");
    }

    #[test]
    fn a_doubled_quote_is_one_piece() {
        assert_aligned(
            "\"\"a\"",
            "\"\"\"\"\"a\"\"\"",
            &[("\"", 1..3), ("\"", 3..5), ("a", 5..6), ("\"", 6..8)],
        );
    }

    #[test]
    fn a_line_break_is_the_space_it_is_shown_as() {
        assert_aligned(
            "a   b ",
            "\"a\r\n\n\rb \"",
            &[
                ("a", 1..2),
                (" ", 2..4),
                (" ", 4..5),
                (" ", 5..6),
                ("b", 6..7),
                (" ", 7..8),
            ],
        );
    }

    #[test]
    fn a_field_that_goes_on_after_its_quotes_has_quotes_of_its_own() {
        assert_aligned(
            "ac\"\"d",
            "\"a\"c\"\"d",
            &[
                ("a", 1..2),
                ("c", 3..4),
                ("\"", 4..5),
                ("\"", 5..6),
                ("d", 6..7),
            ],
        );
    }

    #[test]
    fn a_field_that_is_never_closed_goes_on_to_its_end() {
        assert_aligned("a\"", "\"a\"\"", &[("a", 1..2), ("\"", 2..4)]);
    }

    #[test]
    fn a_mark_joins_what_a_quote_and_a_break_are_shown_as() {
        assert_aligned(
            "\"\u{301} \u{301}b",
            "\"\"\"\u{301}\r\n\u{301}b\"",
            &[("\"\u{301}", 1..5), (" \u{301}", 5..9), ("b", 9..10)],
        );
        // A prepended mark, before a quote.
        assert_aligned(
            "\u{600}\"b",
            "\"\u{600}\"\"b\"",
            &[("\u{600}\"", 1..5), ("b", 5..6)],
        );
    }

    #[test]
    fn a_value_that_is_not_the_fields_has_its_rest_at_the_end() {
        assert_aligned("abc", "\"a\"", &[("a", 1..2), ("b", 3..3), ("c", 3..3)]);
    }
}
