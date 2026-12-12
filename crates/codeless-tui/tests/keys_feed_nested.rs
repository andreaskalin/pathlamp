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

/// Binds `f12`, which no shipped profile binds, to `command` in the
/// document context.
fn bind_f12(view: &mut EventLoop, command: &str) {
    ok(
        view,
        "keys.bind",
        json!({ "context": "document", "keys": "f12", "command": command }),
    );
}

fn commands(dispatched: &[Value]) -> Vec<&str> {
    dispatched
        .iter()
        .map(|d| d["command"].as_str().unwrap())
        .collect()
}

#[test]
fn a_key_bound_to_the_four_keys_selects_what_they_typed_select() {
    let (_dir, path) = file("three.txt", THREE);
    let mut single = typed(&path);
    let mut view = viewer(&path);
    bind_f12(&mut view, &format!("keys.feed keys='{KEYS}'"));

    key(&mut view, "f12");

    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
    assert_eq!(sel_range(&mut view), sel_range(&mut single));
}

#[test]
fn a_key_bound_to_the_four_keys_fed_by_keys_feed_runs_what_they_run_one_by_one() {
    let (_dir, path) = file("three.txt", THREE);
    let mut single = viewer(&path);
    let wanted = one_by_one(&mut single, KEYS);
    let mut view = viewer(&path);
    bind_f12(&mut view, &format!("keys.feed keys='{KEYS}'"));

    let fed = ok(&mut view, "keys.feed", json!({ "keys": "f12" }));

    let outer = fed["dispatched"].as_array().unwrap();
    assert_eq!(outer.len(), 1, "{fed}");
    let inner = outer[0]["result"]["dispatched"].as_array().unwrap();
    assert_eq!(commands(inner), commands(&wanted));
    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
    assert_eq!(sel_range(&mut view), sel_range(&mut single));
}

/// Regression guard: a key bound to feed itself ends at the dispatch
/// depth limit (1000 `rpc.recursion_limit`), and the viewer is whole
/// after it: it still shows the file and still runs keys.
#[test]
fn a_key_bound_to_feed_itself_ends_at_the_depth_limit_and_leaves_the_viewer_whole() {
    let (_dir, path) = file("three.txt", THREE);
    let mut view = viewer(&path);
    bind_f12(&mut view, "keys.feed keys=f12");

    let fed = ok(&mut view, "keys.feed", json!({ "keys": "f12" }));
    key(&mut view, "f12");

    assert!(fed.to_string().contains("rpc.recursion_limit"), "{fed}");
    assert!(screen(&mut view).iter().any(|row| row == "second line"));
    one_by_one(&mut view, KEYS);
    assert_eq!(selected(&mut view).as_deref(), Some(ALL_THREE));
}
