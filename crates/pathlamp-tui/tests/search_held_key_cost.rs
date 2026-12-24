//! A key typed into a search that takes long on one very long line does not
//! hold the turn (keys-never-wait-for-a-search, release 2). Nothing is held
//! here: the search is a real one, `name.*zzz|v` on a line of 1 MB, where
//! each match of `v` after a `name` reads to the end of the line. The turn
//! of the key is measured against the same key in a viewer that waits for
//! the whole search, in this test, so a slow machine slows both alike.

mod search_held_common;

use std::time::{Duration, Instant};

use search_held_common::*;
use serde_json::json;

/// The key must take less than this part of the whole search.
const PART: u32 = 4;

/// The prompt open with `name.*zzzv` in it, answered, and the cursor
/// before the `v`: the next key, `|`, makes it `name.*zzz|v`. (Typed from
/// the front, `name.*zzz|` would match nothing at every place of the line,
/// which is slower still.)
fn typed(view: &mut Viewer) {
    view.key("/");
    view.run(
        "prompt.edit",
        json!({ "action": "insert", "text": "name.*zzzv" }),
    );
    view.key("left");
    view.settle();
}

/// The turn that the key `|` costs.
fn turn_of_the_key(view: &mut Viewer) -> Duration {
    let started = Instant::now();
    view.key("|");
    started.elapsed()
}

#[test]
fn a_key_on_a_line_of_a_megabyte_does_not_hold_the_turn() {
    let piece = "name v ";
    let text = piece.repeat(1_000_000 / piece.len());

    let mut twin = Viewer::instant(&text);
    typed(&mut twin);
    let full = turn_of_the_key(&mut twin);
    let wanted = twin.seen();
    assert!(
        full > Duration::from_millis(300),
        "the fixture: the whole search costs {full:?}"
    );

    let mut view = Viewer::held(&text);
    typed(&mut view);
    let turn = turn_of_the_key(&mut view);
    println!("turn {turn:?}, the whole search {full:?}");
    assert!(
        view.prompt().starts_with("/name.*zzz|v"),
        "{:?}",
        view.prompt()
    );
    assert!(turn < full / PART, "the key took {turn:?} of {full:?}");

    view.settle();
    assert_eq!(view.seen(), wanted);
}
