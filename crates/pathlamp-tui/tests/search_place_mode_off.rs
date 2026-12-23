//! With the cursor mode off, the default, a search begins and ends
//! without moving the screen (release 2, search-place-mode-off).
//!
//! The viewer is 40 columns by 12 rows. A screen is the top, the row of
//! the cursor, the sideways scroll, the cursor's line and the rows of the
//! document. The interesting places are those where the screen begins in
//! the middle of a wrapped line. `search_place_mode_off_guards.rs` has
//! what is right already.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use column_motions_common::report;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use reload_while_typing_common::{PLAIN, Reload, ZEBRA, after_reload, then_key};
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

#[derive(Debug, PartialEq)]
struct Screen {
    top: u64,
    row: u64,
    hscroll: u64,
    line: Value,
    rows: Vec<String>,
}

/// The screen without the status line and the breadcrumbs, which name
/// the temporary directory.
fn shown(view: &mut EventLoop) -> Screen {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    let info = info(view);
    Screen {
        top: info["top"].as_u64().unwrap(),
        row: info["cursor"].as_u64().unwrap(),
        hscroll: info["hscroll"].as_u64().unwrap(),
        line: report(view)["line"].clone(),
        rows,
    }
}

fn session_line(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone()
}

/// The screen is `wanted`, and the session is on the line the view shows.
#[track_caller]
fn assert_screen(view: &mut EventLoop, wanted: &Screen, context: &str) {
    let now = shown(view);
    assert_eq!(&now, wanted, "{context}");
    assert_eq!(session_line(view), now.line, "the session: {context}");
}

fn scroll(view: &mut EventLoop, rows: i64) {
    ok(
        view,
        "view.scroll",
        json!({ "unit": "line", "count": rows }),
    );
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

// ----- the documents

/// Lines 1 to 60, every third of them long enough for several rows.
fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {n}\n"),
        })
        .collect()
}

/// Headings, long paragraphs of joined lines and code.
fn markdown() -> String {
    (1..=12)
        .map(|n| {
            format!(
                "## Part {n}\n\n{}\n{}\n\n```rust\nfn f{n}() {{}}\n```\n\n",
                "alpha beta gamma delta ".repeat(4),
                "epsilon zeta eta theta ".repeat(4),
            )
        })
        .collect()
}

fn code() -> String {
    (1..=40)
        .map(|n| {
            format!("fn f{n}() {{ let long = \"some text that is wide enough to wrap {n}\"; }}\n")
        })
        .collect()
}

/// One line, shown formatted.
fn json_line() -> String {
    let items: Vec<String> = (1..=40)
        .map(|n| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6)))
        .collect();
    format!("[{}]\n", items.join(","))
}

/// A viewer of `text`, scrolled `rows` rows down; the cursor mode off.
fn viewer(name: &str, text: &str, rows: i64) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(text, name, WIDTH, HEIGHT);
    scroll(&mut view, rows);
    assert!(report(&mut view).get("col").is_none(), "the mode is off");
    (view, dir)
}

/// The results list of a project's lines that wrap.
fn results(rows: i64) -> (EventLoop, TempDir) {
    let long: String = (1..=40)
        .map(|n| format!("the long line number {n} {}\n", "of some words ".repeat(5)))
        .collect();
    let (mut view, dir) = selecting(&long, "a.txt", WIDTH, HEIGHT);
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "long" }),
    );
    scroll(&mut view, rows);
    (view, dir)
}

/// Rows to scroll: to the first and to later rows of wrapped lines.
const ROWS: [i64; 7] = [3, 5, 13, 30, 31, 37, 59];

/// Each way to open the search prompt.
fn open(view: &mut EventLoop, how: &str) {
    match how {
        "/" | "?" => key(view, how),
        direction => drop(ok(
            view,
            "prompt.open",
            json!({ "kind": "search", "direction": direction }),
        )),
    }
}

const OPENERS: [&str; 4] = ["/", "?", "forward", "backward"];

fn opening_moves_nothing(make: impl Fn(i64) -> (EventLoop, TempDir)) {
    for rows in ROWS {
        for how in OPENERS {
            let (mut view, _dir) = make(rows);
            let before = shown(&mut view);
            open(&mut view, how);
            assert_screen(&mut view, &before, &format!("row {rows}, {how}"));
        }
    }
}

/// Typed lines: none, one with a match on the way, one without.
const TYPED: [&str; 4] = ["", "4", "short 49", "qqq"];

/// The ways out that keep the place: Escape, the command, and Enter on an
/// empty line.
fn leave(view: &mut EventLoop, typed: &str, how: &str) {
    match how {
        "esc" => key(view, "esc"),
        "prompt.abort" => drop(ok(view, "prompt.abort", json!({}))),
        _ if typed.is_empty() => key(view, "enter"),
        // With no match Enter leaves the prompt open.
        _ if typed == "qqq" => {
            key(view, "enter");
            key(view, "esc");
        }
        _ => key(view, "esc"),
    }
}

fn escape_is_the_same_screen(make: impl Fn(i64) -> (EventLoop, TempDir)) {
    for rows in ROWS {
        for typed in TYPED {
            for how in ["esc", "prompt.abort", "enter"] {
                let (mut view, _dir) = make(rows);
                let before = shown(&mut view);
                key(&mut view, "/");
                type_in(&mut view, typed);
                leave(&mut view, typed, how);
                assert_screen(
                    &mut view,
                    &before,
                    &format!("row {rows}, /{typed} then {how}"),
                );
            }
        }
    }
}

// ----- opening and cancelling

#[test]
fn opening_the_prompt_in_wrapped_text_moves_nothing() {
    opening_moves_nothing(|rows| viewer("a.txt", &lines(), rows));
}

#[test]
fn opening_the_prompt_in_markdown_moves_nothing() {
    opening_moves_nothing(|rows| viewer("a.md", &markdown(), rows));
}

#[test]
fn opening_the_prompt_in_code_moves_nothing() {
    opening_moves_nothing(|rows| viewer("a.rs", &code(), rows));
}

#[test]
fn opening_the_prompt_in_one_line_of_formatted_json_moves_nothing() {
    opening_moves_nothing(|rows| viewer("a.json", &json_line(), rows));
}

#[test]
fn opening_the_prompt_in_a_results_list_moves_nothing() {
    opening_moves_nothing(results);
}

#[test]
fn escape_in_wrapped_text_gives_the_same_screen() {
    escape_is_the_same_screen(|rows| viewer("a.txt", &lines(), rows));
}

#[test]
fn escape_in_markdown_gives_the_same_screen() {
    escape_is_the_same_screen(|rows| viewer("a.md", &markdown(), rows));
}

#[test]
fn escape_in_code_gives_the_same_screen() {
    escape_is_the_same_screen(|rows| viewer("a.rs", &code(), rows));
}

#[test]
fn escape_in_one_line_of_formatted_json_gives_the_same_screen() {
    escape_is_the_same_screen(|rows| viewer("a.json", &json_line(), rows));
}

#[test]
fn escape_in_a_results_list_gives_the_same_screen() {
    escape_is_the_same_screen(results);
}

#[test]
fn escape_with_a_pane_in_focus_gives_the_same_screen() {
    for rows in ROWS {
        let (mut view, _dir) = viewer("a.txt", &lines(), 0);
        ok(&mut view, "pane.toggle", json!({ "name": "history" }));
        scroll(&mut view, rows);
        ok(&mut view, "pane.focus", json!({ "name": "history" }));
        let before = shown(&mut view);
        ok(&mut view, "prompt.open", json!({ "kind": "search" }));
        type_in(&mut view, "short 4");
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(shown(&mut view), before, "row {rows}");
    }
}

/// One thing typed: a character, or a character taken back.
#[derive(Debug, Clone, Copy)]
enum Typed {
    Char(char),
    Back,
}

fn typed_key() -> impl Strategy<Value = Typed> {
    prop_oneof![
        6 => prop::sample::select(vec!['l', 'o', 'n', 'g', ' ', '1', '4', 'x', 'q'])
            .prop_map(Typed::Char),
        1 => Just(Typed::Back),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Any document, place and typed line: Escape gives the screen from
    /// before the prompt.
    #[test]
    fn escape_after_anything_typed_is_the_screen_from_before(
        lengths in prop::collection::vec(0usize..25, 1..30),
        wrap in any::<bool>(),
        rows in 0i64..90,
        sideways in 0usize..3,
        backward in any::<bool>(),
        typed in prop::collection::vec(typed_key(), 0..6),
    ) {
        let text: String = lengths
            .iter()
            .enumerate()
            .map(|(n, &len)| format!("l{n} {}\n", "long ".repeat(len)))
            .collect();
        let (mut view, _dir) = selecting(&text, "a.txt", WIDTH, HEIGHT);
        if !wrap {
            ok(&mut view, "view.wrap", json!({ "enabled": false }));
        }
        scroll(&mut view, rows);
        if !wrap {
            ok(&mut view, "view.hscroll", json!({ "offset": sideways * 7 }));
        }
        let before = shown(&mut view);
        key(&mut view, if backward { "?" } else { "/" });
        prop_assert_eq!(&shown(&mut view), &before, "opened");
        for stroke in typed {
            match stroke {
                Typed::Char(' ') => key(&mut view, "space"),
                Typed::Char(ch) => key(&mut view, &ch.to_string()),
                // On an empty line it would be Escape's job.
                Typed::Back => drop(ok(
                    &mut view,
                    "prompt.edit",
                    json!({ "action": "delete_char" }),
                )),
            }
        }
        key(&mut view, "esc");
        let after = shown(&mut view);
        prop_assert_eq!(&after, &before);
        prop_assert_eq!(session_line(&mut view), after.line);
    }
}

// ----- a new layout while typing

fn option(view: &mut EventLoop, name: &str, value: bool) {
    ok(view, "config.set", json!({ "name": name, "value": value }));
}

fn resize(view: &mut EventLoop, width: u16, height: u16) {
    ok(
        view,
        "view.resize",
        json!({ "width": width, "height": height }),
    );
}

/// The changes, by a letter: line numbers, a narrower and a lower
/// screen, wrapping, and a reload with a long line added above.
fn change(view: &mut EventLoop, what: char) {
    match what {
        'n' => option(view, "view.line_numbers", true),
        'N' => option(view, "view.line_numbers", false),
        's' => resize(view, 25, HEIGHT),
        'S' => resize(view, WIDTH, HEIGHT),
        'h' => resize(view, WIDTH, 7),
        'w' => drop(ok(view, "view.wrap", json!({ "enabled": false }))),
        'W' => drop(ok(view, "view.wrap", json!({ "enabled": true }))),
        'r' => {
            let info = ok(view, "doc.info", json!({}));
            let path = info["path"].as_str().unwrap().to_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, format!("{}\n\n{text}", "above ".repeat(20))).unwrap();
            ok(view, "doc.reload", json!({ "path": path }));
        }
        _ => unreachable!("{what}"),
    }
}

/// Escape after `changes` made while a line is typed leaves the reader
/// where the changes alone do: on the text the search began at. Unlike
/// the other screens these are not compared with the one from before.
fn escape_is_where_the_changes_alone_leave_the_reader(changes: &str) {
    for (name, text) in [("a.txt", lines()), ("a.md", markdown())] {
        for rows in [5, 30, 59] {
            let (mut alone, _dir) = viewer(name, &text, rows);
            changes.chars().for_each(|what| change(&mut alone, what));
            let wanted = shown(&mut alone);
            // No match, one on the screen, one far off.
            for typed in ["qqq", "a", "short 49", "Part 9"] {
                let (mut view, _dir) = viewer(name, &text, rows);
                key(&mut view, "/");
                type_in(&mut view, typed);
                changes.chars().for_each(|what| change(&mut view, what));
                key(&mut view, "esc");
                let now = shown(&mut view);
                let context = format!("{name} row {rows}, /{typed} {changes}");
                assert_eq!(now, wanted, "{context}");
                assert_eq!(session_line(&mut view), now.line, "the session: {context}");
            }
        }
    }
}

#[test]
fn escape_after_line_numbers_shows_the_text_the_search_began_at() {
    escape_is_where_the_changes_alone_leave_the_reader("n");
    escape_is_where_the_changes_alone_leave_the_reader("nN");
}

#[test]
fn escape_after_a_narrower_screen_shows_the_text_the_search_began_at() {
    escape_is_where_the_changes_alone_leave_the_reader("s");
    escape_is_where_the_changes_alone_leave_the_reader("nsNS");
}

#[test]
fn escape_on_a_lower_screen_shows_the_text_the_search_began_at() {
    escape_is_where_the_changes_alone_leave_the_reader("h");
}

#[test]
fn escape_after_view_wrap_shows_the_text_the_search_began_at() {
    escape_is_where_the_changes_alone_leave_the_reader("w");
    escape_is_where_the_changes_alone_leave_the_reader("wW");
}

#[test]
fn escape_after_a_reload_with_lines_above_shows_the_text_the_search_began_at() {
    escape_is_where_the_changes_alone_leave_the_reader("r");
}

// ----- a reload that removes the match, or adds a nearer one

#[test]
fn a_reload_that_removes_a_far_match_shows_what_typing_in_the_new_text_shows() {
    after_reload(false, ZEBRA, Reload::Gone);
}

#[test]
fn a_reload_that_removes_a_near_match_shows_what_typing_in_the_new_text_shows() {
    after_reload(false, PLAIN, Reload::Gone);
}

#[test]
fn a_reload_that_adds_a_match_nearer_than_a_far_one_shows_it() {
    after_reload(false, ZEBRA, Reload::Nearer);
}

#[test]
fn a_reload_that_adds_a_match_nearer_than_a_near_one_shows_it() {
    after_reload(false, PLAIN, Reload::Nearer);
}

#[test]
fn enter_after_a_far_match_was_removed_is_enter_in_the_new_text() {
    then_key(false, ZEBRA, ZEBRA, Reload::Gone, "enter");
}

#[test]
fn enter_after_a_near_match_was_removed_is_enter_in_the_new_text() {
    then_key(false, PLAIN, PLAIN, Reload::Gone, "enter");
}

// ----- after a search by command was left running

/// Ways a script leaves a search: on a match, with no pattern, and
/// stepped on.
const LEFT: [&[(&str, &str)]; 3] = [
    &[("search.start", "short")],
    &[("search.start", "")],
    &[("search.start", "short 49"), ("search.next", "")],
];

/// A search begun by command and left running, then `rows` rows read on;
/// and a viewer that only reads there.
fn left_running(commands: &[(&str, &str)], rows: i64) -> (EventLoop, TempDir) {
    let (mut view, dir) = viewer("a.txt", &lines(), 40);
    for &(method, pattern) in commands {
        let params = if method == "search.start" {
            json!({ "pattern": pattern })
        } else {
            json!({})
        };
        ok(&mut view, method, params);
    }
    scroll(&mut view, rows);
    (view, dir)
}

/// The rows read on after the search was left: none, to a line's start,
/// and into the middle of one.
const READ_ON: [i64; 3] = [0, 40, 45];

#[test]
fn a_prompt_after_a_search_left_running_begins_at_the_place_shown() {
    for commands in LEFT {
        for rows in READ_ON {
            for how in OPENERS {
                let (mut view, _dir) = left_running(commands, rows);
                let before = shown(&mut view);
                let context = format!("{commands:?}, {rows} rows on, {how}");
                open(&mut view, how);
                assert_screen(&mut view, &before, &context);
                key(&mut view, "esc");
                assert_screen(&mut view, &before, &context);
            }
        }
    }
}

#[test]
fn escape_after_typing_over_a_search_left_running_goes_back_to_the_place_shown() {
    for commands in LEFT {
        for rows in READ_ON {
            for typed in ["4", "short 49", "qqq"] {
                let (mut view, _dir) = left_running(commands, rows);
                let before = shown(&mut view);
                key(&mut view, "/");
                type_in(&mut view, typed);
                key(&mut view, "esc");
                let context = format!("{commands:?}, {rows} rows on, /{typed}");
                assert_screen(&mut view, &before, &context);
            }
        }
    }
}

#[test]
fn enter_over_a_search_left_running_searches_from_the_place_shown() {
    for commands in LEFT {
        for how in ["/", "?"] {
            let (mut view, _dir) = left_running(commands, 40);
            let from = shown(&mut view).line.as_u64().unwrap();
            // The short lines are those whose number is not a multiple of 3.
            let next = |n: &u64| !n.is_multiple_of(3);
            // The search wraps at the ends of the document.
            let wanted = if how == "/" {
                (from + 1..=60).chain(1..=from).find(next)
            } else {
                (from..=60).chain(1..from).rev().find(next)
            };
            key(&mut view, how);
            type_in(&mut view, "short");
            key(&mut view, "enter");
            assert_eq!(
                shown(&mut view).line,
                json!(wanted.unwrap()),
                "{commands:?} {how} from line {from}"
            );
        }
    }
}

// ----- the directory pane, its listing changed while typing

/// `a.txt` among fifty more files and five hidden ones.
fn directory() -> (TempDir, std::path::PathBuf) {
    let (tmp, path) = mouse_common::file("a.txt", &lines());
    for n in 10..60 {
        std::fs::write(path.with_file_name(format!("file-{n}.txt")), "x\n").unwrap();
    }
    for n in 0..5 {
        std::fs::write(path.with_file_name(format!(".h{n}")), "x\n").unwrap();
    }
    (tmp, path)
}

/// The top, the rows of the pane, the one with the cursor marked, and
/// the session's line.
fn listed(view: &mut EventLoop) -> (u64, Vec<String>, Value) {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    let pane: Vec<String> = rows
        .iter()
        .map(|row| row.split('│').next().unwrap().trim_end().to_owned())
        .collect();
    (top(view), pane, session_line(view))
}

/// The directory pane with the cursor `rows` entries down.
fn pane(path: &std::path::Path, column: bool, rows: i64) -> EventLoop {
    let mut view = selecting_path(path, 60, 14);
    ok(&mut view, "pane.toggle", json!({ "name": "dir" }));
    if column {
        ok(&mut view, "view.column", json!({ "enabled": true }));
    }
    scroll(&mut view, rows);
    view
}

fn escape_in_the_pane_goes_back_to_the_entry(column: bool, change: &str, params: &Value) {
    let (_tmp, path) = directory();
    for rows in [1, 10, 30] {
        let mut alone = pane(&path, column, rows);
        ok(&mut alone, change, params.clone());
        let wanted = listed(&mut alone);
        // No match, one near, one far.
        for typed in ["", "zzzz", "3", "35"] {
            let mut view = pane(&path, column, rows);
            ok(&mut view, "prompt.open", json!({ "kind": "search" }));
            type_in(&mut view, typed);
            ok(&mut view, change, params.clone());
            key(&mut view, "esc");
            assert_eq!(listed(&mut view), wanted, "{rows} down, /{typed}");
        }
    }
}

#[test]
fn escape_after_hidden_files_are_shown_goes_back_to_the_entry() {
    escape_in_the_pane_goes_back_to_the_entry(false, "dir.toggle_hidden", &json!({}));
}

#[test]
fn escape_after_hidden_files_are_shown_goes_back_to_the_entry_in_the_cursor_mode() {
    escape_in_the_pane_goes_back_to_the_entry(true, "dir.toggle_hidden", &json!({}));
}

#[test]
fn escape_after_the_listing_is_sorted_anew_goes_back_to_the_entry() {
    let reversed = json!({ "by": "name", "reverse": true });
    for column in [false, true] {
        escape_in_the_pane_goes_back_to_the_entry(column, "dir.sort", &reversed);
    }
}
