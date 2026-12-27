//! What the parser takes for one thing in a text of spans before it looks for
//! anything in it: tags, addresses in angle brackets, and what is behind the
//! text of a link.
//!
//! comrak has no way to ask this of it, so its rules are written down again
//! here, and the tests ask it whether they are the same ones. Each function
//! gives the byte offset right after what it finds.

/// Where the openers are that nothing closes: the parser does not look for the
/// end of a later one of the same kind.
#[derive(Debug, Default)]
pub(crate) struct Unclosed {
    comment: bool,
    cdata: bool,
    declaration: bool,
    instruction: bool,
}

/// The end of the tag, comment or address in angle brackets that starts at the
/// `<` at `at` of `s`, if one does.
pub(crate) fn angle(s: &str, at: usize, unclosed: &mut Unclosed) -> Option<usize> {
    let _ = (s, at, unclosed);
    None
}

/// The end of the address and title of a link, its `)` included, that start at
/// the `(` at `at` of `s`.
pub(crate) fn target(s: &str, at: usize) -> Option<usize> {
    let _ = (s, at);
    None
}

/// The label in square brackets that starts at `at` of `s`, without them, and
/// its end.
pub(crate) fn label(s: &str, at: usize) -> Option<(&str, usize)> {
    let _ = (s, at);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use comrak::Arena;
    use comrak::nodes::NodeValue;
    use proptest::prelude::*;

    /// The end of the span that comrak finds after the first `before` bytes of
    /// `s`, if it is one of those that `is` tells, on the first line.
    fn in_comrak(s: &str, before: usize, is: fn(&NodeValue) -> bool) -> Option<usize> {
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, s, &crate::options());
        let paragraph = root.first_child()?;
        paragraph.children().find_map(|node| {
            let ast = node.data();
            let place = ast.sourcepos;
            let found = is(&ast.value) && place.start.column == before + 1;
            found.then_some(place.end.column)
        })
    }

    fn angle_of(s: &str) -> Option<usize> {
        angle(s, 1, &mut Unclosed::default())
    }

    fn is_angle(value: &NodeValue) -> bool {
        matches!(value, NodeValue::HtmlInline(_) | NodeValue::Link(_))
    }

    fn is_link(value: &NodeValue) -> bool {
        matches!(value, NodeValue::Link(_))
    }

    #[test]
    fn tags_and_addresses_end_at_their_own_bracket() {
        for (s, end) in [
            ("a<b>c", Some(4)),
            ("a<b t=\"$x$>\" u='>' v=w/>c", Some(24)),
            ("a</b >c", Some(6)),
            ("a<b t=\"x\"u>c", None),
            ("a<http://a.b/$x$>c", Some(17)),
            ("a<b@c.de>f", Some(9)),
            ("a<!-- > -->c", Some(11)),
            ("a<?x > ?>c", Some(9)),
            ("a<!X y>c", Some(7)),
            ("a<![CDATA[>]]>c", Some(14)),
            ("a<b c", None),
            ("a< b>", None),
        ] {
            assert_eq!(angle_of(s), end, "{s:?}");
            assert_eq!(in_comrak(s, 1, is_angle), end, "{s:?}");
        }
    }

    #[test]
    fn only_the_first_opener_that_is_not_closed_is_looked_for() {
        let mut unclosed = Unclosed::default();
        assert_eq!(angle("<!-- <!-- x", 0, &mut unclosed), None);
        assert!(unclosed.comment);
        assert_eq!(angle("<!-- <!-- x", 5, &mut unclosed), None);
    }

    #[test]
    fn a_target_ends_at_its_parenthesis() {
        for (s, end) in [
            ("[a](u$x$)b", Some(9)),
            ("[a](u(v)w)b", Some(10)),
            ("[a](<u )> \"t )\" )b", Some(17)),
            ("[a]()b", Some(5)),
            ("[a](u v)b", None),
            ("[a](u 't\\' v')b", Some(14)),
            ("[a](u \"t\"v)", None),
            ("[a](u", None),
        ] {
            assert_eq!(target(s, 3), end, "{s:?}");
            assert_eq!(in_comrak(s, 0, is_link), end, "{s:?}");
        }
    }

    #[test]
    fn a_label_has_no_bracket_in_it_but_an_escaped_one() {
        assert_eq!(label("a[ b\\] ]c", 1), Some(("b\\]", 8)));
        assert_eq!(label("a[b[c]", 1), None);
        assert_eq!(label("ab]", 1), None);
        assert_eq!(label(&format!("[{}]", "a".repeat(1001)), 0), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        #[test]
        fn an_angle_bracket_is_read_as_comrak_reads_it(
            pieces in prop::collection::vec(prop::sample::select(&[
                "b", "B1", " ", " ", "\t", "/", ">", ">", "=", "\"", "'", "!", "!--", "--",
                "-", "?", "[CDATA[", "]", "]]>", "-->", "?>", "http:", "x@y", ".z", "é",
                "$", "_", ":", "\\", "<", "`",
            ][..]), 0..10),
        ) {
            let s = format!("a<{}", pieces.concat());
            prop_assert_eq!(angle_of(&s), in_comrak(&s, 1, is_angle), "{:?}", s);
        }

        #[test]
        fn a_target_is_read_as_comrak_reads_it(
            pieces in prop::collection::vec(prop::sample::select(&[
                "u", " ", " ", "\"", "\"", "'", "(", ")", ")", "\\", "<", ">", "$", "é", "\t",
            ][..]), 0..12),
        ) {
            let s = format!("[a]({}", pieces.concat());
            prop_assert_eq!(target(&s, 3), in_comrak(&s, 0, is_link), "{:?}", s);
        }
    }
}
