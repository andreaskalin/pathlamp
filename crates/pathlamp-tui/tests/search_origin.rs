//! The place a search began at (release 2, search-place-mode-off): when the
//! view goes back to it, and when it does not, over jumps, other documents,
//! panes and reloads. With the cursor mode on and off the rule is the same.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::report;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Lines 1 to 60, every third of them long enough for several rows.
fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {n}\n"),
        })
        .collect()
}

/// A viewer on `a.txt`, with `b.txt` beside it, scrolled `rows` rows down.
fn viewer(column: bool, rows: i64) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&lines(), "a.txt", 40, 12);
    if column {
        ok(&mut view, "view.column", json!({ "enabled": true }));
    }
    scroll(&mut view, rows);
    (view, dir)
}

fn scroll(view: &mut EventLoop, rows: i64) {
    let params = json!({ "unit": "line", "count": rows });
    ok(view, "view.scroll", params);
}

fn path(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

/// The top, the cursor's row, the sideways scroll and the cursor.
fn shown(view: &mut EventLoop) -> Value {
    let info = info(view);
    json!([info["top"], info["cursor"], info["hscroll"], report(view)])
}

#[track_caller]
fn assert_agree(view: &mut EventLoop, context: &str) {
    let session = ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    assert_eq!(report(view)["line"], session, "{context}");
}

/// Another document shown while the line is typed ends the place; the view
/// is then where the session is, not on some row of the screen.
#[test]
fn a_search_back_after_another_document_was_shown_is_where_the_session_is() {
    for column in [true, false] {
        let (mut view, _dir) = viewer(column, 0);
        let here = path(&mut view);
        let other = here.replace("a.txt", "b.txt");
        std::fs::write(&other, "other\n").unwrap();
        key(&mut view, "/");
        ok(&mut view, "doc.open", json!({ "path": other }));
        key(&mut view, "q");
        assert_eq!(path(&mut view), here, "the premise: typing goes back");
        // Going to the other document has ended the cursor mode.
        ok(&mut view, "view.column", json!({ "enabled": column }));
        ok(&mut view, "view.goto", json!({ "target": "bottom" }));
        key(&mut view, "q");
        assert_eq!(report(&mut view)["line"], 1, "column {column}");
        assert_agree(&mut view, &format!("column {column}"));
    }
}

/// A jump within the document while the line is typed does not end the
/// search: Escape goes back to where it began, as `search.abort` does.
#[test]
fn escape_after_a_jump_within_the_document_shows_the_screen_the_search_began_on() {
    for rows in [5, 31, 59] {
        let (mut view, _dir) = viewer(false, rows);
        let before = shown(&mut view);
        let path = path(&mut view);
        key(&mut view, "/");
        key(&mut view, "4");
        let far = json!({ "path": path, "line": 55 });
        ok(&mut view, "nav.goto", far);
        assert_eq!(report(&mut view)["line"], 55, "the jump is shown");
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), before, "{rows} rows down");
        assert_agree(&mut view, &format!("{rows} rows down"));
    }
}

/// A search with no match has put the view where it began once. Focus that
/// moves to a pane and back shows the document again, with no search made:
/// the reader who has read on stays there.
#[test]
fn a_pane_opened_and_closed_after_reading_on_does_not_go_back() {
    for prompt in [false, true] {
        let (mut view, _dir) = viewer(false, 5);
        if prompt {
            key(&mut view, "/");
            key(&mut view, "q");
        } else {
            ok(&mut view, "search.start", json!({ "pattern": "qqq" }));
        }
        scroll(&mut view, 40);
        let read_on = report(&mut view)["line"].clone();
        for _ in 0..2 {
            ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
        }
        assert_eq!(report(&mut view)["line"], read_on, "prompt {prompt}");
        assert_agree(&mut view, &format!("prompt {prompt}"));
    }
}

/// In the directory pane too: opened on a listing where a search with no
/// match is in progress, it shows the entry the session is on.
#[test]
fn a_listing_given_to_the_pane_shows_the_entry_the_session_is_on() {
    let (mut view, dir) = viewer(false, 0);
    for n in 10..40 {
        std::fs::write(dir.path().join(format!("f{n}")), "").unwrap();
    }
    ok(&mut view, "doc.open", json!({ "path": dir.path() }));
    scroll(&mut view, 4);
    ok(&mut view, "search.start", json!({ "pattern": "qqq" }));
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    assert_eq!(report(&mut view)["line"], 5);
    assert_agree(&mut view, "in the pane");
}

/// A place is not taken for where the search began because the text has
/// changed: the session's is another line.
#[test]
fn a_reload_after_reading_on_does_not_make_the_place_the_origin() {
    for column in [true, false] {
        let (mut view, _dir) = viewer(column, 0);
        let here = path(&mut view);
        let other = here.replace("a.txt", "b.txt");
        std::fs::write(&other, "other\n").unwrap();
        key(&mut view, "/");
        ok(&mut view, "doc.open", json!({ "path": other }));
        key(&mut view, "q");
        scroll(&mut view, 40);
        std::fs::write(&here, format!("new\n{}", lines())).unwrap();
        ok(&mut view, "doc.reload", json!({ "path": here }));
        key(&mut view, "esc");
        assert_eq!(report(&mut view)["line"], 2, "column {column}");
        assert_agree(&mut view, &format!("column {column}"));
    }
}

/// `a.txt` with a listing `sub` of 26 entries beside it, the cursor on the
/// last of them; and the path of `a.txt`.
fn on_the_last_entry() -> (EventLoop, TempDir, String) {
    let (mut view, dir) = viewer(false, 0);
    let file = path(&mut view);
    let sub = file.replace("a.txt", "sub");
    std::fs::create_dir(&sub).unwrap();
    for n in 10..36 {
        std::fs::write(format!("{sub}/f{n}"), "").unwrap();
    }
    ok(&mut view, "doc.open", json!({ "path": sub }));
    ok(&mut view, "view.goto", json!({ "target": "bottom" }));
    (view, dir, file)
}

fn resize(view: &mut EventLoop, width: u16, height: u16) {
    let params = json!({ "width": width, "height": height });
    ok(view, "view.resize", params);
}

/// Opens a search, types and presses Escape: the screen stays as it was,
/// and the session is then on the line the reader is on.
#[track_caller]
fn assert_a_search_moves_nothing(view: &mut EventLoop, context: &str) {
    let before = shown(view);
    for open in ["forward", "back"] {
        for typed in ["", "q", "3"] {
            // By command: a pane has other prompts on the keys.
            let params = json!({ "kind": "search", "direction": open });
            ok(view, "prompt.open", params);
            assert_eq!(shown(view), before, "{context}: {open}");
            assert_agree(view, context);
            for key_typed in typed.chars() {
                key(view, &key_typed.to_string());
            }
            key(view, "esc");
            assert_eq!(shown(view), before, "{context}: {open}{typed} Escape");
            assert_agree(view, context);
        }
    }
}

/// The way back to a place of a higher screen brings the cursor onto the
/// lower one, off the line the session has. The place shown is the reader's.
#[test]
fn a_search_begins_at_the_line_shown_not_at_another_the_session_has() {
    let (mut view, _dir, file) = on_the_last_entry();
    ok(&mut view, "doc.open", json!({ "path": file }));
    resize(&mut view, 40, 8);
    ok(&mut view, "nav.back", json!({}));
    assert_ne!(report(&mut view)["line"], 26, "the premise: brought in");
    assert_a_search_moves_nothing(&mut view, "after Back on a lower screen");
}

/// The title of the pane takes a row of the listing.
#[test]
fn a_search_in_a_listing_given_to_the_pane_begins_at_the_entry_shown() {
    let (mut view, _dir, _) = on_the_last_entry();
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    assert_a_search_moves_nothing(&mut view, "in the pane");
}

#[test]
fn a_search_from_the_line_shown_goes_to_the_match_after_it() {
    let (mut view, _dir, file) = on_the_last_entry();
    ok(&mut view, "doc.open", json!({ "path": file }));
    resize(&mut view, 40, 8);
    ok(&mut view, "nav.back", json!({}));
    let from = report(&mut view)["line"].as_u64().unwrap();
    key(&mut view, "/");
    key(&mut view, "f");
    key(&mut view, "enter");
    assert_eq!(report(&mut view)["line"], from, "the entry it begins on");
}

/// A screen made higher shows more above the end, also when the search began
/// on the last full screen of the lower one.
#[test]
fn going_back_on_a_higher_screen_leaves_no_rows_blank_under_the_end() {
    for column in [false, true] {
        for typed in ["", "s", "qqq"] {
            let begin = || {
                let (mut view, dir) = viewer(column, 0);
                ok(&mut view, "view.goto", json!({ "target": "bottom" }));
                (view, dir)
            };
            let (mut alone, _alone) = begin();
            resize(&mut alone, 40, 18);
            let wanted = shown(&mut alone);
            let (mut view, _dir) = begin();
            key(&mut view, "/");
            for ch in typed.chars() {
                key(&mut view, &ch.to_string());
            }
            resize(&mut view, 40, 18);
            key(&mut view, "esc");
            let context = format!("column {column}, /{typed}");
            assert_eq!(shown(&mut view), wanted, "Escape: {context}");

            let (mut view, _dir) = begin();
            key(&mut view, "/");
            resize(&mut view, 40, 18);
            key(&mut view, "q");
            assert_eq!(shown(&mut view), wanted, "no match: {context}");
        }
    }
}

/// The last row shows two joined lines. `view.goto` goes to the second of
/// them, a scroll to the row, which is the first: a place kept from before
/// the reader scrolled away and back is not the one shown now.
#[test]
fn a_search_keeps_the_line_of_a_row_scrolled_away_from_and_back_to() {
    let text: String = (1..=30)
        .map(|n| format!("### Part {n}\n\nshort {n}\nlazy line\n\n"))
        .collect();
    let (mut view, _dir) = selecting(&text, "a.md", 40, 12);
    ok(&mut view, "view.goto", json!({ "target": "bottom" }));
    let last = report(&mut view)["line"].clone();
    key(&mut view, "?");
    key(&mut view, "esc");
    scroll(&mut view, -14);
    scroll(&mut view, 26);
    assert_ne!(report(&mut view)["line"], last, "the premise: the first");
    assert_a_search_moves_nothing(&mut view, "scrolled away and back");
}
