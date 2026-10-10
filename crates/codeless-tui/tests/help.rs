//! The help on the virtual client: `help.open` shows the generated
//! `help` document in the document area (`docs/decisions.md`, P43), the
//! keys that open and leave it, and the `help` key context.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_core::help::{Binding, Entry, NO_DESCRIPTION, sections};
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Turn, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

/// A viewer of `width` by `height` on a text file of 30 rows.
fn viewing_sized(width: u16, height: u16) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-help-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.txt");
    let text: String = (1..=30).map(|n| format!("row {n}\n")).collect();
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

/// 80 columns by 12 rows: ten rows of document, so the file scrolls.
fn viewing() -> EventLoop {
    viewing_sized(80, 12)
}

fn send(event_loop: &mut EventLoop, method: &str, params: Value) -> (Turn, Result<Value, Value>) {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    let turn = event_loop.turn().unwrap();
    let result = answer
        .try_recv()
        .unwrap()
        .map_err(|error| serde_json::to_value(error).unwrap());
    (turn, result)
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    send(event_loop, method, params).1
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

/// The command strings `keys` ran.
fn ran(view: &mut EventLoop, keys: &str) -> Vec<String> {
    key(view, keys)["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

fn bind(view: &mut EventLoop, context: &str, keys: &str, command: &str) {
    ok(
        view,
        "keys.bind",
        json!({"context": context, "keys": keys, "command": command}),
    );
}

fn lines(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The rows of the document area, trimmed at the end.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let lines = lines(view);
    lines[1..lines.len() - 1]
        .iter()
        .map(|row| row.trim_end().to_owned())
        .collect()
}

fn kind(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["kind"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn in_help(view: &mut EventLoop) -> bool {
    kind(view) == "help"
}

fn context(view: &mut EventLoop) -> String {
    ok(view, "pane.list", json!({}))["context"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Where the view is: the document, the first line on screen and the
/// cursor's line.
fn place(view: &mut EventLoop) -> (String, Value, Value) {
    let path = ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let info = ok(view, "view.info", json!({}));
    (path, info["top"].clone(), info["cursor"].clone())
}

/// Scrolls the file, so that there is a line and a top to return to.
fn scrolled(view: &mut EventLoop) -> (String, Value, Value) {
    ok(view, "view.goto", json!({"target": "line", "value": 20}));
    ok(view, "view.scroll", json!({"unit": "line", "count": 3}));
    let at = place(view);
    assert_ne!(at.1, json!(0), "the file is scrolled: {at:?}");
    at
}

const CONTEXTS: [&str; 8] = [
    "document", "toc", "dir", "results", "prompt", "hints", "select", "help",
];

/// Every entry of the help, from the two commands it is generated from.
fn entries(view: &mut EventLoop) -> Vec<Entry> {
    let described: Vec<(String, String)> = ok(view, "rpc.discover", json!({}))["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["name"].as_str().unwrap().into(),
                m["description"].as_str().unwrap().into(),
            )
        })
        .collect();
    let contexts: Vec<(String, Vec<Binding>)> = CONTEXTS
        .iter()
        .map(|context| {
            let bindings = ok(view, "keys.effective", json!({ "context": context }))["bindings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["context"] == *context)
                .map(|b| Binding {
                    keys: b["keys"].as_str().unwrap().into(),
                    command: b["command"].as_str().unwrap().into(),
                    origin: b["origin"].as_str().unwrap().into(),
                })
                .collect();
            ((*context).to_owned(), bindings)
        })
        .collect();
    sections(&contexts, &described)
        .into_iter()
        .flat_map(|section| section.entries)
        .collect()
}

/// An entry as the reader sees it: keys, command string, summary and
/// origins, the code spans of the summary without their backticks.
fn shown(entry: &Entry) -> String {
    format!(
        "{} - {} - {} ({})",
        entry.keys.join(", "),
        entry.command,
        entry
            .summary
            .as_deref()
            .unwrap_or(NO_DESCRIPTION)
            .replace('`', ""),
        entry.origins.join(", ")
    )
}

/// `text` without its white space: what wrapping does not change.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

/// The whole help as drawn `width` columns wide, on a screen tall
/// enough to hold all of it, without white space.
fn drawn(width: u16) -> (String, Vec<Entry>) {
    let mut view = viewing_sized(width, 4000);
    let entries = entries(&mut view);
    key(&mut view, "f1");
    let rows = rows(&mut view);
    assert!(
        rows.last().is_some_and(String::is_empty),
        "the screen holds the whole help"
    );
    (squeezed(&rows.join("\n")), entries)
}

#[test]
fn at_80_columns_and_at_40_every_entry_is_drawn_whole() {
    for width in [80, 40] {
        let (drawn, entries) = drawn(width);
        assert!(entries.len() > 50, "{}", entries.len());
        for entry in &entries {
            let whole = squeezed(&shown(entry));
            assert!(drawn.contains(&whole), "{width} columns: {whole}");
        }
    }
}

#[test]
fn no_help_line_is_wider_than_the_document_area() {
    for width in [80, 40] {
        let mut view = viewing_sized(width, 24);
        key(&mut view, "f1");
        assert!(in_help(&mut view));
        // Nothing to scroll to sideways: the scroll stays at 0.
        ok(&mut view, "view.hscroll", json!({"count": 8}));
        assert_eq!(
            ok(&mut view, "view.info", json!({}))["hscroll"],
            0,
            "{width}"
        );
    }
}

#[test]
fn paging_down_reaches_the_end_of_the_last_entry() {
    for width in [80, 40] {
        let mut view = viewing_sized(width, 24);
        let last = entries(&mut view).pop().unwrap();
        key(&mut view, "f1");
        let mut top = json!(-1);
        let mut pages = 0;
        loop {
            let now = ok(&mut view, "view.info", json!({}))["top"].clone();
            if now == top {
                break;
            }
            top = now;
            pages += 1;
            key(&mut view, "pgdn");
        }
        assert!(pages > 3, "{pages} pages at {width} columns");
        let end = squeezed(&rows(&mut view).join("\n"));
        let tail = squeezed(&shown(&last));
        let tail = &tail[tail.len().saturating_sub(30)..];
        assert!(end.ends_with(tail), "{width} columns: {tail} at {end}");
    }
}

#[test]
fn a_literal_entry_shows_both_keys_of_an_alias_the_command_and_the_summary() {
    let mut view = viewing_sized(200, 400);
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert_eq!(shown[0], "# Keys", "{shown:#?}");
    assert!(
        shown
            .iter()
            .any(|row| row.contains("f1, g ? - help.open - Generates the help")),
        "{shown:#?}"
    );
}

#[test]
fn a_bound_command_that_rpc_discover_lacks_is_shown_as_undescribed() {
    let mut view = viewing_sized(200, 400);
    bind(&mut view, "document", "F", "nosuch.command a=1");
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert!(
        shown
            .iter()
            .any(|row| row.contains("F - nosuch.command a=1 - (no description) (user)")),
        "{shown:#?}"
    );
}

#[test]
fn a_user_binding_with_markdown_characters_is_drawn_as_written() {
    let mut view = viewing_sized(200, 400);
    let command = "config.get name=*a*_b_[c](d)<e>|f|`g`";
    bind(&mut view, "document", "*", command);
    bind(&mut view, "document", "_ `", "config.get name=**k**");
    bind(&mut view, "document", "[ <", "config.get name=<b>|</b>");
    key(&mut view, "f1");
    let shown = rows(&mut view);
    for whole in [
        format!("* - {command} - "),
        "_ ` - config.get name=**k** - ".to_owned(),
        "[ < - config.get name=<b>|</b> - ".to_owned(),
    ] {
        assert!(
            shown.iter().any(|row| row.contains(&whole)),
            "{whole}: {shown:#?}"
        );
    }
}

#[test]
fn f1_and_g_question_mark_open_help_and_the_same_key_returns_in_the_vi_profile() {
    for keys in ["f1", "g ?"] {
        let mut view = viewing();
        let left = scrolled(&mut view);
        assert_eq!(ran(&mut view, keys), ["help.open"], "{keys}");
        assert!(in_help(&mut view), "{keys}");
        assert_eq!(rows(&mut view)[0], "# Keys", "{keys}");
        assert_eq!(ran(&mut view, keys), ["nav.back"], "{keys} again");
        assert_eq!(place(&mut view), left, "{keys} again");
    }
}

#[test]
fn f1_opens_help_and_returns_in_the_emacs_profile() {
    // `ctrl-h m` is not bound: `ctrl-h` is `backspace` to a terminal and
    // the keymap lint reserves it, so it cannot start a sequence.
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "emacs"}));
    let left = scrolled(&mut view);
    key(&mut view, "f1");
    assert!(in_help(&mut view));
    key(&mut view, "f1");
    assert_eq!(place(&mut view), left);
}

#[test]
fn f1_h_and_capital_h_open_help_and_return_in_the_less_profile() {
    for keys in ["f1", "h", "H"] {
        let mut view = viewing();
        ok(&mut view, "keys.profile", json!({"name": "less"}));
        let left = scrolled(&mut view);
        key(&mut view, keys);
        assert!(in_help(&mut view), "{keys}");
        key(&mut view, keys);
        assert_eq!(place(&mut view), left, "{keys} again");
    }
}

#[test]
fn q_in_help_goes_back_and_a_second_q_closes_the_session() {
    for profile in ["vi", "emacs", "less"] {
        let mut view = viewing();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        let left = scrolled(&mut view);
        key(&mut view, "f1");
        let (turn, fed) = send(&mut view, "keys.feed", json!({"keys": "q"}));
        assert_eq!(turn, Turn::Continue, "{profile}");
        assert_eq!(fed.unwrap()["dispatched"][0]["command"], "nav.back");
        assert_eq!(place(&mut view), left, "{profile}");
        let (turn, fed) = send(&mut view, "keys.feed", json!({"keys": "q"}));
        assert_eq!(fed.unwrap()["dispatched"][0]["command"], "session.close");
        assert_eq!(turn, Turn::Closed, "{profile}");
    }
}

#[test]
fn going_back_in_the_history_leaves_help_and_forward_shows_it_again() {
    let mut view = viewing();
    let left = scrolled(&mut view);
    key(&mut view, "f1");
    key(&mut view, "pgdn");
    let in_the_help = place(&mut view);
    assert_eq!(ran(&mut view, "left"), ["nav.back"]);
    assert_eq!(place(&mut view), left);
    key(&mut view, "right");
    // The session keeps source lines: the top is the first row of the
    // entry that was on top, wherever in its wrapped rows the view was.
    let again = place(&mut view);
    assert_eq!((again.0, again.2), (in_the_help.0, in_the_help.2));
}

#[test]
fn the_keys_of_the_document_work_in_the_help() {
    let mut view = viewing();
    key(&mut view, "f1");
    let before = place(&mut view);
    assert_eq!(ran(&mut view, "j"), ["view.scroll unit=line"]);
    assert_ne!(place(&mut view), before);
    assert_eq!(ran(&mut view, "G"), ["view.goto target=line"]);
    assert!(rows(&mut view).join("\n").contains("help"));
}

#[test]
fn slash_searches_the_help_and_finds_a_command_name() {
    let mut view = viewing_sized(80, 24);
    key(&mut view, "f1");
    assert!(!rows(&mut view).join("\n").contains("name=history"));
    let fed = key(&mut view, "/");
    assert!(fed.to_string().contains("kind=search"), "{fed}");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "pane.toggle name=history"}),
    );
    key(&mut view, "enter");
    assert!(in_help(&mut view));
    let matches = ok(&mut view, "search.matches", json!({}));
    assert_eq!(matches["matches"].as_array().unwrap().len(), 1, "{matches}");
    assert!(
        rows(&mut view)
            .join("\n")
            .contains("pane.toggle name=history")
    );
}

#[test]
fn the_key_context_is_help_while_the_document_area_shows_the_help_and_has_focus() {
    let mut view = viewing();
    assert_eq!(context(&mut view), "document");
    key(&mut view, "f1");
    assert_eq!(context(&mut view), "help");
    // A pane with focus has its own context; back on the help, `help`.
    key(&mut view, "t");
    assert_eq!(context(&mut view), "toc");
    key(&mut view, "esc");
    assert_eq!(context(&mut view), "help");
    key(&mut view, "t");
    key(&mut view, "q");
    assert!(!in_help(&mut view));
    assert_eq!(context(&mut view), "document");
}

#[test]
fn a_user_binding_in_the_help_context_works_in_the_help_only() {
    let mut view = viewing();
    bind(&mut view, "help", "z", "view.goto target=bottom");
    assert_eq!(ran(&mut view, "z"), Vec::<String>::new());
    key(&mut view, "f1");
    assert_eq!(ran(&mut view, "z"), ["view.goto target=bottom"]);
}

#[test]
fn opening_help_with_a_pane_focused_shows_it_in_the_document_area() {
    let mut view = viewing();
    key(&mut view, "t");
    assert_eq!(context(&mut view), "toc");
    assert_eq!(ran(&mut view, "f1"), ["help.open"]);
    assert!(in_help(&mut view));
    let shown = lines(&mut view);
    assert!(shown[1].contains("# Keys"), "{shown:#?}");
}

#[test]
fn help_is_not_a_pane() {
    let mut view = viewing();
    for method in ["pane.toggle", "pane.open", "pane.close"] {
        let error = dispatch(&mut view, method, json!({"name": "help"})).unwrap_err();
        assert_eq!(error["code"], -32602, "{method}: {error}");
        assert_eq!(error["data"]["kind"], "pane.unknown", "{method}: {error}");
    }
    assert!(!in_help(&mut view));
}

#[test]
fn opening_help_again_shows_a_rebound_key() {
    let mut view = viewing_sized(200, 400);
    key(&mut view, "f1");
    key(&mut view, "q");
    bind(&mut view, "document", "z", "search.next");
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert!(
        shown
            .iter()
            .any(|row| row.contains("n, z - search.next - ")),
        "{shown:#?}"
    );
}
