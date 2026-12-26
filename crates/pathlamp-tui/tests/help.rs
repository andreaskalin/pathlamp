//! The help on the virtual client: `help.open` shows the generated
//! `help` document in the document area (`docs/decisions.md`, P43), the
//! keys that open and leave it, and the `help` key context.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::help::{Binding, Entry, NO_DESCRIPTION, sections};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Turn, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

/// A viewer of `width` by `height` on a text file of 30 rows.
fn viewing_sized(width: u16, height: u16) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-help-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join("doc.txt");
    let text: String = (1..=30).map(|n| format!("row {n}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size { width, height };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

/// 80 columns by 12 rows: ten rows of document, so the file scrolls.
fn viewing() -> (EventLoop, tempfile::TempDir) {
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

/// The first row of the help opened from a document in the vi profile.
const TITLE: &str = "Keys: document, vi · q, f1 or g ?: back · space: all keys";

const CONTEXTS: [&str; 12] = [
    "document", "toc", "dir", "results", "prompt", "hints", "ask", "select", "help", "cursor",
    "record", "link",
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
                    label: b["label"].as_str().map(Into::into),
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

/// An entry as the reader sees it: keys, label if any, command string,
/// summary and origins, the code spans of the summary without their
/// backticks.
fn shown(entry: &Entry) -> String {
    let label = entry
        .label
        .as_ref()
        .map_or(String::new(), |label| format!("{label} - "));
    format!(
        "{} - {label}{} - {} ({})",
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
    let (mut view, _tmp) = viewing_sized(width, 4000);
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
        let (mut view, _tmp) = viewing_sized(width, 24);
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
        let (mut view, _tmp) = viewing_sized(width, 24);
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
        let closing = squeezed("The keys of document work here too, unless bound above.");
        assert!(
            // The last context, `link`, has no keys in the vi profile.
            end.ends_with(&format!("{tail}{closing}##linkNobindings.{closing}")),
            "{width} columns: {tail} at {end}"
        );
    }
}

#[test]
fn a_literal_entry_shows_both_keys_of_an_alias_the_command_and_the_summary() {
    let (mut view, _tmp) = viewing_sized(200, 400);
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert_eq!(shown[0], TITLE, "{shown:#?}");
    assert!(
        shown
            .iter()
            .any(|row| row.contains("f1, g ? - help - help.open - Generates the help")),
        "{shown:#?}"
    );
}

#[test]
fn a_bound_command_that_rpc_discover_lacks_is_shown_as_undescribed() {
    let (mut view, _tmp) = viewing_sized(200, 400);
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
    let (mut view, _tmp) = viewing_sized(200, 400);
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
        let (mut view, _tmp) = viewing();
        let left = scrolled(&mut view);
        assert_eq!(ran(&mut view, keys), ["help.open"], "{keys}");
        assert!(in_help(&mut view), "{keys}");
        assert_eq!(rows(&mut view)[0], TITLE, "{keys}");
        assert_eq!(ran(&mut view, keys), ["nav.back"], "{keys} again");
        assert_eq!(place(&mut view), left, "{keys} again");
    }
}

#[test]
fn f1_opens_help_and_returns_in_the_emacs_profile() {
    // `ctrl-h m` is not bound: `ctrl-h` is `backspace` to a terminal and
    // the keymap lint reserves it, so it cannot start a sequence.
    let (mut view, _tmp) = viewing();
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
        let (mut view, _tmp) = viewing();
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
        let (mut view, _tmp) = viewing();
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
    let (mut view, _tmp) = viewing();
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
    let (mut view, _tmp) = viewing();
    key(&mut view, "f1");
    let before = place(&mut view);
    assert_eq!(ran(&mut view, "j"), ["view.scroll unit=line"]);
    assert_ne!(place(&mut view), before);
    assert_eq!(ran(&mut view, "G"), ["view.goto target=line"]);
    assert!(
        rows(&mut view)
            .join("\n")
            .contains("The keys of document work here too"),
        "the end of the help's last section"
    );
}

#[test]
fn slash_searches_the_help_and_finds_a_command_name() {
    let (mut view, _tmp) = viewing_sized(80, 24);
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
    let (mut view, _tmp) = viewing();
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
    let (mut view, _tmp) = viewing();
    bind(&mut view, "help", "z", "view.goto target=bottom");
    assert_eq!(ran(&mut view, "z"), Vec::<String>::new());
    key(&mut view, "f1");
    assert_eq!(ran(&mut view, "z"), ["view.goto target=bottom"]);
}

#[test]
fn opening_help_with_a_pane_focused_shows_it_in_the_document_area() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "t");
    assert_eq!(context(&mut view), "toc");
    assert_eq!(ran(&mut view, "f1"), ["help.open"]);
    assert!(in_help(&mut view));
    let shown = lines(&mut view);
    assert!(shown[1].contains("Keys: toc, vi"), "{shown:#?}");
}

#[test]
fn help_is_not_a_pane() {
    let (mut view, _tmp) = viewing();
    for method in ["pane.toggle", "pane.open", "pane.close"] {
        let error = dispatch(&mut view, method, json!({"name": "help"})).unwrap_err();
        assert_eq!(error["code"], -32602, "{method}: {error}");
        assert_eq!(error["data"]["kind"], "pane.unknown", "{method}: {error}");
    }
    assert!(!in_help(&mut view));
}

#[test]
fn opening_help_again_shows_a_rebound_key() {
    let (mut view, _tmp) = viewing_sized(200, 400);
    key(&mut view, "f1");
    key(&mut view, "q");
    bind(&mut view, "document", "z", "search.next");
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert!(
        shown
            .iter()
            .any(|row| row.contains("n, z - next match - search.next - ")),
        "{shown:#?}"
    );
}

/// The text of spans, without its markup.
fn plain(spans: &Value) -> String {
    spans
        .as_array()
        .into_iter()
        .flatten()
        .map(|span| match span.get("children") {
            Some(children) => plain(children),
            None => span["text"].as_str().unwrap_or_default().to_owned(),
        })
        .collect()
}

/// The key sheet of the help the session holds: the cells of its table
/// read down each pair of columns in turn, empty pairs left out, as
/// `(key, what it does)` (a block's title has no key), and how many
/// pairs of columns the table has.
fn sheet(view: &mut EventLoop) -> (Vec<(String, String)>, usize) {
    let blocks = ok(view, "doc.blocks", json!({}))["blocks"].clone();
    let table = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "table")
        .expect("the help has a sheet")
        .clone();
    let rows = table["rows"].as_array().unwrap();
    let pairs = rows[0].as_array().unwrap().len() / 2;
    let mut out = Vec::new();
    for pair in 0..pairs {
        for row in rows {
            let (key, text) = (plain(&row[2 * pair]), plain(&row[2 * pair + 1]));
            if !(key.is_empty() && text.is_empty()) {
                out.push((key, text));
            }
        }
    }
    (out, pairs)
}

/// How many pairs of columns the sheet of the help has.
fn pairs(view: &mut EventLoop) -> usize {
    sheet(view).1
}

/// The pairs of cells (key, what it does) on the screen: the rows of
/// the document area that are table rows, cut at the column separators.
fn on_screen(view: &mut EventLoop) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for row in rows(view) {
        if !row.contains('│') {
            continue;
        }
        let cells: Vec<&str> = row.split('│').map(str::trim).collect();
        for pair in cells.chunks(2) {
            let text = pair.get(1).copied().unwrap_or_default();
            if !(pair[0].is_empty() && text.is_empty()) {
                out.push((pair[0].to_owned(), text.to_owned()));
            }
        }
    }
    out
}

fn revision(view: &mut EventLoop) -> u64 {
    ok(view, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap()
}

fn resize(view: &mut EventLoop, width: u16, height: u16) {
    ok(
        view,
        "view.resize",
        json!({"width": width, "height": height}),
    );
}

const GROUPS: [&str; 7] = [
    "Move",
    "Search",
    "Links & history",
    "Panes",
    "Select",
    "View",
    "Session",
];

/// The pairs of cells on the screen as `on_screen` has them, with the
/// rows an entry wraps onto joined to it: a row with no key whose text
/// is not the name of a group continues the entry above it in its
/// column. An entry cut off by the screen's end stays cut.
fn entries_on_screen(view: &mut EventLoop) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut last: Vec<Option<usize>> = Vec::new();
    for row in rows(view) {
        if !row.contains('│') {
            continue;
        }
        let cells: Vec<&str> = row.split('│').map(str::trim).collect();
        for (column, pair) in cells.chunks(2).enumerate() {
            let text = pair.get(1).copied().unwrap_or_default();
            if last.len() <= column {
                last.resize(column + 1, None);
            }
            if pair[0].is_empty() && text.is_empty() {
                continue;
            }
            let continues = |entry: usize, out: &[(String, String)]| {
                let (key, above) = &out[entry];
                if key.is_empty() {
                    let joined = format!("{above} {text}");
                    GROUPS.iter().any(|group| group.starts_with(&joined))
                } else {
                    !GROUPS.iter().any(|group| group.starts_with(text))
                }
            };
            match last[column] {
                Some(entry) if pair[0].is_empty() && continues(entry, &out) => {
                    out[entry].1.push(' ');
                    out[entry].1.push_str(text);
                }
                _ => {
                    last[column] = Some(out.len());
                    out.push((pair[0].to_owned(), text.to_owned()));
                }
            }
        }
    }
    out
}

/// The keys of the entries of `entries` that are not on `screen`, whole:
/// the key and all of its text (`entries_on_screen`), so that an entry
/// whose description is cut off is below it, and a key that appears
/// twice is matched with its own text.
fn below_the_screen<'a>(
    entries: &'a [(String, String)],
    screen: &[(String, String)],
) -> Vec<&'a str> {
    entries
        .iter()
        .filter(|entry| !entry.0.is_empty() && !screen.contains(entry))
        .map(|(key, _)| key.as_str())
        .collect()
}

/// The vi sheet has 58 entries, more than 80x24 holds: the
/// Session group is wholly below the first screen with `[ [`, `}`, `{`,
/// `g d`, `g r`, `f`, `H`, `L`, the marks keys, `r`, `#`, `M` and `x`,
/// nineteen entries in all (P56: 80x24 does not constrain it).
#[test]
fn at_80x24_in_the_vi_profile_six_groups_and_all_but_nineteen_entries_are_on_the_first_screen() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    let (entries, pairs) = sheet(&mut view);
    assert_eq!(pairs, 3);
    assert_eq!(entries.len(), 58 + 7);
    assert_eq!(ok(&mut view, "view.info", json!({}))["top"], 0);
    let shown = rows(&mut view);
    assert_eq!(shown[0], TITLE, "{shown:#?}");
    let screen = entries_on_screen(&mut view);
    for group in &GROUPS[..6] {
        assert!(
            screen.contains(&(String::new(), (*group).to_owned())),
            "{group}: {shown:#?}"
        );
    }
    assert!(
        !screen.contains(&(String::new(), "Session".to_owned())),
        "{shown:#?}"
    );
    assert_eq!(
        below_the_screen(&entries, &screen),
        [
            "[ [", "}", "{", "g d", "g r", "f", "H", "L", "m <char>", "' <char>", "r", "#", "M",
            "x", ":", "E", "ctrl-z", "q", "f1"
        ],
        "{shown:#?}"
    );
    assert!(screen.contains(&("j".to_owned(), "line down".to_owned())));
    assert!(screen.contains(&("t".to_owned(), "table of contents".to_owned())));
}

/// At 80x26 six groups are on the first screen, and the Session group
/// and eleven entries of the others (`}`, `{`, `g r`, `f`, `H`, `L`, the
/// two marks keys, `#`, `M` and `x`) are below it.
#[test]
fn at_80x26_in_the_vi_profile_six_groups_and_all_but_sixteen_entries_are_on_the_first_screen() {
    let (mut view, _tmp) = viewing_sized(80, 26);
    key(&mut view, "f1");
    let (entries, pairs) = sheet(&mut view);
    assert_eq!(pairs, 3);
    assert_eq!(ok(&mut view, "view.info", json!({}))["top"], 0);
    let shown = rows(&mut view);
    let screen = entries_on_screen(&mut view);
    for group in &GROUPS[..6] {
        assert!(
            screen.contains(&(String::new(), (*group).to_owned())),
            "{group}: {shown:#?}"
        );
    }
    assert_eq!(
        below_the_screen(&entries, &screen),
        [
            "}", "{", "g r", "f", "H", "L", "m <char>", "' <char>", "#", "M", "x", ":", "E",
            "ctrl-z", "q", "f1"
        ],
        "{shown:#?}"
    );
}

#[test]
fn the_viewer_asks_for_a_column_per_26_columns_of_the_document_area() {
    for (width, columns) in [
        (25, 1),
        (40, 1),
        (51, 1),
        (52, 2),
        (80, 3),
        (104, 4),
        (200, 4),
    ] {
        let (mut view, _tmp) = viewing_sized(width, 24);
        key(&mut view, "f1");
        assert_eq!(pairs(&mut view), columns, "{width} columns");
    }
}

#[test]
fn at_40_columns_the_sheet_is_one_column_and_no_entry_is_cut_and_at_80_it_is_three() {
    let (mut view, _tmp) = viewing_sized(40, 200);
    key(&mut view, "f1");
    let (entries, pairs) = sheet(&mut view);
    assert_eq!(pairs, 1);
    let screen = on_screen(&mut view);
    for entry in &entries {
        assert!(screen.contains(entry), "{entry:?}: {screen:#?}");
    }
    ok(&mut view, "view.hscroll", json!({"count": 8}));
    assert_eq!(ok(&mut view, "view.info", json!({}))["hscroll"], 0);
    resize(&mut view, 80, 200);
    let (wide, pairs) = sheet(&mut view);
    assert_eq!(pairs, 3);
    assert_eq!(wide, entries);
    // An entry may wrap in a narrower column (`go to definition` does at
    // 80 columns); it is not cut: all of its text is on the screen.
    let screen = entries_on_screen(&mut view);
    assert_eq!(below_the_screen(&entries, &screen), <[&str; 0]>::default());
}

#[test]
fn a_resize_that_changes_the_columns_opens_the_help_again_in_place_and_one_q_returns() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    let left = scrolled(&mut view);
    key(&mut view, "f1");
    let first = revision(&mut view);
    resize(&mut view, 40, 24);
    assert!(in_help(&mut view));
    assert_eq!(pairs(&mut view), 1);
    assert_eq!(context(&mut view), "help");
    resize(&mut view, 80, 24);
    assert_eq!(pairs(&mut view), 3);
    assert!(revision(&mut view) > first);
    assert_eq!(rows(&mut view)[0], TITLE);
    assert_eq!(ran(&mut view, "q"), ["nav.back"]);
    assert_eq!(place(&mut view), left);
}

#[test]
fn a_terminal_resize_that_changes_the_columns_opens_the_help_again() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    let left = scrolled(&mut view);
    key(&mut view, "f1");
    assert_eq!(pairs(&mut view), 3);
    view.sender()
        .send(Event::Resize(Size {
            width: 40,
            height: 24,
        }))
        .unwrap();
    view.turn().unwrap();
    assert_eq!(pairs(&mut view), 1);
    let screen = on_screen(&mut view);
    assert!(
        screen.contains(&("j".to_owned(), "line down".to_owned())),
        "the screen shows the new sheet: {screen:#?}"
    );
    key(&mut view, "q");
    assert_eq!(place(&mut view), left);
}

#[test]
fn a_resize_that_keeps_the_columns_does_not_open_the_help_again() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    let first = revision(&mut view);
    resize(&mut view, 90, 30);
    key(&mut view, "j");
    assert_eq!(revision(&mut view), first);
    // Going back and forward shows the same help again.
    key(&mut view, "q");
    key(&mut view, "right");
    assert!(in_help(&mut view));
    assert_eq!(revision(&mut view), first);
}

#[test]
fn a_pane_that_takes_columns_from_the_help_changes_the_sheets_columns() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    assert_eq!(pairs(&mut view), 3);
    key(&mut view, "t");
    assert_eq!(pairs(&mut view), 1, "48 columns are left");
    key(&mut view, "t");
    assert_eq!(pairs(&mut view), 3);
    key(&mut view, "q");
    assert!(!in_help(&mut view), "one q leaves");
}

#[test]
fn the_reading_position_in_the_help_survives_a_resize() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 40}),
    );
    let line = |view: &mut EventLoop| {
        ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone()
    };
    assert_eq!(line(&mut view), 40);
    resize(&mut view, 40, 24);
    assert_eq!(pairs(&mut view), 1);
    assert_eq!(line(&mut view), 40);
}

#[test]
fn help_opened_by_command_is_laid_out_for_the_viewers_width_too() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    ok(&mut view, "help.open", json!({}));
    assert_eq!(pairs(&mut view), 3);
    ok(&mut view, "nav.back", json!({}));
    ok(
        &mut view,
        "help.open",
        json!({"columns": 1, "context": "dir"}),
    );
    assert_eq!(pairs(&mut view), 3, "the width is the client's");
    assert!(
        rows(&mut view)[0].starts_with("Keys: dir, vi"),
        "the context asked for is kept"
    );
}

#[test]
fn with_the_toc_focused_the_help_lists_the_tocs_keys_first_and_names_it() {
    let (mut view, _tmp) = viewing_sized(120, 24);
    key(&mut view, "t");
    assert_eq!(context(&mut view), "toc");
    key(&mut view, "f1");
    let shown = lines(&mut view);
    assert!(shown[1].contains("Keys: toc, vi · "), "{shown:#?}");
    let (entries, _) = sheet(&mut view);
    assert_eq!(entries[0], (String::new(), "toc keys".to_owned()));
    assert_eq!(entries[1], ("j".to_owned(), "next heading".to_owned()));
    assert!(entries.contains(&(String::new(), "Move".to_owned())));
    assert!(
        shown
            .iter()
            .any(|row| row.contains(" h ") && row.contains("│ collapse")),
        "{shown:#?}"
    );
}

#[test]
fn in_the_less_profile_the_sheet_has_no_panes_group_and_names_less() {
    let (mut view, _tmp) = viewing_sized(80, 26);
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    key(&mut view, "f1");
    let shown = rows(&mut view);
    assert!(
        shown[0].starts_with("Keys: document, less · "),
        "{shown:#?}"
    );
    let (entries, _) = sheet(&mut view);
    assert!(!entries.contains(&(String::new(), "Panes".to_owned())));
    let screen = on_screen(&mut view);
    assert!(screen.contains(&(String::new(), "Move".to_owned())));
    assert!(!screen.iter().any(|(_, text)| text == "Panes"));
    for entry in &entries {
        assert!(screen.contains(entry), "{entry:?}: {shown:#?}");
    }
}

#[test]
fn a_rebound_search_next_shows_its_new_key_and_unbound_it_has_no_entry() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    assert!(on_screen(&mut view).contains(&("n".to_owned(), "next match".to_owned())));
    key(&mut view, "q");
    bind(&mut view, "document", "z", "search.next");
    key(&mut view, "f1");
    let screen = on_screen(&mut view);
    assert!(
        screen.contains(&("z".to_owned(), "next match".to_owned())),
        "{screen:#?}"
    );
    key(&mut view, "q");
    for keys in ["z", "n"] {
        ok(
            &mut view,
            "keys.unbind",
            json!({"context": "document", "keys": keys}),
        );
    }
    key(&mut view, "f1");
    let screen = on_screen(&mut view);
    assert!(
        !screen.iter().any(|(_, text)| text == "next match"),
        "{screen:#?}"
    );
    assert!(screen.contains(&("N".to_owned(), "previous match".to_owned())));
}

#[test]
fn paging_down_from_the_sheet_reaches_the_reference() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    assert!(!rows(&mut view).join("\n").contains("All keys"));
    assert_eq!(ran(&mut view, "space"), ["view.scroll unit=page"]);
    let shown = rows(&mut view).join("\n");
    assert!(shown.contains("# All keys"), "{shown}");
    assert!(shown.contains("## document"), "{shown}");
    assert!(
        shown.contains(" - config.toggle name=view.line_numbers - "),
        "an entry of the reference: {shown}"
    );
}

/// Searches for `text` with `/` and accepts; the source lines of the
/// matches.
fn search(view: &mut EventLoop, text: &str) -> Vec<u64> {
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
    key(view, "enter");
    ok(view, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["range"]["start"]["line"].as_u64().unwrap())
        .collect()
}

#[test]
fn slash_finds_a_label_on_the_sheet_and_in_the_reference_and_a_command_name_in_the_reference() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    let reference = ok(&mut view, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .lines()
        .position(|l| l == "# All keys")
        .unwrap() as u64
        + 1;
    let label = search(&mut view, "half page down");
    assert_eq!(label.len(), 2, "{label:?}");
    assert!(label[0] < reference, "on the sheet");
    assert!(label[1] > reference, "in the reference");
    assert!(in_help(&mut view));
    assert!(rows(&mut view).join("\n").contains("half page down"));
    let command = search(&mut view, "view.scroll unit=half_page count=-1");
    assert_eq!(command.len(), 1, "{command:?}");
    assert!(command[0] > reference, "in the reference");
    assert!(
        rows(&mut view)
            .join("\n")
            .contains("view.scroll unit=half_page count=-1")
    );
}

/// The columns of the directory pane, 32 wide, row by row.
fn dir_pane(view: &mut EventLoop) -> Vec<String> {
    let shown = lines(view);
    shown[1..shown.len() - 1]
        .iter()
        .map(|row| row.chars().take(32).collect())
        .collect()
}

#[test]
fn help_from_the_focused_dir_pane_returns_focus_to_the_document_first_and_q_shows_the_file() {
    let (mut view, _tmp) = viewing_sized(120, 24);
    let left = scrolled(&mut view);
    key(&mut view, "-");
    assert_eq!(context(&mut view), "dir");
    assert_eq!(kind(&mut view), "directory");
    let listing = dir_pane(&mut view);
    assert!(listing.join("\n").contains("doc.txt"), "{listing:#?}");
    assert_eq!(ran(&mut view, "f1"), ["help.open"]);
    assert!(in_help(&mut view));
    assert_eq!(context(&mut view), "help");
    let shown = lines(&mut view);
    assert!(shown[1].contains("Keys: dir, vi · "), "{shown:#?}");
    assert_eq!(dir_pane(&mut view), listing, "the pane keeps its listing");
    let (entries, _) = sheet(&mut view);
    assert_eq!(entries[0], (String::new(), "dir keys".to_owned()));
    assert_eq!(ran(&mut view, "q"), ["nav.back"]);
    assert_eq!(place(&mut view), left, "the file, where it was left");
    assert_eq!(context(&mut view), "document");
    let shown = lines(&mut view);
    assert!(
        shown.iter().any(|row| row.contains("row 20")),
        "the area shows the file, not the help: {shown:#?}"
    );
    assert!(!shown.join("\n").contains("Keys: "), "{shown:#?}");
    assert_eq!(dir_pane(&mut view), listing, "the pane as it was");
    let panes = ok(&mut view, "pane.list", json!({}));
    assert_eq!(panes["panes"][0]["name"], "dir", "{panes}");
    // The directory is one step back, as after `esc` in the pane.
    assert_eq!(ran(&mut view, "H"), ["nav.back"]);
    assert_eq!(kind(&mut view), "directory");
    assert_eq!(context(&mut view), "dir");
}

#[test]
fn leaving_the_dir_pane_with_esc_and_opening_help_is_what_help_from_the_pane_does() {
    let history = |view: &mut EventLoop| ok(view, "nav.history", json!({}));
    let (mut by_esc, _tmp) = viewing_sized(120, 24);
    scrolled(&mut by_esc);
    key(&mut by_esc, "-");
    key(&mut by_esc, "esc");
    key(&mut by_esc, "f1");
    let (mut direct, _tmp) = viewing_sized(120, 24);
    scrolled(&mut direct);
    key(&mut direct, "-");
    key(&mut direct, "f1");
    let kinds = |list: Value| -> Vec<String> {
        list["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let path = e["location"]["path"].as_str().unwrap();
                match path.rsplit('/').next().unwrap_or_default() {
                    name @ ("doc.txt" | "help:keys") => name.to_owned(),
                    _ => "the directory".to_owned(),
                }
            })
            .collect()
    };
    let expected = kinds(history(&mut by_esc));
    assert_eq!(kinds(history(&mut direct)), expected);
    assert_eq!(expected.last().map(String::as_str), Some("help:keys"));
    assert_eq!(
        expected.len(),
        4,
        "file, directory, file, help: {expected:?}"
    );
}

/// The document area of the vi sheet at 80x24: a link changes the style
/// of its text, not its width. With 58 entries the Session group
/// and the last entries of the columns are below the screen.
const VI_SHEET_AT_80X24: [&str; 22] = [
    "Keys: document, vi · q, f1 or g ?: back · space: all keys",
    "",
    "       │ Move            │          │ Search         │        │ Panes",
    "───────┼─────────────────┼──────────┼────────────────┼────────┼─────────────────",
    " j     │ line down       │ /        │ search forward │ t      │ table of",
    "       │                 │          │                │        │ contents",
    " k     │ line up         │ ?        │ search         │ -      │ directory pane",
    "       │                 │          │ backward       │        │",
    " space │ page down       │ n        │ next match     │ g h    │ history",
    " b     │ page up         │ N        │ previous match │ T      │ show contents",
    " d     │ half page down  │ esc      │ clear search   │ w      │ next pane",
    " u     │ half page up    │ g /      │ search project │        │ Select",
    " .     │ scroll right    │ g f      │ find file      │ v      │ cursor mode",
    " ,     │ scroll left     │ g t      │ find heading   │ V      │ select lines",
    " home  │ top             │ g n      │ next result    │ Y      │ copy line",
    " end   │ bottom          │ g p      │ previous       │ g y    │ copy location",
    "       │                 │          │ result         │        │",
    " G     │ go to line      │          │ Links &        │ S      │ send selection",
    "       │                 │          │ history        │        │",
    " g g   │ first line      │ tab      │ next link      │        │ View",
    " %     │ go to percent   │ F        │ previous link  │ W      │ toggle wrap",
    " ] ]   │ next heading    │ enter    │ follow link    │ =      │ toggle format",
];

#[test]
fn the_vi_sheet_at_80x24_is_drawn_character_for_character_with_session_below_the_screen() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    key(&mut view, "f1");
    assert_eq!(rows(&mut view), VI_SHEET_AT_80X24);
}

#[test]
fn f1_from_the_cursor_mode_shows_the_modes_keys_first_and_leaves_the_mode() {
    let (mut view, _tmp) = viewing_sized(80, 24);
    let left = scrolled(&mut view);
    key(&mut view, "v");
    key(&mut view, "f1");

    assert!(in_help(&mut view));
    let rows = rows(&mut view);
    assert!(rows[0].starts_with("Keys: cursor, vi · "), "{}", rows[0]);
    assert!(rows[2].contains("cursor keys"), "{}", rows[2]);
    let own: Vec<Vec<&str>> = rows
        .iter()
        .skip_while(|row| !row.starts_with('─'))
        .skip(1)
        .map(|row| row.split('│').take(2).map(str::trim).collect())
        .filter(|cells: &Vec<&str>| !cells[0].is_empty())
        .take(4)
        .collect();
    assert_eq!(
        own,
        [
            ["h", "char left"],
            ["l", "char right"],
            ["j", "row down"],
            ["k", "row up"],
        ]
    );

    key(&mut view, "f1");
    assert_eq!(place(&mut view).0, left.0, "back in the document");
    assert!(
        ok(&mut view, "view.cursor", json!({})).get("col").is_none(),
        "the mode was left by the jump"
    );
    assert_eq!(ran(&mut view, "w"), ["pane.focus direction=next"]);
}
