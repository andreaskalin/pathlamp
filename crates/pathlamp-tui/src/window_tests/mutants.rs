//! What `cargo mutants` found unpinned in the window (viewport-layout):
//! the rule the window slides by, what the height pass measures, the
//! horizontal scroll and the cursor brought back after a change, the
//! first window of a document opened after another, and a step back
//! over two headings in one block.
//!
//! The documents are small `text` files, whose blocks are their source
//! lines and one layout line each, on a screen of a few rows: the window
//! logic is exercised in full well below the large document's size.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_layout::LayoutOptions;
use serde_json::json;
use tempfile::TempDir;

use super::{EventLoop, Size, Viewing, laid_out, ok, temp_file, viewing};

/// A screen of 10 document rows.
const SMALL: Size = Size {
    width: 80,
    height: 12,
};

/// A `text` file of `lines` short lines, `line <n>`.
fn text(name: &str, lines: usize) -> (TempDir, PathBuf) {
    let text: Vec<String> = (1..=lines).map(|n| format!("line {n}")).collect();
    temp_file(name, &text.join("\n"))
}

/// The area's window and where it is, in the whole document's lines.
#[derive(Debug, Clone, PartialEq)]
struct Placed {
    window: Range<usize>,
    /// The global line the window's first line is.
    base: usize,
    /// The global line after the window's last.
    end: usize,
    blocks: usize,
    top: usize,
    cursor: usize,
    screen: usize,
}

impl Placed {
    fn of(event_loop: &mut EventLoop) -> Placed {
        let area = event_loop.view_mut().area();
        Placed {
            window: area.window.clone(),
            base: area.base,
            end: area.base + area.layout.lines.len(),
            blocks: area.blocks,
            top: area.global_top(),
            cursor: area.global_cursor(),
            screen: area.rows.unwrap(),
        }
    }

    /// The lines the screen and the cursor are on.
    fn shown(&self) -> Range<usize> {
        self.top.min(self.cursor)..(self.top + self.screen).max(self.cursor + 1)
    }

    /// Whether this window holds `lines` with a screen of lines around
    /// them, as far as the document goes.
    fn holds(&self, lines: &Range<usize>) -> bool {
        (self.window.start == 0 || self.base + self.screen <= lines.start)
            && (self.window.end >= self.blocks || self.end >= lines.end + self.screen)
    }

    /// Whether this window covers two screens of lines above `lines`
    /// and three below them, as far as the document goes.
    fn placed_around(&self, lines: &Range<usize>) -> bool {
        (self.window.start == 0 || self.base <= lines.start.saturating_sub(2 * self.screen))
            && (self.window.end >= self.blocks || self.end >= lines.end + 3 * self.screen)
    }
}

/// Scrolling a line, half a page and a page at a time, down and back
/// up: after every step the window holds the screen with a screen of
/// lines around it; it slides exactly when the window it had did not
/// hold the new screen so, laying nothing out while it does not; and a
/// window that slid covers two screens above the screen and three below
/// it.
#[test]
fn the_window_slides_exactly_when_the_screen_nears_its_edge() {
    let (_tmp, path) = text("slide.txt", 400);
    let (mut event_loop, runs) = viewing(&path, SMALL, false);
    let mut steps = Vec::new();
    for (unit, count, times) in [
        ("line", 1, 150),
        ("page", 1, 4),
        ("half_page", -1, 3),
        ("line", -1, 150),
        ("half_page", 1, 9),
        ("line", -1, 40),
        ("page", -1, 20),
    ] {
        steps.extend(std::iter::repeat_n((unit, count), times));
    }
    let mut before = Placed::of(&mut event_loop);
    runs.take();
    for (step, (unit, count)) in steps.into_iter().enumerate() {
        ok(
            &mut event_loop,
            "view.scroll",
            json!({"unit": unit, "count": count}),
        );
        let after = Placed::of(&mut event_loop);
        let what = format!("step {step}, {unit} {count}: {before:?} -> {after:?}");
        let lines = after.shown();
        assert!(after.holds(&lines), "{what}: a screen of slack");
        if before.holds(&lines) {
            assert_eq!(after.window, before.window, "{what}: it does not slide");
            assert_eq!(laid_out(&runs), 0, "{what}: nothing laid out");
        } else {
            assert_ne!(after.window, before.window, "{what}: it slides");
            assert!(after.placed_around(&lines), "{what}: placed around");
            runs.take();
        }
        before = after;
    }
}

/// Putting the cursor on a line in the middle of the screen, as a line
/// or a column, does not slide the window: it holds the line with a
/// screen around it already.
#[test]
fn the_cursor_put_on_the_screen_keeps_the_window() {
    let (_tmp, path) = text("cursor.txt", 400);
    let (mut event_loop, runs) = viewing(&path, SMALL, false);
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": 200}),
    );
    let before = Placed::of(&mut event_loop);
    assert!(
        before.window.start > 0,
        "{before:?}: a window below the top"
    );
    runs.take();
    let middle = before.top + before.screen / 2 + 1;
    for params in [
        json!({"line": middle}),
        json!({"line": middle + 1, "col": 2}),
        json!({"line": middle - 1}),
    ] {
        ok(&mut event_loop, "view.cursor", params.clone());
        let after = Placed::of(&mut event_loop);
        assert_eq!(after.window, before.window, "{params}: {after:?}");
        assert_eq!(after.top, before.top, "{params}: the screen stays");
        assert_eq!(laid_out(&runs), 0, "{params}: nothing laid out");
    }
}

/// Has the area's height pass add the blocks it measures to the
/// returned count, and lays the area out again, so that it measures
/// from nothing.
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

/// The blocks measured since the last call.
fn take(measured: &AtomicUsize) -> usize {
    measured.swap(0, Ordering::Relaxed)
}

/// The height pass measures a prefix of the document, on demand: laying
/// out the first window, stepping to the next block, a resize that
/// keeps the width and laying out again in place measure no more than
/// the blocks near the screen while the view is not scrolled sideways.
#[test]
fn the_height_pass_measures_only_what_the_window_needs() {
    let lines = 3000;
    let (_tmp, path) = text("measure.txt", lines);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    let measured = count_measured(&mut event_loop);
    let near = |what: &str, count: usize| {
        assert!(
            count < lines / 4,
            "{what}: {count} of {lines} blocks measured"
        );
    };
    near("the first window", take(&measured));
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "block", "direction": "next"}),
    );
    near("the next block", take(&measured));
    event_loop.view_mut().attach(Size {
        width: SMALL.width,
        height: SMALL.height - 3,
    });
    near("a resize", take(&measured));
    event_loop.view_mut().set_code_line_numbers(true);
    near("laid out in place", take(&measured));
}

/// Stepping 500 blocks on measures the blocks it steps over as it
/// reaches them, past the prefix measured for the window, and lands on
/// the 500th block start on.
#[test]
fn a_long_step_measures_on_as_it_goes() {
    let (_tmp, path) = text("long-step.txt", 3000);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "block", "direction": "next", "count": 500}),
    );
    assert_eq!(super::cursor_line(&mut event_loop), Some(501));
}

/// A view that lays out the whole document (one without rows) counts,
/// steps and measures its width from its layout: it never runs the
/// height pass.
#[test]
fn a_view_of_the_whole_document_runs_no_height_pass() {
    let (_tmp, path) = text("whole.txt", 400);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    event_loop.view_mut().area_mut().rows = None;
    let measured = count_measured(&mut event_loop);
    assert!(!event_loop.view_mut().area().windowed, "the whole document");
    for (method, params) in [
        ("view.scroll", json!({"unit": "page", "count": 3})),
        ("view.goto", json!({"target": "block", "direction": "next"})),
        ("view.goto", json!({"target": "line", "value": 200})),
        ("view.goto", json!({"target": "bottom"})),
        ("view.hscroll", json!({"offset": 1000})),
        ("view.goto", json!({"target": "top"})),
    ] {
        ok(&mut event_loop, method, params.clone());
        assert_eq!(take(&measured), 0, "{method} {params}");
    }
}

/// A text of 200 short lines whose third line is `long` cells wide.
fn with_long_line(long: usize) -> String {
    let mut text: Vec<String> = (1..=200).map(|n| format!("line {n}")).collect();
    text[2] = "x".repeat(long);
    text.join("\n")
}

/// A wider client brings the horizontal scroll back to what the widest
/// line still reaches past it.
#[test]
fn a_wider_client_brings_the_horizontal_scroll_back() {
    let (_tmp, path) = temp_file("wider.txt", &with_long_line(200));
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    let reached = ok(&mut event_loop, "view.hscroll", json!({"offset": 1000}));
    assert_eq!(reached["offset"], json!(200 - 80));
    event_loop.view_mut().attach(Size {
        width: 150,
        height: SMALL.height,
    });
    assert_eq!(event_loop.view_mut().area().hscroll, 200 - 150);
}

/// A reload whose widest line got shorter brings the horizontal scroll
/// back to what that line still reaches past the screen.
#[test]
fn a_reload_with_shorter_lines_brings_the_horizontal_scroll_back() {
    let (_tmp, path) = temp_file("shorter.txt", &with_long_line(200));
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    event_loop.session_mut().set_change_poster(|_| {});
    let reached = ok(&mut event_loop, "view.hscroll", json!({"offset": 1000}));
    assert_eq!(reached["offset"], json!(200 - 80));
    std::fs::write(&path, with_long_line(100)).unwrap();
    ok(
        &mut event_loop,
        "doc.reload",
        json!({"path": path.to_str().unwrap()}),
    );
    let info = ok(&mut event_loop, "view.info", json!({}));
    assert_eq!(info["hscroll"], json!(100 - 80));
}

/// A client with fewer rows keeps the cursor on the screen: a cursor
/// below the new last row is brought up onto it.
#[test]
fn fewer_rows_keep_the_cursor_on_the_screen() {
    let (_tmp, path) = text("fewer.txt", 200);
    let size = Size {
        width: 80,
        height: 24,
    };
    let (mut event_loop, _runs) = viewing(&path, size, false);
    ok(&mut event_loop, "view.cursor", json!({"line": 15}));
    let before = Placed::of(&mut event_loop);
    assert_eq!(before.cursor - before.top, 14, "{before:?}");
    event_loop.view_mut().attach(Size {
        width: 80,
        height: 10,
    });
    let after = Placed::of(&mut event_loop);
    assert_eq!(after.screen, 8);
    assert_eq!(after.top, before.top, "{after:?}");
    assert_eq!(after.cursor, after.top + after.screen - 1, "{after:?}");
}

/// A document opened while another is shown far down lays out the
/// window at its own top only: the view starts from the top, not from
/// where the other was.
#[test]
fn another_document_lays_out_the_window_at_its_top() {
    let (_tmp, first) = text("first.txt", 2000);
    let (_tmp, second) = text("second.txt", 2000);
    let (mut event_loop, runs) = viewing(&first, SMALL, false);
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": 1500}),
    );
    runs.take();
    ok(
        &mut event_loop,
        "doc.open",
        json!({"path": second.to_str().unwrap()}),
    );
    let window = event_loop.view_mut().area().window.clone();
    assert_eq!(window.start, 0, "{window:?}");
    for run in runs.take() {
        assert!(
            run.end <= window.end,
            "{run:?} laid out beyond the window {window:?}"
        );
    }
    assert_eq!(super::cursor_line(&mut event_loop), Some(1));
}

/// Stepping back to the previous heading in a window, from below a
/// list whose two items are headings, lands on the second of them: one
/// step is one heading, however many one top-level block holds.
#[test]
fn a_step_back_over_a_block_of_two_headings_takes_one() {
    let paragraphs = |range: Range<usize>| -> String {
        range
            .map(|n| format!("Paragraph {n}.\n\n"))
            .collect::<String>()
    };
    let text = format!(
        "{}- # First\n- # Second\n\n{}",
        paragraphs(1..121),
        paragraphs(121..241)
    );
    // The second item's line: two per paragraph above the list.
    let second = 2 * 120 + 2;
    let (_tmp, path) = temp_file("headings.md", &text);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "line", "value": second + 6}),
    );
    let placed = Placed::of(&mut event_loop);
    assert!(
        placed.window.start > 0 && placed.window.end < placed.blocks,
        "{placed:?}: a window"
    );
    ok(
        &mut event_loop,
        "view.goto",
        json!({"target": "heading", "direction": "prev"}),
    );
    assert_eq!(super::cursor_line(&mut event_loop), Some(second as u64));
}

// viewport-layout-cursor: the column cursor and the selection.

/// `sel.extend` to a position far below the window slides the window to
/// the free end and puts the cursor on its line.
#[test]
fn a_selection_extended_far_away_brings_the_cursor_to_its_end() {
    let (_tmp, path) = text("extend.txt", 400);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(&mut event_loop, "view.cursor", json!({"line": 5, "col": 1}));
    ok(&mut event_loop, "sel.start", json!({}));
    ok(
        &mut event_loop,
        "sel.extend",
        json!({"to": {"line": 300, "col": 1}}),
    );
    assert_eq!(super::cursor_line(&mut event_loop), Some(300));
    let placed = Placed::of(&mut event_loop);
    assert!(placed.window.contains(&299), "{placed:?}");
    assert!(placed.holds(&placed.shown()), "{placed:?}");
}

/// The column cursor walking down row by row slides the window to the
/// row it walks onto when that row nears the window's edge: the window
/// is placed two screens above that row, as it is around any line it is
/// placed for, and so never more.
#[test]
fn a_walk_down_the_rows_places_the_window_around_the_row() {
    let (_tmp, path) = text("walk.txt", 300);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(&mut event_loop, "view.column", json!({"enabled": true}));
    let mut before = Placed::of(&mut event_loop);
    let mut slid = 0;
    for step in 0..250 {
        ok(
            &mut event_loop,
            "view.goto",
            json!({"target": "row", "direction": "next"}),
        );
        let after = Placed::of(&mut event_loop);
        let what = format!("step {step}: {before:?} -> {after:?}");
        assert!(after.holds(&after.shown()), "{what}: a screen of slack");
        if after.window != before.window {
            slid += 1;
            assert!(
                after.placed_around(&(after.cursor..after.cursor + 1)),
                "{what}: placed around the row"
            );
            assert_eq!(
                after.base,
                after.cursor - 2 * after.screen,
                "{what}: two screens above the row"
            );
        }
        before = after;
    }
    assert!(slid > 0, "the window slid");
}

/// A screen of `size` as masks of its document rows: `S` for a cell
/// drawn reversed (the selection's style, and the column cursor's), `.`
/// for any other.
fn masks(event_loop: &mut EventLoop, size: Size) -> Vec<String> {
    event_loop.draw().unwrap();
    (1..size.height - 1)
        .map(|y| {
            (0..size.width)
                .map(|x| {
                    let style = event_loop.front_end().style_at(x, y).unwrap();
                    if style.reverse { 'S' } else { '.' }
                })
                .collect()
        })
        .collect()
}

/// A text of 400 lines: `line <n>`, but empty from line 101 to 200 and
/// from 301 to 370, and every third line from 201 to 300.
fn gappy() -> (TempDir, PathBuf) {
    let text: Vec<String> = (1..=400)
        .map(|n| match n {
            101..=200 | 301..=370 => String::new(),
            _ if n > 200 && n % 3 == 0 => String::new(),
            _ => format!("line {n}"),
        })
        .collect();
    temp_file("gappy.txt", &text.join("\n"))
}

/// A selection that reaches from far above the window, or to far below
/// it, over empty lines or text up to the window's edge, paints the
/// screen as the view of the whole document does: its empty rows on the
/// screen are marked where today's view marks them, with the column
/// cursor on (and scrolled away from both ends) and without it.
#[test]
fn a_selection_over_empty_lines_beyond_the_window_paints_as_the_whole_document() {
    let (_tmp, path) = gappy();
    let (mut window, _runs) = viewing(&path, SMALL, false);
    let (mut whole, _runs) = viewing(&path, SMALL, false);
    {
        let area = whole.view_mut().area_mut();
        area.rows = None;
        let width = u16::try_from(area.width).unwrap();
        area.lay_out(Some(width));
    }
    // A jump ends the selection, and a motion moves its free end: the
    // screen is moved by scrolling, and the selection set after.
    let down = |lines: i64| ("view.scroll", json!({"unit": "line", "count": lines}));
    let set = |start: usize, end: usize| {
        let range = json!({"start": {"line": start, "col": 1}, "end": {"line": end, "col": 1}});
        ("sel.set", json!({ "range": range }))
    };
    let scenarios: Vec<Vec<(&str, serde_json::Value)>> = vec![
        // To empty lines below the window, past the text above the
        // screen: the empty rows on the screen are past its last
        // character, and not marked.
        vec![down(301), set(230, 365)],
        // To text below the window: they are inside it, and marked.
        vec![down(301), set(230, 390)],
        // Empty lines above the window, with the column cursor on the
        // screen: the rows from its anchor's to the cursor's are marked.
        vec![
            ("view.column", json!({"enabled": true})),
            down(249),
            ("view.cursor", json!({"line": 258, "col": 1})),
            set(120, 180),
        ],
    ];
    for (index, scenario) in scenarios.into_iter().enumerate() {
        for view in [&mut window, &mut whole] {
            ok(view, "view.column", json!({"enabled": false}));
            ok(view, "view.goto", json!({"target": "top"}));
        }
        for (method, params) in scenario {
            let what = format!("scenario {index}: {method} {params}");
            let got = ok(&mut window, method, params.clone());
            let want = ok(&mut whole, method, params);
            assert_eq!(got, want, "{what}");
            let placed = Placed::of(&mut window);
            assert!(placed.window.len() < placed.blocks, "{what}: a window");
            assert_eq!(
                masks(&mut window, SMALL),
                masks(&mut whole, SMALL),
                "{what}: {placed:?}"
            );
        }
    }
}

/// The blocks the area's height pass has measured, as its measure
/// tells them: the follow of a search shows the document anew, with a
/// height pass of its own, which [`count_measured`] does not see.
fn measured_blocks(event_loop: &mut EventLoop) -> usize {
    let measure = format!("{:?}", event_loop.view_mut().area().measure);
    measure.matches("BlockHeight {").count()
}

/// A search in the cursor mode, with the view not scrolled sideways,
/// lands on its match measuring only the blocks near it.
#[test]
fn a_search_in_the_cursor_mode_measures_only_near_the_match() {
    let lines = 3000;
    let (_tmp, path) = text("search.txt", lines);
    let (mut event_loop, _runs) = viewing(&path, SMALL, false);
    ok(&mut event_loop, "view.column", json!({"enabled": true}));
    ok(
        &mut event_loop,
        "search.start",
        json!({"pattern": "line 150"}),
    );
    assert_eq!(super::cursor_line(&mut event_loop), Some(150));
    assert!(
        event_loop.view_mut().area().column.is_some(),
        "the cursor mode stays"
    );
    let count = measured_blocks(&mut event_loop);
    assert!(count < lines / 4, "{count} of {lines} blocks measured");
}
