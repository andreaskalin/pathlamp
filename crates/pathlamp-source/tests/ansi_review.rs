//! Two defects of `parse_ansi` an architect review found: a long line
//! of many spans parses in time quadratic in its length, and CAN and SUB
//! do not abort a control string as ECMA-48 says they do.
//!
//! Two tests here time the parser, so this binary runs alone in
//! `cargo xtask ci` (`ALONE` in `xtask/src/runner.rs`).

use std::time::Duration;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_model::Document;
use pathlamp_source::parse_ansi;
use pathlamp_text::TextStore;
use thread_time::thread_time;

fn doc(bytes: &[u8]) -> Document {
    parse_ansi("-", TextStore::from_bytes(bytes))
}

/// The visible text of each line: its spans' texts joined.
fn visible(d: &Document) -> Vec<String> {
    d.blocks
        .iter()
        .map(|b| b.spans.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

// A long line of many spans parses in linear time.

/// One line, no line ending, of `n` red `x`, each its own span.
fn many_spans(n: usize) -> Vec<u8> {
    b"\x1b[31mx\x1b[0m".repeat(n)
}

/// The time one parse of `bytes`, one line, takes.
fn parse_time(bytes: &[u8]) -> Duration {
    let store = TextStore::from_bytes(bytes);
    let (d, took) = thread_time(|| parse_ansi("-", store));
    assert_eq!(d.blocks.len(), 1);
    took
}

#[test]
fn the_spans_of_a_long_line_have_their_columns() {
    let n = 50_000;
    let d = doc(&many_spans(n));
    let spans = &d.blocks[0].spans;
    assert_eq!(spans.len(), n);
    // The i-th `x` is byte and character 10 i + 5 of the line.
    let last = spans.last().unwrap();
    let at = 10 * (n - 1) + 5;
    assert_eq!(last.text, "x");
    assert_eq!(
        (last.source.start.offset, last.source.end.offset),
        (at, at + 1)
    );
    assert_eq!((last.source.start.line, last.source.end.line), (1, 1));
    assert_eq!(
        (last.source.start.col, last.source.end.col),
        (at + 1, at + 2)
    );
    let middle = &spans[n / 2];
    assert_eq!(middle.source.start.col, 10 * (n / 2) + 6);
}

#[test]
fn a_line_eight_times_as_long_takes_about_eight_times_as_long() {
    // Linear: about 8 times; quadratic: about 64. The bound leaves room
    // for a loaded machine.
    let (short, long) = (many_spans(10_000), many_spans(80_000));
    let ratio = |[short, long]: [Duration; 2]| long.as_secs_f64() / short.as_secs_f64().max(1e-6);
    in_turns(
        3,
        || [parse_time(&short), parse_time(&long)],
        |&times| ratio(times) <= 20.0,
    )
    .unwrap_or_else(|times| {
        panic!(
            "8 times the spans took {:.1} times as long ({:?}, then {:?})",
            ratio(times),
            times[0],
            times[1]
        )
    });
}

#[test]
fn a_line_of_two_hundred_thousand_spans_parses_within_seconds() {
    let bytes = many_spans(200_000);
    let parsed = || {
        let store = TextStore::from_bytes(&bytes);
        let (d, took) = thread_time(|| parse_ansi("-", store));
        assert_eq!(d.blocks[0].spans.len(), 200_000);
        [took]
    };
    in_turns(1, parsed, |&[took]| took < Duration::from_secs(5))
        .unwrap_or_else(|[took]| panic!("2 000 000 bytes of 200 000 spans took {took:?}"));
}

// CAN (0x18) and SUB (0x1A) abort a control string: what follows is text
// again, and the CAN or SUB shows as it does when it cuts a CSI. The
// `ESC \` that would have ended the string is then a sequence of its own.

const HEAD: &[u8] = b"\x1b[1mhead\x1b[0m\n";

fn coloured(line: &[u8]) -> Vec<String> {
    let mut bytes = HEAD.to_vec();
    bytes.extend_from_slice(line);
    let d = doc(&bytes);
    let mut lines = visible(&d);
    assert_eq!(lines.remove(0), "head");
    lines
}

#[test]
fn a_can_or_sub_that_cuts_a_csi_is_text() {
    // The CSI path as built: the byte that cannot continue the CSI ends
    // it and is text again. The control strings below are held to it.
    assert_eq!(coloured(b"a\x1b[3\x18hidden words"), ["a\x18hidden words"]);
    assert_eq!(coloured(b"a\x1b[3\x1ahidden words"), ["a\x1ahidden words"]);
}

#[test]
fn can_aborts_an_osc() {
    assert_eq!(
        coloured(b"a\x1b]0;\x18hidden words\x07b"),
        ["a\x18hidden words\x07b"]
    );
}

#[test]
fn sub_aborts_an_osc() {
    assert_eq!(
        coloured(b"a\x1b]0;title\x1ahidden words\x1b\\b"),
        ["a\x1ahidden wordsb"]
    );
}

#[test]
fn can_and_sub_abort_a_dcs() {
    assert_eq!(
        coloured(b"a\x1bPq#0\x18hidden words\x1b\\b"),
        ["a\x18hidden wordsb"]
    );
    assert_eq!(
        coloured(b"a\x1bP1$q\x1ahidden words\x1b\\b"),
        ["a\x1ahidden wordsb"]
    );
}

#[test]
fn can_and_sub_abort_sos_pm_and_apc() {
    for kind in *b"X^_" {
        for abort in [0x18u8, 0x1a] {
            let mut line = b"a\x1b".to_vec();
            line.push(kind);
            line.extend_from_slice(b"payload");
            line.push(abort);
            line.extend_from_slice(b"hidden words\x1b\\b");
            let mut expected = String::from("a");
            expected.push(char::from(abort));
            expected.push_str("hidden wordsb");
            assert_eq!(coloured(&line), [expected], "ESC {}", char::from(kind));
        }
    }
}
