//! Shared by the tests of a reload while a search is typed
//! (reload-while-typing, release 2): the fixture, the four reloads, and
//! what a test compares.
//!
//! Every test compares a viewer that was reloaded while the prompt was
//! open with a viewer that was reloaded first and had the same typed
//! after: the text of the reload from the start, as
//! `docs/configuration.md` ("Files that change") says a search goes on
//! in the new text.
//!
//! The same cases run with the search held (keys-never-wait-for-a-search),
//! in the test programs named in [`HELD`]: the line is typed, and the
//! file reloaded, while the search waits at a gate. The viewer they are
//! compared with is never held.
#![allow(dead_code)]

#[path = "../search_held_common/gate.rs"]
mod gate;

use crate::column_motions_common::*;
use crate::mouse_select_common::*;
use gate::{DEADLINE, Gate, Hold, WAIT};
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use std::time::Instant;
use tempfile::TempDir;

/// Whether this test program holds the search.
const HELD: bool = matches!(
    env!("CARGO_CRATE_NAME").as_bytes(),
    b"reload_while_typing_search_held" | b"reload_while_typing_search_held_cases"
);

thread_local! {
    /// The gate of the searches of this test's viewers.
    static GATE: Gate = Gate::default();
}

/// `steps` with every search they start held, then released and its answer
/// waited for; just `steps` where the search is not held. `typed` says that
/// they type a pattern, so a search must have come to the gate.
fn held(view: &mut EventLoop, typed: bool, steps: impl FnOnce(&mut EventLoop)) {
    if !HELD {
        return steps(view);
    }
    let gate = GATE.with(Gate::clone);
    view.session_mut().set_search_wait(Some(WAIT));
    {
        let _open_again = Hold(gate.clone());
        gate.close();
        let before = gate.arrived();
        steps(view);
        gate.check();
        if typed {
            gate.wait_arrived(before + 1);
        }
    }
    let started = Instant::now();
    loop {
        ok(view, "rpc.ping", json!({}));
        if !view.session_mut().search_busy() {
            break;
        }
        assert!(
            started.elapsed() < DEADLINE,
            "the search never came to its end"
        );
        std::thread::yield_now();
    }
    ok(view, "rpc.ping", json!({}));
    view.session_mut().set_search_wait(None);
}
pub const WIDTH: u16 = 30;
pub const HEIGHT: u16 = 12;

/// The screen rows compared: the breadcrumbs and eight rows of the
/// document. While the message `reloaded` is on the status area it takes
/// the last row of the document beside the prompt (a viewer that was
/// reloaded first and has pressed a key has none), so the rows below
/// these are not the same in the two viewers whatever they show.
const ROWS: usize = 9;

/// A source line of 57 characters: two rows at 30 columns.
fn long(tag: &str) -> String {
    format!("{tag} aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk\n")
}

/// `above` long lines, then three long lines (the cursor is on the
/// third of them, on its second row), then `plain 4` to `plain 40`,
/// `zebra target`, and four more plain lines.
pub fn text(above: usize) -> String {
    let mut text = String::new();
    for n in 1..=above {
        text.push_str(&long(&format!("A{n}")));
    }
    for n in 1..=3 {
        text.push_str(&long(&format!("L{n}")));
    }
    for n in 4..=40 {
        text.push_str(&format!("plain {n}\n"));
    }
    text.push_str("zebra target\n");
    for n in 42..=45 {
        text.push_str(&format!("plain {n}\n"));
    }
    text
}

/// Where the cursor stands when the search begins in the cursor mode:
/// line 3, character 56, on the second row of its line.
pub const START: Pos = (3, 56);

/// The search whose match is off the screen below the cursor, and the one
/// whose match is on it.
pub const ZEBRA: &str = "zebra";
pub const PLAIN: &str = "plain 5";

#[derive(Clone, Copy, Debug)]
pub enum Reload {
    /// The same text read again.
    Same,
    /// Three long lines (six rows) added above everything.
    Above,
    /// The match is gone.
    Gone,
    /// A match nearer than the one there was, on the screen.
    Nearer,
}

impl Reload {
    pub fn text(self, pattern: &str) -> String {
        match (self, pattern) {
            (Reload::Same, _) => text(0),
            (Reload::Above, _) => text(3),
            (Reload::Gone, ZEBRA) => text(0).replace("zebra", "zonk"),
            (Reload::Gone, _) => text(0).replace("plain 5\n", "plane 5\n"),
            (Reload::Nearer, ZEBRA) => text(0).replacen("plain 4\n", "zebra near\nplain 4\n", 1),
            (Reload::Nearer, _) => text(0).replacen("plain 4\n", "plain 5 again\n", 1),
        }
    }
}

/// A viewer on the text, in the cursor mode with the cursor at `START`,
/// or with the mode off and the cursor line moved three lines down (the
/// top follows it).
pub fn viewer(cursor_mode: bool) -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting(&text(0), "doc.txt", WIDTH, HEIGHT);
    if HELD {
        let hook = GATE.with(|gate| gate.clone()).hook();
        view.session_mut().hold_search(hook);
    }
    if cursor_mode {
        assert_eq!(place(&mut view, START.0, START.1), START);
    } else {
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": 3 }),
        );
        assert!(top(&mut view) > 0, "the fixture: the document is scrolled");
        assert!(
            report(&mut view).get("col").is_none(),
            "the fixture: the cursor mode is off"
        );
    }
    (view, tmp)
}

/// The file written with `text` and read again, as a script does; where
/// the search is held, it is while the file is read.
pub fn reload(view: &mut EventLoop, text: &str) {
    held(view, false, |view| reload_now(view, text));
}

fn reload_now(view: &mut EventLoop, text: &str) {
    let path = ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

/// `typed` as the keys of a reader.
pub fn type_keys(view: &mut EventLoop, typed: &str) {
    for ch in typed.chars() {
        key(
            view,
            &if ch == ' ' {
                "space".to_owned()
            } else {
                ch.to_string()
            },
        );
    }
}

/// What the reader sees: where the cursor stands, the top, and the
/// screen's rows with the cells drawn highlighted (the cursor and the
/// match) on them.
#[derive(Debug, PartialEq, Clone)]
pub struct Seen {
    pub at: Value,
    pub top: u64,
    pub rows: Vec<String>,
    pub cells: Vec<Cell>,
}

/// `rows` of the screen: `ROWS`, or all but the status row.
pub fn seen(view: &mut EventLoop, rows: usize) -> Seen {
    let mut lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.truncate(rows);
    Seen {
        at: report(view),
        top: top(view),
        rows: lines,
        cells: highlight(view, WIDTH, HEIGHT)
            .into_iter()
            .filter(|cell| usize::from(cell.1) <= rows)
            .collect(),
    }
}

/// The screen while the message of a reload is on it.
pub fn seen_now(view: &mut EventLoop) -> Seen {
    seen(view, ROWS)
}

/// The viewer with the prompt open and `typed` in it: the keys `/` and
/// then the characters.
pub fn typing(cursor_mode: bool, typed: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(cursor_mode);
    key(&mut view, "/");
    held(&mut view, true, |view| type_keys(view, typed));
    (view, tmp)
}

/// The viewer reloaded while `typed` is in the prompt.
pub fn reloaded_while_typing(cursor_mode: bool, typed: &str, new: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(cursor_mode);
    key(&mut view, "/");
    // Where the search is held, the reload comes before the answer.
    held(&mut view, true, |view| {
        type_keys(view, typed);
        reload_now(view, new);
    });
    (view, tmp)
}

/// The viewer that has the new text first and `typed` in the prompt
/// after.
pub fn reloaded_first(cursor_mode: bool, typed: &str, new: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewer(cursor_mode);
    reload_now(&mut view, new);
    key(&mut view, "/");
    type_keys(&mut view, typed);
    (view, tmp)
}

/// The viewer of a search typed, with the premises: the match is
/// highlighted and, for `zebra`, the screen scrolled to it.
pub fn typed(cursor_mode: bool, pattern: &str) -> (EventLoop, TempDir, Seen) {
    let (mut start, _s) = viewer(cursor_mode);
    let start_top = top(&mut start);
    let (mut view, tmp) = typing(cursor_mode, pattern);
    let before = seen_now(&mut view);
    if pattern == ZEBRA {
        assert_ne!(before.top, start_top, "the fixture: the match scrolls");
    } else if cursor_mode {
        assert_eq!(
            before.top, start_top,
            "the fixture: the match is on the screen"
        );
    }
    let shown = if pattern == ZEBRA {
        "zebra target"
    } else {
        "plain 5"
    };
    assert!(
        before.rows.iter().any(|row| row.contains(shown)),
        "the match is on the screen: {before:?}"
    );
    assert!(
        !before.cells.is_empty(),
        "the match is highlighted: {before:?}"
    );
    (view, tmp, before)
}

/// A reload while `pattern` is typed: the screen is as in the viewer
/// that had the new text first and the same typed.
pub fn after_reload(cursor_mode: bool, pattern: &str, how: Reload) {
    let new = how.text(pattern);
    let (mut first, _a) = reloaded_first(cursor_mode, pattern, &new);
    let wanted = seen_now(&mut first);
    let (mut view, _b, before) = typed(cursor_mode, pattern);
    reload(&mut view, &new);
    let after = seen_now(&mut view);
    assert_eq!(
        after, wanted,
        "as in the viewer that had the new text first; typing had left {before:?}"
    );
    if HELD {
        let (mut view, _c) = reloaded_while_typing(cursor_mode, pattern, &new);
        assert_eq!(seen_now(&mut view), wanted, "reloaded before the answer");
    }
}

/// A key after a reload while `typed` is in the prompt, against the
/// viewer that had the new text first: all the screen but the status
/// row, which names the temporary directory.
pub fn then_key(cursor_mode: bool, typed: &str, pattern: &str, how: Reload, pressed: &str) {
    let rows = usize::from(HEIGHT) - 1;
    let new = how.text(pattern);
    let (mut first, _a) = reloaded_first(cursor_mode, typed, &new);
    key(&mut first, pressed);
    let wanted = seen(&mut first, rows);
    let (mut view, _b) = reloaded_while_typing(cursor_mode, typed, &new);
    key(&mut view, pressed);
    assert_eq!(seen(&mut view, rows), wanted, "after {pressed:?}");
}

/// The same text read again: nothing moves.
pub fn literally_the_same(pattern: &str) {
    let (mut view, _t, before) = typed(true, pattern);
    reload(&mut view, &text(0));
    assert_eq!(seen_now(&mut view), before);
}

/// Lines added above: the cursor is on the same text and the same row
/// of the screen, the match where it moved to.
pub fn literally_above(pattern: &str) {
    let (mut view, _t, before) = typed(true, pattern);
    reload(&mut view, &text(3));
    let after = seen_now(&mut view);
    let (line, col) = pos(&before.at);
    assert_eq!(pos(&after.at), (line + 3, col), "the same text");
    assert_eq!(after.top, before.top + 6, "six rows above");
    assert_eq!(after.rows, before.rows, "the same screen");
    assert_eq!(after.cells, before.cells, "the cursor's cell and the match");
}
