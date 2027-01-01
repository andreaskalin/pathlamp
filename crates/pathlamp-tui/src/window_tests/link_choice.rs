//! Property: after any row of keys the chosen link, if there is one, was
//! chosen by the last key that moved on (moving-on ends the choice).
//!
//! It is asked here, of the view itself: whatever asks for the choice
//! from outside, such as `view.follow`, acts on it.

use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{EventLoop, Size, dispatch, ok, viewing};
use crate::front_end::Viewing;

/// Keys of the three profiles. Not among them: what ends the viewer or
/// the loop or starts a program (`q`, `ctrl-z`, `E`, less's `v`).
const KEYS: [&str; 56] = [
    "tab",
    "tab",
    "tab",
    "shift-tab",
    "F",
    "esc",
    "esc",
    "enter",
    "enter",
    "j",
    "j",
    "k",
    "space",
    "b",
    "d",
    "u",
    "g",
    "G",
    "%",
    "p",
    "n",
    "N",
    "/",
    "?",
    ":",
    "a",
    "x",
    "1",
    "5",
    "m",
    "'",
    "y",
    "Y",
    "f",
    "h",
    "H",
    "l",
    "L",
    "t",
    "T",
    "w",
    "W",
    ".",
    ",",
    "r",
    "=",
    "o",
    "{",
    "}",
    "left",
    "right",
    "home",
    "end",
    "down",
    "up",
    "backspace",
];

#[derive(Debug, Clone, Copy)]
enum Shown {
    Document,
    List,
    Directory,
}

/// A directory of markdown files with links to each other.
fn files() -> TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-link-choice-")
        .tempdir()
        .unwrap();
    let text = "# x one\n\n[a](a.md) and [b](b.md)\n\n[here](#two) x\n\n[gone](gone.md)\n\n\
                p1\n\np2\n\n## Two\n\n[x](b.md)\n\np3\n\np4\n\np5\n";
    for name in ["start.md", "a.md", "b.md"] {
        std::fs::write(tmp.path().join(name), text).unwrap();
    }
    tmp
}

fn shown(what: Shown, profile: &str) -> (EventLoop, TempDir) {
    let tmp = files();
    let start = tmp.path().join("start.md");
    let size = Size {
        width: 40,
        height: 8,
    };
    let (mut view, _) = viewing(&start, size, false);
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    match what {
        Shown::Document => {}
        Shown::List => {
            let pattern = json!({"pattern": "x", "mode": "regex"});
            ok(&mut view, "search.filter_lines", pattern);
        }
        Shown::Directory => {
            ok(&mut view, "doc.open", json!({ "path": tmp.path() }));
        }
    }
    (view, tmp)
}

fn chosen(view: &mut EventLoop) -> bool {
    let view = view.view_mut();
    view.area().focus.is_some() || view.dir().focus.is_some()
}

/// The document and the cursor's row in it.
fn place(view: &mut EventLoop) -> (Value, Value) {
    let path = ok(view, "session.info", json!({}))["location"]["path"].take();
    let cursor = dispatch(view, "view.cursor", json!({})).map(|mut at| at["index"].take());
    (path, cursor.unwrap_or_default())
}

/// What `ran`, one dispatched command, says of the choice: `Some(true)`
/// when it chose a link, `Some(false)` when it moved on.
fn said(ran: &Value, moved: bool) -> Option<bool> {
    let command = ran["command"].as_str().unwrap();
    let method = command.split(' ').next().unwrap();
    let failed = ran.get("error").is_some();
    match method {
        "view.goto" if command.contains("target=link") => Some(true),
        "view.scroll" | "view.goto" | "view.cursor" | "view.record_step" | "view.clear_link"
        | "search.clear" => Some(false),
        "search.next" | "search.prev" | "mark.jump" | "view.follow" if !failed => Some(false),
        _ if method.starts_with("nav.") || method.starts_with("dir.") => (!failed).then_some(false),
        // The search typed goes to its match.
        "prompt.accept" if moved => Some(false),
        _ => None,
    }
}

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 96;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_chosen_link_was_chosen_by_the_last_key_that_moved_on(
        what in prop::sample::select(vec![Shown::Document, Shown::List, Shown::Directory]),
        profile in prop::sample::select(vec!["vi", "emacs", "less"]),
        keys in prop::collection::vec(prop::sample::select(KEYS.to_vec()), 1..24),
    ) {
        let (mut view, _tmp) = shown(what, profile);
        let mut may = false;
        for (step, key) in keys.iter().enumerate() {
            let before = place(&mut view);
            let fed = ok(&mut view, "keys.feed", json!({ "keys": key }));
            let moved = place(&mut view) != before;
            for ran in fed["dispatched"].as_array().unwrap() {
                may = said(ran, moved).unwrap_or(may);
            }
            prop_assert!(
                may || !chosen(&mut view),
                "after {:?}, which ran {fed}",
                &keys[..=step],
            );
        }
    }
}
