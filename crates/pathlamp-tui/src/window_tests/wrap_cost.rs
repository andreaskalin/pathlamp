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

/// A hit that the view scrolls to is on a line wide enough for the scroll, so
/// the others are not measured for it, however often it is done.
#[test]
fn a_scroll_that_a_line_near_the_screen_reaches_measures_nothing() {
    let mut text: Vec<String> = (1..=LINES).map(|n| format!("line {n}")).collect();
    for (line, col) in [(3, 300), (1500, 500), (2900, 700)] {
        text[line - 1] = format!("{}HIT{}", "x".repeat(col), "x".repeat(200));
    }
    let (_tmp, path) = temp_file("far.txt", &text.join("\n"));
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(&mut event_loop, "view.wrap", json!({"enabled": false}));
    // The height pass down to the last hit is done.
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": 2900}),
    );
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    let measured = count_measured(&mut event_loop);
    take(&measured);
    ok(&mut event_loop, "search.start", json!({"pattern": "HIT"}));
    ok(&mut event_loop, "search.accept", json!({}));
    ok(&mut event_loop, "search.next", json!({}));
    let area = event_loop.view_mut().area_mut();
    assert_eq!(area.hscroll, 500 - 40);
    let count = take(&measured);
    assert!(count < LINES * 3 / 4, "{count} of {LINES} blocks measured");
}

/// A document without `line` blocks is laid out alike whether lines wrap or
/// not, so [`crate::view::DocView::chops`] need not say.
#[test]
fn tables_and_rendered_markdown_have_no_lines_that_wrap_or_not() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let files = |folder| std::fs::read_dir(fixtures.join(folder)).unwrap();
    let paths = ["markdown", "code", "text"].into_iter().flat_map(files);
    let mut paths: Vec<_> = paths.map(|entry| entry.unwrap().path()).collect();
    paths.retain(|path| std::fs::metadata(path).is_ok_and(|of| of.is_file() && of.len() < 200_000));
    let rows = "a,long words in it\n\"two\nlines\",b,c\n\n1\n".repeat(9);
    let (_tmp, table) = temp_file("table.csv", &rows);
    paths.push(table);
    let (mut with, mut without) = (0, 0);
    for path in paths {
        let (mut event_loop, _runs) = viewing(&path, SMALL, false);
        let area = event_loop.view_mut().area_mut();
        if area.has_lines {
            with += 1;
            continue;
        }
        let Some(document) = &area.document else {
            continue;
        };
        without += 1;
        for width in [12, 40, 200] {
            let laid_out = |wrap_lines| {
                let options = LayoutOptions {
                    wrap_lines,
                    ..area.options.clone()
                };
                document(width, &options)
            };
            assert!(laid_out(true) == laid_out(false), "{path:?} at {width}");
        }
    }
    assert!(with > 3 && without > 5, "{with} with, {without} without");
}
