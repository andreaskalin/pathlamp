//! What Back already does with the place left, kept while the rest of it
//! is made right: directories, the help, the directory pane, a table
//! scrolled sideways and the record view.

mod back_keeps_place_common;

use back_keeps_place_common::*;
use serde_json::json;

/// A table wider than the screen, with rows that wrap.
fn table() -> String {
    let mut text = String::from("| a | b | c |\n|---|---|---|\n");
    for n in 1..=20 {
        text.push_str(&format!(
            "| {} | {} | {n:02}w900 {n:02}w901 {n:02}w902 |\n",
            words(n, 2),
            words(n, 7)
        ));
    }
    text
}

/// A directory document is cut again each time it is shown, so no row of
/// it is cut at the top.
#[test]
fn a_directory_stepped_by_entry() {
    for (down, up) in LIST_WALKS {
        for way in WAYS {
            let mut viewer = Viewer::of(Kind::Directory, &MIXED, WIDTH, HEIGHT);
            let (left, back) =
                there_and_back(&mut viewer, way, |viewer| viewer.walk(down, up), |_| {});
            assert_eq!(back, left, "{way:?}, walk {down} {up}");
        }
    }
}

#[test]
fn enter_on_an_entry_of_a_directory_and_back_returns_to_it() {
    for down in [4, 7, 8] {
        let mut viewer = Viewer::of(Kind::Directory, &MIXED, WIDTH, HEIGHT);
        viewer.walk(down, 0);
        let left = viewer.shot();
        viewer.keys("enter");
        assert_eq!(viewer.kind(), "text", "walk {down}: {:#?}", viewer.shot());
        viewer.keys("H");
        assert_eq!(viewer.shot(), left, "walk {down}");
    }
}

/// `help.open` and the directory pane keep the place today.
#[test]
fn help_and_the_directory_pane_leave_the_screen_as_it_was() {
    for (open, close) in [("f1", "f1"), ("f1", "q")] {
        for walk in WALKS {
            let mut viewer = Viewer::of(Kind::Text, &MIXED, WIDTH, HEIGHT);
            viewer.go(walk);
            let left = viewer.shot();
            viewer.keys(open);
            viewer.keys(close);
            assert_eq!(viewer.shot(), left, "help, {close}, {walk:?}");
        }
    }
    for walk in WALKS {
        let mut viewer = Viewer::of(Kind::Text, &MIXED, 60, HEIGHT);
        viewer.go(walk);
        let left = viewer.shot();
        viewer.ok("pane.toggle", json!({"name": "dir"}));
        viewer.ok("pane.toggle", json!({"name": "dir"}));
        assert_eq!(viewer.shot(), left, "directory pane, {walk:?}");
    }
}

#[test]
fn a_table_scrolled_sideways() {
    for (down, up) in [(17, 0), (17, 3), (17, 6)] {
        for way in WAYS {
            let mut viewer = Viewer::files(&[("doc.md", table())], 30, HEIGHT);
            let (left, back) = there_and_back(
                &mut viewer,
                way,
                |viewer| {
                    viewer.walk(down, up);
                    viewer.ok("view.hscroll", json!({"count": 7}));
                },
                |_| {},
            );
            assert_eq!(left.hscroll, 7, "{left:#?}");
            assert_eq!(back, left, "{way:?}, walk {down} {up}");
        }
    }
}

/// The record view is not of the history: what is asked is that a jump
/// back to an entry of the same file, with the view on, lands on the
/// line of that entry and shows it.
#[test]
fn a_jump_in_the_record_view() {
    let csv: String = (0..30)
        .map(|n| format!("{n:02}w000,{n:02}w001,{n:02}w002,{n:02}w003\n"))
        .collect();
    let mut viewer = Viewer::files(&[("doc.csv", format!("a,b,c,d\n{csv}"))], 30, HEIGHT);
    viewer.ok("view.goto", json!({"target": "line", "value": 20}));
    viewer.ok("view.record", json!({"enabled": true}));
    viewer.step(2);
    let left = viewer.shot();
    let (entry, _) = viewer.session_place();
    let path = viewer.doc.to_str().unwrap().to_owned();
    viewer.ok("nav.goto", json!({ "path": path, "line": 2 }));
    viewer.ok("nav.jump", json!({ "index": entry }));
    let back = viewer.shot();
    assert_eq!(back.line, left.line, "{left:#?} {back:#?}");
    assert!(
        (0..6).contains(&back.cursor_row),
        "the cursor is off the screen: {back:#?}"
    );
}
