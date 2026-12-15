//! What wrapping long lines costs the main loop (release 2,
//! wrap-long-lines): a location change at offset 0 measures nothing,
//! and the width a wrapped document could be scrolled to is measured
//! once, not on every `view.hscroll`.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_layout::LayoutOptions;
use serde_json::json;

use super::{EventLoop, Size, Viewing, ok, temp_file, viewing};

const SMALL: Size = Size {
    width: 80,
    height: 12,
};

const LINES: usize = 3000;

/// 3000 short lines, the third 200 columns wide.
fn wide_third() -> (tempfile::TempDir, std::path::PathBuf) {
    let mut text: Vec<String> = (1..=LINES).map(|n| format!("line {n}")).collect();
    text[2] = "x".repeat(200);
    temp_file("wrap-cost.txt", &text.join("\n"))
}

/// Counts the blocks the area's height pass measures from now on.
fn count_measured(event_loop: &mut EventLoop) -> Arc<AtomicUsize> {
    let measured = Arc::new(AtomicUsize::new(0));
    let told = Arc::clone(&measured);
    let area = event_loop.view_mut().area_mut();
    let inner = area.measurer.take().expect("a document is shown");
    area.measurer = Some(Box::new(
        move |pieces: &pathlamp_layout::Pieces,
              width: usize,
              options: &LayoutOptions,
              blocks: Range<usize>| {
            told.fetch_add(blocks.len(), Ordering::Relaxed);
            inner(pieces, width, options, blocks)
        },
    ));
    let width = u16::try_from(area.width).unwrap();
    area.lay_out(Some(width));
    measured
}

fn take(measured: &AtomicUsize) -> usize {
    measured.swap(0, Ordering::Relaxed)
}

#[test]
fn a_jump_at_offset_0_measures_no_more_than_the_window_needs() {
    let (_tmp, path) = wide_third();
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    let measured = Arc::new(AtomicUsize::new(0));
    let told = Arc::clone(&measured);
    event_loop.view_mut().area_mut().measure_probe = Some(Arc::new(move |blocks| {
        told.fetch_add(blocks.len(), Ordering::Relaxed);
    }));
    for line in [60, 120, 5] {
        ok(
            &mut event_loop,
            "nav.goto",
            json!({"path": path.to_str().unwrap(), "line": line}),
        );
        let count = take(&measured);
        assert!(
            count < LINES / 4,
            "goto {line}: {count} of {LINES} blocks measured"
        );
    }
}

#[test]
fn the_reach_of_a_wrapped_document_is_measured_once() {
    let (_tmp, path) = wide_third();
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    let measured = count_measured(&mut event_loop);
    ok(&mut event_loop, "view.hscroll", json!({"count": 1}));
    ok(&mut event_loop, "view.hscroll", json!({"offset": 0}));
    take(&measured);
    ok(&mut event_loop, "view.hscroll", json!({"count": 1}));
    ok(&mut event_loop, "view.hscroll", json!({"offset": 0}));
    ok(&mut event_loop, "view.hscroll", json!({"count": 5}));
    let count = take(&measured);
    assert!(
        count < LINES / 4,
        "{count} of {LINES} blocks measured by later scrolls"
    );
}
