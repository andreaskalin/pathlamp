//! The rows of a drawing (markdown 6, mermaid-diagrams): every one leads
//! to the whole code of its block, so what is painted or looked for by
//! source offset has rules of its own there. And what the view keeps of
//! its height pass when a drawing comes is what a fresh one measures.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::{Drawing, Drawings, DrawnId, Glyphs, PictureSize};
use proptest::prelude::*;
use ratatui::style::Modifier;
use serde_json::json;

use super::{EventLoop, Size, caps, ok, temp_file};
use crate::Client;
use crate::front_end::Viewing;
use crate::view::{render, text_lines};
use crate::window::drawn_otherwise;

const SIZE: Size = Size {
    width: 60,
    height: 40,
};

/// Nine rows high as it is drawn. Its code starts at line 4 of [`TEXT`],
/// its rows are the rows 3 to 11 of the document, from 0.
const TEXT: &str = "\
before

```mermaid
flowchart TD
    a[Alpha] --> b[Beta]
```

a flowchart after
";

const ROWS: std::ops::Range<usize> = 3..12;

/// A viewer on `text`, its diagrams drawn.
fn drawn(text: &str, size: Size) -> (tempfile::TempDir, EventLoop) {
    let (tmp, path) = temp_file("drawings.md", text);
    let mut session = Session::with_extensions(&[crate::register]);
    session.set_cache_dir(None);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    settle(&mut event_loop);
    (tmp, event_loop)
}

/// Turns the loop until no drawing is under way and none was started by
/// the end of the last. A turn takes and starts drawings once, and one may
/// have ended before the turn has: so more quiet turns than the drawings
/// here have to be started one after the other.
fn settle(event_loop: &mut EventLoop) {
    let started = Instant::now();
    let mut quiet = 0;
    while quiet < 12 {
        assert!(started.elapsed() < Duration::from_secs(60), "never ended");
        let jobs = ok(event_loop, "job.list", json!({}));
        let mut jobs = jobs["jobs"].as_array().unwrap().iter();
        let running = jobs.any(|j| j["command"] == "doc.draw" && j["state"] == "running");
        quiet = if running { 0 } else { quiet + 1 };
        std::thread::yield_now();
    }
}

/// The document rows with a cell that is reversed.
fn reversed(event_loop: &mut EventLoop) -> Vec<usize> {
    let shown = render(event_loop.view_mut(), SIZE);
    let rows = 1..SIZE.height - 1;
    rows.filter(|&y| {
        let mut cells = (0..SIZE.width).map(|x| &shown[(x, y)]);
        cells.any(|cell| cell.modifier.contains(Modifier::REVERSED))
    })
    .map(|y| usize::from(y - 1))
    .collect()
}

/// The search is at the match over it, so the block stays drawn.
#[test]
fn a_match_in_the_code_of_a_drawing_marks_none_of_its_cells() {
    let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
    ok(
        &mut event_loop,
        "search.start",
        json!({"pattern": "before|flowchart", "mode": "regex"}),
    );
    let marked = reversed(&mut event_loop);
    assert_eq!(marked, [0, 14], "the matches over it and under it");
}

/// It is its source whatever a search does, and a search in it goes by the
/// rules of one in any code block.
#[test]
fn a_block_that_cannot_be_drawn_is_not_opened() {
    let bad = TEXT.replace("a[Alpha] --> b[Beta]", "]] Beta [[");
    for (text, opens) in [(bad.as_str(), false), (TEXT, true)] {
        let (_tmp, mut event_loop) = drawn(text, SIZE);
        ok(&mut event_loop, "search.start", json!({"pattern": "Beta"}));
        let area = event_loop.view_mut().area();
        let block = area.layout.lines[area.cursor].block.as_str().into();
        assert_eq!(area.opened.has(&block), opens, "{text}");
    }
}

/// No highlighter knows the language today; one that did would colour
/// what the cells do not show.
#[test]
fn the_colours_of_the_code_are_not_on_its_drawing() {
    let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
    let plain = render(event_loop.view_mut(), SIZE);
    assert!(text_lines(&plain)[5].starts_with("│ │ Alpha │"));
    let view = event_loop.view_mut();
    let path = view.area().path.clone().unwrap();
    let start = TEXT.find("flowchart").unwrap();
    let span = json!({"start": start, "end": start + 9, "class": "token.keyword"});
    let progress = json!({
        "path": path, "revision": 1, "first_line": 4, "last_line": 4, "tokens": [span],
    });
    view.tokens.take(
        "doc.progressed",
        &json!({"job": "j0", "progress": progress}),
    );
    assert_eq!(render(view, SIZE), plain);
}

/// The other rows show the same source as the one it is on.
#[test]
fn the_column_cursor_is_on_one_row_of_a_drawing() {
    let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
    ok(&mut event_loop, "view.cursor", json!({"line": 4}));
    ok(&mut event_loop, "view.column", json!({"enabled": true}));
    assert_eq!(reversed(&mut event_loop), [ROWS.start]);
    ok(&mut event_loop, "keys.feed", json!({"keys": "j"}));
    assert_eq!(reversed(&mut event_loop), [ROWS.start + 1]);
}

/// Whichever line of the code it is in, a jump shows a drawing from its
/// first row.
#[test]
fn a_jump_into_the_code_lands_on_the_first_row_of_its_drawing() {
    for (line, col) in [(4, 1), (4, 6), (5, 7)] {
        let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
        ok(
            &mut event_loop,
            "view.cursor",
            json!({"line": line, "col": col}),
        );
        assert_eq!(
            event_loop.view_mut().area().global_cursor(),
            ROWS.start,
            "{line}:{col}"
        );
    }
}

/// The place on a drawing is a row of it, kept while the width changes
/// there and back, its source shown between.
#[test]
fn a_resize_there_and_back_keeps_the_row_of_a_drawing() {
    for column in [false, true] {
        let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
        ok(&mut event_loop, "view.cursor", json!({"line": 4}));
        ok(&mut event_loop, "view.column", json!({"enabled": column}));
        ok(&mut event_loop, "keys.feed", json!({"keys": "j j j j"}));
        for width in [40, SIZE.width] {
            let size = json!({"width": width, "height": SIZE.height});
            ok(&mut event_loop, "view.resize", size);
            settle(&mut event_loop);
            let cursor = event_loop.view_mut().area().global_cursor();
            assert_eq!(cursor, ROWS.start + 4, "at {width}, column {column}");
        }
    }
}

/// Paragraphs before, between and after `diagrams` diagrams, and some of
/// those in a list.
fn long(paragraphs: usize, diagrams: usize) -> String {
    let some = |n: usize| "Words of a paragraph that wraps at most widths.\n\n".repeat(n);
    let mut text = some(paragraphs);
    for n in 0..diagrams {
        let nodes: String = (0..=n % 5)
            .map(|m| format!("    a{m} --> b{m}[Node {m}]\n"))
            .collect();
        let block = format!("```mermaid\nflowchart TD\n{nodes}```\n");
        if n % 3 == 2 {
            text.push_str("- item\n\n");
            text.extend(block.lines().map(|line| format!("  {line}\n")));
            text.push('\n');
        } else {
            text.push_str(&format!("{block}\n"));
        }
        text.push_str(&some(paragraphs / 2));
    }
    text
}

/// When a drawing comes, the height pass above a reader far down is kept
/// but for the blocks that are drawn.
#[test]
fn a_drawing_that_comes_measures_no_paragraph_again() {
    let (tmp, path) = temp_file("drawings.md", &long(2000, 1));
    let measured = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut session = Session::with_extensions(&[crate::register]);
    session.set_cache_dir(None);
    let off = json!({"name": "view.draw", "value": false});
    session.dispatch("config.set", off).unwrap();
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    let count = std::sync::Arc::clone(&measured);
    event_loop.view_mut().area_mut().measure_probe =
        Some(std::sync::Arc::new(move |run: std::ops::Range<usize>| {
            count.fetch_add(run.len(), std::sync::atomic::Ordering::SeqCst);
        }));
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    ok(&mut event_loop, "view.goto", json!({"target": "bottom"}));
    settle(&mut event_loop);
    assert!(measured.swap(0, std::sync::atomic::Ordering::SeqCst) > 2000);
    ok(
        &mut event_loop,
        "config.set",
        json!({"name": "view.draw", "value": true}),
    );
    settle(&mut event_loop);
    assert_eq!(event_loop.view_mut().area().options.drawings.len(), 1);
    let again = measured.load(std::sync::atomic::Ordering::SeqCst);
    assert!(again < 200, "{again} pieces measured again");
    drop(tmp);
}

/// The same for a formula whose picture comes, whose picture is another size,
/// and whose picture goes.
#[test]
fn a_picture_that_comes_measures_no_paragraph_again() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let words = "Words of a paragraph.\n\n".repeat(1500);
    let (_tmp, path) = temp_file("pictures.md", &format!("{words}$$x^2$$\n\n{words}"));
    let measured = Arc::new(AtomicUsize::new(0));
    let mut session = Session::with_extensions(&[crate::register]);
    session.set_cache_dir(None);
    session.set_pictures(|_| None);
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    let count = Arc::clone(&measured);
    event_loop.view_mut().area_mut().measure_probe =
        Some(Arc::new(move |run: std::ops::Range<usize>| {
            count.fetch_add(run.len(), Ordering::SeqCst);
        }));
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    ok(&mut event_loop, "view.goto", json!({"target": "bottom"}));
    settle(&mut event_loop);
    assert!(measured.swap(0, Ordering::SeqCst) > 3000);
    for rows in [Some(3), Some(9), None] {
        let size = rows.map(|rows| pathlamp_layout::PictureSize { cols: 10, rows });
        // What a function gives later the session cannot see: another size is
        // another function.
        event_loop.session_mut().set_pictures(move |_| size);
        settle(&mut event_loop);
        let area = event_loop.view_mut().area_mut();
        assert_eq!(area.options.drawings.len(), usize::from(rows.is_some()));
        let (heights, _) = area.measure.measured();
        // The blank one above it too.
        let shown = heights[1500].height;
        assert_eq!(shown, 1 + usize::from(rows.unwrap_or(1)), "{rows:?}");
        let again = measured.swap(0, Ordering::SeqCst);
        assert!(again < 200, "{rows:?}: {again} pieces measured again");
    }
}

fn picture(cols: u16) -> Drawing {
    Drawing::Picture(PictureSize { cols, rows: 1 })
}

/// The core makes them anew when a job ends that has only bitmaps again: the
/// view has the new ones then, so that they are the same at the next frame.
#[test]
fn drawings_made_again_as_they_were_are_taken_over_and_lay_nothing_out() {
    let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
    let view = event_loop.view_mut();
    let had = view.area().drawings.clone();
    assert_eq!(had.len(), 1, "the premise");
    let again: Drawings = had
        .iter()
        .map(|(id, drawing)| (id.clone(), drawing.clone()))
        .collect();
    let measured = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = std::sync::Arc::clone(&measured);
    view.area_mut().measure_probe =
        Some(std::sync::Arc::new(move |run: std::ops::Range<usize>| {
            count.fetch_add(run.len(), std::sync::atomic::Ordering::SeqCst);
        }));
    view.set_drawings(again.clone());
    assert!(view.area().drawings.is_same(&again));
    assert!(view.area().options.drawings.is_same(&again));
    assert_eq!(measured.load(std::sync::atomic::Ordering::SeqCst), 0);
}

/// What a formula of a block has in one or both of two drawings.
fn any_drawings() -> impl Strategy<Value = Drawings> {
    let id = (0..4usize, prop::option::of(0..3usize)).prop_map(|(block, span)| DrawnId {
        block: ["b1", "b1.2", "b10", "b2"][block].into(),
        span,
    });
    let one = (id, (1..3u16).prop_map(picture));
    prop::collection::vec(one, 0..10).prop_map(|all| all.into_iter().collect())
}

proptest! {
    /// Those that a look at each by itself tells.
    #[test]
    fn the_blocks_drawn_otherwise_are_found_side_by_side(
        had in any_drawings(),
        now in any_drawings(),
    ) {
        let ids = had.keys().chain(now.keys());
        let others = ids.filter(|id| had.get(*id) != now.get(*id));
        let right: HashSet<&str> = others
            .map(|id| id.block.split('.').next().unwrap())
            .collect();
        prop_assert_eq!(drawn_otherwise(&had, &now), right);
        prop_assert!(drawn_otherwise(&had, &had.clone()).is_empty());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Wherever the reader is and whatever the widths, the heights the
    /// view keeps and the rows it holds are those of a fresh layout.
    #[test]
    fn what_is_kept_when_drawings_come_is_what_a_fresh_layout_makes(
        paragraphs in 0usize..60,
        diagrams in 1usize..8,
        widths in prop::collection::vec(12u16..100, 1..4),
        percent in 0u8..=100,
        scroll in -20i64..=20,
    ) {
        let (_tmp, mut event_loop) = drawn(&long(paragraphs, diagrams), SIZE);
        ok(&mut event_loop, "view.goto", json!({"target": "percent", "value": percent}));
        ok(&mut event_loop, "view.scroll", json!({"unit": "line", "count": scroll}));
        for width in widths {
            ok(&mut event_loop, "view.resize", json!({"width": width, "height": 20}));
            settle(&mut event_loop);
            let view = event_loop.view_mut().area_mut();
            prop_assert_eq!(view.options.drawings.len(), diagrams);
            let (heights, starts) = view.measure.measured();
            let (heights, starts) = (heights.to_vec(), starts.to_vec());
            let options = view.layout_options();
            let measurer = view.measurer.as_ref().unwrap();
            let fresh = measurer(&view.pieces, view.text_width, &options, 0..heights.len());
            prop_assert_eq!(&heights, &fresh);
            let ends = fresh.iter().scan(0, |end, height| {
                *end += height.height;
                Some(*end)
            });
            let counted: Vec<usize> = std::iter::once(0).chain(ends).collect();
            prop_assert_eq!(&starts, &counted);
            let whole = (view.document.as_ref().unwrap())(view.text_width, &options);
            let held = view.base..view.base + view.layout.lines.len();
            prop_assert_eq!(&view.layout.lines, &whole.lines[held]);
        }
    }
}
