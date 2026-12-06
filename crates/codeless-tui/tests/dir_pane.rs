//! The directory pane: the directory is the session's current document
//! exactly while the pane has focus (`docs/decisions.md`, P29), the pane
//! draws it, and the document area keeps showing the file.
//!
//! The viewer is 80 columns by 14 rows; the pane takes the first 32
//! columns, 31 of them for the listing, below its title row. The
//! fixture tree is listed directories first: `alpha/`, `beta/`,
//! `gamma/`, `a.md`, `b.md`, `long.txt`, and the dotfile `.hidden`
//! only while hidden files are shown.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The source line of each entry of the fixture's root listing.
const BETA: u64 = 2;
const A_MD: u64 = 4;
const B_MD: u64 = 5;
const LONG: u64 = 6;

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

/// A fresh copy of the fixture tree; its root, canonical.
fn tree() -> PathBuf {
    static TREES: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-dir-pane-{}-{}",
        std::process::id(),
        TREES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (dir, file) in [("alpha", "x.md"), ("beta", "inner.md"), ("gamma", "y.md")] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join(file), format!("# {file}\n")).unwrap();
    }
    std::fs::write(root.join("a.md"), "# A\n\nThe file a.\n").unwrap();
    std::fs::write(root.join("b.md"), "# B\n\nThe file b.\n").unwrap();
    let long: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    std::fs::write(root.join("long.txt"), long).unwrap();
    std::fs::write(root.join(".hidden"), "dot\n").unwrap();
    std::fs::canonicalize(root).unwrap()
}

fn viewing(path: &Path) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    if path.is_dir() {
        ok(
            &mut event_loop,
            "dir.open",
            json!({ "path": path_of(path) }),
        );
    } else {
        event_loop
            .open(path.to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
    }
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
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

/// Feeds `keys` and returns the commands they ran.
fn feed(event_loop: &mut EventLoop, keys: &str) -> Vec<String> {
    let result = ok(event_loop, "keys.feed", json!({ "keys": keys }));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The pane's listing: the first 31 columns of the rows below its
/// title (which sits below the breadcrumbs bar), the marker and the
/// fold arrow (the quiet tree's) and the blanks around the name
/// trimmed, empty rows left out.
fn listing(event_loop: &mut EventLoop) -> Vec<String> {
    screen(event_loop)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            let row: String = row.chars().take(31).collect();
            row.trim_start_matches(['>', ' ', '▼', '▶'])
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// The document area's text: the columns right of the pane on the rows
/// between the breadcrumbs bar and the status line.
fn area(event_loop: &mut EventLoop) -> String {
    screen(event_loop)
        .iter()
        .skip(1)
        .take(13)
        .map(|row| row.chars().skip(32).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn info(event_loop: &mut EventLoop) -> Value {
    ok(event_loop, "view.info", json!({}))
}

fn cursor(event_loop: &mut EventLoop) -> u64 {
    info(event_loop)["cursor"].as_u64().unwrap()
}

fn focus(event_loop: &mut EventLoop) -> String {
    ok(event_loop, "pane.list", json!({}))["focus"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn history(event_loop: &mut EventLoop) -> Vec<Value> {
    ok(event_loop, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["location"].clone())
        .collect()
}

fn current_path(event_loop: &mut EventLoop) -> String {
    let history = ok(event_loop, "nav.history", json!({}));
    let index = history["index"].as_u64().unwrap() as usize;
    history["entries"][index]["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn path_of(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

#[test]
fn opening_the_pane_on_a_file_makes_its_directory_current_with_the_cursor_on_the_file() {
    let root = tree();
    let mut view = viewing(&root.join("b.md"));
    let before = history(&mut view).len();

    ok(&mut view, "pane.toggle", json!({"name": "dir"}));

    assert_eq!(focus(&mut view), "dir");
    assert_eq!(cursor(&mut view), B_MD, "view.info's cursor is on b.md");
    let entries = history(&mut view);
    assert_eq!(entries.len(), before + 1, "the directory is one jump");
    assert_eq!(entries.last().unwrap()["path"], path_of(&root));
    assert_eq!(current_path(&mut view), path_of(&root));
    assert_eq!(
        listing(&mut view),
        ["alpha/", "beta/", "gamma/", "a.md", "b.md", "long.txt"]
    );
    assert!(
        area(&mut view).contains("The file b."),
        "the area keeps the file"
    );
}

#[test]
fn going_up_from_a_subdirectory_selects_the_subdirectory_just_left() {
    let root = tree();
    let mut view = viewing(&root.join("beta").join("inner.md"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(listing(&mut view), ["inner.md"]);
    assert_eq!(cursor(&mut view), 1);

    assert_eq!(feed(&mut view, "h"), ["dir.up"]);

    assert_eq!(current_path(&mut view), path_of(&root));
    assert_eq!(cursor(&mut view), BETA, "beta/, not the first entry");
    assert_eq!(focus(&mut view), "dir");
    assert!(
        area(&mut view).contains("inner.md"),
        "the area keeps the file"
    );

    feed(&mut view, "enter");
    assert_eq!(current_path(&mut view), path_of(&root.join("beta")));
    assert_eq!(feed(&mut view, "left"), ["dir.up"]);
    assert_eq!(cursor(&mut view), BETA);
}

#[test]
fn enter_on_a_file_entry_opens_it_with_one_history_entry_and_returns_focus() {
    let root = tree();
    let mut view = viewing(&root.join("a.md"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(cursor(&mut view), A_MD);
    assert_eq!(feed(&mut view, "j"), ["view.scroll unit=line"]);
    assert_eq!(cursor(&mut view), B_MD, "j moves the session cursor");
    let before = history(&mut view).len();

    assert_eq!(feed(&mut view, "enter"), ["dir.enter"]);

    assert_eq!(history(&mut view).len(), before + 1);
    assert_eq!(current_path(&mut view), path_of(&root.join("b.md")));
    assert_eq!(focus(&mut view), "document");
    assert_eq!(ok(&mut view, "pane.list", json!({}))["context"], "document");
    assert!(area(&mut view).contains("The file b."));
    assert_eq!(
        feed(&mut view, "f"),
        ["hints.show"],
        "the keys resolve in the document again"
    );
}

#[test]
fn right_and_l_enter_the_entry_under_the_cursor() {
    let root = tree();
    let mut view = viewing(&root.join("a.md"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    feed(&mut view, "k");
    feed(&mut view, "k");
    assert_eq!(cursor(&mut view), BETA);
    assert_eq!(feed(&mut view, "l"), ["dir.enter"]);
    assert_eq!(current_path(&mut view), path_of(&root.join("beta")));
    assert_eq!(focus(&mut view), "dir", "a directory stays in the pane");
    assert_eq!(feed(&mut view, "right"), ["dir.enter"]);
    assert_eq!(
        current_path(&mut view),
        path_of(&root.join("beta").join("inner.md"))
    );
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn esc_returns_to_the_file_at_its_line_and_top_and_back_re_enters_the_listing() {
    let root = tree();
    let mut view = viewing(&root.join("long.txt"));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 40}),
    );
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -3}),
    );
    let before = info(&mut view);
    let (line, top) = (before["cursor"].clone(), before["top"].clone());
    assert_ne!(top, json!(0));

    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(cursor(&mut view), LONG);
    assert_eq!(feed(&mut view, "esc"), ["pane.focus name=document"]);

    assert_eq!(focus(&mut view), "document");
    assert_eq!(current_path(&mut view), path_of(&root.join("long.txt")));
    let after = info(&mut view);
    assert_eq!((after["cursor"].clone(), after["top"].clone()), (line, top));
    let location = history(&mut view).last().unwrap().clone();
    assert_eq!(location["pos"]["line"], before["cursor"]);
    assert!(
        listing(&mut view).contains(&"long.txt".to_owned()),
        "the open pane keeps its last listing"
    );

    ok(&mut view, "nav.back", json!({}));
    assert_eq!(current_path(&mut view), path_of(&root));
    assert_eq!(focus(&mut view), "dir");
    assert_eq!(cursor(&mut view), LONG);
    assert!(
        area(&mut view).contains("line 40"),
        "the area keeps the file"
    );
}

#[test]
fn closing_the_focused_pane_returns_to_the_file_too() {
    let root = tree();
    let mut view = viewing(&root.join("long.txt"));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 30}),
    );
    let before = info(&mut view);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    let after = info(&mut view);
    assert_eq!(after["panes"], json!([]));
    assert_eq!(current_path(&mut view), path_of(&root.join("long.txt")));
    assert_eq!(after["cursor"], before["cursor"]);
}

#[test]
fn hidden_files_are_listed_while_toggled_on() {
    let root = tree();
    let mut view = viewing(&root.join("a.md"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert!(!listing(&mut view).contains(&".hidden".to_owned()));
    ok(&mut view, "dir.toggle_hidden", json!({}));
    assert!(listing(&mut view).contains(&".hidden".to_owned()));
    ok(&mut view, "dir.toggle_hidden", json!({}));
    assert!(!listing(&mut view).contains(&".hidden".to_owned()));
}

#[test]
fn started_on_a_directory_the_document_has_no_file_and_closing_returns_the_listing() {
    let root = tree();
    let mut view = viewing(&root);
    assert!(screen(&mut view)[1].starts_with("alpha/"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(listing(&mut view)[0], "alpha/");
    assert!(area(&mut view).trim().is_empty(), "no file in the area");

    let error = dispatch(&mut view, "pane.focus", json!({"name": "document"})).unwrap_err();
    assert_eq!(error["code"], 1002);
    assert_eq!(focus(&mut view), "dir");

    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(focus(&mut view), "document");
    assert!(screen(&mut view)[1].starts_with("alpha/"));
    assert_eq!(current_path(&mut view), path_of(&root));
}

#[test]
fn the_dir_pane_open_and_focused_matches_the_snapshot() {
    let root = tree();
    let mut view = viewing(&root.join("b.md"));
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    // The bar and the status line hold the fixture's path, which differs
    // per run.
    let rows = screen(&mut view);
    insta::assert_snapshot!("dir_pane_focused", rows[1..14].join("\n"));
}
