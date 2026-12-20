//! The place a search began at (search-return-place, release 2), where
//! the acceptance tests do not look: several new layouts while one
//! search is typed, other documents than plain lines, a reload that
//! changes the line itself, and what ends the place.
//!
//! The reference is a viewer with the same changes and no prompt: the
//! place held over new layouts (`relayout_keeps_place.rs`).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_common::{dispatch, file, top};
use mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

/// What the reader sees and holds: the cursor, the cell it is drawn in,
/// the top and the rows of the document.
type Seen = (Value, Option<Cell>, Value, Vec<String>);

fn seen(view: &mut EventLoop) -> Seen {
    let cursor = report(view);
    let cell = highlight(view, WIDTH, HEIGHT).first().copied();
    let top = ok(view, "view.info", json!({}))["top"].clone();
    let rows = ok(view, "view.render", json!({}))["lines"].clone();
    let mut rows: Vec<String> = serde_json::from_value(rows).unwrap();
    rows.pop();
    (cursor, cell, top, rows)
}

/// Lines 1 to 60, every third of them long enough for several rows.
fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {n}\n"),
        })
        .collect()
}

/// Headings, paragraphs of joined lines, a list, a table and code.
fn markdown() -> String {
    (1..=12)
        .map(|n| {
            format!(
                "## Part {n}\n\nalpha {n} beta gamma\ndelta epsilon zeta eta theta\niota kappa\n\n\
                 - item {n} with **bold** words that go on for a while\n\n\
                 | a {n} | b |\n|---|---|\n| one {n} | two three four five six seven eight nine |\n\n\
                 ```rust\nfn f{n}() {{ let long = \"some text that is wide enough to wrap\"; }}\n```\n\n"
            )
        })
        .collect()
}

fn option(view: &mut EventLoop, name: &str, value: Value) {
    ok(view, "config.set", json!({ "name": name, "value": value }));
}

fn path_of(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

fn rewrite(view: &mut EventLoop, change: impl Fn(&str) -> String) {
    let path = path_of(view);
    let text = change(&std::fs::read_to_string(&path).unwrap());
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

/// The changes the sweep makes, by a letter.
fn change(view: &mut EventLoop, what: char) {
    match what {
        'n' => option(view, "view.line_numbers", json!(true)),
        'N' => option(view, "view.line_numbers", json!(false)),
        'j' => option(view, "view.join_lines", json!(false)),
        'J' => option(view, "view.join_lines", json!(true)),
        'w' => option(view, "view.wrap", json!(false)),
        'W' => option(view, "view.wrap", json!(true)),
        's' => drop(ok(
            view,
            "view.resize",
            json!({ "width": 25, "height": HEIGHT }),
        )),
        'S' => drop(ok(
            view,
            "view.resize",
            json!({ "width": WIDTH, "height": HEIGHT }),
        )),
        'h' => drop(ok(
            view,
            "view.resize",
            json!({ "width": WIDTH, "height": 7 }),
        )),
        'r' => rewrite(view, |text| {
            format!("new words {}\n\n{text}", "above ".repeat(20))
        }),
        _ => unreachable!("{what}"),
    }
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// The places the sweeps begin a search at, a row on from them, and the
/// changes they make while it is typed.
fn fixtures() -> [(&'static str, String, Vec<Pos>); 2] {
    [
        ("a.txt", lines(), vec![(3, 60), (30, 100), (60, 110)]),
        (
            "a.md",
            markdown(),
            vec![(4, 9), (9, 3), (11, 20), (14, 30), (140, 6)],
        ),
    ]
}

const CHANGES: [&str; 10] = [
    "n", "r", "nN", "nsNS", "jw", "jJwW", "nrN", "rsS", "srnS", "rr",
];

/// Runs `before` on a viewer of the fixture, then the changes, then
/// `after`; what is seen then.
fn swept(
    (name, text, (line, col)): (&str, &str, Pos),
    before: impl Fn(&mut EventLoop),
    changes: &str,
    after: impl Fn(&mut EventLoop),
) -> Seen {
    let (mut view, _dir) = selecting(text, name, WIDTH, HEIGHT);
    place(&mut view, line, col);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 1 }),
    );
    before(&mut view);
    for what in changes.chars() {
        change(&mut view, what);
    }
    after(&mut view);
    let mut seen = seen(&mut view);
    // The breadcrumbs name the temporary directory.
    seen.3.remove(0);
    seen
}

/// Every fixture, place and change for which `check` says two different
/// things.
fn sweep(check: impl Fn((&str, &str, Pos), &str) -> (Seen, Seen)) {
    for (name, text, places) in &fixtures() {
        for &at in places {
            for changes in CHANGES {
                let (now, wanted) = check((name, text, at), changes);
                assert_eq!(now, wanted, "{name} {at:?} {changes:?}");
            }
        }
    }
}

#[test]
fn escape_after_any_new_layouts_is_where_they_alone_leave_the_reader() {
    sweep(|at, changes| {
        let typed = if changes.len() % 2 == 0 { "a" } else { "qqq" };
        let prompt = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, typed);
        };
        let now = swept(at, prompt, changes, |view| key(view, "esc"));
        (now, swept(at, |_| (), changes, |_| ()))
    });
}

/// The last character is a key, which also clears the message of a
/// reload on the row above the prompt.
#[test]
fn a_character_typed_after_any_new_layouts_goes_on_as_if_they_were_made_first() {
    sweep(|at, changes| {
        let (first, last) = if at.0 == "a.md" {
            ("Part 1", "1")
        } else {
            ("short 4", "9")
        };
        let typed = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, first);
        };
        let now = swept(at, typed, changes, |view| key(view, last));
        let whole = |view: &mut EventLoop| {
            key(view, "/");
            type_in(view, &format!("{first}{last}"));
        };
        (now, swept(at, |_| (), changes, whole))
    });
}

/// The commands in one request, which the view catches up with once.
fn batch(view: &mut EventLoop, commands: &[(&str, Value)]) {
    let request: Vec<Value> = (0..)
        .zip(commands)
        .map(|(id, (method, params))| {
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answered: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
    for response in answered.as_array().unwrap() {
        assert!(response.get("error").is_none(), "{commands:?}: {answered}");
    }
}

#[test]
fn a_reload_and_the_end_of_the_search_in_one_request_do_what_they_do_in_two() {
    let insert = |text: &str| ("prompt.edit", json!({ "action": "insert", "text": text }));
    for (name, text, places) in &fixtures() {
        for &at in places {
            for last in [insert("9"), ("prompt.abort", json!({}))] {
                let typed = |view: &mut EventLoop| {
                    key(view, "/");
                    type_in(view, if at.0 % 2 == 0 { "short 4" } else { "Part " });
                };
                let end = |together: bool| {
                    let last = last.clone();
                    move |view: &mut EventLoop| {
                        let path = path_of(view);
                        let text = std::fs::read_to_string(&path).unwrap();
                        std::fs::write(&path, format!("{}\n{text}", "above ".repeat(20))).unwrap();
                        let reload = ("doc.reload", json!({ "path": path }));
                        if together {
                            batch(view, &[reload, last.clone()]);
                        } else {
                            batch(view, &[reload]);
                            batch(view, std::slice::from_ref(&last));
                        }
                    }
                };
                let wanted = swept((name, text, at), typed, "", end(false));
                let now = swept((name, text, at), typed, "", end(true));
                assert_eq!(now, wanted, "{name} {at:?} {last:?}");
            }
        }
    }
}

/// A viewer of [`lines`] on a later row of line 30, its search prompt
/// open with a far match typed.
fn searching(typed: &str) -> (EventLoop, tempfile::TempDir) {
    let (mut view, dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut view, 30, 100);
    key(&mut view, "/");
    type_in(&mut view, typed);
    (view, dir)
}

/// The cursor mode turned on by a command while the search is typed.
#[test]
fn escape_leaves_a_column_cursor_on_that_was_turned_on_while_typing() {
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    column_off(&mut view);
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    key(&mut view, "/");
    type_in(&mut view, "short 4");
    column_on(&mut view);
    change(&mut view, 'n');
    key(&mut view, "esc");
    let cursor = report(&mut view);
    assert_eq!(cursor["line"], 5, "{cursor}");
    assert!(cursor.get("col").is_some(), "{cursor}");
}

#[test]
fn with_the_cursor_mode_off_a_search_and_a_new_layout_do_not_turn_it_on() {
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    column_off(&mut view);
    ok(&mut view, "view.cursor", json!({ "line": 30 }));
    key(&mut view, "/");
    type_in(&mut view, "short 4");
    change(&mut view, 'n');
    key(&mut view, "0");
    let cursor = report(&mut view);
    assert_eq!((&cursor["line"], cursor.get("col")), (&json!(40), None));
    key(&mut view, "esc");
    let cursor = report(&mut view);
    assert_eq!((&cursor["line"], cursor.get("col")), (&json!(30), None));
}

#[test]
fn escape_on_a_lower_screen_shows_the_text_the_search_began_at() {
    let (mut view, _dir) = searching("qqq");
    let before = report(&mut view);
    change(&mut view, 'h');
    key(&mut view, "esc");
    assert_eq!(report(&mut view), before);
    assert!(seen(&mut view).1.is_some(), "on the screen");
}

#[test]
fn enter_after_a_new_layout_goes_to_the_match_and_back_to_the_start() {
    for changes in ["n", "s", "r"] {
        let after = |typed_first: bool| {
            let (mut view, dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
            place(&mut view, 30, 100);
            let typed = |view: &mut EventLoop| {
                key(view, "/");
                type_in(view, "short 49");
            };
            if typed_first {
                typed(&mut view);
            }
            changes.chars().for_each(|what| change(&mut view, what));
            if !typed_first {
                typed(&mut view);
            }
            key(&mut view, "enter");
            let at = seen(&mut view);
            ok(&mut view, "nav.back", json!({}));
            let back = ok(&mut view, "session.info", json!({}))["location"]["pos"].clone();
            drop(dir);
            (at.0, at.1, back)
        };
        assert_eq!(after(true), after(false), "{changes}");
    }
}

/// The line the search began at is changed, or gone: the place is the
/// one a reload alone finds.
#[test]
fn escape_after_a_reload_that_takes_the_line_away_is_where_the_reload_alone_goes() {
    let long = |n: usize| format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5));
    let edits: [(String, &str); 3] = [
        (long(30), ""),
        (long(30), "long 30 alpha\n"),
        (format!("short 29\n{}short 31\n", long(30)), "other\n"),
    ];
    for (from, to) in edits {
        let edit = |view: &mut EventLoop| rewrite(view, |text| text.replace(&from, to));
        let (mut alone, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
        place(&mut alone, 30, 100);
        edit(&mut alone);
        for typed in ["", "short 4", "qqq"] {
            let (mut view, _dir) = searching(typed);
            edit(&mut view);
            key(&mut view, "esc");
            let (now, wanted) = (seen(&mut view), seen(&mut alone));
            assert_eq!(now.0, wanted.0, "/{typed} {to:?}");
            assert_eq!((now.1, now.2), (wanted.1, wanted.2), "/{typed} {to:?}");
        }
    }
}

/// With the keys in a pane, a search by command is in the document.
#[test]
fn escape_with_a_pane_in_focus_goes_back_too() {
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    ok(&mut view, "pane.toggle", json!({ "name": "history" }));
    ok(&mut view, "pane.focus", json!({ "name": "history" }));
    place(&mut view, 30, 100);
    let before = report(&mut view);
    ok(&mut view, "prompt.open", json!({ "kind": "search" }));
    type_in(&mut view, "short 4");
    change(&mut view, 'n');
    ok(&mut view, "prompt.abort", json!({}));
    let after = report(&mut view);
    assert_eq!(
        (&after["line"], &after["col"]),
        (&before["line"], &before["col"])
    );
}

/// Another document opened while the prompt is open ends the place:
/// Escape stays in it, and a pane that closes there moves nothing.
#[test]
fn a_jump_to_another_document_while_typing_ends_the_place() {
    let (mut view, dir) = searching("short 4");
    let other = dir.path().join("other.txt");
    std::fs::write(&other, lines()).unwrap();
    ok(
        &mut view,
        "doc.open",
        json!({ "path": other.to_str().unwrap() }),
    );
    key(&mut view, "esc");
    place(&mut view, 7, 3);
    let before = seen(&mut view);
    change(&mut view, 'n');
    change(&mut view, 'N');
    assert_eq!(seen(&mut view), before);
    key(&mut view, "/");
    type_in(&mut view, "short 4");
    key(&mut view, "esc");
    assert_eq!(seen(&mut view), before);
}

/// The place stays held after Escape, so that a layout changed before or
/// during the search and back after it ends on the same screen; also in
/// the rows of formatted JSON.
#[test]
fn a_layout_changed_back_after_escape_is_the_screen_from_before() {
    let items: Vec<String> = (1..=40)
        .map(|n| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6)))
        .collect();
    let json = format!("[{}]\n", items.join(","));
    for (name, text, at) in [("a.txt", lines(), (30, 100)), ("a.json", json, (1, 1000))] {
        for (before, during, after) in [("n", "", "N"), ("", "n", "N"), ("n", "s", "SN")] {
            let (mut view, _dir) = selecting(&text, name, WIDTH, HEIGHT);
            if name == "a.json" {
                ok(&mut view, "view.format", json!({ "enabled": true }));
            }
            place(&mut view, at.0, at.1);
            let began = seen(&mut view);
            before.chars().for_each(|what| change(&mut view, what));
            key(&mut view, "/");
            type_in(&mut view, "4");
            during.chars().for_each(|what| change(&mut view, what));
            key(&mut view, "esc");
            after.chars().for_each(|what| change(&mut view, what));
            assert_eq!(seen(&mut view), began, "{name} {before} {during} {after}");
        }
    }
}

/// The screen begins in the middle of a wrapped line.
#[test]
fn escape_without_a_new_layout_is_the_same_screen_to_the_row() {
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut view, 30, 100);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 8 }),
    );
    let began = seen(&mut view);
    assert!(began.3[1].starts_with("a gamma"), "{began:?}");
    for typed in ["short 4", "qqq"] {
        key(&mut view, "/");
        type_in(&mut view, typed);
        key(&mut view, "esc");
        assert_eq!(seen(&mut view), began, "/{typed}");
    }
}

/// The line itself is changed by a reload, then a character is typed.
#[test]
fn escape_after_a_changed_line_and_a_typed_character_is_where_the_reload_goes() {
    let shorter = |view: &mut EventLoop| rewrite(view, |text| text.replace("gamma", "gam"));
    let (mut alone, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut alone, 30, 101);
    shorter(&mut alone);
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut view, 30, 101);
    key(&mut view, "/");
    key(&mut view, "4");
    shorter(&mut view);
    key(&mut view, "9");
    key(&mut view, "esc");
    let (now, wanted) = (seen(&mut view), seen(&mut alone));
    assert_eq!((now.0, now.1, now.2), (wanted.0, wanted.1, wanted.2));
}

/// The directory pane lays its listing out at every character typed, in
/// the same rows: the screen goes on from the match before, as it does in
/// the document.
#[test]
fn typing_in_the_directory_pane_goes_on_from_the_screen_shown() {
    let (_tmp, path) = file("a.txt", &lines());
    for n in 10..60 {
        std::fs::write(path.with_file_name(format!("file-{n}.txt")), "x\n").unwrap();
    }
    let mut view = selecting_path(&path, 60, 14);
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    column_on(&mut view);
    let began = top(&mut view);
    ok(&mut view, "prompt.open", json!({ "kind": "search" }));
    key(&mut view, "3");
    key(&mut view, "5");
    let shown = top(&mut view);
    assert!(shown > began, "the match scrolls");
    key(&mut view, "backspace");
    let three = top(&mut view);
    assert!(three > began, "not back on the screen it began on: {three}");
    key(&mut view, "esc");
    assert_eq!(top(&mut view), began);
}

/// The line of the cursor the view draws, and the one the session has.
fn view_and_session(view: &mut EventLoop) -> (Value, Value) {
    let shown = report(view)["line"].clone();
    let info = ok(view, "session.info", json!({}));
    (shown, info["location"]["pos"]["line"].clone())
}

/// The prompt left open, its search over or of another document: a
/// search a script starts and gives up leaves the reader where it began.
#[test]
fn a_search_by_command_under_an_open_prompt_has_no_origin_of_the_prompt() {
    let (mut view, dir) = searching("short 49");
    let other = dir.path().join("b.txt");
    let text: String = (1..=80).map(|n| format!("other {n} words\n")).collect();
    std::fs::write(&other, text).unwrap();
    ok(
        &mut view,
        "doc.open",
        json!({ "path": other.to_str().unwrap() }),
    );
    place(&mut view, 70, 5);
    ok(&mut view, "search.start", json!({ "pattern": "other 75" }));
    ok(&mut view, "search.abort", json!({}));
    assert_eq!(view_and_session(&mut view), (json!(70), json!(70)));
}

#[test]
fn a_search_ended_by_command_under_its_prompt_gives_its_place_to_no_other() {
    let (mut view, _dir) = searching("short 49");
    ok(&mut view, "search.abort", json!({}));
    place(&mut view, 11, 2);
    change(&mut view, 'n');
    ok(&mut view, "search.start", json!({ "pattern": "zz" }));
    ok(&mut view, "search.abort", json!({}));
    assert_eq!(view_and_session(&mut view), (json!(11), json!(11)));
}

/// The prompt begins a search at the place shown, also when a script has
/// left one in progress that began elsewhere.
#[test]
fn a_prompt_over_a_search_left_in_progress_begins_where_the_reader_is() {
    let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut view, 5, 2);
    ok(&mut view, "search.start", json!({ "pattern": "" }));
    place(&mut view, 53, 3);
    key(&mut view, "/");
    key(&mut view, "4");
    key(&mut view, "esc");
    assert_eq!(view_and_session(&mut view), (json!(53), json!(53)));
}

/// The place is the one the prompt opened at, whatever else its request
/// does before the view catches up.
#[test]
fn a_motion_or_escape_in_the_request_that_opens_the_prompt_keeps_its_place() {
    let open = ("prompt.open", json!({ "kind": "search" }));
    let motion = ("view.cursor", json!({ "line": 10, "col": 2 }));
    let escape = ("prompt.abort", json!({}));
    for also in [
        vec![motion.clone()],
        vec![escape.clone()],
        vec![motion, escape],
    ] {
        let (mut view, _dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
        place(&mut view, 33, 100);
        let began = seen(&mut view);
        let commands: Vec<_> = std::iter::once(open.clone()).chain(also).collect();
        batch(&mut view, &commands);
        let _ = dispatch(&mut view, "prompt.abort", json!({}));
        assert_eq!(seen(&mut view), began, "{commands:?}");
    }
}
