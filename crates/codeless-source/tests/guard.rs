//! Long lines: a `line` block longer than the threshold is `guarded`,
//! and still holds its one `token` span over the whole line.

use std::time::{Duration, Instant};

use codeless_model::{Document, SpanKind};
use codeless_source::parse;
use codeless_text::TextStore;
use proptest::prelude::*;

fn doc(path: &str, text: &str, threshold: usize) -> Document {
    parse(path, TextStore::from_bytes(text.as_bytes()), threshold)
}

#[test]
fn a_line_of_200_000_bytes_is_guarded_with_one_span_over_all_of_it_and_quickly() {
    let line = "var a=1;".repeat(25_000);
    assert_eq!(line.len(), 200_000);
    let started = Instant::now();
    let d = doc("bundle.js", &line, 20_000);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "parsing took {:?}",
        started.elapsed()
    );
    let block = &d.blocks[0];
    assert!(block.guarded);
    assert_eq!(block.spans.len(), 1);
    assert_eq!(block.spans[0].kind, SpanKind::Token);
    assert_eq!(block.spans[0].class, None);
    assert_eq!(block.spans[0].text, line);
    assert_eq!(block.spans[0].source, block.source);
    assert_eq!(block.source.end.offset, 200_000);
}

#[test]
fn a_line_of_exactly_the_threshold_is_not_guarded_and_one_byte_more_is() {
    assert!(!doc("a.js", &"x".repeat(100), 100).blocks[0].guarded);
    assert!(doc("a.js", &"x".repeat(101), 100).blocks[0].guarded);
}

#[test]
fn the_threshold_counts_bytes_not_characters() {
    assert!(doc("a.js", &"é".repeat(51), 100).blocks[0].guarded);
    assert!(!doc("a.js", &"é".repeat(50), 100).blocks[0].guarded);
}

#[test]
fn the_terminator_does_not_count_towards_the_threshold() {
    let d = doc(
        "a.js",
        &format!("{}\r\n{}\n", "x".repeat(100), "y".repeat(100)),
        100,
    );
    assert!(d.blocks.iter().all(|b| !b.guarded));
}

#[test]
fn a_file_mixing_ordinary_and_guarded_lines_is_one_document() {
    let long = "z".repeat(300);
    let d = doc("a.js", &format!("let a = 1;\n{long}\n\nlet b = 2;\n"), 100);
    let guarded: Vec<bool> = d.blocks.iter().map(|b| b.guarded).collect();
    assert_eq!(guarded, [false, true, false, false]);
    assert_eq!(d.blocks[1].spans[0].text, long);
    assert_eq!(d.blocks[0].spans[0].text, "let a = 1;");
    assert_eq!(d.blocks[3].spans[0].text, "let b = 2;");
}

#[test]
fn guarded_is_absent_from_the_json_unless_true() {
    let d = doc("a.js", &format!("short\n{}\n", "x".repeat(10)), 5);
    let json = serde_json::to_value(&d).unwrap();
    assert!(
        json["blocks"][0]
            .as_object()
            .unwrap()
            .get("guarded")
            .is_none()
    );
    assert_eq!(json["blocks"][1]["guarded"], true);
}

proptest! {
    #[test]
    fn a_guarded_span_always_covers_the_full_line(
        len in 0usize..400,
        threshold in 1usize..150,
        before in "([a-z]{0,5}\n){0,2}",
        after in "(\n[a-z]{0,5}){0,2}",
        wide in any::<bool>(),
    ) {
        let unit = if wide { "é" } else { "x" };
        let line = unit.repeat(len);
        let d = doc("a.js", &format!("{before}{line}{after}"), threshold);
        let at = before.matches('\n').count();
        // An empty line at the very end of the text is no line at all.
        let Some(block) = d.blocks.get(at) else {
            prop_assert!(line.is_empty() && after.is_empty());
            return Ok(());
        };
        prop_assert_eq!(block.guarded, line.len() > threshold);
        prop_assert_eq!(block.source.end.offset - block.source.start.offset, line.len());
        if !line.is_empty() {
            prop_assert_eq!(block.spans.len(), 1);
            prop_assert_eq!(&block.spans[0].text, &line);
            prop_assert_eq!(block.spans[0].source, block.source);
        }
    }
}
