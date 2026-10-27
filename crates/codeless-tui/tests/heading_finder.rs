//! The heading finder on the virtual client: `prompt.open
//! kind=headings`, the list of the document's headings beneath the
//! prompt, the selection, and what accept and abort do.
//!
//! The viewer is 60 columns by 15 rows, so the list has 4 rows. The
//! documents are files of a throwaway directory.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 15,
};

/// `Design stances` is on line 5 and `Milestones` on line 9.
const PLAN: &str = "\
# Plan

An introduction to the plan.

## Design stances

What the design stands for.

## Milestones

The order of the work.

## Open questions

Nothing yet.
";

const STANCES: usize = 5;
const MILESTONES: usize = 9;

const SYMBOLS: &str = include_str!("../../../fixtures/code/symbols.rs");

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A document of `count` headings, `H1` to `Hn`, each with a line of
/// text below it: heading `n` is on line `2 * n - 1`.
fn many(count: usize) -> String {
    (1..=count).map(|n| format!("# H{n}\ntext {n}\n")).collect()
}

struct Fixture {
    view: EventLoop,
}

/// A viewer on `name`, one of `files` written to a new directory.
fn viewing_files(files: &[(&str, &str)], name: &str) -> Fixture {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-heading-finder-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let session = Session::with_extensions(&[codeless_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join(name).to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Fixture { view }
}

fn viewing(text: &str) -> Fixture {
    viewing_files(&[("plan.md", text)], "plan.md")
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    serde_json::from_value(lines).unwrap()
}

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
}

fn select(view: &mut EventLoop, direction: &str) -> Result<Value, Value> {
    dispatch(
        view,
        "prompt.edit",
        json!({"action": "select", "direction": direction}),
    )
}

fn cursor_line(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["line"].as_u64().unwrap()
}

fn goto_line(view: &mut EventLoop, line: usize) {
    ok(view, "view.goto", json!({"target": "line", "value": line}));
}

fn history_len(view: &mut EventLoop) -> usize {
    ok(view, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

fn open_finder(view: &mut EventLoop) {
    ok(view, "prompt.open", json!({"kind": "headings"}));
}

/// The `count` rows above the prompt row, top to bottom, trimmed.
fn list(view: &mut EventLoop, count: usize) -> Vec<String> {
    let rows = screen(view);
    let prompt = rows.len() - 1;
    rows[prompt - count..prompt]
        .iter()
        .map(|row| row.trim().to_owned())
        .collect()
}

// Opening, listing, narrowing.

#[test]
fn opening_lists_every_heading_above_the_prompt_in_document_order() {
    let mut fixture = viewing(PLAN);
    open_finder(&mut fixture.view);
    assert_eq!(
        list(&mut fixture.view, 4),
        ["Plan", "Design stances", "Milestones", "Open questions"]
    );
}

/// For each of the last `count` rows above the prompt: a mask, `R`
/// where the cell is reversed and `.` where it is not, then `|` and
/// the row's text.
fn masks(fixture: &mut Fixture, count: usize) -> Vec<String> {
    let rows = screen(&mut fixture.view);
    let prompt = rows.len() - 1;
    (prompt - count..prompt)
        .map(|y| {
            let mask: String = (0..30u16)
                .map(|x| {
                    let style = fixture
                        .view
                        .front_end()
                        .style_at(x, u16::try_from(y).unwrap())
                        .unwrap();
                    if style.reverse { 'R' } else { '.' }
                })
                .collect();
            format!("{mask}|{}", rows[y].trim_end())
        })
        .collect()
}

#[test]
fn typing_puts_the_match_first_with_its_matched_cells_set_apart() {
    let mut fixture = viewing(PLAN);
    open_finder(&mut fixture.view);
    insert(&mut fixture.view, "stances");
    let found = ok(
        &mut fixture.view,
        "search.headings",
        json!({"pattern": "stances"}),
    );
    let first = &found["headings"][0];
    assert_eq!(first["text"], "Design stances");
    let count = found["headings"].as_array().unwrap().len();
    let rows = masks(&mut fixture, count);
    let mask = rows[0].split('|').next().unwrap();
    let text = rows[0].split('|').nth(1).unwrap();
    assert!(text.contains("Design stances"), "{rows:?}");
    let at = text.find("Design stances").unwrap();
    let positions: Vec<usize> = first["positions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| usize::try_from(p.as_u64().unwrap()).unwrap())
        .collect();
    assert!(!positions.is_empty());
    // The selected row is reversed, the matched cells the other way round.
    for (x, c) in mask.chars().enumerate() {
        let matched = positions.iter().any(|p| at + p == x);
        assert_eq!(c, if matched { '.' } else { 'R' }, "column {x} of {rows:?}");
    }
    insta::assert_snapshot!("finder_headings_stances", rows.join("\n"));
}

#[test]
fn the_heading_the_reading_position_is_under_is_selected_first() {
    let mut fixture = viewing(PLAN);
    goto_line(&mut fixture.view, MILESTONES + 1);
    open_finder(&mut fixture.view);
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), MILESTONES as u64);
}

#[test]
fn a_selection_below_the_first_rows_is_listed() {
    let mut fixture = viewing(&many(8));
    // Line 15 is the heading `H8`; the list has 4 rows.
    goto_line(&mut fixture.view, 14);
    open_finder(&mut fixture.view);
    let rows = list(&mut fixture.view, 4);
    assert!(rows.contains(&"H7".to_owned()), "{rows:?}");
    assert!(!rows.contains(&"H1".to_owned()), "{rows:?}");
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), 13);
}

// Selecting and accepting.

#[test]
fn accept_goes_to_the_line_of_the_heading_with_history_and_back_returns() {
    let mut fixture = viewing(PLAN);
    let from = cursor_line(&mut fixture.view);
    let before = history_len(&mut fixture.view);
    open_finder(&mut fixture.view);
    insert(&mut fixture.view, "stances");
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), STANCES as u64);
    assert_eq!(history_len(&mut fixture.view), before + 1);
    ok(&mut fixture.view, "nav.back", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), from);
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.not_open", "{error}");
}

#[test]
fn select_moves_the_selection_and_accept_goes_there() {
    let mut fixture = viewing(PLAN);
    open_finder(&mut fixture.view);
    select(&mut fixture.view, "next").unwrap();
    select(&mut fixture.view, "next").unwrap();
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), MILESTONES as u64);
}

#[test]
fn accepting_with_no_match_keeps_the_prompt_open() {
    let mut fixture = viewing(PLAN);
    open_finder(&mut fixture.view);
    insert(&mut fixture.view, "zzzzzz");
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
    ok(&mut fixture.view, "prompt.abort", json!({}));
}

// Abort.

#[test]
fn abort_leaves_the_view_as_it_was_also_after_the_selection_moved() {
    let mut fixture = viewing(PLAN);
    let view = ok(&mut fixture.view, "view.info", json!({}));
    let history = history_len(&mut fixture.view);
    open_finder(&mut fixture.view);
    select(&mut fixture.view, "next").unwrap();
    select(&mut fixture.view, "next").unwrap();
    ok(&mut fixture.view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut fixture.view, "view.info", json!({})), view);
    assert_eq!(history_len(&mut fixture.view), history);
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.not_open", "{error}");
}

// Documents without headings.

#[test]
fn a_plain_text_document_opens_the_finder_with_an_empty_list() {
    let mut fixture = viewing_files(&[("notes.txt", "one\ntwo\n")], "notes.txt");
    ok(
        &mut fixture.view,
        "prompt.open",
        json!({"kind": "headings"}),
    );
    let rows = screen(&mut fixture.view);
    assert!(rows.last().unwrap().contains('#'), "{rows:?}");
    insert(&mut fixture.view, "one");
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
    ok(&mut fixture.view, "prompt.abort", json!({}));
}

#[test]
fn a_source_document_lists_its_definitions_once_they_are_extracted() {
    let mut fixture = viewing_files(&[("symbols.rs", SYMBOLS)], "symbols.rs");
    ok(
        &mut fixture.view,
        "prompt.open",
        json!({"kind": "headings"}),
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    // No key is pressed: each `view.render` turns the loop, until the
    // list shows the definitions.
    loop {
        let rows = screen(&mut fixture.view);
        if rows.iter().any(|row| row.trim() == "geometry") {
            break;
        }
        assert!(Instant::now() < deadline, "the list never filled: {rows:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    ok(&mut fixture.view, "prompt.abort", json!({}));
}

// Keys.

fn feed(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let result = ok(view, "keys.feed", json!({"keys": keys}));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn g_t_opens_the_heading_finder() {
    let mut fixture = viewing(PLAN);
    assert_eq!(
        feed(&mut fixture.view, "g t"),
        ["prompt.open kind=headings"]
    );
    assert_eq!(
        feed(&mut fixture.view, "down"),
        ["prompt.edit action=select direction=next"]
    );
    assert_eq!(feed(&mut fixture.view, "esc"), ["prompt.abort"]);
}

#[test]
fn keys_lint_is_clean() {
    let mut fixture = viewing(PLAN);
    assert_eq!(
        ok(&mut fixture.view, "keys.lint", json!({}))["errors"],
        json!([])
    );
}

// The list scrolls to keep the selected row in the middle.

fn selected_rows(line: usize) -> Vec<String> {
    let mut fixture = viewing(&many(10));
    goto_line(&mut fixture.view, line);
    open_finder(&mut fixture.view);
    list(&mut fixture.view, 4)
}

#[test]
fn a_selected_row_in_the_middle_of_a_long_list_is_listed_in_the_middle() {
    // Heading `H6` is on line 11, the sixth of ten; the list has 4 rows.
    assert_eq!(selected_rows(11), ["H4", "H5", "H6", "H7"]);
}

#[test]
fn the_last_row_selected_ends_a_full_list() {
    // Heading `H10` is on line 19.
    assert_eq!(selected_rows(19), ["H7", "H8", "H9", "H10"]);
}

#[test]
fn the_first_row_selected_starts_a_full_list() {
    assert_eq!(selected_rows(1), ["H1", "H2", "H3", "H4"]);
}

// The reading position selects only while the line is empty.

#[test]
fn a_typed_line_selects_the_first_match_not_the_heading_the_reading_is_under() {
    let mut fixture = viewing(&many(8));
    goto_line(&mut fixture.view, 13);
    open_finder(&mut fixture.view);
    insert(&mut fixture.view, "H");
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), 1);
}

#[test]
fn emptying_the_line_selects_the_heading_the_reading_is_under_again() {
    let mut fixture = viewing(&many(8));
    goto_line(&mut fixture.view, 13);
    open_finder(&mut fixture.view);
    insert(&mut fixture.view, "H");
    ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "delete_char"}),
    );
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(cursor_line(&mut fixture.view), 13);
}
