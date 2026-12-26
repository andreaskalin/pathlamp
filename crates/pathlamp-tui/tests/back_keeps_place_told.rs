//! What the session is told of the rows of a place, where the screen is not
//! what the location alone would show: each case is a place left and gone
//! back to, as in `back_keeps_place.rs`.

mod back_keeps_place_common;

use back_keeps_place_common::*;
use serde_json::{Value, json};

/// Goes to another file and back, and expects the screen left.
#[track_caller]
fn assert_back(viewer: &mut Viewer, what: &str) {
    let left = viewer.shot();
    viewer.goto_other();
    viewer.ok("nav.back", json!({}));
    assert_eq!(viewer.shot(), left, "{what}");
}

fn location(viewer: &mut Viewer) -> Value {
    viewer.ok("session.info", json!({}))["location"].clone()
}

/// Headings, each with a line under it.
fn headings() -> Viewer {
    let text: String = (1..=9)
        .map(|n| format!("## {n:02}h\n\n{}\n\n", words(n, 4)))
        .collect();
    Viewer::files(&[("doc.md", text)], WIDTH, HEIGHT)
}

/// A step to the last heading puts it at the top, past the last full
/// screen.
#[test]
fn a_top_past_the_last_full_screen() {
    let to_the_last = json!({"target": "heading", "direction": "next", "count": 8});
    let mut viewer = headings();
    viewer.ok("view.goto", to_the_last.clone());
    let left = viewer.shot();
    assert_eq!(left.rows.last().unwrap(), "", "the premise: {left:#?}");
    assert_back(&mut viewer, "Back from a file");
    viewer.keys("f1 f1");
    assert_eq!(viewer.shot(), left, "from the help");

    // A higher screen is filled, as after a resize.
    viewer.goto_other();
    viewer.resize(WIDTH, HEIGHT + 6);
    viewer.ok("nav.back", json!({}));
    let back = viewer.shot();
    assert_eq!(back.line, left.line);
    assert_ne!(back.rows.last().unwrap(), "", "{back:#?}");
}

/// In the cursor mode a match on the screen leaves the screen where it is.
#[test]
fn a_match_gone_to_in_the_cursor_mode() {
    let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
    viewer.walk(12, 0);
    viewer.ok("view.column", json!({"enabled": true}));
    viewer.ok("search.start", json!({"pattern": "w002"}));
    viewer.ok("search.accept", json!({}));
    let left = viewer.shot();
    assert!(left.cursor_row > 0 && left.offset.is_some(), "{left:#?}");
    viewer.goto_other();
    viewer.ok("nav.back", json!({}));
    viewer.ok("view.column", json!({"enabled": true}));
    assert_eq!(viewer.shot(), left);
}

/// A listing made anew keeps the entry on its row.
#[test]
fn a_listing_filtered_and_left_at_once() {
    let mut viewer = Viewer::of(Kind::Directory, &MIXED, WIDTH, HEIGHT);
    viewer.walk(5, 0);
    viewer.ok("dir.filter", json!({"text": "w"}));
    assert!(viewer.shot().cursor_row > 0);
    assert_back(&mut viewer, "after a filter");
}

/// Rows moved within a line are told, and the session's cursor in the line,
/// where the next search goes on from, is left alone.
#[test]
fn a_move_within_a_line_leaves_the_sessions_column() {
    let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
    let path = viewer.doc.to_str().unwrap().to_owned();
    viewer.ok("nav.goto", json!({"path": path, "line": 4, "col": 9}));
    viewer.step(1);
    let told = location(&mut viewer);
    assert_eq!(
        (&told["pos"]["line"], &told["pos"]["col"]),
        (&json!(4), &json!(9))
    );
    assert_eq!(viewer.shot().line, 4);
    assert_back(&mut viewer, "on a later row than the column's");
}

/// A place told by a script with rows its lines do not have is shown with
/// the cursor on its line, on the screen.
#[test]
fn rows_that_do_not_hold_are_hints_only() {
    let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
    let told = json!({"line": 6, "top_line": 4, "top_row": 90, "cursor_row": 70});
    viewer.ok("nav.update", told);
    viewer.goto_other();
    viewer.ok("nav.back", json!({}));
    let shot = viewer.shot();
    assert_eq!(shot.line, 6);
    assert!((0..7).contains(&shot.cursor_row), "{shot:#?}");
}

/// A file closed meanwhile is opened again, and the rows of a large one are
/// there only once a job has made them: the place is shown then.
#[test]
fn large_json_closed_meanwhile() {
    let line = |at: usize| {
        let values: Vec<String> = (0..30)
            .map(|n| format!("{{\"id\":{},\"zz\":[1,2]}}", at * 30 + n))
            .collect();
        values.join(",")
    };
    let lines: Vec<String> = (0..3000).map(line).collect();
    let text = format!("[{}]\n", lines.join(",\n"));
    let mut viewer = Viewer::files(&[("doc.json", text)], 40, HEIGHT);
    let formatted = |viewer: &mut Viewer| {
        let begun = std::time::Instant::now();
        while viewer.ok("view.info", json!({}))["format"]["formatted"] != true {
            assert!(begun.elapsed().as_secs() < 60, "the plan is made");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    formatted(&mut viewer);
    viewer.walk(3000, 1);
    let left = viewer.shot();
    let path = viewer.doc.to_str().unwrap().to_owned();
    viewer.goto_other();
    viewer.ok("doc.close", json!({ "path": path }));
    viewer.ok("nav.back", json!({}));
    formatted(&mut viewer);
    assert_eq!(viewer.shot(), left);
}

/// One line of JSON, whose rows differ in number and place with the width:
/// every third value wraps on a narrow screen only.
fn wrapping_json() -> Viewer {
    let entries: Vec<String> = (0..60)
        .map(|n| format!("{{\"id\":{n},\"t\":\"{}\"}}", words(n, n % 3 * 3)))
        .collect();
    let text = format!("[{}]\n", entries.join(","));
    Viewer::files(&[("doc.json", text)], 30, HEIGHT)
}

/// The text of the cursor's row.
fn cursor_text(viewer: &mut Viewer) -> String {
    let shot = viewer.shot();
    let row = usize::try_from(shot.cursor_row).unwrap();
    shot.rows[row].trim().to_owned()
}

/// Leaves for another file, does `between`, comes back.
fn back_after(viewer: &mut Viewer, between: impl Fn(&mut Viewer)) {
    viewer.goto_other();
    between(viewer);
    viewer.ok("nav.back", json!({}));
}

#[test]
fn a_row_of_one_line_json_is_found_by_its_text_in_another_layout() {
    type Go = fn(&mut Viewer);
    let to_a_match: Go = |viewer| {
        viewer.ok("search.start", json!({"pattern": "id"}));
        viewer.ok("search.accept", json!({}));
        for _ in 0..40 {
            viewer.keys("n");
        }
    };
    let below_a_match: Go = |viewer| {
        viewer.ok("search.start", json!({"pattern": "\"id\":40"}));
        viewer.ok("search.accept", json!({}));
        viewer.keys("k");
    };
    let without_a_match: Go = |viewer| viewer.step(191);
    let wider: Go = |viewer| viewer.resize(60, HEIGHT);
    let pane: Go = |viewer| {
        viewer.ok("pane.toggle", json!({"name": "toc"}));
    };
    for (what, go) in [
        ("at a match", to_a_match),
        ("off a match", below_a_match),
        ("no match", without_a_match),
    ] {
        for (how, between) in [("wider", wider), ("a pane", pane)] {
            let mut viewer = wrapping_json();
            if how == "a pane" {
                viewer.resize(60, HEIGHT);
            }
            go(&mut viewer);
            let left = cursor_text(&mut viewer);
            back_after(&mut viewer, between);
            let back = cursor_text(&mut viewer);
            let same = back.contains(&left) || (how == "a pane" && back.contains(&left[..8]));
            assert!(same, "{what}, {how}: {left:?} and {back:?}");
        }
    }
}

/// The file as written, and formatted when it is opened again.
#[test]
fn a_match_left_in_the_text_as_written_is_found_in_the_formatted() {
    let mut viewer = wrapping_json();
    viewer.ok(
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
    viewer.ok("search.start", json!({"pattern": "\"id\":40"}));
    viewer.ok("search.accept", json!({}));
    back_after(&mut viewer, |viewer| {
        viewer.ok(
            "config.set",
            json!({"name": "format.auto", "value": "always"}),
        );
    });
    assert!(cursor_text(&mut viewer).contains("\"id\": 40"));
}

/// The text of a later row of a wrapped line, the cursor mode off.
#[test]
fn a_later_row_of_a_wrapped_line_is_found_by_its_text_on_a_wider_screen() {
    let mut viewer = Viewer::of(Kind::Text, &[2, 60, 3], WIDTH, HEIGHT);
    viewer.step(14);
    let left = cursor_text(&mut viewer);
    back_after(&mut viewer, |viewer| viewer.resize(45, HEIGHT));
    let back = cursor_text(&mut viewer);
    assert!(back.contains(&left[..6]), "{left:?} and {back:?}");
}

/// Places told by a script, with no rows, or with those of an uncut top.
#[test]
fn a_top_row_of_0_is_the_same_as_none() {
    for text in ["one\n\nthree\nfour\n", "one\n  two\nthree\nfour\n"] {
        for col in [1, 3] {
            if text.starts_with("one\n\n") && col > 1 {
                continue;
            }
            let shown = |top_row: Option<usize>| {
                let mut viewer = Viewer::files(&[("doc.txt", text.to_owned())], WIDTH, HEIGHT);
                let mut told = json!({"line": 2, "col": col, "top_line": 1});
                if let Some(top_row) = top_row {
                    told["top_row"] = json!(top_row);
                }
                viewer.ok("nav.update", told);
                back_after(&mut viewer, |_| {});
                let back = viewer.shot();
                viewer.ok("view.column", json!({"enabled": true}));
                (back, viewer.shot())
            };
            let (back, in_the_mode) = shown(Some(0));
            assert_eq!(back.line, 2, "{text:?}");
            assert_eq!((back, in_the_mode), shown(None), "{text:?}, column {col}");
        }
    }
}

/// What a script told is not mixed with rows of where the view stands.
#[test]
fn a_move_by_rows_leaves_the_place_a_script_told() {
    let mut viewer = Viewer::of(Kind::Text, &[12; 50], WIDTH, HEIGHT);
    viewer.ok("nav.update", json!({"line": 40, "top_line": 38}));
    let told = location(&mut viewer);
    viewer.keys("j");
    assert_eq!(viewer.shot().line, 1, "the premise: within the line");
    assert_eq!(location(&mut viewer), told);
}

/// A match late in the cursor's row, which was left and come back to: the
/// row begins before it, and on a narrower screen that is another row.
#[test]
fn a_match_in_the_cursors_row_is_the_text_left() {
    let mut viewer = Viewer::of(Kind::Text, &[2, 60, 3], 45, HEIGHT);
    viewer.ok("search.start", json!({"pattern": "02w023"}));
    viewer.ok("search.accept", json!({}));
    viewer.keys("j");
    let mut steps = 0;
    while !cursor_text(&mut viewer).contains("02w023") && steps < 9 {
        viewer.keys("k");
        steps += 1;
    }
    let left = cursor_text(&mut viewer);
    assert!(left.find("02w023") > Some(20), "the premise: {left:?}");
    back_after(&mut viewer, |viewer| viewer.resize(WIDTH, HEIGHT));
    let back = cursor_text(&mut viewer);
    assert!(back.contains("02w023"), "{left:?} and {back:?}");
}

/// Where the cursor mode begins when it is turned on.
fn column_of_the_mode(viewer: &mut Viewer) -> Value {
    viewer.ok("view.column", json!({"enabled": true}))["col"].clone()
}

/// The character left is that of a place come back to, once: not of the
/// place a search began at, nor of a mode turned off since.
#[test]
fn the_mode_begins_on_the_character_left_after_back_only() {
    let mut viewer = Viewer::of(Kind::Text, &[2, 2, 2, 2], 40, HEIGHT);
    viewer.walk(1, 0);
    viewer.column(5);
    viewer.ok("search.start", json!({"pattern": "04w"}));
    viewer.ok("view.column", json!({"enabled": false}));
    viewer.ok("search.abort", json!({}));
    assert_eq!(column_of_the_mode(&mut viewer), 1, "after a search aborted");

    viewer.keys("l l");
    back_after(&mut viewer, |_| {});
    assert_eq!(column_of_the_mode(&mut viewer), 3, "after Back");
    viewer.ok("view.column", json!({"enabled": false}));
    assert_eq!(column_of_the_mode(&mut viewer), 1, "turned off since");
}

/// Has a search begin on a character of the cursor mode, and cancels it with
/// the mode turned off meanwhile; without `search`, only turns the mode off.
fn end_the_mode(viewer: &mut Viewer, search: bool) {
    viewer.column(5);
    if search {
        viewer.ok("search.start", json!({"pattern": "04w"}));
    }
    viewer.ok("view.column", json!({"enabled": false}));
    if search {
        viewer.ok("search.abort", json!({}));
    }
}

/// The cursor mode was turned off, so the place left has no character: the
/// mode begins at the start of the line, as it did before the reader left.
#[test]
fn after_back_the_mode_does_not_begin_where_a_cancelled_search_did() {
    for search in [false, true] {
        let mut viewer = Viewer::of(Kind::Text, &[2, 2, 2, 2], 40, HEIGHT);
        viewer.walk(1, 0);
        end_the_mode(&mut viewer, search);
        assert_back(&mut viewer, "the screen");
        assert_eq!(column_of_the_mode(&mut viewer), 1, "searched: {search}");
    }
}

/// The session is told the cursor's row, which the character no longer says,
/// and keeps the character the search began at.
#[test]
fn a_search_cancelled_after_the_mode_leaves_the_location_the_mode_left() {
    let left = |search| {
        let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
        viewer.go(WALKS[0]);
        end_the_mode(&mut viewer, search);
        let told = location(&mut viewer);
        (told["pos"].clone(), told["view"].clone(), viewer.shot())
    };
    let plain = left(false);
    assert_eq!(plain.0["col"], 6, "the premise: {plain:#?}");
    assert_eq!(plain.1["cursor_row"], 4, "the premise: {plain:#?}");
    assert_eq!(left(true), plain);
}
