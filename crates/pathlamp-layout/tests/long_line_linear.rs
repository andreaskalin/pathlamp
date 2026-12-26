//! Laying out one long source line takes linear time (layout-ceiling-arm64).
//!
//! `Builder::range` turns the start and end of every wrapped row into a
//! position. Counting the columns from the start of the source line
//! makes the layout of one line quadratic in its length. Two tests
//! guard that: a ratio of times at two lengths, which needs no
//! wall-clock limit that depends on the machine, and a property test
//! that the positions of the wrapped rows stay those the store gives.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use proptest::prelude::*;
use std::time::Duration;
use thread_time::thread_time;

fn text_doc(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// One line of about `len` bytes of words, with a wide and a combined
/// grapheme now and then, so that the rows are not all linear.
fn one_line(len: usize) -> String {
    let mut out = String::with_capacity(len + 64);
    let mut i = 0usize;
    while out.len() < len {
        out.push_str("the quick brown fox jumps over the lazy dog ");
        match i % 3 {
            0 => out.push('日'),
            1 => out.push_str("e\u{301}"),
            _ => {}
        }
        i += 1;
    }
    out
}

/// The time one layout of `d`, a document of `len` bytes, takes at
/// width 20.
fn time(d: &Document, len: usize) -> Duration {
    let (l, took) = thread_time(|| layout(d, 20, &LayoutOptions::default(), Glyphs::Unicode));
    assert!(l.lines.len() > len / 40, "the line wraps");
    took
}

/// Four times the text must take about four times as long, not more.
///
/// The layout has a linear part of its own (a, per byte) and, while it
/// is quadratic, a part of b * length^2, so t(L) = a*L + b*L^2. Measured
/// unoptimised at width 20 on the quadratic code: t(500 KB) = 0.60 s and
/// t(2 MB) = 6.4 s, so a = 0.52 and b = 1.34 (per MB and MB^2); at the
/// lengths below the ratio t(4L) / t(L) comes to about 9. A linear layout
/// gives exactly 4. The threshold is 6, between the two with margin on
/// both sides: noise of 1.5x on a linear layout still passes, and the
/// quadratic one is 1.5x above it. Each time is the fastest of a few runs
/// measured in turns, which cuts the noise of a loaded machine (load only
/// adds time). A
/// narrow width makes many rows, which makes the quadratic part
/// large against the linear one; the test takes about six seconds.
#[test]
fn laying_out_one_long_line_takes_linear_time() {
    const SHORT: usize = 300_000;
    const LONG: usize = 4 * SHORT;
    let (short, long) = (one_line(SHORT), one_line(LONG));
    let (short, long) = (text_doc(&short), text_doc(&long));
    let ratio = |[short, long]: [Duration; 2]| long.as_secs_f64() / short.as_secs_f64();
    in_turns(
        2,
        || [time(&short, SHORT), time(&long, LONG)],
        |&times| ratio(times) < 6.0,
    )
    .unwrap_or_else(|times| {
        panic!(
            "4x the text took {:.1}x the time ({:?} for {SHORT} bytes, {:?} for {LONG}); \
             linear is 4x, quadratic about 9x",
            ratio(times),
            times[0],
            times[1]
        )
    });
}

// ---------------------------------------------------------------------
// The positions of the wrapped rows.
// ---------------------------------------------------------------------

/// A piece of a long line or its ending.
fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => "[a-z]{1,9} ".prop_map(|s| s),
        2 => Just("日本語 ".to_string()),
        1 => Just("日".to_string()),
        2 => Just("e\u{301}".to_string()),
        1 => Just("\u{301}".to_string()),
        1 => Just("é ".to_string()),
        1 => Just("x".repeat(10)),
        // A line ending: empty lines come of two in a row.
        2 => Just("\n".to_string()),
        2 => Just("\r\n".to_string()),
        2 => Just("\r".to_string()),
    ]
}

/// A line that ends exactly at the wrap boundary of `width` columns,
/// with an ending of every kind.
fn boundary_line(width: usize) -> impl Strategy<Value = String> {
    prop_oneof![Just("\n"), Just("\r\n"), Just("\r"), Just("")]
        .prop_map(move |end| format!("{}{end}", "a".repeat(width)))
}

fn long_text() -> impl Strategy<Value = (String, usize)> {
    (1usize..40).prop_flat_map(|width| {
        let body = prop::collection::vec(piece(), 0..200).prop_map(|v| v.concat());
        let edge = prop::collection::vec(boundary_line(width), 0..4).prop_map(|v| v.concat());
        (body, edge).prop_map(move |(b, e)| (format!("{e}{b}{e}"), width))
    })
}

proptest! {
    #[test]
    fn wrapped_rows_have_the_positions_the_store_gives((text, width) in long_text()) {
        let store = TextStore::from_bytes(text.as_bytes());
        let d = text_doc(&text);
        let l = layout(&d, width, &LayoutOptions::default(), Glyphs::Unicode);
        for (i, line) in l.lines.iter().enumerate() {
            for pos in [line.source.start, line.source.end] {
                prop_assert_eq!(
                    Ok(pos),
                    store.offset_to_pos(pos.offset),
                    "line {} of {:?} at width {}", i, text, width
                );
            }
        }
    }
}
