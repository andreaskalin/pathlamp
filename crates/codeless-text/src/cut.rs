//! Cutting a long name in the middle so that its start and end survive.

use unicode_segmentation::UnicodeSegmentation;

use crate::width::{WidthOptions, grapheme_width, graphemes, width_of};

/// Shortens `text` to at most `width` columns by replacing its middle with
/// `mark`, keeping a start and an end. Never splits a grapheme cluster, so
/// wide characters stay whole; columns a wide character would overflow are
/// left unused.
///
/// * Text that already fits is returned unchanged.
/// * The end keeps at least the extension (from the last `.`, when that is
///   not the first character) if it fits and leaves a column for the start;
///   otherwise the start and end share the room evenly, the start getting
///   the odd column.
/// * If `width` is narrower than `mark`, there is no room for it: the
///   result is the longest prefix of `text` that fits in `width` columns.
/// * If `width` leaves room for the mark but not for both a start and an
///   end, the result is a start and the mark, or just the mark.
///
/// The caller chooses `mark`, for example `…` or `..` in Ascii.
pub fn cut_middle(text: &str, width: usize, mark: &str, options: WidthOptions) -> String {
    if width_of(text, options) <= width {
        return text.to_string();
    }
    let mark_width = width_of(mark, options);
    if width < mark_width {
        return take_prefix(text, width, options).to_string();
    }
    let avail = width - mark_width;
    let ext_width = text
        .rfind('.')
        .filter(|&i| i > 0)
        .map_or(0, |i| width_of(&text[i..], options));
    let tail_budget = if ext_width > 0 && ext_width < avail {
        (avail / 2).max(ext_width)
    } else {
        avail / 2
    };
    let head = take_prefix(text, avail - tail_budget, options);
    let tail = take_suffix(text, tail_budget, options);
    format!("{head}{mark}{tail}")
}

/// The longest prefix of `text` of at most `width` columns.
fn take_prefix(text: &str, width: usize, options: WidthOptions) -> &str {
    let mut used = 0;
    let mut end = 0;
    for g in graphemes(text) {
        used += grapheme_width(g, options);
        if used > width {
            break;
        }
        end += g.len();
    }
    &text[..end]
}

/// The longest suffix of `text` of at most `width` columns.
fn take_suffix(text: &str, width: usize, options: WidthOptions) -> &str {
    let mut used = 0;
    let mut start = text.len();
    for g in text.graphemes(true).rev() {
        used += grapheme_width(g, options);
        if used > width {
            break;
        }
        start -= g.len();
    }
    &text[start..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const OPT: WidthOptions = WidthOptions {
        ambiguous: crate::AmbiguousWidth::Narrow,
    };

    fn cut(text: &str, width: usize, mark: &str) -> String {
        cut_middle(text, width, mark, OPT)
    }

    fn text_strategy() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            prop_oneof![
                4 => "[a-z.\\-_]",
                2 => "[\u{4e00}-\u{4e30}]",
                1 => Just("e\u{301}".to_string()),
                1 => Just("\u{1f1f8}\u{1f1ea}".to_string()),
            ],
            0..60,
        )
        .prop_map(|v| v.concat())
    }

    proptest! {
        #[test]
        fn result_fits_and_keeps_start_and_end(
            text in text_strategy(),
            width in 3usize..40,
            ascii in any::<bool>(),
        ) {
            let mark = if ascii { ".." } else { "\u{2026}" };
            let out = cut(&text, width, mark);
            prop_assert!(width_of(&out, OPT) <= width);
            if width_of(&text, OPT) <= width {
                prop_assert_eq!(&out, &text);
            } else {
                let ok = out.char_indices().any(|(i, _)| {
                    out[i..].starts_with(mark) &&
                    text.starts_with(&out[..i]) && text.ends_with(&out[i + mark.len()..])
                });
                prop_assert!(ok, "{out:?} is not start + mark + end of {text:?}");
            }
        }
    }

    #[test]
    fn text_that_fits_is_unchanged() {
        assert_eq!(cut("main.rs", 7, "\u{2026}"), "main.rs");
        assert_eq!(cut("", 0, "\u{2026}"), "");
    }

    #[test]
    fn similar_long_names_stay_distinguishable_and_keep_extension() {
        let a = cut("very-long-module-name-for-parser.rs", 26, "\u{2026}");
        let b = cut("very-long-module-name-for-printer.rs", 26, "\u{2026}");
        assert_ne!(a, b);
        assert!(a.ends_with(".rs") && b.ends_with(".rs"), "{a} {b}");
        assert!(width_of(&a, OPT) <= 26 && width_of(&b, OPT) <= 26);
    }

    #[test]
    fn extension_is_kept_even_when_it_exceeds_half() {
        let out = cut("ab-cdefghijklmnop.markdown", 14, "\u{2026}");
        assert!(out.ends_with(".markdown"), "{out}");
        assert!(out.starts_with("ab"), "{out}");
    }

    #[test]
    fn dot_as_first_character_is_not_an_extension() {
        let out = cut(".abcdefghijklmnopqrstuvwxyz", 10, "\u{2026}");
        assert_eq!(width_of(&out, OPT), 10);
        assert!(out.starts_with(".abcd"), "{out}");
    }

    #[test]
    fn wide_characters_are_never_split_or_overflow() {
        let text = "\u{4e00}\u{4e01}\u{4e02}\u{4e03}\u{4e04}\u{4e05}\u{4e06}\u{4e07}";
        for width in 3..=15 {
            let out = cut(text, width, "\u{2026}");
            assert!(width_of(&out, OPT) <= width, "{width}: {out}");
            assert!(out.contains('\u{2026}'));
            assert!(
                out.chars()
                    .all(|c| c == '\u{2026}' || ('\u{4e00}'..='\u{4e07}').contains(&c))
            );
        }
        assert_eq!(cut(text, 5, "\u{2026}"), "\u{4e00}\u{2026}\u{4e07}");
    }

    #[test]
    fn combining_marks_stay_with_their_base() {
        let text = "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}";
        let out = cut(text, 4, "..");
        assert_eq!(out, "e\u{301}..e\u{301}");
    }

    #[test]
    fn narrower_than_the_mark_gives_a_plain_prefix() {
        assert_eq!(cut("abcdef", 1, ".."), "a");
        assert_eq!(cut("abcdef", 0, ".."), "");
        assert_eq!(cut("\u{4e00}\u{4e01}", 1, ".."), "");
    }

    #[test]
    fn exactly_the_mark_width_gives_just_the_mark() {
        assert_eq!(cut("abcdef", 2, ".."), "..");
    }
}
