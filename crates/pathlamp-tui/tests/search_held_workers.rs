//! The search worker (keys-never-wait-for-a-search, release 2): compiling
//! a pattern is on it too, and a search that cannot be stopped yet does
//! not keep the next from starting, up to 4 of them.

mod search_held_common;

use std::time::{Duration, Instant};

use search_held_common::*;
use serde_json::json;

/// The prompt open and answered, then held.
fn opened_then_held() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    view.close();
    view
}

/// A pattern that does not compile is found out by the worker: the hook is
/// called before the pattern is compiled.
#[test]
fn a_pattern_is_compiled_on_the_worker() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("(");
    twin.key("enter");
    let wanted = (twin.seen(), twin.status());
    assert!(
        wanted.1.trim_start().starts_with("/("),
        "the fixture: refused {wanted:?}"
    );

    let mut view = opened_then_held();
    let held = view.gate().arrived();
    view.type_keys("(");
    view.gate().wait_arrived(held + 1);
    view.key("enter");
    assert!(view.prompt().starts_with("/("), "{:?}", view.prompt());

    view.release();
    assert_eq!((view.seen(), view.status()), wanted);
}

/// A pattern that takes long to compile and finds nothing.
const COSTLY: &str = r"\w{150}foo";

#[test]
fn a_pattern_that_is_long_to_compile_does_not_hold_the_turn() {
    // What compiling costs here: the same pattern typed in one piece into
    // an instant viewer, on a text that is searched in no time.
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    let started = Instant::now();
    twin.run("prompt.edit", json!({ "action": "insert", "text": COSTLY }));
    let full = started.elapsed();
    let wanted = twin.seen();
    assert!(
        full > Duration::from_millis(100),
        "the fixture: compiling costs {full:?}"
    );

    let mut view = opened_then_held();
    let held = view.gate().arrived();
    let started = Instant::now();
    let answer = view.request("prompt.edit", json!({ "action": "insert", "text": COSTLY }));
    let turn = started.elapsed();
    println!("turn {turn:?}, compiled and searched in {full:?}");
    assert!(turn < full / 3, "the turn took {turn:?} of {full:?}");
    view.gate().wait_arrived(held + 1);

    view.release();
    view.reply(&answer).unwrap();
    assert_eq!(view.seen(), wanted);
}

/// A text with a match for every prefix of `PATTERN`, the longest last.
const LETTERS: &str = "none\n\
                       ab\n\
                       abcd\n\
                       abcdef\n\
                       abcdefgh\n\
                       abcdefghij\n\
                       abcdefghijkl\n\
                       end\n";
const PATTERN: &str = "abcdefghijkl";

/// The prompt open with the first 4 characters typed, each of them a
/// search that waits at the gate.
fn four_stuck() -> Viewer {
    let mut view = Viewer::held(LETTERS);
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    for (n, ch) in PATTERN.chars().take(4).enumerate() {
        view.key(&ch.to_string());
        view.gate().wait_arrived(held + n + 1);
    }
    view
}

#[test]
fn four_searches_at_most_are_stuck_and_the_last_one_typed_is_answered() {
    let mut twin = Viewer::instant(LETTERS);
    twin.key("/");
    twin.type_keys(PATTERN);
    let wanted = (twin.seen(), twin.status());
    assert_eq!(
        twin.line(),
        7,
        "the fixture: only the last line matches all"
    );

    let mut view = four_stuck();
    let arrived = view.gate().arrived();
    for ch in PATTERN.chars().skip(4) {
        view.key(&ch.to_string());
    }
    assert!(
        view.prompt().starts_with("/abcdefghijkl"),
        "{:?}",
        view.prompt()
    );
    // Long for a thread to start in, so a fifth that was allowed is here.
    assert!(
        !view.gate().reaches(arrived + 1, Duration::from_millis(300)),
        "a fifth search started beside 4 that are stuck"
    );

    view.release();
    assert_eq!((view.seen(), view.status()), wanted);
    assert_eq!(view.gate().most(), 4);
}

#[test]
fn escape_ends_the_search_at_once_with_every_worker_stuck() {
    let mut twin = Viewer::instant(LETTERS);
    let began = twin.seen();

    let mut view = four_stuck();
    view.type_keys("efg");
    view.key("esc");
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
    assert_eq!(view.seen(), began);

    // A search begun now waits for a worker, and no key with it.
    view.key("/");
    view.type_keys("abcdef");
    assert!(view.prompt().starts_with("/abcdef"), "{:?}", view.prompt());

    view.release();
    assert_eq!(view.line(), 4, "the last one typed is answered");
    assert!(view.gate().most() <= 4, "{}", view.gate().most());
}
