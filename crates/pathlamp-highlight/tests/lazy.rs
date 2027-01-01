//! Checkpointed highlighting: resuming from cached parse states, and
//! the viewport-first order of chunks.

use pathlamp_highlight::{
    CHECKPOINT_INTERVAL, Checkpointed, Highlighted, Highlighter, LanguageId, SyntectHighlighter,
    TokenSpan, chunk_lines, resolve_language, viewport_order,
};
use proptest::prelude::*;

/// Counts the lines it has seen in its state, and classes a line as a
/// comment while a `/*` opened on an earlier line is unclosed.
struct Counting;

impl Highlighter for Counting {
    type State = (usize, bool);

    fn highlight(
        &self,
        _language: LanguageId,
        text: &str,
        state: Option<&(usize, bool)>,
    ) -> Highlighted<(usize, bool)> {
        let (seen, open) = state.copied().unwrap_or((0, false));
        let spans = if open && !text.is_empty() {
            vec![TokenSpan {
                range: 0..text.len(),
                class: "token.comment",
            }]
        } else {
            Vec::new()
        };
        let open = (open || text.contains("/*")) && !text.contains("*/");
        Highlighted {
            spans,
            symbols: Vec::new(),
            state: (seen + 1, open),
        }
    }
}

fn rust() -> LanguageId {
    resolve_language("rust").unwrap()
}

fn lines(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("let x{i} = {i};")).collect()
}

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

#[test]
fn the_interval_is_five_hundred_lines() {
    assert_eq!(CHECKPOINT_INTERVAL, 500);
    assert_eq!(Checkpointed::<()>::new(rust()).interval(), 500);
}

#[test]
fn a_cold_request_replays_every_line_before_it() {
    let text = lines(1200);
    let mut cache = Checkpointed::new(rust());
    let out = cache.highlight(&Counting, &refs(&text), 1000..1001);
    assert_eq!(out.len(), 1);
    assert_eq!(cache.replayed(), 1000);
}

#[test]
fn resuming_near_line_1000_does_not_replay_from_line_1() {
    let text = lines(1200);
    let text = refs(&text);
    let mut cache = Checkpointed::new(rust());
    cache.highlight(&Counting, &text, 0..text.len());
    assert_eq!(cache.replayed(), 0);
    assert_eq!(cache.checkpoints(), 2, "at lines 500 and 1000");
    cache.highlight(&Counting, &text, 1000..1010);
    assert_eq!(cache.replayed(), 0, "line 1000 is a checkpoint");
    cache.highlight(&Counting, &text, 1003..1004);
    assert_eq!(cache.replayed(), 3, "from the checkpoint at 1000");
    cache.highlight(&Counting, &text, 999..1000);
    assert_eq!(cache.replayed(), 3 + 499, "from the checkpoint at 500");
}

#[test]
fn a_cold_request_leaves_checkpoints_behind_it() {
    let text = lines(1200);
    let text = refs(&text);
    let mut cache = Checkpointed::new(rust());
    cache.highlight(&Counting, &text, 1100..1101);
    assert_eq!(cache.replayed(), 1100);
    cache.highlight(&Counting, &text, 600..601);
    assert_eq!(cache.replayed(), 1100 + 100);
}

#[test]
fn state_carries_across_a_checkpoint() {
    let mut text = lines(30);
    text[8] = "/* open".into();
    text[12] = "close */".into();
    let text = refs(&text);
    let mut cache = Checkpointed::with_interval(rust(), 10);
    let out = cache.highlight(&Counting, &text, 10..12);
    assert_eq!(out[0].len(), 1);
    assert_eq!(out[0][0].class, "token.comment");
    // Again, now from the checkpoint at 10.
    let again = cache.highlight(&Counting, &text, 10..12);
    assert_eq!(again, out);
}

#[test]
fn a_line_far_down_is_approached_an_interval_at_a_time() {
    let text = lines(1700);
    let text = refs(&text);
    let mut cache = Checkpointed::new(rust());
    for known in 1..=2 {
        assert!(cache.approach(&Counting, &text, 1200));
        assert_eq!(cache.checkpoints(), known);
        assert_eq!(cache.replayed(), known * 500);
    }
    assert!(
        !cache.approach(&Counting, &text, 1200),
        "1200 is near enough"
    );
    assert_eq!(cache.replayed(), 1000);
    let out = cache.highlight(&Counting, &text, 1200..1201);
    assert_eq!(out.len(), 1);
    assert_eq!(cache.replayed(), 1200, "from the checkpoint at 1000");
}

#[test]
fn there_is_nothing_to_approach_past_the_end() {
    let text = lines(700);
    let text = refs(&text);
    let mut cache = Checkpointed::new(rust());
    assert!(cache.approach(&Counting, &text, 5000));
    assert!(!cache.approach(&Counting, &text, 5000), "the text has 700");
    assert_eq!(cache.checkpoints(), 1);
}

#[test]
fn a_range_past_the_end_is_clamped() {
    let text = lines(5);
    let mut cache = Checkpointed::new(rust());
    assert_eq!(cache.highlight(&Counting, &refs(&text), 3..99).len(), 2);
    assert!(cache.highlight(&Counting, &refs(&text), 7..9).is_empty());
}

#[test]
fn chunks_follow_the_checkpoints() {
    assert_eq!(chunk_lines(0, 500), Vec::<std::ops::Range<usize>>::new());
    assert_eq!(chunk_lines(1200, 500), vec![0..500, 500..1000, 1000..1200]);
    assert_eq!(chunk_lines(500, 500), vec![0..500]);
}

#[test]
fn without_a_viewport_chunks_go_in_order() {
    let chunks = chunk_lines(2000, 500);
    assert_eq!(viewport_order(&chunks, None), vec![0, 1, 2, 3]);
}

#[test]
fn chunks_nearest_the_viewport_come_first() {
    let chunks = chunk_lines(3000, 500);
    let order = viewport_order(&chunks, Some(&(2600..2650)));
    assert_eq!(order, vec![5, 4, 3, 2, 1, 0]);
    let order = viewport_order(&chunks, Some(&(1450..1550)));
    assert_eq!(order[..2], [2, 3]);
    assert_eq!(order.len(), 6);
}

fn source_line() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("fn main() {".to_string()),
        Just("}".to_string()),
        Just("/* a comment".to_string()),
        Just("   still comment */ let y = 2;".to_string()),
        Just("let s = \"a string".to_string()),
        Just("   continued\";".to_string()),
        Just("// line comment".to_string()),
        Just(String::new()),
        "[a-z ]{0,12}".prop_map(|s| format!("let {s} = 1;")),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The lazy, checkpointed path gives every line the classes a
    /// single pass from line 1 gives it, whatever order the chunks are
    /// asked in.
    #[test]
    fn checkpointed_equals_a_single_pass(
        text in proptest::collection::vec(source_line(), 0..60),
        interval in 1usize..12,
        viewport in 0usize..60,
    ) {
        let highlighter = SyntectHighlighter::new();
        let text = refs(&text);
        let mut state = None;
        let mut full: Vec<Vec<TokenSpan>> = Vec::new();
        for line in &text {
            let out = highlighter.highlight(rust(), line, state.as_ref());
            full.push(out.spans);
            state = Some(out.state);
        }
        let mut cache = Checkpointed::with_interval(rust(), interval);
        let chunks = chunk_lines(text.len(), interval);
        let mut lazy: Vec<Option<Vec<TokenSpan>>> = vec![None; text.len()];
        for i in viewport_order(&chunks, Some(&(viewport..viewport + 1))) {
            let range = chunks[i].clone();
            for (line, spans) in range.clone().zip(cache.highlight(&highlighter, &text, range)) {
                lazy[line] = Some(spans);
            }
        }
        let lazy: Vec<Vec<TokenSpan>> = lazy.into_iter().map(Option::unwrap).collect();
        prop_assert_eq!(lazy, full);
    }

    /// Past the first checkpoint, resuming replays fewer lines than
    /// starting from line 1 would.
    #[test]
    fn resuming_is_cheaper_than_from_line_1(at in 500usize..1500) {
        let text = lines(1500);
        let text = refs(&text);
        let mut cache = Checkpointed::new(rust());
        cache.highlight(&Counting, &text, 0..text.len());
        cache.highlight(&Counting, &text, at..at + 1);
        prop_assert!(cache.replayed() < at);
        prop_assert!(cache.replayed() < CHECKPOINT_INTERVAL);
    }
}

#[test]
fn chunks_are_ordered_by_their_exact_distance_from_the_viewport() {
    // Chunks 0..10, 10..20, 20..30, 30..40, 40..50.
    let chunks = chunk_lines(50, 10);
    // Distances: 0..10 -> 21, 10..20 -> 11, 20..30 -> 1, 30..40 -> 0 (overlap),
    // 40..50 -> 0 (overlap).
    let order = viewport_order(&chunks, Some(&(31..45)));
    assert_eq!(order, vec![3, 4, 2, 1, 0]);
    // Equal distance either side: the earlier first. Chunk 1 ends 5 lines
    // before the viewport, chunk 3 starts 5 lines after it.
    let chunks = vec![0..5, 20..25, 30..35, 45..50];
    let order = viewport_order(&chunks, Some(&(10..15)));
    assert_eq!(order, vec![0, 1, 2, 3]);
    let order = viewport_order(&chunks, Some(&(36..44)));
    assert_eq!(order, vec![2, 3, 1, 0]);
}

#[test]
fn a_chunk_touching_the_viewport_is_one_line_away_not_overlapping() {
    let chunks = vec![0..10, 10..20, 20..30];
    // The viewport is exactly chunk 1: it overlaps, its neighbours touch.
    let order = viewport_order(&chunks, Some(&(10..20)));
    assert_eq!(order, vec![1, 0, 2]);
    // A viewport at 21..22 overlaps nothing: chunk 2 (20..30) overlaps it.
    let order = viewport_order(&chunks, Some(&(21..22)));
    assert_eq!(order, vec![2, 1, 0]);
}
