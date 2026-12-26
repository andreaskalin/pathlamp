//! The rows of a drawing (markdown 6, mermaid-diagrams): every one leads
//! to the whole code of its block, so what is painted or looked for by
//! source offset has rules of its own there. And what the view keeps of
//! its height pass when a drawing comes is what a fresh one measures.

use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use ratatui::style::Modifier;
use serde_json::json;

use super::{EventLoop, Size, caps, ok, temp_file};
use crate::Client;
use crate::front_end::Viewing;
use crate::view::{render, text_lines};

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
/// the end of the last.
fn settle(event_loop: &mut EventLoop) {
    let started = Instant::now();
    let mut quiet = 0;
    while quiet < 2 {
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

#[test]
fn a_match_in_the_code_of_a_drawing_marks_none_of_its_cells() {
    let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
    ok(
        &mut event_loop,
        "search.start",
        json!({"pattern": "flowchart"}),
    );
    assert_eq!(reversed(&mut event_loop), [14], "the match under it");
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
    for pattern in ["flowchart", "Beta"] {
        let (_tmp, mut event_loop) = drawn(TEXT, SIZE);
        ok(&mut event_loop, "search.start", json!({"pattern": pattern}));
        assert_eq!(
            event_loop.view_mut().area().global_cursor(),
            ROWS.start,
            "{pattern}"
        );
    }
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
