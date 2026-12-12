//! Keys fed from inside another command act as keys pressed one by one:
//! a `keys.feed` run from the `:` prompt or by a key bound to it reads
//! each key in the key context the key before it left, as a
//! `keys.feed` a script sends does (keys-feed-sequence), and its first
//! key in the context the command that ran it left.

mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use mouse_common::file;
use mouse_select_common::*;
use serde_json::{Value, json};
use std::path::Path;

const THREE: &str = "one two three\nsecond line\nthird\n";

/// The three lines, up to the end of the last (`$`), not its newline.
const ALL_THREE: &str = "one two three\nsecond line\nthird";

/// The four keys that select the three lines in the vi profile.
const KEYS: &str = "v v G $";

fn viewer(path: &Path) -> EventLoop {
    let mut view = selecting_path(path, 100, 20);
    ok(&mut view, "keys.profile", json!({ "name": "vi" }));
    view
}

/// What `keys.feed` reports for each key of `keys` in a call of its own.
fn one_by_one(view: &mut EventLoop, keys: &str) -> Vec<Value> {
    keys.split(' ')
        .flat_map(|key| {
            ok(view, "keys.feed", json!({ "keys": key }))["dispatched"]
                .as_array()
                .unwrap()
                .clone()
        })
        .collect()
}

/// A viewer fed the four keys one by one: what a reader typing them gets.
fn typed(path: &Path) -> EventLoop {
    let mut view = viewer(path);
    one_by_one(&mut view, KEYS);
    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
    view
}

/// Opens the `:` prompt with `keys.feed keys='v v G $'` on its line.
fn prompt_with_feed(view: &mut EventLoop) {
    ok(view, "prompt.open", json!({ "kind": "command" }));
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": format!("keys.feed keys='{KEYS}'") }),
    );
}

#[test]
fn keys_fed_from_the_prompt_select_what_the_four_keys_typed_select() {
    let (_dir, path) = file("three.txt", THREE);
    let mut single = typed(&path);
    let mut view = viewer(&path);

    prompt_with_feed(&mut view);
    ok(&mut view, "prompt.accept", json!({}));

    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
    assert_eq!(sel_range(&mut view), sel_range(&mut single));
}

#[test]
fn keys_fed_from_the_prompt_accepted_with_enter_select_what_the_four_keys_typed_select() {
    let (_dir, path) = file("three.txt", THREE);
    let mut single = typed(&path);
    let mut view = viewer(&path);

    prompt_with_feed(&mut view);
    key(&mut view, "enter");

    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
    assert_eq!(sel_range(&mut view), sel_range(&mut single));
}
