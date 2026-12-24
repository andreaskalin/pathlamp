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
