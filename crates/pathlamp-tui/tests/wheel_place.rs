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
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
/// Ten rows of document between the breadcrumbs and the status line.
const HEIGHT: u16 = 12;

/// 120 lines, `line 001 alpha` and on.
fn text() -> String {
    (1..=120)
        .map(|line| format!("line {line:03} alpha\n"))
        .collect()
}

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

/// What a reader sees and what the next key goes by.
fn state(view: &mut EventLoop) -> Value {
    json!({
        "rows": document_rows(view),
        "cursor": ok(view, "view.cursor", json!({})),
        "selection": selected(view),
        "mode": status(view).contains("LINE"),
    })
}

/// The lines `from` to `to` selected in the cursor mode, the cursor on `to`.
fn by_lines(view: &mut EventLoop, from: u64, to: u64) {
    ok(view, "view.cursor", json!({ "line": from }));
    ok(view, "sel.start", json!({ "mode": "line" }));
    ok(view, "view.cursor", json!({ "line": to }));
}

/// A viewer whose wheel took the screen `count` ticks from what `select`
/// marked, and the twin whose wheel was never turned.
fn wheeled(
    text: &str,
    name: &str,
    select: impl Fn(&mut EventLoop),
    (down, count): (bool, usize),
) -> [(EventLoop, TempDir); 2] {
    let mut viewers = [true, false].map(|_| selecting(text, name, WIDTH, HEIGHT));
    for (view, _dir) in &mut viewers {
        select(view);
    }
    ticks(&mut viewers[0].0, down, count);
    viewers
}

/// `y` and `enter` end the selection and show its start, also when the
/// cursor is there already.
#[test]
fn a_yank_of_a_selection_made_upwards_shows_its_start() {
    for chord in ["y", "enter"] {
        let viewers = wheeled(&text(), "log.txt", |view| by_lines(view, 6, 5), (true, 40));
        let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
        for step in [chord, "j", "v"] {
            key(&mut view, step);
            key(&mut twin, step);
            assert_eq!(state(&mut view), state(&mut twin), "{chord}, {step}");
        }
    }
}

/// A drag in the mode ends it where the screen is: the text does not move at
/// the press, on the way or at the release.
#[test]
fn a_drag_in_the_mode_after_the_wheel_moves_no_text() {
    for from in [(6, 3), (6, 9)] {
        for to in [(10, 4), (10, 9), (2, 3)] {
            let (mut view, _dir) = selecting(&text(), "log.txt", WIDTH, HEIGHT);
            by_lines(&mut view, 5, 6);
            ticks(&mut view, true, 40);
            let rows = document_rows(&mut view);

            motion(&mut view, from, to);
            assert_eq!(document_rows(&mut view), rows, "{from:?} {to:?}");
            release(&mut view, from, to);

            assert_eq!(document_rows(&mut view), rows, "{from:?} {to:?}");
            assert!(selected(&mut view).is_some(), "{from:?} {to:?}");
        }
    }
}

/// A key that moves the cursor comes back to it, though there is no further
/// to go.
#[test]
fn a_motion_with_nowhere_to_go_brings_the_view_back() {
    let up = ["k", "h", "b", "0", "{", "[ [", "ctrl-u", "ctrl-b"];
    let down = ["j", "}", "$", "ctrl-d", "ctrl-f"];
    let mut stayed = Vec::new();
    for (line, wheel, keys) in [(1, true, &up[..]), (120, false, &down[..])] {
        for chord in keys {
            let viewers = wheeled(
                &text(),
                "log.txt",
                |view| by_lines(view, line, line),
                (wheel, 40),
            );
            let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
            for part in chord.split(' ') {
                key(&mut view, part);
                key(&mut twin, part);
            }
            if state(&mut view) != state(&mut twin) {
                stayed.push(*chord);
            }
        }
    }
    assert!(stayed.is_empty(), "{stayed:?}");
}

/// The record shown is the one of the row that the cursor is on.
#[test]
fn the_record_view_after_the_wheel_shows_the_records_of_the_cursor() {
    let mut table = String::from("name,age\n");
    table.extend((0..100).map(|row| format!("n{row:02},{row}\n")));
    let viewers = wheeled(&table, "t.csv", |view| by_lines(view, 5, 6), (true, 40));
    let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
    for viewer in [&mut view, &mut twin] {
        ok(viewer, "view.record", json!({ "enabled": true }));
    }
    assert_eq!(document_rows(&mut view), document_rows(&mut twin));
    for chord in ["ctrl-f", "ctrl-d", "ctrl-b"] {
        let before = document_rows(&mut view);
        key(&mut view, chord);
        key(&mut twin, chord);
        assert_ne!(document_rows(&mut view), before, "{chord}");
        assert_eq!(
            document_rows(&mut view),
            document_rows(&mut twin),
            "{chord}"
        );
    }
}

/// Whatever leaves the document and comes back finds the cursor's line, as
/// without the wheel.
#[test]
fn another_document_and_back_keeps_the_line_of_the_cursor() {
    type Visit = (&'static str, fn(&mut EventLoop));
    let visits: [Visit; 2] = [
        ("help", |view| {
            ok(view, "help.open", json!({}));
        }),
        ("document", |view| {
            let info = ok(view, "session.info", json!({}));
            let path = info["location"]["path"].as_str().unwrap();
            let other = std::path::Path::new(path).with_file_name("other.txt");
            std::fs::write(&other, "other\n").unwrap();
            ok(view, "doc.open", json!({ "path": other }));
        }),
    ];
    for (what, visit) in visits {
        for (line, down) in [(5, true), (100, false)] {
            let viewers = wheeled(
                &text(),
                "log.txt",
                |view| by_lines(view, line, line + 1),
                (down, 40),
            );
            let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
            for viewer in [&mut view, &mut twin] {
                visit(viewer);
                ok(viewer, "nav.back", json!({}));
            }
            let at = |view: &mut EventLoop| ok(view, "view.cursor", json!({}))["line"].clone();
            assert_eq!(at(&mut view), at(&mut twin), "{what} {line}");
            for viewer in [&mut view, &mut twin] {
                key(viewer, "j");
            }
            assert_eq!(at(&mut view), at(&mut twin), "{what} {line}, j");
        }
    }
}

/// What changes the selection or goes on from the cursor by a command does it
/// from the cursor's place, and shows it.
#[test]
fn a_command_after_the_wheel_does_what_it_does_at_the_place_of_the_cursor() {
    let links: String = (1..=120)
        .map(|n| format!("- line {n:03} [to](#x{n})\n"))
        .collect();
    let steps: [(&str, Value); 6] = [
        (
            "view.goto",
            json!({ "target": "link", "direction": "next" }),
        ),
        (
            "sel.set",
            json!({ "range": { "start": { "offset": 0 }, "end": { "offset": 10 } } }),
        ),
        ("sel.extend", json!({ "to": { "line": 9, "col": 1 } })),
        ("sel.clear", json!({})),
        ("view.column", json!({ "enabled": false })),
        ("sel.start", json!({ "mode": "char" })),
    ];
    let mut differ = Vec::new();
    for (method, params) in steps {
        let viewers = wheeled(&links, "a.md", |view| by_lines(view, 5, 6), (true, 40));
        let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
        let answers = [&mut view, &mut twin].map(|v| dispatch(v, method, params.clone()).is_ok());
        assert_eq!(answers, [true, true], "{method}");
        if state(&mut view) != state(&mut twin) {
            differ.push(method);
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}

/// The mode ended by a command while a search is typed leaves the cursor on
/// the screen, whatever the search finds.
#[test]
fn the_mode_ended_under_an_open_prompt_leaves_the_cursor_on_the_screen() {
    let viewers = wheeled(&text(), "log.txt", |view| by_lines(view, 5, 6), (true, 40));
    let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
    for viewer in [&mut view, &mut twin] {
        key(viewer, "/");
        ok(viewer, "view.column", json!({ "enabled": false }));
        key(viewer, "q");
    }
    assert_eq!(state(&mut view), state(&mut twin));
    for viewer in [&mut view, &mut twin] {
        key(viewer, "esc");
    }
    assert_eq!(state(&mut view), state(&mut twin));
}

/// While the wheel has the screen the reader is told of the cursor of the mode,
/// where it was left, and no line of the screen is drawn as the cursor's.
#[test]
fn the_place_of_the_cursor_is_told_while_the_wheel_has_the_screen() {
    let (mut view, _dir) = selecting(&text(), "log.txt", WIDTH, HEIGHT);
    by_lines(&mut view, 5, 6);
    let info = |view: &mut EventLoop| ok(view, "session.info", json!({}))["location"].clone();
    let before = (status(&mut view), info(&mut view));

    ticks(&mut view, true, 40);

    assert_eq!((status(&mut view), info(&mut view)), before);
    assert!(before.0.contains("6/120"), "{}", before.0);
    let first = view.front_end().style_at(0, 1).unwrap();
    for y in 1..HEIGHT - 1 {
        for x in 0..WIDTH {
            let style = view.front_end().style_at(x, y).unwrap();
            assert_eq!(style, first, "{x} {y}");
        }
    }
}

/// Outside the mode the cursor is the view's own, on the screen.
#[test]
fn outside_the_mode_the_cursor_on_the_screen_is_told() {
    let (mut view, _dir) = selecting(&text(), "log.txt", WIDTH, HEIGHT);
    let from = cell_of(&mut view, "003", 0);
    drag(&mut view, from, (from.0 + 2, from.1 + 1));

    ticks(&mut view, true, 40);

    let line = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    assert!((41..=50).contains(&line), "{line}");
    let told = ok(&mut view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    assert_eq!(told, line);
    assert!(status(&mut view).contains(&format!("{line}/120")));
}

/// A reload ends the selection and not the mode: the wheel goes on from the
/// screen, and a key from the cursor.
#[test]
fn the_wheel_goes_on_from_the_screen_after_a_reload_in_the_mode() {
    let viewers = wheeled(&text(), "log.txt", |view| by_lines(view, 5, 6), (true, 40));
    let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
    for viewer in [&mut view, &mut twin] {
        write_and_reload(viewer, |text| format!("new\n{text}"));
    }
    let rows = document_rows(&mut view);

    ticks(&mut view, true, 1);

    assert_eq!(document_rows(&mut view)[..9], rows[1..]);
    for viewer in [&mut view, &mut twin] {
        key(viewer, "j");
    }
    assert_eq!(state(&mut view), state(&mut twin));
}

/// A prompt that is given up leaves the screen that the wheel went to, and a
/// search is made from the cursor.
#[test]
fn a_prompt_given_up_leaves_the_screen_and_a_search_begins_at_the_cursor() {
    let viewers = wheeled(&text(), "log.txt", |view| by_lines(view, 5, 6), (true, 40));
    let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
    let rows = document_rows(&mut view);
    for chord in [":", "esc"] {
        key(&mut view, chord);
    }
    assert_eq!(document_rows(&mut view), rows);
    for chord in ["/", "0", "enter"] {
        key(&mut view, chord);
        key(&mut twin, chord);
        assert_eq!(state(&mut view), state(&mut twin), "{chord}");
    }
}

/// While it is on the screen the cursor is drawn at its place, and scrolls
/// with the text.
#[test]
fn a_cursor_the_wheel_leaves_on_the_screen_is_drawn_at_its_place() {
    for by_rows in [false, true] {
        let (mut view, _dir) = selecting(&text(), "log.txt", WIDTH, HEIGHT);
        ok(&mut view, "view.cursor", json!({ "line": 5, "col": 3 }));
        let mode = if by_rows { "line" } else { "char" };
        ok(&mut view, "sel.start", json!({ "mode": mode }));
        ok(&mut view, "view.cursor", json!({ "line": 6, "col": 7 }));
        view.draw().unwrap();
        let styles = |view: &EventLoop, rows: std::ops::Range<u16>| -> Vec<_> {
            rows.flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
                .map(|(x, y)| view.front_end().style_at(x, y))
                .collect()
        };
        let before = styles(&view, 3..9);

        ticks(&mut view, true, 2);

        assert_eq!(styles(&view, 1..7), before, "{by_rows}");
    }
}

/// A narrower screen may break a line at the blank the cursor is on, which is
/// then no character of a row. The selection ends where it does without the
/// wheel, also by a key with nowhere to go.
#[test]
fn a_line_broken_at_the_cursor_ends_the_selection_where_it_does_without_the_wheel() {
    let long = "alpha bravo charlie delta echo foxtrot golf hotel india juliett\n\n".to_owned();
    let mark = |view: &mut EventLoop| {
        ok(view, "view.cursor", json!({ "line": 1, "col": 1 }));
        ok(view, "sel.start", json!({ "mode": "char" }));
        ok(view, "view.cursor", json!({ "line": 1, "col": 26 }));
    };
    for width in 20..40 {
        let viewers = wheeled(&(long.clone() + &text()), "notes.md", mark, (true, 40));
        let [(mut view, _dir), (mut twin, _twin_dir)] = viewers;
        for viewer in [&mut view, &mut twin] {
            let size = json!({ "width": width, "height": HEIGHT });
            ok(viewer, "view.resize", size);
            key(viewer, "k");
        }
        assert_eq!(state(&mut view), state(&mut twin), "{width}");
    }
}

/// A terminal that tells nothing of the focus leaves the first click of a
/// double or triple one without an effect. The text stays all the same, and in
/// the cursor mode the keys go on from the word.
#[test]
fn a_double_or_triple_click_after_the_wheel_moves_no_text_where_no_focus_is_told() {
    let mut moved = Vec::new();
    for pointed in [false, true] {
        for (count, marked) in [(2, "alpha"), (3, "line 045 alpha")] {
            let (mut view, _dir) = selecting(&text(), "log.txt", WIDTH, HEIGHT);
            if pointed {
                let from = cell_of(&mut view, "003", 0);
                drag(&mut view, from, (from.0 + 2, from.1 + 1));
            } else {
                by_lines(&mut view, 3, 4);
            }
            ticks(&mut view, true, 40);
            let rows = document_rows(&mut view);
            let at = cell_of(&mut view, "045", 6);
            for _ in 0..count {
                click(&mut view, at.0, at.1);
            }
            if document_rows(&mut view) != rows {
                moved.push((pointed, count));
                continue;
            }
            assert_eq!(selected(&mut view).unwrap(), marked, "{pointed}");
            if pointed {
                // Outside the mode such a click moves no cursor.
                continue;
            }
            key(&mut view, "j");
            let line = ok(&mut view, "view.cursor", json!({}))["line"].clone();
            assert_eq!(line, 46, "{pointed} {count}");
        }
    }
    assert!(moved.is_empty(), "{moved:?}");
}

/// JSON on one line, an array of 80 objects of a member each.
fn json_text() -> String {
    let objects: Vec<_> = (1..=80).map(|n| format!("{{\"k{n}\":{n}}}")).collect();
    format!("[{}]", objects.join(","))
}

/// Paragraphs with a block of code after each, whose line is wider than the
/// screen.
fn code() -> String {
    (1..=30)
        .map(|n| {
            format!(
                "para {n}\n\n```text\nlong {n} {}\n```\n\n",
                "word ".repeat(12)
            )
        })
        .collect()
}

/// `Y` copies the line of the cursor, also as rows of a formatted document.
#[test]
fn the_line_of_the_cursor_is_copied_after_the_wheel() {
    let json = |view: &mut EventLoop| {
        ok(view, "view.format", json!({ "enabled": true }));
        for chord in ["j", "j", "V"] {
            key(view, chord);
        }
    };
    let lines = |view: &mut EventLoop| by_lines(view, 4, 4);
    let mut other = Vec::new();
    for (name, text, select) in [
        ("a.json", json_text(), &json as &dyn Fn(&mut EventLoop)),
        ("log.txt", text(), &lines),
        ("doc.md", code(), &lines),
    ] {
        let copies = wheeled(&text, name, select, (true, 40)).map(|(mut view, _dir)| {
            key(&mut view, "Y");
            copied().last().cloned()
        });
        if copies[0] != copies[1] {
            other.push((name, copies));
        }
    }
    assert!(other.is_empty(), "{other:?}");
}

/// `W` wraps the block that the cursor is in, wherever the wheel went.
#[test]
fn the_block_of_the_cursor_is_wrapped_after_the_wheel() {
    let [(mut view, _dir), (mut twin, _twin_dir)] =
        wheeled(&code(), "doc.md", |view| by_lines(view, 4, 4), (true, 40));
    for _ in 0..2 {
        let answer = ok(&mut view, "view.wrap", json!({}));
        assert_eq!(answer, ok(&mut twin, "view.wrap", json!({})));
        assert_eq!(answer["kind"], "code");
    }
}

/// A step of no records moves nothing, and answers for the cursor.
#[test]
fn a_step_of_no_records_tells_the_row_of_the_cursor_after_the_wheel() {
    let answers = wheeled(&tables(), "doc.md", |view| by_lines(view, 5, 5), (true, 41))
        .map(|(mut view, _dir)| ok(&mut view, "view.record_step", json!({ "count": 0 })));
    assert_eq!(answers[0], answers[1]);
    assert!(answers[1]["row"].is_u64(), "{answers:?}");
}

/// In a list the entry of the cursor is followed.
#[test]
fn the_entry_of_the_cursor_is_followed_after_the_wheel() {
    let select = |view: &mut EventLoop| {
        let lines = json!({ "pattern": "alpha", "mode": "regex" });
        ok(view, "search.filter_lines", lines);
        by_lines(view, 4, 4);
    };
    let places = wheeled(&text(), "log.txt", select, (true, 40)).map(|(mut view, _dir)| {
        ok(&mut view, "view.follow", json!({}));
        ok(&mut view, "session.info", json!({}))["location"]["pos"]["line"].clone()
    });
    assert_eq!(places, [json!(4), json!(4)]);
}

/// With the record view on and the cursor outside a table, the wheel scrolls
/// over the tables: a record is shown for the cursor, which stays.
#[test]
fn the_wheel_shows_no_record_while_it_leaves_a_selection_outside_the_tables() {
    let mut lost = Vec::new();
    for pointed in [false, true] {
        let select = |view: &mut EventLoop| {
            ok(view, "view.cursor", json!({ "line": 5 }));
            ok(view, "view.record", json!({ "enabled": true }));
            ok(view, "view.cursor", json!({ "line": 1 }));
            if pointed {
                let from = cell_of(view, "001", 0);
                drag(view, from, (from.0 + 2, from.1));
            } else {
                key(view, "V");
            }
        };
        let [(mut view, _dir), (mut twin, _twin_dir)] =
            wheeled(&tables(), "doc.md", select, (true, 0));
        let marked = selected(&mut twin);
        assert!(marked.is_some(), "{pointed}");
        for tick in 1..=40 {
            ticks(&mut view, true, 1);
            let top = ok(&mut view, "view.info", json!({}))["top"].clone();
            if selected(&mut view) != marked || top != tick {
                lost.push((pointed, tick, top));
                break;
            }
        }
        for viewer in [&mut view, &mut twin] {
            key(viewer, "j");
        }
        if lost.is_empty() && !pointed {
            assert_eq!(state(&mut view), state(&mut twin));
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}
