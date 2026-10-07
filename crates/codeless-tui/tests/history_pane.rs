//! The history pane on the virtual client: `pane.move` and `pane.pick`
//! by command and by key, with a fixture history of five locations.
//!
//! The viewer is 80 columns by 14 rows; the pane takes the first 32
//! columns, 31 of them for the rows, below its title row. The history is
//! `f1.txt` .. `f5.txt`, oldest first, each left with its cursor on line
//! `10 * n` and the top line above it; the session is at the last.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn viewing() -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-history-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths: Vec<PathBuf> = (1..=5)
        .map(|n| {
            let path = dir.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(paths[0].to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    for (n, path) in paths.iter().enumerate() {
        let line = 10 * (n + 1);
        if n > 0 {
            ok(
                &mut event_loop,
                "nav.goto",
                json!({"path": path, "line": line}),
            );
        }
        ok(
            &mut event_loop,
            "nav.update",
            json!({"line": line, "top_line": line - 1}),
        );
    }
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

/// The pane's rows: the first 31 columns below the title (itself below
/// the breadcrumbs bar), trimmed.
fn rows(event_loop: &mut EventLoop) -> Vec<String> {
    screen(event_loop)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            row.chars()
                .take(31)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

fn focus(event_loop: &mut EventLoop) -> String {
    ok(event_loop, "pane.list", json!({}))["focus"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn history(event_loop: &mut EventLoop) -> Value {
    ok(event_loop, "nav.history", json!({}))
}

fn current(event_loop: &mut EventLoop) -> u64 {
    history(event_loop)["index"].as_u64().unwrap()
}

fn open(event_loop: &mut EventLoop) {
    ok(event_loop, "pane.toggle", json!({"name": "history"}));
}

#[test]
fn the_rows_are_the_history_entries_in_order_with_the_current_one_marked() {
    let mut view = viewing();
    open(&mut view);
    assert_eq!(focus(&mut view), "history");
    let entries = history(&mut view);
    assert_eq!(entries["entries"].as_array().unwrap().len(), 5);
    assert_eq!(
        rows(&mut view),
        [
            " f1.txt:10",
            " f2.txt:20",
            " f3.txt:30",
            " f4.txt:40",
            "*f5.txt:50"
        ]
    );
}

#[test]
fn the_cursor_starts_on_the_current_entry_and_move_returns_the_index() {
    let mut view = viewing();
    ok(&mut view, "nav.jump", json!({"index": 2}));
    open(&mut view);
    let moved = |view: &mut EventLoop, p: Value| ok(view, "pane.move", p)["index"].clone();
    assert_eq!(moved(&mut view, json!({"direction": "next"})), 3);
    assert_eq!(
        moved(&mut view, json!({"direction": "next", "count": 5})),
        4
    );
    assert_eq!(
        moved(&mut view, json!({"direction": "prev", "count": 2})),
        2
    );
    assert_eq!(
        moved(&mut view, json!({"direction": "prev", "count": 9})),
        0
    );
    assert_eq!(moved(&mut view, json!({"index": 3})), 3);
    assert_eq!(moved(&mut view, json!({"index": 99})), 4);
    assert_eq!(moved(&mut view, json!({"name": "history", "index": 1})), 1);
}

#[test]
fn move_and_pick_on_the_panes_without_a_history_cursor() {
    let mut view = viewing();
    for name in ["toc", "dir", "help"] {
        ok(&mut view, "pane.open", json!({"name": name}));
    }
    for name in ["toc", "dir"] {
        let error =
            dispatch(&mut view, "pane.move", json!({"name": name, "index": 0})).unwrap_err();
        assert_eq!(error["code"], 1002, "{name}");
        assert!(error.to_string().contains("pane.no_cursor"), "{error}");
    }
    let error = dispatch(&mut view, "pane.pick", json!({"name": "help"})).unwrap_err();
    assert_eq!(error["code"], 1002);
    // The help pane has a cursor of its own, so only `pane.pick` is
    // refused there; without `name` the focused pane is meant, and
    // `help` took focus last.
    assert_eq!(
        ok(&mut view, "pane.move", json!({"direction": "next"}))["index"],
        1
    );
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    let error = dispatch(&mut view, "pane.move", json!({"direction": "next"})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn move_and_pick_with_a_closed_pane_or_no_focus_are_errors() {
    let mut view = viewing();
    for method in ["pane.move", "pane.pick"] {
        let error =
            dispatch(&mut view, method, json!({"name": "history", "index": 0})).unwrap_err();
        assert_eq!(error["code"], -32602, "{method}");
        let error = dispatch(&mut view, method, json!({"name": "nope", "index": 0})).unwrap_err();
        assert_eq!(error["code"], -32602, "{method}");
    }
    let error = dispatch(&mut view, "pane.move", json!({"index": 0})).unwrap_err();
    assert_eq!(error["code"], 1002, "the document has focus");
    open(&mut view);
    let error = dispatch(&mut view, "pane.move", json!({})).unwrap_err();
    assert_eq!(error["code"], -32602, "neither `direction` nor `index`");
}

#[test]
fn pick_on_the_toc_focuses_the_document() {
    let mut view = viewing();
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    ok(&mut view, "pane.pick", json!({}));
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn pick_on_the_dir_pane_is_dir_enter() {
    let mut view = viewing();
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    let before = history(&mut view)["entries"].as_array().unwrap().len();
    // The cursor is on f5.txt, the file the pane was opened from.
    let picked = ok(&mut view, "pane.pick", json!({}));
    let path = picked["location"]["path"].as_str().unwrap();
    assert!(path.ends_with("f5.txt"), "{picked}");
    assert_eq!(focus(&mut view), "document");
    assert_eq!(
        history(&mut view)["entries"].as_array().unwrap().len(),
        before + 1
    );
}

#[test]
fn selecting_an_entry_jumps_to_it_and_restores_its_stored_view() {
    let mut view = viewing();
    open(&mut view);
    assert_eq!(feed(&mut view, "k"), ["pane.move direction=prev"]);
    assert_eq!(feed(&mut view, "up"), ["pane.move direction=prev"]);
    assert_eq!(feed(&mut view, "up"), ["pane.move direction=prev"]);
    let before = history(&mut view)["entries"].as_array().unwrap().len();

    assert_eq!(feed(&mut view, "enter"), ["pane.pick"]);

    assert_eq!(current(&mut view), 1, "f2.txt, three up from f5.txt");
    let after = history(&mut view);
    assert_eq!(
        after["entries"].as_array().unwrap().len(),
        before,
        "no entry added"
    );
    let stored = &after["entries"][1]["location"];
    assert_eq!(stored["pos"]["line"], 20);
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(info["cursor"], stored["pos"]["line"]);
    assert_eq!(
        info["top"],
        stored["view"]["top_line"].as_u64().unwrap() - 1
    );
    assert_eq!(focus(&mut view), "document");
    assert!(screen(&mut view)[1].contains("row"), "the document shows");
    // The pane stays open and follows the jump.
    let panes = ok(&mut view, "pane.list", json!({}));
    assert_eq!(panes["panes"][0]["name"], "history");
    assert_eq!(
        rows(&mut view)[1],
        "*f2.txt:20",
        "the list is read again, the current entry marked"
    );
}

#[test]
fn g_h_opens_the_pane_and_esc_leaves_it_open_without_navigating() {
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    assert_eq!(feed(&mut view, "g h"), ["pane.toggle name=history"]);
    assert_eq!(focus(&mut view), "history");
    assert_eq!(feed(&mut view, "k"), ["pane.move direction=prev"]);
    let location = ok(&mut view, "nav.history", json!({}));

    assert_eq!(feed(&mut view, "esc"), ["pane.focus name=document"]);

    assert_eq!(focus(&mut view), "document");
    let panes = ok(&mut view, "pane.list", json!({}))["panes"].clone();
    assert_eq!(panes[0]["name"], "history", "the pane stays open");
    assert_eq!(history(&mut view), location, "nothing moved");
    assert_eq!(current(&mut view), 4);

    assert_eq!(feed(&mut view, "g h"), ["pane.toggle name=history"]);
    assert_eq!(ok(&mut view, "pane.list", json!({}))["panes"], json!([]));
}

#[test]
fn g_h_j_enter_g_h_jumps_and_leaves_no_pane_open() {
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    assert_eq!(feed(&mut view, "g h"), ["pane.toggle name=history"]);
    assert_eq!(feed(&mut view, "j"), ["pane.move direction=next"]);
    let picked = ok(
        &mut view,
        "pane.move",
        json!({"direction": "next", "count": 0}),
    )["index"]
        .clone();
    assert_eq!(feed(&mut view, "enter"), ["pane.pick"]);
    assert_eq!(focus(&mut view), "document");
    assert_eq!(
        ok(&mut view, "nav.history", json!({}))["index"],
        picked,
        "the picked entry is current"
    );
    assert_eq!(feed(&mut view, "g h"), ["pane.toggle name=history"]);
    assert_eq!(ok(&mut view, "pane.list", json!({}))["panes"], json!([]));
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn the_keys_move_in_the_list_and_clamp() {
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    open(&mut view);
    assert_eq!(feed(&mut view, "home"), ["pane.move index=0"]);
    let cursor_row = |view: &mut EventLoop| {
        ok(view, "pane.move", json!({"direction": "next", "count": 0}))["index"].clone()
    };
    assert_eq!(cursor_row(&mut view), 0);
    assert_eq!(feed(&mut view, "down"), ["pane.move direction=next"]);
    assert_eq!(feed(&mut view, "j"), ["pane.move direction=next"]);
    assert_eq!(cursor_row(&mut view), 2);
    assert_eq!(feed(&mut view, "end"), ["pane.move index=-1"]);
    assert_eq!(cursor_row(&mut view), 4);
    feed(&mut view, "j");
    assert_eq!(cursor_row(&mut view), 4, "clamped at the end");
}

#[test]
fn emacs_opens_with_h_and_moves_with_j_and_k() {
    let mut view = viewing();
    ok(&mut view, "keys.profile", json!({"name": "emacs"}));
    assert_eq!(feed(&mut view, "H"), ["pane.toggle name=history"]);
    assert_eq!(feed(&mut view, "k"), ["pane.move direction=prev"]);
    assert_eq!(feed(&mut view, "j"), ["pane.move direction=next"]);
}

#[test]
fn the_history_pane_open_and_focused_matches_the_snapshot() {
    let mut view = viewing();
    open(&mut view);
    ok(&mut view, "pane.move", json!({"index": 1}));
    // The bar and the status line hold the fixture's path, which differs
    // per run.
    let lines = screen(&mut view);
    insta::assert_snapshot!("history_pane_focused", lines[1..14].join("\n"));
}

#[test]
fn a_negative_index_counts_from_the_end_and_is_clamped() {
    let mut view = viewing();
    open(&mut view);
    let to = |view: &mut EventLoop, index: i64| {
        ok(view, "pane.move", json!({"index": index}))["index"].clone()
    };
    assert_eq!(to(&mut view, -1), 4);
    assert_eq!(to(&mut view, -2), 3);
    assert_eq!(to(&mut view, -5), 0);
    assert_eq!(to(&mut view, -99), 0);
}

#[test]
fn close_without_a_name_closes_the_focused_pane() {
    let mut view = viewing();
    let error = dispatch(&mut view, "pane.close", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "the document has focus");
    open(&mut view);
    ok(&mut view, "pane.close", json!({}));
    assert_eq!(ok(&mut view, "pane.list", json!({}))["panes"], json!([]));
}
