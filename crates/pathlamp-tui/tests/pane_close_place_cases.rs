//! Cases of pane-close-place beyond its acceptance tests
//! (`pane_close_place.rs`): what becomes of the place left for the
//! directory pane or the help when the document, the layout or the
//! session's location changes meanwhile. A viewer is compared with one
//! that looked at neither, or with the jump alone.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod pane_close_common;

use mouse_select_common::*;
use pane_close_common::*;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};

/// The line the session has the cursor on.
fn session_line(view: &mut EventLoop) -> usize {
    let info = ok(view, "session.info", json!({}));
    usize::try_from(info["location"]["pos"]["line"].as_u64().unwrap()).unwrap()
}

/// What the reader sees, the view and the session being on the same line.
fn agreed(view: &mut EventLoop, what: &str) -> Seen {
    let at = seen(view);
    assert_eq!(at.line, session_line(view), "the session's line: {what}");
    at
}

/// Moves the column cursor `count` words on, which places the cursor at
/// no offset, as a goto does.
fn by_words(view: &mut EventLoop, count: usize) {
    let word = json!({ "target": "word", "direction": "next", "count": count });
    ok(view, "view.goto", word);
}

const PANE_AND_HELP: [(&str, Act, Act); 2] = [("pane", dash, dash), ("help", f1, q)];

#[test]
fn the_cursor_mode_ended_by_the_pane_leaves_the_line_its_character_was_on() {
    let text = "first words here\nsecond line words\nthird line words here\n";
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = selecting(text, "doc.md", 60, HEIGHT);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        by_words(&mut view, 8);
        assert_eq!(agreed(&mut view, what).line, 3, "the premise");
        there(&mut view);
        back(&mut view);
        let at = agreed(&mut view, what);
        assert_eq!((at.line, at.col), (3, None), "the mode ended: {what}");
    }
}

#[test]
fn the_text_of_the_cursor_mode_is_on_its_row_after_a_resize_meanwhile() {
    for (what, there, back) in PANE_AND_HELP {
        for width in [22, 44] {
            let place = |view: &mut EventLoop| {
                // The character is the last word of its row, not the first.
                by_words(view, 5);
            };
            let (mut view, _tmp) = prepared(false, Top::Line, true);
            place(&mut view);
            there(&mut view);
            resize(&mut view, width);
            back(&mut view);
            let (mut alone, _tmp) = prepared(false, Top::Line, true);
            place(&mut alone);
            resize(&mut alone, width);
            let (at, wanted) = (agreed(&mut view, what), seen(&mut alone));
            assert_eq!(
                (at.index, at.top, &at.rows),
                (wanted.index, wanted.top, &wanted.rows),
                "{what}, {width} columns"
            );
        }
    }
}

/// Paragraphs, and a table whose second column wraps at 40 columns.
fn table() -> String {
    let words = |n: usize| format!("alpha {n} beta gamma\ndelta epsilon zeta eta theta\n\n");
    let row = "| one | two three four five six seven eight nine |\n\n";
    (1..=12)
        .map(|n| words(n) + "| a | b |\n|---|---|\n" + row)
        .collect()
}

/// A viewer in the cursor mode on the first row of the table row on line
/// `line`, on a word that a narrower table has on a later row.
fn on_a_table(line: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    let at = json!({ "line": line, "col": 30 });
    ok(&mut view, "view.cursor", at);
    (view, tmp)
}

#[test]
fn the_row_of_a_table_is_given_back_after_the_cursor_mode() {
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = on_a_table(55);
        let before = seen(&mut view);
        assert!(before.cursor_row().contains("three four"), "{before:?}");
        there(&mut view);
        back(&mut view);
        let after = agreed(&mut view, what);
        assert_eq!(after.index, before.index, "the cursor: {what}");
        assert_eq!(after.top, before.top, "the top: {what}");
        assert_eq!(after.rows, before.rows, "the screen: {what}");
    }
}

#[test]
fn the_view_and_the_session_agree_on_a_tables_divider_after_the_cursor_mode() {
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": 4 }),
        );
        let before = agreed(&mut view, what);
        assert_eq!(before.line, 5, "on the divider: {before:?}");
        there(&mut view);
        back(&mut view);
        let after = agreed(&mut view, what);
        assert_eq!((after.index, after.top), (before.index, before.top));
    }
}

/// Rewrites the file shown with `change` and reloads it.
fn rewrite(view: &mut EventLoop, path: &str, change: fn(&str) -> String) {
    let old = std::fs::read_to_string(path).unwrap();
    std::fs::write(path, change(&old)).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

/// A viewer that looks at the pane or the help while `change` is made to
/// its file, beside one that does not look; `mode` with the cursor mode
/// on, five words on from the place, and left by command in the other.
fn reloaded_meanwhile(mode: bool, change: fn(&str) -> String) {
    for (what, there, back) in PANE_AND_HELP {
        for md in FIXTURES {
            let what = format!("{what} {} mode {mode}", name(md));
            let after = |look: bool| {
                let (mut view, _tmp) = prepared(md, Top::Middle, mode);
                if mode {
                    by_words(&mut view, 5);
                }
                let path = path_of(&mut view);
                if look {
                    there(&mut view);
                }
                rewrite(&mut view, &path, change);
                if look {
                    back(&mut view);
                } else {
                    ok(&mut view, "view.column", json!({ "enabled": false }));
                }
                agreed(&mut view, &what)
            };
            assert_eq!(after(true), after(false), "{what}");
        }
    }
}

#[test]
fn a_reload_with_lines_added_above_meanwhile_keeps_the_text_on_its_row() {
    reloaded_meanwhile(false, |old| {
        format!("new\n\nnew {}\n\n{old}", "x ".repeat(40))
    });
}

#[test]
fn a_reload_of_the_same_text_meanwhile_keeps_the_place() {
    // A file saved without a change, also after a save that had one.
    let fewer = |old: &str| old.replace("A3w21 A3w22 A3w23 ", "");
    for mode in [false, true] {
        reloaded_meanwhile(mode, str::to_owned);
    }
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = prepared(false, Top::Middle, false);
        let path = path_of(&mut view);
        rewrite(&mut view, &path, fewer);
        let before = agreed(&mut view, what);
        there(&mut view);
        rewrite(&mut view, &path, str::to_owned);
        back(&mut view);
        assert_eq!(agreed(&mut view, what), before, "{what}");
    }
}

#[test]
fn a_reload_that_leaves_fewer_lines_than_the_place_had_keeps_the_text() {
    let tail = |old: &str| old[old.find("Lw01").unwrap()..].replace("plain", "p");
    reloaded_meanwhile(false, tail);
    reloaded_meanwhile(false, tail_only);
}

/// The long line `L` alone.
fn tail_only(old: &str) -> String {
    let from = &old[old.find("Lw01").unwrap()..];
    from[..=from.find('\n').unwrap()].to_owned()
}

#[test]
fn a_reload_that_moves_the_character_of_the_cursor_mode_to_another_row_goes_with_it() {
    reloaded_meanwhile(true, |old| {
        old.replace("Lw05 Lw06 Lw07 Lw08 Lw09 Lw10 Lw11 ", "")
    });
    reloaded_meanwhile(true, |old| format!("new\n\n{old}"));
}

#[test]
fn a_reload_during_the_second_look_after_the_cursor_mode_keeps_the_text_on_its_row() {
    for (what, there, back) in PANE_AND_HELP {
        let after = |look: bool| {
            let (mut view, _tmp) = prepared(false, Top::Line, true);
            by_words(&mut view, 5);
            let path = path_of(&mut view);
            if look {
                there(&mut view);
                back(&mut view);
                there(&mut view);
            } else {
                ok(&mut view, "view.column", json!({ "enabled": false }));
            }
            rewrite(&mut view, &path, |old| format!("new\n\n{old}"));
            if look {
                back(&mut view);
            }
            agreed(&mut view, what)
        };
        assert_eq!(after(true), after(false), "{what}");
    }
}

#[test]
fn a_reload_meanwhile_on_a_tables_divider_agrees_with_the_session() {
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        let down = json!({ "unit": "line", "count": 4 });
        ok(&mut view, "view.scroll", down);
        let before = agreed(&mut view, what);
        let path = path_of(&mut view);
        there(&mut view);
        rewrite(&mut view, &path, |old| format!("{old}\nmore\n"));
        back(&mut view);
        let after = agreed(&mut view, what);
        assert_eq!((after.index, after.top), (before.index, before.top));
    }
}

/// Several commands in one request: the view catches up once, after all
/// of them.
fn at_once(view: &mut EventLoop, commands: &[(&str, Value)]) {
    let request: Vec<Value> = (0..)
        .zip(commands)
        .map(|(id, (method, params)): (i32, _)| {
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answer = answer.try_recv().unwrap();
    assert!(!answer.contains("\"error\""), "{answer}");
}

/// The way back by command.
fn the_way_back(what: &str) -> (&'static str, Value) {
    match what {
        "pane" => ("pane.close", json!({ "name": "dir" })),
        _ => ("nav.back", json!({})),
    }
}

/// `line` of the file at the top of the screen, on its first row: what a
/// jump to it shows.
fn assert_jumped(at: &Seen, line: usize, what: &str) {
    assert_eq!((at.line, at.screen_row()), (line, 0), "{what}: {at:?}");
}

#[test]
fn a_jump_made_with_the_way_back_wins_also_one_to_the_line_left() {
    for (what, there, _) in PANE_AND_HELP {
        for line in [line_of_l(false), 2] {
            let (mut view, _tmp) = prepared(false, Top::Middle, false);
            let path = path_of(&mut view);
            there(&mut view);
            let jump = ("nav.goto", json!({ "path": path, "line": line }));
            at_once(&mut view, &[the_way_back(what), jump]);
            let at = agreed(&mut view, what);
            assert_jumped(&at, line, what);
            assert!(at.cursor_row().contains("w01"), "{what}: {at:?}");
        }
    }
}

#[test]
fn a_jump_to_the_line_left_wins_when_the_session_had_no_view_of_the_place() {
    // The place is where a jump put it, so its location says no view.
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    let path = path_of(&mut view);
    let goto = |line| ("nav.goto", json!({ "path": path, "line": line }));
    at_once(&mut view, &[goto(line_of_l(false))]);
    let jumped = agreed(&mut view, "the jump");
    f1(&mut view);
    q(&mut view);
    assert_eq!(agreed(&mut view, "back"), jumped);
    f1(&mut view);
    let back = the_way_back("help");
    at_once(&mut view, &[back, goto(line_of_l(false))]);
    assert_jumped(&agreed(&mut view, "jump"), line_of_l(false), "jump");
}

/// As in two requests: the view goes back to the place left, and the
/// session holds the line the script told it then.
#[test]
fn a_location_a_script_gives_with_the_way_back_is_taken_as_in_a_request_after_it() {
    for (what, there, _) in PANE_AND_HELP {
        let left = |together: bool| {
            let (mut view, _tmp) = prepared(false, Top::Middle, false);
            there(&mut view);
            let told = ("nav.update", json!({ "line": 2, "top_line": 2 }));
            let commands = [the_way_back(what), told];
            if together {
                at_once(&mut view, &commands);
            } else {
                for (method, params) in &commands {
                    ok(&mut view, method, params.clone());
                }
            }
            (seen(&mut view), session_line(&mut view))
        };
        assert_eq!(left(true), left(false), "{what}");
    }
}

#[test]
fn a_motion_made_with_closing_the_pane_wins() {
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    dash(&mut view);
    let goto = ("view.goto", json!({ "target": "line", "value": 20 }));
    at_once(&mut view, &[the_way_back("pane"), goto]);
    assert_eq!(agreed(&mut view, "motion").line, 20);
}

#[test]
fn a_jump_out_of_the_pane_or_the_help_ends_the_place() {
    for (what, there, _) in PANE_AND_HELP {
        let (mut view, _tmp) = prepared(false, Top::Line, false);
        let path = path_of(&mut view);
        let left = agreed(&mut view, what);
        there(&mut view);
        ok(&mut view, "nav.goto", json!({ "path": path, "line": 20 }));
        assert_jumped(&agreed(&mut view, what), 20, what);
        // Back over the listing or the help to the line left: a step in
        // the history like any other. Beside the listing the screen is
        // narrower than the one left; over the help it is that one.
        ok(&mut view, "nav.back", json!({}));
        ok(&mut view, "nav.back", json!({}));
        let at = agreed(&mut view, what);
        assert_eq!(at.line, line_of_l(false), "{what}");
        if what == "help" {
            assert_eq!(at, left, "{what}");
        }
        // And aside again from there: that place.
        ok(&mut view, "nav.forward", json!({}));
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(agreed(&mut view, what), at, "{what}");
    }
}

#[test]
fn searches_and_jumps_within_the_help_leave_the_place() {
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    let before = agreed(&mut view, "before");
    f1(&mut view);
    key(&mut view, "/");
    key(&mut view, "c");
    key(&mut view, "o");
    key(&mut view, "enter");
    key(&mut view, "n");
    ok(&mut view, "help.open", json!({}));
    let mut steps = 0;
    while in_help(&mut view) {
        steps += 1;
        assert!(steps < 5, "q leaves the help");
        q(&mut view);
    }
    assert_eq!(agreed(&mut view, "back"), before);
}

#[test]
fn the_help_opened_from_the_pane_comes_back_to_the_place() {
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    let before = agreed(&mut view, "before");
    dash(&mut view);
    key(&mut view, "j");
    f1(&mut view);
    assert!(in_help(&mut view));
    q(&mut view);
    ok(&mut view, "pane.close", json!({ "name": "dir" }));
    assert_eq!(agreed(&mut view, "back"), before);
}

#[test]
fn back_and_forward_through_the_listing_and_the_help_keep_the_place() {
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    dash(&mut view);
    // The pane stays open, narrow: the place in that layout.
    ok(&mut view, "pane.focus", json!({ "name": "document" }));
    let before = agreed(&mut view, "in the narrow area");
    assert!(before.cursor_row().contains("Lw19"), "{before:?}");
    // Back into the listing, and forward out of it.
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(focus(&mut view), "dir");
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(agreed(&mut view, "forward"), before);
    f1(&mut view);
    q(&mut view);
    ok(&mut view, "nav.forward", json!({}));
    assert!(in_help(&mut view));
    q(&mut view);
    assert_eq!(agreed(&mut view, "out of the help again"), before);
}

#[test]
fn a_file_closed_and_changed_while_the_help_is_shown_is_shown_at_the_line_left() {
    let (mut view, _tmp) = prepared(false, Top::Middle, false);
    let path = path_of(&mut view);
    f1(&mut view);
    ok(&mut view, "doc.close", json!({ "path": path }));
    std::fs::write(&path, "one\ntwo\nthree\nfour\nfive\n").unwrap();
    q(&mut view);
    let at = agreed(&mut view, "another text");
    assert_eq!((at.line, at.cursor_row()), (4, "four"));
}

#[test]
fn the_record_view_is_shown_again_after_the_pane() {
    let (mut view, _tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 55 }),
    );
    ok(&mut view, "view.record", json!({ "enabled": true }));
    let before = agreed(&mut view, "before");
    dash(&mut view);
    dash(&mut view);
    assert_eq!(agreed(&mut view, "back"), before);
}

#[test]
fn a_jump_and_back_in_a_directory_the_document_area_shows_ends_the_cursor_mode() {
    // No pane: a listing in the area is a document like any other.
    let (mut view, _tmp) = prepared(false, Top::Line, false);
    let path = path_of(&mut view);
    ok(&mut view, "dir.up", json!({}));
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "view.cursor", json!({ "line": 3, "col": 2 }));
    let away = ("nav.goto", json!({ "path": path, "line": 20 }));
    at_once(&mut view, &[away, ("nav.back", json!({}))]);
    let at = agreed(&mut view, "back");
    assert_eq!((at.line, at.col), (3, None));
}

#[test]
fn a_selection_started_while_the_pane_has_the_focus_ends_on_the_way_back() {
    for reload in [false, true] {
        let (mut view, _tmp) = prepared(false, Top::Middle, false);
        let before = agreed(&mut view, "before");
        let path = path_of(&mut view);
        dash(&mut view);
        ok(&mut view, "sel.start", json!({}));
        if reload {
            rewrite(&mut view, &path, |old| format!("{old}more\n"));
        }
        dash(&mut view);
        assert_eq!(selected(&mut view), None, "reload {reload}");
        let after = agreed(&mut view, "back");
        assert_eq!(after, before, "no cursor mode, reload {reload}");
    }
}

#[test]
fn a_code_block_that_wraps_again_after_the_help_has_the_cursor_on_its_text() {
    let text = format!("```rust\n// {}```\n\nplain\n", long("C"));
    let (mut view, _tmp) = selecting(&text, "doc.md", WIDTH, HEIGHT);
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 2 }),
    );
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    ok(&mut view, "view.column", json!({ "enabled": true }));
    by_words(&mut view, 20);
    assert!(!agreed(&mut view, "before").rows[2].contains("Cw"), "cut");
    // The mode of a block lasts while the document is shown.
    f1(&mut view);
    q(&mut view);
    let after = agreed(&mut view, "back");
    assert!(after.cursor_row().contains("Cw20"), "{after:?}");
}

#[test]
fn a_full_history_drops_its_oldest_entries_and_keeps_the_place() {
    // The help, the pane, the help from the pane, and a folder entered
    // there in two ways.
    for way in 0..5 {
        let (mut view, tmp) = prepared(false, Top::Middle, false);
        std::fs::create_dir(tmp.path().join("folder")).unwrap();
        let path = path_of(&mut view);
        let jumps: Vec<(&str, Value)> = (0..1010)
            .map(|n| ("nav.goto", json!({ "path": path, "line": 5 + n % 30 })))
            .collect();
        at_once(&mut view, &jumps);
        let line = json!({ "target": "line", "value": 4 });
        ok(&mut view, "view.goto", line);
        let down = json!({ "unit": "line", "count": 3 });
        ok(&mut view, "view.scroll", down);
        let before = agreed(&mut view, "before");
        assert!(before.cursor_row().starts_with("Lw19"), "{before:?}");
        match way {
            0 => {
                f1(&mut view);
                q(&mut view);
            }
            1 => {
                dash(&mut view);
                dash(&mut view);
            }
            2 => {
                dash(&mut view);
                f1(&mut view);
                q(&mut view);
                ok(&mut view, "pane.close", json!({ "name": "dir" }));
            }
            _ => {
                dash(&mut view);
                ok(&mut view, "view.goto", json!({ "target": "top" }));
                let enter = ("dir.enter", json!({}));
                if way == 3 {
                    at_once(&mut view, &[enter]);
                } else {
                    // The view sees none of the steps between.
                    let up = ("dir.up", json!({}));
                    at_once(&mut view, &[enter.clone(), up, enter]);
                }
                assert!(path_of(&mut view).ends_with("folder"));
                dash(&mut view);
            }
        }
        assert_eq!(agreed(&mut view, "back"), before, "way {way}");
    }
}
