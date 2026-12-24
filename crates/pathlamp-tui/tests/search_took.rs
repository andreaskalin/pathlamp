//! What a search takes beside the place it began at, the record view and
//! the focus of the directory pane, around what is typed: reopening the
//! prompt, two commands in one turn, a reload and a pane command.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const TABLE: &str = "\
# Title

| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc |
|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc |

after the table
";

fn table() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(TABLE, "a.md", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    (view, dir)
}

fn record() -> (EventLoop, TempDir) {
    let (mut view, dir) = table();
    ok(&mut view, "view.record", json!({ "enabled": true }));
    (view, dir)
}

/// The rows of the document and the cursor.
fn shown(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    json!([rows, ok(view, "view.cursor", json!({}))])
}

fn open(view: &mut EventLoop, direction: &str) {
    ok(
        view,
        "prompt.open",
        json!({ "kind": "search", "direction": direction }),
    );
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// The directory pane with the focus over the help.
fn pane() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting("zz one\n", "a.txt", 100, 14);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    ok(&mut view, "dir.open", json!({ "path": root }));
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    ok(&mut view, "nav.goto", json!({ "path": root.join("a.txt") }));
    ok(&mut view, "help.open", json!({}));
    ok(&mut view, "pane.focus", json!({ "name": "dir" }));
    (view, dir)
}

fn focus(view: &mut EventLoop) -> Value {
    ok(view, "pane.list", json!({}))["focus"].clone()
}

#[test]
fn a_prompt_opened_again_the_other_way_gives_back_what_the_first_took() {
    for (first, again) in [("forward", "backward"), ("backward", "forward")] {
        let (mut view, _dir) = record();
        let before = shown(&mut view);
        open(&mut view, first);
        type_in(&mut view, "after");
        open(&mut view, again);
        type_in(&mut view, "row");
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), before, "{first}, {again}");

        let (mut view, _dir) = pane();
        open(&mut view, first);
        type_in(&mut view, "line");
        open(&mut view, again);
        key(&mut view, "esc");
        assert_eq!(focus(&mut view), "dir", "{first}, {again}");
    }
}

#[test]
fn a_search_started_and_aborted_in_one_turn_leaves_both() {
    let search = |view: &mut EventLoop| {
        let session = view.session_mut();
        session
            .dispatch("search.start", json!({ "pattern": "after" }))
            .unwrap();
        session.dispatch("search.abort", json!({})).unwrap();
        ok(view, "session.info", json!({}));
    };
    let (mut view, _dir) = record();
    let before = shown(&mut view);
    search(&mut view);
    assert_eq!(shown(&mut view), before);

    let (mut view, _dir) = pane();
    search(&mut view);
    assert_eq!(focus(&mut view), "dir");
}

/// A reload closes the record view with no search too.
#[test]
fn after_a_reload_while_typing_the_record_view_stays_closed() {
    for text in [TABLE.to_owned(), TABLE.replace("# Title", "# Other")] {
        let reload = |view: &mut EventLoop, dir: &TempDir| {
            std::fs::write(dir.path().join("a.md"), &text).unwrap();
            ok(view, "doc.reload", json!({}));
        };
        let (mut alone, dir) = record();
        reload(&mut alone, &dir);
        let (mut view, dir) = record();
        key(&mut view, "/");
        type_in(&mut view, "b2");
        reload(&mut view, &dir);
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), shown(&mut alone));
    }
}

#[test]
fn the_record_view_given_back_turns_off_to_the_table_as_it_was() {
    let (mut view, _dir) = table();
    let before = shown(&mut view);
    ok(&mut view, "view.record", json!({ "enabled": true }));
    key(&mut view, "/");
    type_in(&mut view, "after");
    key(&mut view, "esc");
    ok(&mut view, "view.record", json!({ "enabled": false }));
    assert_eq!(shown(&mut view), before);
}

#[test]
fn a_pane_command_while_typing_has_the_last_word_on_the_focus() {
    let toggle = |name: &str| ("pane.toggle", json!({ "name": name }));
    for (commands, wanted) in [
        (vec![toggle("dir")], "document"),
        (vec![toggle("toc")], "toc"),
        (vec![toggle("toc"), toggle("toc")], "document"),
    ] {
        let (mut view, _dir) = pane();
        key(&mut view, "?");
        for (method, params) in &commands {
            ok(&mut view, method, params.clone());
        }
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(focus(&mut view), wanted, "{commands:?}");
    }
}

/// The session's cursor is in its line where `n` left it, and `n` goes on
/// from there.
#[test]
fn escape_after_n_leaves_the_cursor_on_the_match() {
    let text = "one\na zz\nb zz\nc zz\n";
    for typed in ["", "one", "nothing"] {
        let (mut view, _dir) = selecting(text, "a.txt", 40, 12);
        key(&mut view, "/");
        type_in(&mut view, "zz");
        key(&mut view, "enter");
        key(&mut view, "n");
        let at =
            |view: &mut EventLoop| ok(view, "session.info", json!({}))["location"]["pos"].clone();
        let before = at(&mut view);
        assert_eq!((&before["line"], &before["col"]), (&json!(3), &json!(3)));
        key(&mut view, "/");
        type_in(&mut view, typed);
        key(&mut view, "esc");
        assert_eq!(at(&mut view), before, "/{typed}");
        key(&mut view, "n");
        assert_eq!(at(&mut view)["line"], 4, "/{typed}");
    }
}

#[test]
fn the_focus_over_an_empty_results_list_is_given_back() {
    let (mut view, dir) = pane();
    let path = std::fs::canonicalize(dir.path()).unwrap().join("a.txt");
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "path": path, "pattern": "nothing" }),
    );
    ok(&mut view, "pane.focus", json!({ "name": "dir" }));
    key(&mut view, "?");
    type_in(&mut view, "zz");
    key(&mut view, "esc");
    assert_eq!(focus(&mut view), "dir");
}

/// Making the help again takes the focus from the pane, as it does with no
/// search before: it is given back once.
#[test]
fn the_focus_is_given_back_once() {
    let (mut view, _dir) = pane();
    key(&mut view, "?");
    key(&mut view, "esc");
    assert_eq!(focus(&mut view), "dir");
    ok(&mut view, "help.open", json!({}));
    assert_eq!(focus(&mut view), "document");
}

/// The place the history keeps is the one it would keep with no prompt:
/// the row of a match far down one long line.
#[test]
fn going_back_after_escape_shows_the_match_in_a_long_line() {
    let text = format!("{}zz {}\n", "word ".repeat(400), "word ".repeat(400));
    let went_back = |given_up: bool| {
        let (mut view, dir) = selecting(&text, "a.txt", 40, 12);
        let other = std::fs::canonicalize(dir.path()).unwrap().join("b.txt");
        std::fs::write(&other, "other\n").unwrap();
        key(&mut view, "/");
        type_in(&mut view, "zz");
        key(&mut view, "enter");
        if given_up {
            key(&mut view, "/");
            type_in(&mut view, "nothing");
            key(&mut view, "esc");
        }
        ok(&mut view, "nav.goto", json!({ "path": other }));
        ok(&mut view, "nav.back", json!({}));
        shown(&mut view)
    };
    assert_eq!(went_back(true), went_back(false));
}

/// A motion in the record view given back is the reader's: a new layout
/// keeps the place it went to.
#[test]
fn a_motion_in_the_record_view_given_back_holds_over_a_new_size() {
    let resized = |given_up: bool| {
        let (mut view, _dir) = record();
        ok(&mut view, "view.column", json!({ "enabled": true }));
        if given_up {
            key(&mut view, "/");
            type_in(&mut view, "after");
            key(&mut view, "esc");
        }
        key(&mut view, "j");
        ok(
            &mut view,
            "view.resize",
            json!({ "width": 36, "height": 12 }),
        );
        ok(&mut view, "view.cursor", json!({}))
    };
    assert_eq!(resized(true), resized(false));
}

/// `j` keeps the column in the record, so the character the cursor is on is
/// not the one it was put on: a new size keeps the one it is on.
#[test]
fn a_new_size_while_typing_keeps_the_character_in_the_record_view() {
    let wide = TABLE.replace("| b1-bbbbbbbbbbb |", "| b |");
    let resized = |given_up: bool| {
        let (mut view, _dir) = selecting(&wide, "a.md", 40, 12);
        ok(&mut view, "view.cursor", json!({ "line": 5 }));
        ok(&mut view, "view.record", json!({ "enabled": true }));
        ok(&mut view, "view.column", json!({ "enabled": true }));
        for motion in ["l", "l", "j"] {
            key(&mut view, motion);
        }
        if given_up {
            key(&mut view, "/");
        }
        ok(
            &mut view,
            "view.resize",
            json!({ "width": 36, "height": 12 }),
        );
        if given_up {
            key(&mut view, "esc");
        }
        (shown(&mut view), session_at(&mut view))
    };
    assert_eq!(resized(true), resized(false));
}

/// A match in text that is not drawn (a link's target): the column cursor
/// is on a character beside it, where the next search begins.
#[test]
fn escape_after_a_match_in_a_links_target_gives_the_same_screen() {
    let text = format!(
        "{}\nzz text [a](a.txt#L4) end\n{}",
        "one\n\n".repeat(20),
        "\ntwo\n".repeat(20)
    );
    let (mut view, _dir) = selecting(&text, "a.md", 40, 12);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    // From below, so the match is on the first row of the screen.
    ok(&mut view, "view.goto", json!({ "target": "bottom" }));
    key(&mut view, "?");
    type_in(&mut view, "L4");
    key(&mut view, "enter");
    let at = |view: &mut EventLoop| {
        let session = ok(view, "session.info", json!({}))["location"]["pos"].clone();
        json!([shown(view), session])
    };
    let before = at(&mut view);
    key(&mut view, "?");
    for typed in ["o", "n", "Q"] {
        type_in(&mut view, typed);
    }
    key(&mut view, "esc");
    assert_eq!(at(&mut view), before);
}

fn session_at(view: &mut EventLoop) -> Value {
    let pos = &ok(view, "session.info", json!({}))["location"]["pos"];
    json!([pos["line"], pos["col"]])
}

/// The session after `a.txt` was reloaded as `new`, and after a further `n`,
/// from the third `zz` of the file, with or without a prompt given up.
fn after_reload(new: &str, column: bool, given_up: bool) -> [Value; 2] {
    let old = "one\ntwo zz\nthree zz four zz\nfive zz\n";
    let (mut view, dir) = selecting(old, "a.txt", 40, 12);
    key(&mut view, "/");
    type_in(&mut view, "zz");
    key(&mut view, "enter");
    if column {
        key(&mut view, "v");
    }
    key(&mut view, "n");
    key(&mut view, "n");
    assert_eq!(session_at(&mut view), json!([3, 15]), "the premise");
    if given_up {
        key(&mut view, "/");
        type_in(&mut view, "w");
    }
    std::fs::write(dir.path().join("a.txt"), new).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    if given_up {
        key(&mut view, "esc");
    }
    let at = session_at(&mut view);
    key(&mut view, "n");
    [at, session_at(&mut view)]
}

#[test]
fn escape_after_a_reload_has_the_session_where_it_is_without_a_prompt() {
    for new in [
        "one\ntwo zz\nzz zz zz zz zz zz zz\nfive zz\n",
        "one\ntwo zz\nthree zz four zz\nfive zz\n",
        "new\none\ntwo zz\nthree zz four zz\nother zz\n",
        "one\ntwo zz\nx\nfive zz\n",
        "one\n",
    ] {
        for column in [false, true] {
            assert_eq!(
                after_reload(new, column, true),
                after_reload(new, column, false),
                "{new:?}, column {column}"
            );
        }
    }
}

/// The search of the open prompt is in another document than the one shown:
/// the new one begins at the place shown.
#[test]
fn a_prompt_opened_the_other_way_in_another_document_begins_at_the_place_shown() {
    let lines = |name: &str| -> String { (1..=60).map(|n| format!("{name} {n}\n")).collect() };
    let (mut view, dir) = selecting(&lines("a"), "a.txt", 40, 12);
    let other = std::fs::canonicalize(dir.path()).unwrap().join("b.txt");
    std::fs::write(&other, lines("b")).unwrap();
    open(&mut view, "forward");
    type_in(&mut view, "a");
    ok(&mut view, "doc.open", json!({ "path": other }));
    let session = view.session_mut();
    for (method, params) in [
        ("view.scroll", json!({ "unit": "line", "count": 8 })),
        (
            "prompt.open",
            json!({ "kind": "search", "direction": "backward" }),
        ),
    ] {
        session.dispatch(method, params).unwrap();
    }
    ok(&mut view, "session.info", json!({}));
    type_in(&mut view, "nothing");
    assert_eq!(session_at(&mut view), json!([9, 1]));
}

#[test]
fn a_command_that_says_where_the_focus_is_wins_over_what_was_taken() {
    let document = ("pane.focus", json!({ "name": "document" }));
    let close = ("pane.close", json!({ "name": "dir" }));
    let open = ("pane.open", json!({ "name": "dir", "focus": false }));
    for commands in [vec![document], vec![close, open]] {
        for prompt in [true, false] {
            let (mut view, _dir) = pane();
            if prompt {
                key(&mut view, "?");
            } else {
                ok(&mut view, "search.start", json!({ "pattern": "line" }));
            }
            for (method, params) in &commands {
                ok(&mut view, method, params.clone());
            }
            let end = if prompt {
                "prompt.abort"
            } else {
                "search.abort"
            };
            ok(&mut view, end, json!({}));
            assert_eq!(focus(&mut view), "document", "{commands:?} {prompt}");
        }
    }
}

/// Opening another pane without the focus says nothing of it.
#[test]
fn a_pane_opened_without_the_focus_leaves_it_to_be_given_back() {
    let (mut view, _dir) = pane();
    key(&mut view, "?");
    ok(
        &mut view,
        "pane.open",
        json!({ "name": "toc", "focus": false }),
    );
    key(&mut view, "esc");
    assert_eq!(focus(&mut view), "dir");
}

#[test]
fn view_record_during_a_search_wins_over_what_was_taken() {
    for (on_before, pattern, enabled, wanted) in [
        (true, "nothing", vec![false], false),
        (true, "row2", vec![true, false], false),
        (true, "row2", vec![true], true),
        (true, "row2", vec![false, true], true),
        (false, "row2", vec![true], true),
        (false, "row2", vec![true, false], false),
    ] {
        let (mut alone, _dir) = table();
        ok(&mut alone, "view.record", json!({ "enabled": wanted }));
        let (mut view, _dir) = if on_before { record() } else { table() };
        ok(&mut view, "search.start", json!({ "pattern": pattern }));
        for enabled in &enabled {
            ok(&mut view, "view.record", json!({ "enabled": enabled }));
        }
        ok(&mut view, "search.abort", json!({}));
        assert_eq!(
            shown(&mut view),
            shown(&mut alone),
            "{on_before} {pattern} {enabled:?}"
        );
    }
}
