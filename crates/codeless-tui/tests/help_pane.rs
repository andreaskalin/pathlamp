//! The help pane on the virtual client: `pane.toggle name=help`, its
//! generated content, and the keys that open it.
//!
//! The viewer is 400 columns by 400 rows so that the whole content
//! shows: the pane takes the 40 percent it may, 160 columns, 159 of
//! them for the rows below its title (itself below the breadcrumbs bar).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::help::{Binding, sections};
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const COLUMNS: usize = 159;

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn viewing() -> EventLoop {
    viewing_sized(400, 400)
}

fn viewing_sized(width: u16, height: u16) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-help-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.txt");
    let text: String = (1..=30)
        .map(|n| {
            if n % 10 == 0 {
                format!("scroll me {n}\n")
            } else {
                format!("row {n}\n")
            }
        })
        .collect();
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    event_loop.turn().unwrap();
    answer
        .try_recv()
        .unwrap()
        .map_err(|error| serde_json::to_value(error).unwrap())
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
}

/// The pane's rows, below its title and above the status line, trimmed;
/// the blank ones are left out.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines
        .iter()
        .skip(2)
        .take(397)
        .map(|row| {
            row.chars()
                .take(COLUMNS)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// A heading row without its marker column.
fn heading(row: &str) -> &str {
    row.trim_start_matches(['>', ' '])
}

fn is_open(view: &mut EventLoop) -> bool {
    ok(view, "pane.list", json!({}))["panes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "help")
}

fn open(view: &mut EventLoop) {
    ok(view, "pane.toggle", json!({"name": "help"}));
    ok(view, "pane.resize", json!({"name": "help", "width": 160}));
}

const CONTEXTS: [&str; 7] = [
    "document", "toc", "dir", "results", "prompt", "hints", "select",
];

/// The bindings of `context` itself, as `keys.effective` lists them.
fn bindings(view: &mut EventLoop, context: &str) -> Vec<Binding> {
    ok(view, "keys.effective", json!({"context": context}))["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["context"] == context)
        .map(|b| Binding {
            keys: b["keys"].as_str().unwrap().into(),
            command: b["command"].as_str().unwrap().into(),
            origin: b["origin"].as_str().unwrap().into(),
        })
        .collect()
}

fn descriptions(view: &mut EventLoop) -> Vec<(String, String)> {
    ok(view, "rpc.discover", json!({}))["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["name"].as_str().unwrap().into(),
                m["description"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[test]
fn toggle_opens_the_pane_and_a_second_toggle_closes_it() {
    let mut view = viewing();
    assert!(!is_open(&mut view));
    ok(&mut view, "pane.toggle", json!({"name": "help"}));
    assert!(is_open(&mut view));
    assert_eq!(ok(&mut view, "pane.list", json!({}))["focus"], "help");
    ok(&mut view, "pane.toggle", json!({"name": "help"}));
    assert!(!is_open(&mut view));
}

#[test]
fn every_binding_of_every_context_has_a_row_with_its_keys_and_summary() {
    let mut view = viewing();
    open(&mut view);
    let described = descriptions(&mut view);
    let contexts: Vec<(String, Vec<Binding>)> = CONTEXTS
        .iter()
        .map(|c| ((*c).to_owned(), bindings(&mut view, c)))
        .collect();
    let shown = rows(&mut view);
    let mut count = 0;
    for section in sections(&contexts, &described) {
        assert!(
            shown.iter().any(|row| heading(row) == section.context),
            "heading {}",
            section.context
        );
        for entry in section.entries {
            count += 1;
            let expected: String = format!(" {}", entry.text())
                .chars()
                .take(COLUMNS - 1)
                .collect();
            assert!(
                shown
                    .iter()
                    .any(|row| row[1..].trim_end() == expected.trim_end()),
                "{expected:?} in {shown:#?}"
            );
        }
    }
    assert!(count > 50, "{count}");
    // A literal row: both keys of an alias, the command, the summary.
    assert!(
        shown
            .iter()
            .any(|row| row.contains("f1, g ?  pane.toggle name=help - ")),
        "{shown:#?}"
    );
}

#[test]
fn the_sections_follow_the_order_of_the_cheat_sheet() {
    let mut view = viewing();
    open(&mut view);
    let shown = rows(&mut view);
    let headings: Vec<&str> = shown
        .iter()
        .map(|r| heading(r))
        .filter(|r| CONTEXTS.contains(r))
        .collect();
    assert_eq!(headings, CONTEXTS);
    let sheet = ok(&mut view, "keys.effective", json!({"format": "markdown"}))["markdown"]
        .as_str()
        .unwrap()
        .to_owned();
    let sheet: Vec<&str> = sheet
        .lines()
        .filter_map(|l| l.strip_prefix("## "))
        .collect();
    assert_eq!(sheet, CONTEXTS);
}

#[test]
fn a_bound_command_that_rpc_discover_lacks_is_shown_as_undescribed() {
    let mut view = viewing();
    ok(
        &mut view,
        "keys.bind",
        json!({"context": "document", "keys": "F", "command": "nosuch.command a=1"}),
    );
    assert!(
        !descriptions(&mut view)
            .iter()
            .any(|(name, _)| name == "nosuch.command")
    );
    open(&mut view);
    let shown = rows(&mut view);
    assert!(
        shown
            .iter()
            .any(|row| row.contains("F  nosuch.command a=1 - (no description)")),
        "{shown:#?}"
    );
}

#[test]
fn f1_and_g_question_mark_open_the_pane_in_the_vi_profile() {
    for keys in ["f1", "g ?"] {
        let mut view = viewing();
        key(&mut view, keys);
        assert!(is_open(&mut view), "{keys}");
        // In the pane the keys of its context resolve: esc leaves for
        // the document; the pane stays and the same keys close it.
        key(&mut view, "esc");
        key(&mut view, keys);
        assert!(!is_open(&mut view), "{keys} again");
    }
}

#[test]
fn f1_opens_the_pane_in_the_emacs_profile() {
    // `ctrl-h m` is not bound: `ctrl-h` is `backspace` to a terminal and
    // the keymap lint reserves it, so it cannot start a sequence.
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "emacs"}));
    key(&mut view, "f1");
    assert!(is_open(&mut view));
}

#[test]
fn f1_h_and_capital_h_open_the_pane_in_the_less_profile() {
    for keys in ["f1", "h", "H"] {
        let mut view = viewing();
        ok(&mut view, "keys.profile", json!({"name": "less"}));
        key(&mut view, keys);
        assert!(is_open(&mut view), "{keys}");
    }
}

#[test]
fn the_pane_cursor_moves_with_pane_move_and_is_marked() {
    let mut view = viewing();
    open(&mut view);
    assert!(rows(&mut view)[0].starts_with(">document"));
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "next"}))["index"],
        1
    );
    let shown = rows(&mut view);
    assert_eq!(heading(&shown[0]), "document");
    assert!(shown[1].starts_with(">"), "{shown:#?}");
    assert_eq!(ok(&mut view, "pane.move", json!({"index": 0}))["index"], 0);
    let last = ok(&mut view, "pane.move", json!({"index": -1}))["index"]
        .as_u64()
        .unwrap();
    assert!(last > 50);
    assert_eq!(
        ok(&mut view, "pane.move", json!({"index": 9999}))["index"],
        last
    );
}

#[test]
fn filter_narrows_the_rows_to_the_matching_text_and_keeps_their_heading() {
    let mut view = viewing();
    open(&mut view);
    let whole = rows(&mut view).len();
    ok(&mut view, "pane.filter", json!({"text": "PANE.TOGGLE"}));
    let shown = rows(&mut view);
    assert!(shown.len() < whole);
    assert!(shown.iter().any(|r| r.contains("pane.toggle name=help")));
    assert!(
        shown.iter().all(|r| {
            CONTEXTS.contains(&heading(r)) || r.to_lowercase().contains("pane.toggle")
        }),
        "{shown:#?}"
    );
    ok(&mut view, "pane.filter", json!({"text": ""}));
    assert_eq!(rows(&mut view).len(), whole);
}

#[test]
fn find_moves_the_pane_cursor_and_reports_no_match() {
    let mut view = viewing();
    open(&mut view);
    let found = ok(
        &mut view,
        "pane.find",
        json!({"text": "pane.toggle name=history"}),
    );
    let at = found["index"].as_u64().unwrap();
    assert_eq!(
        ok(&mut view, "pane.move", json!({"index": at}))["index"],
        at
    );
    let marked: Vec<String> = rows(&mut view)
        .into_iter()
        .filter(|r| r.starts_with('>'))
        .collect();
    assert_eq!(marked.len(), 1);
    assert!(marked[0].contains("pane.toggle name=history"), "{marked:?}");
    let error = dispatch(&mut view, "pane.find", json!({"text": "zzzz no such text"})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn slash_in_the_pane_searches_the_pane_and_leaves_the_search_of_the_document_alone() {
    let mut view = viewing();
    ok(&mut view, "search.start", json!({"pattern": "row"}));
    ok(&mut view, "search.accept", json!({}));
    let before = ok(&mut view, "search.matches", json!({}));
    assert!(!before["matches"].as_array().unwrap().is_empty());
    open(&mut view);
    let fed = key(&mut view, "/");
    assert!(fed.to_string().contains("kind=find"), "{fed}");
    insert(&mut view, "scroll");
    key(&mut view, "enter");
    let marked: Vec<String> = rows(&mut view)
        .into_iter()
        .filter(|r| r.starts_with('>'))
        .collect();
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert!(marked[0].to_lowercase().contains("scroll"), "{marked:?}");
    assert_eq!(ok(&mut view, "search.matches", json!({})), before);
}

/// The row of the marked line on screen, with the rows of the pane's
/// body: the lines of `view.render` from below the title to above the
/// status line.
fn marked_on_screen(view: &mut EventLoop, height: usize) -> (usize, usize) {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    let body: Vec<usize> = (2..height - 1).collect();
    let at = body
        .iter()
        .position(|&y| lines[y].starts_with('>'))
        .expect("a marked row on screen");
    (at, body.len())
}

#[test]
fn filter_keeps_one_heading_for_each_context_with_a_match() {
    let mut view = viewing();
    open(&mut view);
    ok(&mut view, "pane.filter", json!({"text": "pane."}));
    let shown = rows(&mut view);
    let headings: Vec<&str> = shown
        .iter()
        .map(|r| heading(r))
        .filter(|r| CONTEXTS.contains(r))
        .collect();
    assert!(headings.contains(&"document"), "{shown:#?}");
    let mut once = headings.clone();
    once.dedup();
    assert_eq!(headings, once, "{shown:#?}");
    // Each heading is followed by a row, the first one of its context.
    for (i, row) in shown.iter().enumerate() {
        if CONTEXTS.contains(&heading(row)) {
            let next = shown.get(i + 1).expect("a row after the heading");
            assert!(!CONTEXTS.contains(&heading(next)), "{shown:#?}");
        }
    }
    let rows_of_document = shown
        .iter()
        .skip(1)
        .take_while(|r| !CONTEXTS.contains(&heading(r)))
        .count();
    assert!(rows_of_document > 1, "{shown:#?}");
}

#[test]
fn filter_keeps_the_cursor_on_the_line_it_is_on_when_that_still_matches() {
    let mut view = viewing();
    open(&mut view);
    let found = ok(
        &mut view,
        "pane.find",
        json!({"text": "pane.toggle name=history"}),
    );
    assert!(found["index"].as_u64().unwrap() > 2);
    ok(&mut view, "pane.filter", json!({"text": "pane.toggle"}));
    let marked: Vec<String> = rows(&mut view)
        .into_iter()
        .filter(|r| r.starts_with('>'))
        .collect();
    assert_eq!(marked.len(), 1, "{marked:?}");
    assert!(marked[0].contains("pane.toggle name=history"), "{marked:?}");
}

#[test]
fn find_goes_on_from_the_cursor_in_either_direction() {
    let mut view = viewing();
    open(&mut view);
    let first = ok(&mut view, "pane.find", json!({"text": "pane.toggle"}))["index"]
        .as_u64()
        .unwrap();
    let second = ok(&mut view, "pane.find", json!({"text": "pane.toggle"}))["index"]
        .as_u64()
        .unwrap();
    assert!(second > first, "{first} then {second}");
    let back = ok(
        &mut view,
        "pane.find",
        json!({"text": "pane.toggle", "direction": "prev"}),
    )["index"]
        .as_u64()
        .unwrap();
    assert_eq!(back, first);
}

#[test]
fn pane_move_counts_from_the_cursor() {
    let mut view = viewing();
    open(&mut view);
    for expected in 1..=3 {
        assert_eq!(
            ok(&mut view, "pane.move", json!({"direction": "next"}))["index"],
            expected
        );
    }
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "prev"}))["index"],
        2
    );
}

#[test]
fn focusing_the_open_pane_again_keeps_its_cursor() {
    let mut view = viewing();
    open(&mut view);
    ok(&mut view, "pane.move", json!({"index": 3}));
    ok(&mut view, "pane.focus", json!({"name": "help"}));
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "next"}))["index"],
        4
    );
}

#[test]
fn the_body_scrolls_to_keep_the_cursor_in_the_middle() {
    let height = 23;
    let mut view = viewing_sized(400, height);
    open(&mut view);
    ok(&mut view, "pane.move", json!({"index": 30}));
    let (at, body) = marked_on_screen(&mut view, usize::from(height));
    assert_eq!(body % 2, 0, "{body}");
    assert_eq!(at, body / 2, "{body} rows");
}

#[test]
fn the_cursor_line_alone_is_drawn_in_the_cursor_style() {
    let height = 23;
    let mut view = viewing_sized(400, height);
    open(&mut view);
    ok(&mut view, "pane.move", json!({"index": 3}));
    let (at, body) = marked_on_screen(&mut view, usize::from(height));
    let bold: Vec<bool> = (0..body)
        .map(|i| {
            view.front_end()
                .style_at(5, u16::try_from(i + 2).unwrap())
                .is_some_and(|style| style.bold)
        })
        .collect();
    let expected: Vec<bool> = (0..body).map(|i| i == at).collect();
    assert_eq!(bold, expected);
}
