//! `grapheme_boundary_at_or_after` (release 2, long-line-non-ascii-cost):
//! the first grapheme boundary at or after an offset, at a character
//! boundary, inside a character, inside a grapheme and at the end, and
//! where the rule needs context from far before the offset (a run of
//! regional indicators, an emoji ZWJ sequence and an Indic conjunct
//! with a long run of marks), always that of a walk over the whole
//! text's graphemes.

use pathlamp_text::{grapheme_boundary_at_or_after, graphemes};
use proptest::prelude::*;

/// Every grapheme boundary of `s`: the start of each grapheme, and the
/// end.
fn boundaries(s: &str) -> Vec<usize> {
    let mut out = vec![0];
    let mut at = 0;
    for g in graphemes(s) {
        at += g.len();
        out.push(at);
    }
    out
}

/// The first boundary of the whole text at or after `at`.
fn walked(s: &str, at: usize) -> usize {
    let all = boundaries(s);
    all[all.partition_point(|&b| b < at)]
}

#[test]
fn at_a_grapheme_boundary_it_is_that_boundary() {
    assert_eq!(grapheme_boundary_at_or_after("abc", 0, 0), 0);
    assert_eq!(grapheme_boundary_at_or_after("abc", 0, 1), 1);
    assert_eq!(grapheme_boundary_at_or_after("a日b", 0, 4), 4);
    assert_eq!(grapheme_boundary_at_or_after("a日b", 1, 4), 4);
}

#[test]
fn inside_a_character_it_moves_past_the_character() {
    // `é` is bytes 1..3, `日` bytes 3..6.
    assert_eq!(grapheme_boundary_at_or_after("aé日b", 0, 2), 3);
    assert_eq!(grapheme_boundary_at_or_after("aé日b", 0, 4), 6);
    assert_eq!(grapheme_boundary_at_or_after("aé日b", 3, 5), 6);
}

#[test]
fn inside_a_grapheme_it_moves_past_the_grapheme() {
    // `e` and two combining marks are bytes 1..6.
    let s = "ae\u{301}\u{302}b";
    assert_eq!(grapheme_boundary_at_or_after(s, 0, 2), 6);
    assert_eq!(grapheme_boundary_at_or_after(s, 1, 3), 6);
    assert_eq!(grapheme_boundary_at_or_after(s, 1, 4), 6);
    // A flag is two regional indicators of 4 bytes each.
    let flag = "x🇸🇪y";
    assert_eq!(grapheme_boundary_at_or_after(flag, 1, 5), 9);
    // CR LF is one grapheme.
    assert_eq!(grapheme_boundary_at_or_after("a\r\nb", 0, 2), 3);
}

#[test]
fn at_or_inside_the_last_grapheme_it_is_the_end() {
    assert_eq!(grapheme_boundary_at_or_after("", 0, 0), 0);
    assert_eq!(grapheme_boundary_at_or_after("abc", 0, 3), 3);
    assert_eq!(grapheme_boundary_at_or_after("abc", 3, 3), 3);
    assert_eq!(grapheme_boundary_at_or_after("ae\u{301}", 0, 2), 4);
    assert_eq!(grapheme_boundary_at_or_after("a日", 1, 2), 4);
}

/// A regional indicator: 4 bytes.
const RI: &str = "\u{1F1F8}";

#[test]
fn in_a_long_run_of_regional_indicators_the_pairs_count_from_the_run_start() {
    // 700 indicators (2800 bytes) after one ASCII byte: they pair from
    // the run's start, so a boundary falls before every even one only,
    // however far into the run.
    let s = format!("x{}z", RI.repeat(700));
    for k in [0, 1, 2, 3, 255, 256, 257, 500, 501, 698, 699] {
        let at = 1 + 4 * k;
        let want = if k % 2 == 0 { at } else { at + 4 };
        assert_eq!(grapheme_boundary_at_or_after(&s, 0, at), want, "k {k}");
        assert_eq!(grapheme_boundary_at_or_after(&s, 1, at), want, "k {k}");
        // From a boundary inside the run, the pairs are the same.
        assert_eq!(grapheme_boundary_at_or_after(&s, 1 + 8, at.max(9)), {
            let at = at.max(9);
            if (at - 1) % 8 == 0 { at } else { at + 4 }
        });
        // Inside an indicator.
        assert_eq!(walked(&s, at + 2), 1 + 4 * (k + 2 - k % 2).min(700));
        assert_eq!(
            grapheme_boundary_at_or_after(&s, 0, at + 2),
            walked(&s, at + 2),
            "k {k}"
        );
    }
    // An odd run: the last indicator is alone.
    let odd = format!("x{}z", RI.repeat(701));
    let last = 1 + 4 * 700;
    assert_eq!(grapheme_boundary_at_or_after(&odd, 0, last), last);
    assert_eq!(grapheme_boundary_at_or_after(&odd, 0, last + 1), last + 4);
}

#[test]
fn an_emoji_zwj_sequence_with_a_long_run_of_marks_is_one_grapheme() {
    // Pictograph, 1000 combining marks (2000 bytes), ZWJ, pictograph:
    // one grapheme, whose ZWJ and second pictograph join only because
    // of the pictograph 2000 bytes before.
    let s = format!("x👨{}\u{200d}👩z", "\u{301}".repeat(1000));
    let end = s.len() - 1;
    let second = end - "👩".len();
    let zwj = second - "\u{200d}".len();
    for at in [2, 1000, zwj, second, second + 1] {
        assert_eq!(grapheme_boundary_at_or_after(&s, 0, at), end, "at {at}");
        assert_eq!(grapheme_boundary_at_or_after(&s, 1, at), end, "at {at}");
        assert_eq!(walked(&s, at), end, "at {at}");
    }
    assert_eq!(grapheme_boundary_at_or_after(&s, 1, end), end);
}

#[test]
fn an_indic_conjunct_with_a_long_run_of_marks_is_one_grapheme() {
    // Consonant, 1000 nuktas (3000 bytes), virama, consonant: one
    // grapheme (GB9c), whose last consonant joins only because of the
    // first, 3000 bytes before.
    let s = format!("xक{}\u{94d}षz", "\u{93c}".repeat(1000));
    let end = s.len() - 1;
    let second = end - "ष".len();
    assert_eq!(walked(&s, second), end);
    for at in [2, 1000, second - 1, second, second + 1, end] {
        assert_eq!(
            grapheme_boundary_at_or_after(&s, 0, at),
            walked(&s, at),
            "at {at}"
        );
        assert_eq!(
            grapheme_boundary_at_or_after(&s, 1, at),
            walked(&s, at),
            "at {at}"
        );
    }
}

/// A unit of text: one that needs context, or plain.
fn unit() -> BoxedStrategy<String> {
    prop_oneof![
        "[ -~]{1,40}".boxed(),
        Just("é".to_string()).boxed(),
        Just("e\u{301}".to_string()).boxed(),
        Just("\u{301}".to_string()).boxed(),
        Just("日本".to_string()).boxed(),
        Just("\r\n".to_string()).boxed(),
        Just("\r".to_string()).boxed(),
        Just("\u{600}".to_string()).boxed(),
        Just("\n".to_string()).boxed(),
        Just("\t".to_string()).boxed(),
        Just("\x1b".to_string()).boxed(),
        Just("\u{200d}".to_string()).boxed(),
        Just("👍🏽".to_string()).boxed(),
        Just("👩🏽\u{200d}💻".to_string()).boxed(),
        Just("\u{1100}\u{1161}\u{11a8}".to_string()).boxed(),
        Just("\u{1100}".to_string()).boxed(),
        Just("\u{1161}".to_string()).boxed(),
        Just("한국".to_string()).boxed(),
        Just("क्ष".to_string()).boxed(),
        Just("\u{94d}".to_string()).boxed(),
        (1usize..600).prop_map(|n| RI.repeat(n)).boxed(),
        (1usize..800)
            .prop_map(|n| format!("👨{}\u{200d}", "\u{301}".repeat(n)))
            .boxed(),
        (1usize..800)
            .prop_map(|n| format!("क{}\u{94d}", "\u{93c}".repeat(n)))
            .boxed(),
    ]
    .boxed()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// From any boundary at or before it, the boundary found for any
    /// offset is the walk's.
    #[test]
    fn the_boundary_is_the_walks_from_any_boundary_before(
        units in prop::collection::vec(unit(), 1..12),
        at in any::<prop::sample::Index>(),
        from in any::<prop::sample::Index>(),
    ) {
        let s = units.concat();
        let at = at.index(s.len() + 1);
        let all = boundaries(&s);
        let before: Vec<usize> = all.iter().copied().filter(|&b| b <= at).collect();
        let from = before[from.index(before.len())];
        prop_assert_eq!(grapheme_boundary_at_or_after(&s, from, at), walked(&s, at));
    }
}
