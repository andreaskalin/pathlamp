//! A list of callers or callees asked in the viewer while the project
//! is indexed is replaced by the complete one when the index is ready,
//! without a key: see `list_fill_common`.

mod list_fill_common;

use list_fill_common::*;
use serde_json::json;

/// How a test asks: at the `:` prompt, or by a key bound to the command.
#[derive(Clone, Copy)]
enum By {
    Prompt,
    Key,
}

/// Asks `line` of the usual project and waits for the index: the list
/// was `partial` before it and is `complete` after it, in one history
/// entry, one step from where the reader was.
#[track_caller]
fn fills(by: By, line: &str, document: &str, partial: &[&str], complete: &[&str]) {
    let mut f = fixture();
    if !f.has_extents() {
        return;
    }
    let before = f.history_len();
    match by {
        By::Prompt => f.command(line),
        By::Key => {
            f.bind(line);
            f.keys(&["z"]);
        }
    }
    let shown = f.later("doc.text", json!({}));
    f.until_indexed();
    assert_lines(&lines_of(&answered(&shown)), partial);
    assert_eq!(f.current(), document);
    assert_lines(&f.lines(), complete);
    assert_eq!(f.history_len(), before + 1);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

fn callers_with_lines(by: By) {
    fills(
        by,
        "sym.callers name=helper",
        &list("callers", "helper"),
        &[
            "main.rs:4: in main:",
            "(indexing: there may be more callers)",
        ],
        &["main.rs:4: in main:", "other.rs:2: in other:"],
    );
}

fn callers_with_none_yet(by: By) {
    fills(
        by,
        "sym.callers name=leaf",
        &list("callers", "leaf"),
        &["no callers of leaf yet (indexing)"],
        &["other.rs:3: in other:"],
    );
}

fn callees_with_lines(by: By) {
    fills(
        by,
        "sym.callees name=main",
        &list("callees", "main"),
        &["main.rs:4:", "(indexing: there may be more callees)"],
        &["main.rs:4:", "other.rs:7:"],
    );
}

fn callees_with_none_yet(by: By) {
    fills(
        by,
        "sym.callees name=other",
        &list("callees", "other"),
        &["no callees of other yet (indexing)"],
        &["other.rs:2:", "other.rs:3:"],
    );
}

#[test]
fn callers_typed_at_the_prompt_with_lines_are_filled_in() {
    callers_with_lines(By::Prompt);
}

#[test]
fn callers_typed_at_the_prompt_with_none_yet_are_filled_in() {
    callers_with_none_yet(By::Prompt);
}

#[test]
fn callers_asked_by_a_bound_key_with_lines_are_filled_in() {
    callers_with_lines(By::Key);
}

#[test]
fn callers_asked_by_a_bound_key_with_none_yet_are_filled_in() {
    callers_with_none_yet(By::Key);
}

#[test]
fn callees_typed_at_the_prompt_with_lines_are_filled_in() {
    callees_with_lines(By::Prompt);
}

#[test]
fn callees_typed_at_the_prompt_with_none_yet_are_filled_in() {
    callees_with_none_yet(By::Prompt);
}

#[test]
fn callees_asked_by_a_bound_key_with_lines_are_filled_in() {
    callees_with_lines(By::Key);
}

#[test]
fn callees_asked_by_a_bound_key_with_none_yet_are_filled_in() {
    callees_with_none_yet(By::Key);
}

/// The name is the identifier at the cursor, not typed.
#[test]
fn callers_of_the_name_at_the_cursor_are_filled_in() {
    fills(
        By::Prompt,
        "sym.callers",
        &list("callers", "helper"),
        &[
            "main.rs:4: in main:",
            "(indexing: there may be more callers)",
        ],
        &["main.rs:4: in main:", "other.rs:2: in other:"],
    );
}
