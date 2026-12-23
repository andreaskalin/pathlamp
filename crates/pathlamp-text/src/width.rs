//! Grapheme iteration, display width and tab expansion.
//!
//! Display columns are 0-based: "placed at column 4" means four columns
//! precede the item. This module only answers "how wide is this text" and
//! "where is the next tab stop"; deciding when to wrap belongs to layout.

use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete, UnicodeSegmentation};
use unicode_width::UnicodeWidthStr;

/// The widest a single grapheme cluster can be, in columns.
const MAX_GRAPHEME_WIDTH: usize = 2;

/// How East Asian ambiguous-width characters are measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmbiguousWidth {
    /// One column (the default, matching most western terminals).
    #[default]
    Narrow,
    /// Two columns (CJK-configured terminals).
    Wide,
}

/// Options controlling how display width is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidthOptions {
    /// Width of East Asian ambiguous-width characters.
    pub ambiguous: AmbiguousWidth,
}

/// Iterates over the extended grapheme clusters of `text`.
pub fn graphemes(text: &str) -> impl Iterator<Item = &str> {
    text.graphemes(true)
}

/// The bytes before an offset that [`grapheme_boundary_at_or_after`]
/// reads as context: enough for nearly all text, which needs only the
/// character before.
const BOUNDARY_CONTEXT: usize = 1024;

/// The first grapheme boundary of `text` at or after the byte offset
/// `at` (inside a character too), or the end of `text` when there is
/// none before it. `from` is a grapheme boundary at or before `at`: the
/// boundaries are those of `text[from..]`, and no context before `from`
/// is read.
///
/// Found by a grapheme cursor at `at`, with at most about a kilobyte
/// before it as context. A rule that needs more (a long run of regional
/// indicators, an emoji ZWJ sequence or an Indic conjunct with a long
/// run of marks) is answered by walking the graphemes from `from`, so
/// the answer is always the walk's.
pub fn grapheme_boundary_at_or_after(text: &str, from: usize, at: usize) -> usize {
    let rest = &text[from..];
    let mut at = at.clamp(from, text.len()) - from;
    while !rest.is_char_boundary(at) {
        at += 1;
    }
    let mut start = at.saturating_sub(BOUNDARY_CONTEXT);
    while !rest.is_char_boundary(start) {
        start += 1;
    }
    let chunk = &rest[start..];
    let mut cursor = GraphemeCursor::new(at, rest.len(), true);
    let found = match cursor.is_boundary(chunk, start) {
        Ok(true) => Ok(Some(at)),
        Ok(false) => cursor.next_boundary(chunk, start),
        Err(incomplete) => Err(incomplete),
    };
    match found {
        Ok(boundary) => from + boundary.unwrap_or(rest.len()),
        Err(_) => walk_to_boundary(text, from, from + at),
    }
}

/// The first grapheme boundary of `text` at or after `at`, walking the
/// graphemes of `text[from..]`.
fn walk_to_boundary(text: &str, from: usize, at: usize) -> usize {
    let mut boundary = from;
    for g in graphemes(&text[from..]) {
        if boundary >= at {
            return boundary;
        }
        boundary += g.len();
    }
    boundary
}

/// The bytes of the grapheme before a seam that [`joins`] reads in one
/// chunk with the character after it: nearly every grapheme is shorter.
const SEAM_CONTEXT: usize = 60;

/// Whether the grapheme `next` joins the grapheme `last` before it into
/// one grapheme cluster: whether `last` followed by `next` has no
/// grapheme boundary between the two. Never when either is empty.
///
/// Two [`other`] characters at the seam, as printable ASCII and CJK
/// ideographs are, have a boundary between them: that is answered from
/// the two alone. Else a grapheme cursor is asked at the seam, with
/// `last` as all the text before it: the end of `last` and the first
/// character of `next` are copied into a buffer on the stack, so
/// nothing is allocated. The cursor reads the character before the seam
/// from that chunk, never from a context it asks for: given only as
/// context, a prepended mark is taken to join whatever follows it, a
/// control too.
pub fn joins(last: &str, next: &str) -> bool {
    let Some(after) = next.chars().next() else {
        return false;
    };
    // Also when `last` is empty.
    let Some(before) = last.chars().next_back() else {
        return false;
    };
    if other(before) && other(after) {
        return false;
    }
    let mut from = last.len().saturating_sub(SEAM_CONTEXT);
    while !last.is_char_boundary(from) {
        from += 1;
    }
    let tail = &last[from..];
    let mut buffer = [0u8; SEAM_CONTEXT + 4];
    buffer[..tail.len()].copy_from_slice(tail.as_bytes());
    let end = tail.len() + after.encode_utf8(&mut buffer[tail.len()..]).len();
    let Ok(chunk) = std::str::from_utf8(&buffer[..end]) else {
        return false;
    };
    let mut cursor = GraphemeCursor::new(last.len(), last.len() + next.len(), true);
    loop {
        match cursor.is_boundary(chunk, from) {
            Ok(boundary) => return !boundary,
            // More of `last` before the chunk, which starts the text.
            Err(GraphemeIncomplete::PreContext(end)) => cursor.provide_context(&last[..end], 0),
            // `is_boundary` asks for nothing but context before the chunk.
            Err(_) => return false,
        }
    }
}

/// Display width in columns of one grapheme cluster.
///
/// Never more than 2. A cluster that starts with a C0/C1 control character
/// (including DEL, tab and the `\r\n` pair) has width 0: control characters
/// are sanitised into visible forms before layout, and tabs are expanded by
/// [`expand_tabs`] before measuring. Combining marks, zero-width joiners and
/// variation selectors add nothing inside a cluster, so ZWJ emoji sequences,
/// VS16 emoji, keycaps and regional-indicator flag pairs measure as one glyph.
pub fn grapheme_width(grapheme: &str, options: WidthOptions) -> usize {
    if grapheme.chars().next().is_none_or(char::is_control) {
        return 0;
    }
    let width = match options.ambiguous {
        AmbiguousWidth::Narrow => grapheme.width(),
        AmbiguousWidth::Wide => grapheme.width_cjk(),
    };
    width.min(MAX_GRAPHEME_WIDTH)
}

/// Whether `text` is printable ASCII: a space or a visible character
/// in every byte, so one cell per byte and a grapheme per byte.
pub fn is_printable_ascii(text: &str) -> bool {
    text.bytes().all(printable)
}

/// Whether `byte` is printable ASCII: a space or a visible character.
fn printable(byte: u8) -> bool {
    matches!(byte, b' '..=b'~')
}

/// The width of `text` on one row that is never broken, counted from
/// its bytes: a run of printable ASCII is one cell per byte, without
/// segmenting it, and the stretches between runs are segmented alone.
///
/// Two printable ASCII bytes in a row have a grapheme boundary between
/// them, and segmenting from a boundary gives the boundaries the whole
/// text has. So the text is cut at every such pair: a stretch starts at
/// the last byte of the run before it (a combining mark may join that
/// byte) and runs on to the first byte of the next pair (a prepended
/// mark may join that byte).
///
/// A stretch with a tab or a character [`sanitise`](crate::sanitise)
/// replaces is not shown as itself: `rule` gives what it adds, called
/// with the stretch, the column counted before it and the printable
/// ASCII byte before it (empty at the start of `text`). Every other
/// stretch adds what [`width_of`] gives it.
pub fn row_width(
    text: &str,
    options: WidthOptions,
    rule: &mut dyn FnMut(&str, usize, &str) -> usize,
) -> usize {
    let bytes = text.as_bytes();
    let (mut col, mut at) = (0, 0);
    while at < bytes.len() {
        let Some(run) = bytes[at..].iter().position(|&byte| !printable(byte)) else {
            return col + bytes.len() - at;
        };
        let start = at + run.saturating_sub(1);
        let end = stretch_end(bytes, at + run);
        col += start - at;
        let stretch = &text[start..end];
        col += if needs_rule(stretch) {
            rule(stretch, col, &text[start.saturating_sub(1)..start])
        } else {
            stretch_width(stretch, options)
        };
        at = end;
    }
    col
}

/// The end of the stretch that holds the byte at `from`: just after the
/// first byte at or after it that a printable ASCII byte follows, when
/// it is printable ASCII too; the end of `bytes` when there is none.
fn stretch_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .windows(2)
        .position(|pair| printable(pair[0]) && printable(pair[1]))
        .map_or(bytes.len(), |pair| from + pair + 1)
}

/// Whether `stretch` is not shown as itself: it has a tab, or a
/// character [`sanitise`](crate::sanitise) replaces.
fn needs_rule(stretch: &str) -> bool {
    // Every such character has a suspect byte.
    stretch.bytes().any(suspect)
        && (stretch.contains('\t') || crate::pieces(stretch).any(|piece| piece.replaced))
}

/// Whether `byte` may be part of a character [`sanitise`](crate::sanitise)
/// replaces: a byte below a space or DEL, or the lead byte of C1
/// controls (0xC2), of the bidi embeddings and isolates (0xE2) or of tag
/// characters (0xF3).
fn suspect(byte: u8) -> bool {
    matches!(byte, 0x00..=0x1f | 0x7f | 0xc2 | 0xe2 | 0xf3)
}

/// What [`width_of`] gives `stretch`, a printable ASCII grapheme counted
/// as one cell without measuring it.
fn stretch_width(stretch: &str, options: WidthOptions) -> usize {
    graphemes(stretch)
        .map(|g| match g.as_bytes() {
            [byte] if printable(*byte) => 1,
            _ => grapheme_width(g, options),
        })
        .sum()
}

/// A part of a line, as [`line_units`] walks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineUnit<'t> {
    /// A run of printable ASCII, each byte a grapheme of the line.
    Plain(&'t str),
    /// A grapheme of the line, and its width ([`grapheme_width`]) when it
    /// is shown as itself: it is no tab, and [`sanitise`](crate::sanitise)
    /// leaves it as it is.
    Grapheme(&'t str, Option<usize>),
}

/// Calls `f` with the graphemes of `text` in order, as [`graphemes`]
/// gives them, runs of printable ASCII together, without segmenting
/// most of the text.
///
/// There is a grapheme boundary between two characters when either is a
/// tab (a control) or both are [`other`]. So a run of printable ASCII is
/// a run of graphemes but for its last byte, which is one too when a tab
/// or an `other` character follows it; any other character with such a
/// boundary on each side is a grapheme alone. Only the text between two
/// such boundaries is segmented, alone, as it may be: no rule of
/// segmentation looks back past an `other` character or a tab.
pub fn line_units<'t>(text: &'t str, options: WidthOptions, f: &mut dyn FnMut(LineUnit<'t>)) {
    let bytes = text.as_bytes();
    // The start of what is still to be walked, a grapheme boundary.
    let mut at = 0;
    while at < bytes.len() {
        if printable(bytes[at]) {
            let run = bytes[at..]
                .iter()
                .position(|&byte| !printable(byte))
                .map_or(bytes.len(), |n| at + n);
            let apart = text[run..]
                .chars()
                .next()
                .is_none_or(|next| next == '\t' || other(next));
            let end = if apart { run } else { run - 1 };
            if end > at {
                f(LineUnit::Plain(&text[at..end]));
                at = end;
                continue;
            }
        }
        let mut chars = text[at..].char_indices();
        let (_, mut before) = chars.next().expect("a character at a boundary");
        let mut end = text.len();
        for (i, c) in chars {
            if before == '\t' || c == '\t' || (other(before) && other(c)) {
                end = at + i;
                break;
            }
            before = c;
        }
        let part = &text[at..end];
        if part.chars().nth(1).is_none() {
            f(line_unit(part, options));
        } else {
            graphemes(part).for_each(|g| f(line_unit(g, options)));
        }
        at = end;
    }
}

/// The grapheme `g` as [`line_units`] gives it.
fn line_unit(g: &str, options: WidthOptions) -> LineUnit<'_> {
    let itself = g != "\t"
        && (!g.bytes().any(suspect) || matches!(crate::sanitise(g), std::borrow::Cow::Borrowed(_)));
    LineUnit::Grapheme(g, itself.then(|| grapheme_width(g, options)))
}

/// Whether `c` is one of a set of characters whose grapheme cluster
/// break property is Other, so that no rule joins one to an `other`
/// character before or after it: printable ASCII, and the letters,
/// punctuation, symbols, kana, ideographs and emoji of the blocks below,
/// without their marks and format characters.
fn other(c: char) -> bool {
    matches!(
        u32::from(c),
        0x20..=0x7e
            | 0xa0..=0xac
            | 0xae..=0x2ff
            | 0x370..=0x482
            | 0x48a..=0x52f
            | 0x1e00..=0x1fff
            | 0x2000..=0x200a
            | 0x2010..=0x2027
            | 0x202f..=0x205f
            | 0x2070..=0x20cf
            | 0x20f1..=0x2bff
            | 0x3000..=0x3029
            | 0x3030..=0x303f
            | 0x3041..=0x3096
            | 0x309b..=0x30ff
            | 0x3400..=0x4dbf
            | 0x4e00..=0x9fff
            | 0xff01..=0xff9d
            | 0xffa0..=0xffef
            | 0x1f300..=0x1f3fa
            | 0x1f400..=0x1f64f
            | 0x1f680..=0x1f6ff
            | 0x1f900..=0x1f9ff
            | 0x20000..=0x2fa1f
    )
}

/// Display width of `text`: the sum of the widths of its graphemes.
pub fn width_of(text: &str, options: WidthOptions) -> usize {
    graphemes(text).map(|g| grapheme_width(g, options)).sum()
}

/// The first tab stop strictly after `column`, for a tab every `tab_width`
/// columns. A `tab_width` of 0 is treated as 1.
pub fn next_tab_stop(column: usize, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);
    (column / tab_width + 1) * tab_width
}

/// Replaces each tab in `text` with spaces up to the next tab stop, counting
/// columns from 0 at the start of `text`.
pub fn expand_tabs(text: &str, tab_width: usize, options: WidthOptions) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for g in graphemes(text) {
        if g == "\t" {
            let stop = next_tab_stop(column, tab_width);
            out.extend(std::iter::repeat_n(' ', stop - column));
            column = stop;
        } else {
            out.push_str(g);
            column += grapheme_width(g, options);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::ops::Range;

    const NARROW: WidthOptions = WidthOptions {
        ambiguous: AmbiguousWidth::Narrow,
    };
    const WIDE: WidthOptions = WidthOptions {
        ambiguous: AmbiguousWidth::Wide,
    };

    const EMOJI: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/emoji.txt"
    ));
    const CJK: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/cjk.txt"
    ));
    const COMBINING: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/text/combining-chars.txt"
    ));

    const FAMILY: &str = "👨\u{200d}👩\u{200d}👧\u{200d}👦";

    /// Every character `other` holds has the grapheme cluster break
    /// property Other: it is no extend, spacing mark or joiner (it does
    /// not join a letter before it), no prepended mark (no letter after
    /// it), no control (a combining mark joins it), no regional
    /// indicator nor Hangul jamo or syllable (it does not join itself, a
    /// vowel or a final jamo).
    #[test]
    fn every_other_character_breaks_as_other() {
        let count = |s: String| graphemes(&s).count();
        let others = (0..=0x2fa1f)
            .filter_map(char::from_u32)
            .filter(|&c| other(c));
        for c in others {
            assert!(
                count(format!("x{c}")) == 2
                    && count(format!("{c}x")) == 2
                    && count(format!("{c}{c}")) == 2
                    && count(format!("{c}\u{1161}")) == 2
                    && count(format!("{c}\u{11a8}")) == 2
                    && count(format!("{c}\u{301}")) == 1,
                "U+{:04X}",
                u32::from(c)
            );
        }
    }

    #[test]
    fn zwj_family_is_one_grapheme() {
        assert_eq!(graphemes(FAMILY).count(), 1);
        assert!(EMOJI.contains(FAMILY), "fixture contains the family emoji");
    }

    #[test]
    fn zwj_family_is_two_columns_not_the_sum_of_parts() {
        assert_eq!(width_of(FAMILY, NARROW), 2);
        assert_eq!(width_of(FAMILY, WIDE), 2);
    }

    #[test]
    fn flag_pair_is_two_columns_not_four() {
        assert_eq!(graphemes("🇸🇪").count(), 1);
        assert_eq!(width_of("🇸🇪", NARROW), 2);
    }

    #[test]
    fn vs16_forces_emoji_presentation_width() {
        assert_eq!(width_of("❤", NARROW), 1);
        assert_eq!(width_of("❤\u{fe0f}", NARROW), 2);
        assert_eq!(width_of("❤\u{fe0f}", WIDE), 2);
    }

    #[test]
    fn vs15_keeps_text_presentation_width() {
        assert_eq!(width_of("❤\u{fe0e}", NARROW), 1);
    }

    #[test]
    fn keycap_is_two_columns() {
        assert_eq!(width_of("1\u{fe0f}\u{20e3}", NARROW), 2);
    }

    #[test]
    fn combining_marks_add_no_width() {
        assert_eq!(graphemes("e\u{301}").count(), 1);
        assert_eq!(width_of("e\u{301}", NARROW), 1);
    }

    #[test]
    fn cjk_is_two_columns_per_character() {
        assert_eq!(width_of("世界", NARROW), 4);
    }

    #[test]
    fn ambiguous_width_option_changes_width_and_matches_setting() {
        let ambiguous = "①";
        assert_eq!(width_of(ambiguous, NARROW), 1);
        assert_eq!(width_of(ambiguous, WIDE), 2);
        assert_eq!(width_of("a", WIDE), 1);
    }

    #[test]
    fn default_options_are_narrow() {
        assert_eq!(WidthOptions::default(), NARROW);
    }

    #[test]
    fn control_characters_have_zero_width() {
        for s in ["\u{7}", "\u{1b}", "\u{7f}", "\u{85}", "\t", "\r\n"] {
            assert_eq!(width_of(s, NARROW), 0, "{s:?}");
        }
    }

    #[test]
    fn empty_text_has_zero_width() {
        assert_eq!(width_of("", NARROW), 0);
    }

    #[test]
    fn tab_stops_are_by_column() {
        assert_eq!(next_tab_stop(0, 4), 4);
        assert_eq!(next_tab_stop(1, 4), 4);
        assert_eq!(next_tab_stop(3, 4), 4);
        assert_eq!(next_tab_stop(4, 4), 8);
        assert_eq!(next_tab_stop(2, 0), 3);
    }

    #[test]
    fn tab_after_a_places_b_at_column_four_not_byte_two() {
        let expanded = expand_tabs("a\tb", 4, NARROW);
        assert_eq!(expanded, "a   b");
        assert_eq!(width_of(expanded.split('b').next().unwrap(), NARROW), 4);
    }

    #[test]
    fn tab_stop_counts_wide_characters_by_columns() {
        // "世" is 2 columns and 3 bytes; the tab fills to column 4.
        assert_eq!(expand_tabs("世\tb", 4, NARROW), "世  b");
    }

    #[test]
    fn consecutive_tabs_and_tab_at_stop() {
        assert_eq!(expand_tabs("\t\t", 4, NARROW), "        ");
        assert_eq!(expand_tabs("abcd\te", 4, NARROW), "abcd    e");
    }

    #[test]
    fn text_without_tabs_is_unchanged() {
        assert_eq!(expand_tabs("héllo 世界", 8, NARROW), "héllo 世界");
    }

    fn corpus_lines() -> Vec<&'static str> {
        [EMOJI, CJK, COMBINING]
            .iter()
            .flat_map(|f| f.lines())
            .collect()
    }

    fn options() -> impl Strategy<Value = WidthOptions> {
        prop_oneof![Just(NARROW), Just(WIDE)]
    }

    proptest! {
        #[test]
        fn width_is_sum_of_grapheme_widths_for_corpus_lines(
            lines in prop::collection::vec(prop::sample::select(corpus_lines()), 0..6),
            options in options(),
        ) {
            let s = lines.join("\n");
            let sum: usize = graphemes(&s).map(|g| grapheme_width(g, options)).sum();
            prop_assert_eq!(width_of(&s, options), sum);
            prop_assert!(graphemes(&s).all(|g| grapheme_width(g, options) <= 2));
        }

        #[test]
        fn width_is_sum_of_grapheme_widths_for_arbitrary_strings(s in any::<String>(), options in options()) {
            let sum: usize = graphemes(&s).map(|g| grapheme_width(g, options)).sum();
            prop_assert_eq!(width_of(&s, options), sum);
            prop_assert!(graphemes(&s).all(|g| grapheme_width(g, options) <= 2));
        }

        #[test]
        fn expanded_text_has_no_tabs_and_tab_free_prefix_widths_agree(s in "[a-z世\t ]{0,20}", tw in 1usize..9) {
            let e = expand_tabs(&s, tw, NARROW);
            prop_assert!(!e.contains('\t'));
            let mut col = 0;
            for g in graphemes(&s) {
                col = if g == "\t" { next_tab_stop(col, tw) } else { col + grapheme_width(g, NARROW) };
            }
            prop_assert_eq!(width_of(&e, NARROW), col);
        }
    }

    #[test]
    fn a_combining_mark_joins_the_letter_before_it() {
        assert!(joins("e", "\u{301}"));
        assert!(joins("e\u{301}", "\u{302}"));
        assert!(!joins("e", "f"));
        assert!(!joins("\u{301}", "e"));
    }

    /// Found by the property below while chopped-turn-cost was built:
    /// unicode-segmentation 1.13.3 takes a prepended mark given only as
    /// context to join anything after it, a control too.
    #[test]
    fn a_prepended_mark_does_not_join_a_control_after_it() {
        assert!(!joins("\u{600}", "\n"));
        assert!(joins("\u{600}", "1"));
    }

    #[test]
    fn a_regional_indicator_joins_a_lone_one_not_a_pair() {
        assert!(joins("\u{1f1f8}", "\u{1f1ea}"));
        assert!(!joins("\u{1f1f8}\u{1f1ea}", "\u{1f1f3}"));
        assert!(!joins("\u{1f1f8}\u{1f1ea}", "\u{1f1f3}\u{1f1f4}"));
    }

    #[test]
    fn an_emoji_joins_a_zero_width_joiner_sequence_before_it() {
        assert!(joins("\u{1f468}\u{200d}", "\u{1f469}"));
        assert!(joins("\u{1f468}", "\u{200d}"));
        assert!(!joins("\u{1f468}", "\u{1f469}"));
        assert!(joins("\u{1f44d}", "\u{1f3fd}"));
    }

    #[test]
    fn hangul_jamo_join_by_their_rules() {
        assert!(joins("\u{1100}", "\u{1161}"));
        assert!(joins("\u{1100}\u{1161}", "\u{11a8}"));
        assert!(joins("\u{1100}", "\u{1100}"));
        assert!(!joins("\u{1161}", "\u{1100}"));
    }

    #[test]
    fn cr_and_lf_join_and_nothing_else_joins_a_control() {
        assert!(joins("\r", "\n"));
        assert!(!joins("\n", "\r"));
        assert!(!joins("a", "\r"));
        assert!(!joins("\x1b", "["));
        assert!(!joins("a", "\x1b"));
    }

    #[test]
    fn a_prepended_mark_joins_what_follows_it() {
        assert!(joins("\u{600}", "1"));
        assert!(!joins("1", "\u{600}"));
    }

    #[test]
    fn an_indic_conjunct_joins_across_its_virama() {
        assert!(joins("\u{915}\u{94d}", "\u{937}"));
        assert!(joins("\u{915}", "\u{94d}"));
    }

    #[test]
    fn nothing_joins_an_empty_grapheme() {
        assert!(!joins("", ""));
        assert!(!joins("", "\u{301}"));
        assert!(!joins("e", ""));
    }

    proptest! {
        /// The seam is a boundary exactly when the join of the two has
        /// the graphemes of each.
        #[test]
        fn joins_is_no_boundary_at_the_seam(
            last in prop::sample::select(vec!["a", "e\u{301}", "\u{1f1f8}", "\u{1f1f8}\u{1f1ea}",
                "\u{1f468}\u{200d}", "\u{1100}", "\u{915}\u{94d}", "\u{600}", "\r", "\t", " ", "\u{6f22}"]),
            next in prop::sample::select(vec!["a", "\u{301}", "\u{1f1ea}", "\u{1f469}", "\u{200d}",
                "\u{1161}", "\u{937}", "1", "\n", "\t", " ", "\u{5b57}", "\u{fe0f}"]),
        ) {
            let joined = format!("{last}{next}");
            let apart = graphemes(&joined).count() == 2;
            prop_assert_eq!(joins(last, next), !apart);
        }
    }

    #[test]
    fn printable_ascii_is_a_space_or_a_visible_character_in_every_byte() {
        assert!(is_printable_ascii(""));
        assert!(is_printable_ascii(" the ~quick fox! "));
        assert!(!is_printable_ascii("a\tb"));
        assert!(!is_printable_ascii("a\x7f"));
        assert!(!is_printable_ascii("caf\u{e9}"));
    }

    /// The stretches `row_width` gives `rule`, each as (stretch, column,
    /// byte before), and the width, with `rule` adding `added`.
    fn row(
        text: &str,
        options: WidthOptions,
        added: usize,
    ) -> (usize, Vec<(String, usize, String)>) {
        let mut asked = Vec::new();
        let width = row_width(text, options, &mut |stretch, col, before| {
            asked.push((stretch.to_string(), col, before.to_string()));
            added
        });
        (width, asked)
    }

    #[test]
    fn printable_ascii_is_a_cell_a_byte_and_asks_for_no_rule() {
        assert_eq!(row("", NARROW, 9), (0, vec![]));
        assert_eq!(row("the lazy dog", NARROW, 9), (12, vec![]));
    }

    #[test]
    fn a_stretch_that_is_not_ascii_is_measured_as_its_graphemes() {
        assert_eq!(row("caf\u{e9} au lait", NARROW, 9), (12, vec![]));
        assert_eq!(row("\u{6f22}\u{5b57}", NARROW, 9), (4, vec![]));
        assert_eq!(row("e\u{301}x", NARROW, 9), (2, vec![]));
        assert_eq!(
            row("\u{600}12", NARROW, 9),
            (width_of("\u{600}12", NARROW), vec![])
        );
        assert_eq!(row("a\u{2460}b", WIDE, 9), (4, vec![]));
    }

    #[test]
    fn a_tab_asks_for_the_rule_for_its_stretch_only() {
        let asked = vec![("b\tc".to_string(), 1, "a".to_string())];
        assert_eq!(row("ab\tcd", NARROW, 10), (12, asked));
        let asked = vec![("\t".to_string(), 0, String::new())];
        assert_eq!(row("\t", NARROW, 4), (4, asked));
    }

    #[test]
    fn a_character_sanitise_replaces_asks_for_the_rule() {
        let asked = vec![("x\x1b[".to_string(), 3, "x".to_string())];
        assert_eq!(row("xxxx\x1b[31m", NARROW, 5), (3 + 5 + 3, asked));
        let asked = vec![("a\u{202e}b".to_string(), 0, String::new())];
        assert_eq!(row("a\u{202e}b", NARROW, 1), (1, asked));
        // A line break and a CR LF pair are not replaced.
        assert_eq!(row("a\r\nb", NARROW, 9), (2, vec![]));
    }

    /// Units of a row: printable ASCII, wide, combining (also a lone
    /// mark), tabs, controls, line breaks, bidi, a prepended mark,
    /// regional indicators, ZWJ emoji, Hangul jamo, Indic conjuncts,
    /// tag characters, ambiguous width.
    const UNITS: &[&str] = &[
        "a",
        "~",
        " ",
        "\t",
        "  \t ",
        "\u{e9}",
        "e\u{301}",
        "\u{301}",
        "a\u{301}\u{302}",
        "\u{200b}",
        "\u{6f22}\u{5b57}",
        "\u{1f600}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\u{1f1f8}\u{1f1ea}",
        "\u{1f1f8}",
        "\u{1f44d}\u{1f3fd}",
        "\u{200d}",
        "\u{fe0f}",
        "\u{1100}\u{1161}\u{11a8}",
        "\u{1100}",
        "\u{1161}",
        "\u{d55c}\u{ad6d}",
        "\u{915}\u{94d}\u{937}",
        "\u{94d}",
        "\u{600}",
        "\u{600}1",
        "\x1b[31m",
        "\x1b",
        "\x7f",
        "\0",
        "\r",
        "\r\n",
        "\n",
        "\u{85}",
        "\u{202e}",
        "\u{2067}",
        "\u{feff}",
        "\u{e0041}",
        "\u{2460}",
        "\u{a1}",
    ];

    fn row_text() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => prop::collection::vec(
                prop_oneof![prop::sample::select(UNITS).prop_map(str::to_string), "[ -~]{1,6}"],
                0..16,
            )
            .prop_map(|units| units.concat()),
            1 => any::<String>(),
        ]
    }

    /// Whether the stretch `s` is not shown as itself: a tab, or a
    /// character `sanitise` replaces.
    fn needs_rule(s: &str) -> bool {
        s.contains('\t') || matches!(crate::sanitise(s), std::borrow::Cow::Owned(_))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        /// With a rule that measures its stretch as `width_of` does, the
        /// count is `width_of` of the text: the stretches are cut at
        /// grapheme boundaries, the column given is the width before the
        /// stretch, the byte given is the one before it, and the rule is
        /// asked exactly for the stretches with a tab or a character
        /// `sanitise` replaces, every such character in one of them.
        #[test]
        fn a_row_is_as_wide_as_its_graphemes_and_asks_for_the_rule_where_it_must(
            text in row_text(),
            options in options(),
        ) {
            let mut asked: Vec<Range<usize>> = Vec::new();
            let width = row_width(&text, options, &mut |stretch, col, before| {
                let start = stretch.as_ptr() as usize - text.as_ptr() as usize;
                asked.push(start..start + stretch.len());
                assert_eq!(col, width_of(&text[..start], options), "{text:?} at {start}");
                assert_eq!(before, &text[start.saturating_sub(1)..start], "{text:?} at {start}");
                assert!(is_printable_ascii(before), "{text:?} at {start}");
                width_of(stretch, options)
            });
            prop_assert_eq!(width, width_of(&text, options), "{:?}", text);
            let mut boundaries = vec![0];
            boundaries.extend(graphemes(&text).scan(0, |at, g| { *at += g.len(); Some(*at) }));
            for stretch in &asked {
                prop_assert!(boundaries.contains(&stretch.start), "{:?} {:?}", text, stretch);
                prop_assert!(boundaries.contains(&stretch.end), "{:?} {:?}", text, stretch);
                prop_assert!(needs_rule(&text[stretch.clone()]), "{:?} {:?}", text, stretch);
            }
            let mut chars = text.char_indices().peekable();
            while let Some((at, c)) = chars.next() {
                let next = chars.peek().map(|&(_, n)| n);
                let replaced = crate::sanitise::replacement(c, next).is_some();
                if c == '\t' || replaced {
                    prop_assert!(
                        asked.iter().any(|stretch| stretch.contains(&at)),
                        "{:?}: {:?} at {}", text, c, at
                    );
                }
            }
        }
    }
}
