//! A paste of more than 1 KiB at `/` or `?` finds itself where the
//! document has it, whatever special characters it has, and `n` and an
//! empty line go on with it as text.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use pathlamp_tui::EventLoop;
use search_pattern_common::*;
use serde_json::json;
use tempfile::TempDir;

const LIMIT: usize = 1024;

/// A viewer on the given lines, the cursor on line 1.
fn viewing_lines(lines: &[&str]) -> (EventLoop, TempDir) {
    selecting_wide(&format!("{}\n", lines.join("\n")), "a.txt")
}

/// Source code with special characters, `bytes` long.
fn code(head: &str, bytes: usize) -> String {
    let mut line: String = head
        .chars()
        .chain("a.b (c) [d] e? ".chars().cycle())
        .take(bytes)
        .collect();
    // Not a space at the end, for the document to keep it.
    line.pop();
    line.push('$');
    line
}

#[test]
fn a_pasted_line_of_more_than_1_kib_finds_itself() {
    for bytes in [LIMIT + 1, 4000] {
        for (how, from) in [("/", 1), ("?", 3)] {
            let pasted = code("let x = ", bytes);
            let (mut view, _dir) = viewing_lines(&["first", &pasted, "last"]);
            go(&mut view, from);
            key(&mut view, how);

            insert(&mut view, &pasted);

            assert_eq!(matched(&mut view), [2], "{how} {bytes}");
            ok(&mut view, "prompt.accept", json!({}));
            assert_eq!(line(&mut view), 2, "{how} {bytes}");
        }
    }
}

#[test]
fn a_pasted_line_that_is_no_valid_pattern_is_not_refused() {
    let pasted = code("fn f(a: &[u8] { ", LIMIT + 1);
    let (mut view, _dir) = viewing_lines(&["first", &pasted]);
    open(&mut view, "forward");

    insert(&mut view, &pasted);

    assert_eq!(matched(&mut view), [2]);
    let accepted = dispatch(&mut view, "prompt.accept", json!({}));
    assert!(accepted.is_ok(), "{accepted:?}");
    assert_eq!(line(&mut view), 2);
}

#[test]
fn n_and_an_empty_line_go_on_with_a_pasted_line_as_text() {
    let pasted = code("foo(", LIMIT + 1);
    let (mut view, _dir) = viewing_lines(&["first", &pasted, "between", &pasted]);
    open(&mut view, "forward");
    insert(&mut view, &pasted);
    let accepted = dispatch(&mut view, "prompt.accept", json!({}));
    assert!(accepted.is_ok(), "{accepted:?}");
    assert_eq!(line(&mut view), 2);

    key(&mut view, "n");
    assert_eq!(line(&mut view), 4);
    go(&mut view, 3);
    key(&mut view, "?");
    key(&mut view, "enter");
    assert_eq!(line(&mut view), 2);
}

/// The rule is the prompt's: a command does what it is told, however
/// long its pattern is.
#[test]
fn a_long_regex_by_command_is_a_pattern_still() {
    let tail = "x".repeat(LIMIT + 100);
    let pattern = format!("foo.bar{tail}");
    let (mut view, _dir) = viewing_lines(&["first", &format!("fooXbar{tail}")]);

    ok(
        &mut view,
        "search.start",
        json!({ "pattern": pattern, "mode": "regex" }),
    );
    assert_eq!(matched(&mut view), [2]);

    ok(&mut view, "search.update", json!({ "pattern": pattern }));
    assert_eq!(matched(&mut view), [2]);
}
