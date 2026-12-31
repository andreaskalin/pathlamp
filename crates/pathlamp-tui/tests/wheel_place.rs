//! While the wheel has the screen, the place of the cursor of the mode, or of
//! the end of a pointed selection, is remembered: the screen is as without a
//! selection, and the next motion goes on from the place.
//!
//! A twin is a viewer that was treated the same but for the wheel, or but for
//! the selection, whichever the test compares with.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const WIDTH: u16 = 40;
/// Ten rows of document between the breadcrumbs and the status line.
const HEIGHT: u16 = 12;

/// 120 lines that take three rows each at [`WIDTH`].
fn wrapped() -> String {
    (1..=120)
        .map(|line| format!("line {line:03} {}\n", "alpha beta ".repeat(8)))
        .collect()
}

/// Paragraphs `line 001` and on, with a table of its own height after each.
fn tables() -> String {
    (1..=60)
        .map(|n| {
            let cell = "cell text ".repeat(n % 9);
            format!("line {n:03} some words\n\n| a | b |\n|---|---|\n| x | {cell} |\n\n")
        })
        .collect()
}

/// The rows of the document area as text.
fn document_rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.remove(0);
    rows.pop();
    rows
}

fn ticks(view: &mut EventLoop, down: bool, count: usize) {
    for _ in 0..count {
        wheel(view, down, 10, 5);
    }
}

fn resize(view: &mut EventLoop, width: u16) {
    let size = json!({ "width": width, "height": HEIGHT });
    ok(view, "view.resize", size);
}

fn write_and_reload(view: &mut EventLoop, change: impl Fn(&str) -> String) {
    let info = ok(view, "session.info", json!({}));
    let path = info["location"]["path"].as_str().unwrap();
    let changed = change(&std::fs::read_to_string(path).unwrap());
    std::fs::write(path, changed).unwrap();
    ok(view, "doc.reload", json!({}));
}

fn unwrap_lines(view: &mut EventLoop) {
    ok(view, "view.wrap", json!({}));
}

fn add_lines_between(view: &mut EventLoop) {
    write_and_reload(view, |text| {
        text.replace("line 030", &format!("{}line 030", "new\n".repeat(19)))
    });
}

/// The screen keeps its text over a new layout as it does without a
/// selection, whatever happens to the rows between it and the cursor.
#[test]
fn a_new_layout_keeps_the_text_on_the_screen_as_without_a_selection() {
    type Change = (&'static str, fn(&mut EventLoop));
    let changes: [Change; 5] = [
        ("60 columns", |view| resize(view, 60)),
        ("30 columns", |view| resize(view, 30)),
        ("wrap", unwrap_lines),
        ("as written", |view| key(view, "=")),
        ("lines added between", add_lines_between),
    ];
    let mut lost = Vec::new();
    for (what, change) in changes {
        for pointed in [false, true] {
            // The line is where a tick scrolls at once, with a selection or
            // without.
            let (name, text, start) = match what {
                "as written" => ("doc.md", tables(), 9),
                _ => ("log.txt", wrapped(), 5),
            };
            let (mut view, _dir) = selecting(&text, name, WIDTH, HEIGHT);
            let (mut twin, _twin_dir) = selecting(&text, name, WIDTH, HEIGHT);
            for viewer in [&mut view, &mut twin] {
                ok(viewer, "view.cursor", json!({ "line": start }));
            }
            if pointed {
                let from = cell_of(&mut view, "line", 0);
                drag(&mut view, from, (from.0 + 2, from.1));
            } else {
                key(&mut view, "V");
            }
            for viewer in [&mut view, &mut twin] {
                ticks(viewer, true, 200);
            }
            let before = document_rows(&mut view);
            assert_eq!(before, document_rows(&mut twin), "{what}, {pointed}");

            change(&mut view);
            change(&mut twin);

            let (shown, wanted) = (document_rows(&mut view), document_rows(&mut twin));
            if shown != wanted {
                lost.push((what, pointed, shown[0].clone(), wanted[0].clone()));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}
