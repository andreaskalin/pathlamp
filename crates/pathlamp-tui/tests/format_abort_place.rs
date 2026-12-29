//! A command that changes nothing leaves the place alone (release 2,
//! format-and-abort-place): `view.format` that changes nothing, and
//! `search.start` then `search.abort` by command, with no prompt.
//!
//! The viewer is 30 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line. A place is the top, the cursor's row,
//! line and column, the sideways scroll and the screen without the
//! status line.

mod mouse_common;

use std::sync::Mutex;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

#[derive(Debug, PartialEq)]
struct Place {
    top: u64,
    hscroll: u64,
    cursor: Value,
    rows: Vec<String>,
}

fn place(view: &mut EventLoop) -> Place {
    let mut rows = screen(view);
    rows.pop();
    let info = info(view);
    Place {
        top: info["top"].as_u64().unwrap(),
        hscroll: info["hscroll"].as_u64().unwrap(),
        cursor: ok(view, "view.cursor", json!({})),
        rows,
    }
}

fn set(view: &mut EventLoop, name: &str, value: impl Into<Value>) {
    ok(
        view,
        "config.set",
        json!({"name": name, "value": value.into()}),
    );
}

fn open(name: &str, text: &str, column: bool) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewing_file(name, text, SIZE, false);
    set(&mut view, "format.auto", "never");
    if column {
        ok(&mut view, "view.column", json!({"enabled": true}));
    }
    (view, tmp)
}

/// Puts the cursor `row` rows down from the top, or at the end.
fn go_to_row(view: &mut EventLoop, row: u64) {
    ok(view, "view.goto", json!({"target": "top"}));
    ok(view, "view.scroll", json!({"unit": "line", "count": row}));
}

fn words(n: usize) -> String {
    "word ".repeat(n)
}

// ----- view.format

/// An array of records, one to a line, each longer than the screen is
/// wide.
fn records(lengths: &[usize]) -> String {
    let items: Vec<String> = lengths
        .iter()
        .enumerate()
        .map(|(n, &len)| format!("{{\"id\":{n},\"label\":\"{}\"}}", words(len)))
        .collect();
    format!("[\n{}\n]\n", items.join(",\n"))
}

fn some_records() -> String {
    records(&[8; 30])
}

fn one_line() -> String {
    some_records().replace('\n', "")
}

fn format(view: &mut EventLoop, enabled: bool) -> Result<Value, Value> {
    dispatch(view, "view.format", json!({"enabled": enabled}))
}

/// Rows that start a line, and rows inside one.
const ROWS: [u64; 4] = [3, 17, 23, 1000];

/// From each of [`ROWS`], `view.format enabled` leaves the place.
fn format_stays(view: &mut EventLoop, enabled: bool) {
    for row in ROWS {
        go_to_row(view, row);
        let before = place(view);
        let _ = format(view, enabled);
        assert_eq!(place(view), before, "enabled {enabled} from row {row}");
    }
}

#[test]
fn formatting_what_is_formatted_already_keeps_the_place() {
    for text in [some_records(), one_line()] {
        for column in [false, true] {
            let (mut view, _tmp) = open("a.json", &text, column);
            assert_eq!(format(&mut view, true).unwrap()["formatted"], true);
            format_stays(&mut view, true);
        }
    }
}

#[test]
fn formatting_what_format_auto_formatted_keeps_the_place() {
    let (mut view, _tmp) = viewing_file("a.json", &one_line(), SIZE, false);
    assert_eq!(info(&mut view)["format"]["formatted"], true);
    format_stays(&mut view, true);
}

#[test]
fn showing_as_written_what_is_as_written_already_keeps_the_place() {
    for text in [some_records(), one_line()] {
        for column in [false, true] {
            let (mut view, _tmp) = open("a.json", &text, column);
            format_stays(&mut view, false);
        }
    }
}

#[test]
fn a_format_that_changes_nothing_keeps_the_sideways_scroll() {
    for column in [false, true] {
        for enabled in [false, true] {
            let (mut view, _tmp) = open("a.json", &some_records(), column);
            if enabled {
                format(&mut view, true).unwrap();
            }
            ok(&mut view, "view.wrap", json!({"enabled": false}));
            go_to_row(&mut view, 5);
            ok(&mut view, "view.hscroll", json!({"offset": 6}));
            let before = place(&mut view);
            assert!(before.hscroll > 0, "the premise: scrolled sideways");
            format(&mut view, enabled).unwrap();
            assert_eq!(place(&mut view), before, "{enabled}, column {column}");
        }
    }
}

/// Not valid, so shown as written whether formatting is asked for or
/// not.
#[test]
fn a_format_of_a_text_that_is_not_valid_keeps_the_place() {
    let text = some_records().replacen('[', "{", 1);
    for column in [false, true] {
        let (mut view, _tmp) = open("a.json", &text, column);
        for enabled in [true, true, false, false, true] {
            format_stays(&mut view, enabled);
        }
    }
}

#[test]
fn a_format_of_a_line_that_is_too_long_keeps_the_place() {
    for column in [false, true] {
        let (mut view, _tmp) = open("a.json", &one_line(), column);
        set(&mut view, "format.max_line", 1024);
        assert_eq!(format(&mut view, true).unwrap()["reason"], "too_long");
        for enabled in [true, false] {
            format_stays(&mut view, enabled);
        }
    }
}

/// Formatting asked for and the plan still being made by a job: the
/// view shows the file as written, and asking again changes nothing.
#[test]
fn asking_again_while_the_plan_is_being_made_keeps_the_place() {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    let (_tmp, path) = file("big.json", &format!("[{}]\n", items.join(",")));
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    // The job's worker waits until the test is over.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = Mutex::new(held);
    session.hold_formatting(move || {
        let _ = held.lock().unwrap().recv();
    });
    for (name, value) in [
        ("format.max_line", json!(1_048_576)),
        ("format.auto", json!("never")),
    ] {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    }
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    assert_eq!(format(&mut view, true).unwrap()["reason"], "pending");
    format_stays(&mut view, true);
    drop(release);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Asking for what is shown, from anywhere in any such document,
    /// leaves the screen.
    #[test]
    fn asking_for_what_is_shown_leaves_the_screen(
        lengths in prop::collection::vec(0usize..20, 1..12),
        minified in any::<bool>(),
        formatted in any::<bool>(),
        column in any::<bool>(),
        row in 0u64..80,
    ) {
        let mut text = records(&lengths);
        if minified {
            text = text.replace('\n', "");
        }
        let (mut view, _tmp) = open("a.json", &text, column);
        format(&mut view, formatted).unwrap();
        go_to_row(&mut view, row);
        let before = place(&mut view);
        format(&mut view, formatted).unwrap();
        prop_assert_eq!(place(&mut view), before);
    }
}

// ----- search.start and search.abort

/// 60 lines of three rows or so; every seventh starts with `zz`.
fn lines() -> String {
    (1..=60)
        .map(|n| {
            let tag = if n % 7 == 0 { "zz" } else { "plain" };
            format!("{tag} {n} {}\n", words(12))
        })
        .collect()
}

fn session_line(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone()
}

/// `search.start` for `pattern`, then `between`, then `search.abort`,
/// with no draw or motion of the reader's.
fn assert_abort_returns(view: &mut EventLoop, pattern: &str, between: &[&str]) {
    let before = place(view);
    ok(view, "search.start", json!({"pattern": pattern}));
    for method in between {
        // `search.next` is an error when nothing matches.
        let params = if *method == "search.update" {
            json!({"pattern": "zz 56"})
        } else {
            json!({})
        };
        let _ = dispatch(view, method, params);
    }
    ok(view, "search.abort", json!({}));
    let after = place(view);
    assert_eq!(after, before, "{pattern:?} {between:?}");
    assert_eq!(session_line(view), after.cursor["line"], "the session");
}

/// On a match far off, one near by, none and an empty pattern.
const PATTERNS: [&str; 4] = ["zz 56", "zz 7", "nothing", ""];

fn abort_returns_from(column: bool, between: &[&str]) {
    for row in [3, 17, 20] {
        for pattern in PATTERNS {
            let (mut view, _tmp) = open("a.txt", &lines(), column);
            go_to_row(&mut view, row);
            assert_abort_returns(&mut view, pattern, between);
        }
    }
}

#[test]
fn a_search_by_command_aborted_leaves_the_view_with_the_cursor_mode_off() {
    abort_returns_from(false, &[]);
}

#[test]
fn a_search_by_command_aborted_leaves_the_view_with_the_cursor_mode_on() {
    abort_returns_from(true, &[]);
}

#[test]
fn an_abort_after_other_search_commands_returns_to_where_the_search_began() {
    for column in [false, true] {
        abort_returns_from(column, &["search.next", "search.next"]);
        abort_returns_from(column, &["search.prev"]);
        abort_returns_from(column, &["search.update"]);
    }
}

/// `search.start` aborts a search in progress first.
#[test]
fn an_abort_after_a_second_start_returns_to_where_the_first_began() {
    for column in [false, true] {
        let (mut view, _tmp) = open("a.txt", &lines(), column);
        go_to_row(&mut view, 17);
        let before = place(&mut view);
        ok(&mut view, "search.start", json!({"pattern": "zz 56"}));
        ok(&mut view, "search.start", json!({"pattern": "zz 35"}));
        ok(&mut view, "search.abort", json!({}));
        assert_eq!(place(&mut view), before, "column {column}");
    }
}

#[test]
fn a_search_by_command_aborted_leaves_formatted_json() {
    for column in [false, true] {
        let (mut view, _tmp) = open("a.json", &one_line(), column);
        format(&mut view, true).unwrap();
        go_to_row(&mut view, 17);
        assert_abort_returns(&mut view, "\"id\": 25", &[]);
    }
}

#[test]
fn a_search_by_command_aborted_keeps_the_sideways_scroll() {
    for column in [false, true] {
        let (mut view, _tmp) = open("a.txt", &lines(), column);
        ok(&mut view, "view.wrap", json!({"enabled": false}));
        go_to_row(&mut view, 17);
        ok(&mut view, "view.hscroll", json!({"offset": 6}));
        assert_abort_returns(&mut view, "zz 56", &[]);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn a_search_started_and_aborted_leaves_the_screen(
        lengths in prop::collection::vec(0usize..25, 1..30),
        column in any::<bool>(),
        row in 0u64..80,
        target in 0usize..30,
    ) {
        let text: String = lengths
            .iter()
            .enumerate()
            .map(|(n, &len)| format!("l{n}x {}\n", words(len)))
            .collect();
        let (mut view, _tmp) = open("a.txt", &text, column);
        go_to_row(&mut view, row);
        let before = place(&mut view);
        ok(&mut view, "search.start", json!({"pattern": format!("l{target}x")}));
        ok(&mut view, "search.abort", json!({}));
        prop_assert_eq!(place(&mut view), before);
    }
}

// ----- guards: right already

/// Asking for the view that markdown is shown in already: rendered, or
/// as it is written.
#[test]
fn a_format_of_markdown_that_changes_nothing_keeps_the_place() {
    for column in [false, true] {
        for enabled in [true, false] {
            let (mut view, _tmp) = open("a.md", &lines(), column);
            let answer = format(&mut view, enabled).unwrap();
            assert_eq!(answer["formatted"], enabled);
            format_stays(&mut view, enabled);
        }
    }
}

/// Guard: a document `view.format` does not apply to.
#[test]
fn a_format_of_a_document_with_one_view_is_an_error_and_keeps_the_place() {
    for name in ["a.txt", "a.csv", "a.rs"] {
        for column in [false, true] {
            let (mut view, _tmp) = open(name, &lines(), column);
            go_to_row(&mut view, 7);
            let before = place(&mut view);
            for params in [
                json!({}),
                json!({"enabled": true}),
                json!({"enabled": false}),
            ] {
                let error = dispatch(&mut view, "view.format", params).unwrap_err();
                assert_eq!(error["code"], json!(1002), "{error}");
                assert_eq!(place(&mut view), before, "{name}");
            }
        }
    }
}

/// Guard: the keys' way, with the prompt open, in the cursor mode.
/// Without the mode it is search-place-mode-off's.
#[test]
fn escape_from_the_search_prompt_goes_back() {
    let (mut view, _tmp) = open("a.txt", &lines(), true);
    go_to_row(&mut view, 17);
    let before = place(&mut view);
    for press in ["/", "z", "z", "space", "5", "6", "esc"] {
        key(&mut view, press);
    }
    assert_eq!(place(&mut view), before);
}
