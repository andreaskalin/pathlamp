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

use column_motions_common::report;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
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
