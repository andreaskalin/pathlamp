//! A line of more than 1 KiB at `/` or `?` is a paste, and is searched
//! for as text; one of 1 024 bytes is a pattern. The length is in bytes.
//! `search_pattern_paste_guards.rs` has what a paste finds.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use pathlamp_tui::EventLoop;
use search_pattern_common::*;
use serde_json::json;
use tempfile::TempDir;

const LIMIT: usize = 1024;

/// `head` filled up with `fill` to `bytes` bytes.
fn filled(head: &str, fill: char, bytes: usize) -> String {
    let mut line = head.to_owned();
    while line.len() + fill.len_utf8() <= bytes {
        line.push(fill);
    }
    while line.len() < bytes {
        line.push('x');
    }
    assert_eq!(line.len(), bytes);
    line
}

/// A viewer on the given lines, the cursor on line 1.
fn viewing_lines(lines: &[&str]) -> (EventLoop, TempDir) {
    selecting_wide(&format!("{}\n", lines.join("\n")), "a.txt")
}

#[test]
fn a_line_of_1_kib_is_a_pattern_and_one_byte_more_is_text() {
    // In bytes: `é` is two.
    for fill in ['x', 'é'] {
        for (bytes, lines) in [(LIMIT, &[2][..]), (LIMIT + 1, &[3])] {
            let pattern = filled("foo.bar", fill, bytes);
            let as_pattern = pattern.replacen('.', "X", 1);
            // As text it is on line 3 only; as a pattern on line 2 too.
            let (mut view, _dir) = viewing_lines(&["first", &as_pattern, &pattern]);
            open(&mut view, "forward");

            insert(&mut view, &pattern);

            let wanted: &[u64] = if bytes == LIMIT { &[2, 3] } else { lines };
            assert_eq!(matched(&mut view), wanted, "{fill} {bytes}");
        }
    }
}

#[test]
fn a_line_that_grows_past_1_kib_and_shrinks_again_is_read_as_it_is_now() {
    let pattern = filled("foo.bar", 'x', LIMIT);
    let as_pattern = pattern.replacen('.', "X", 1);
    let longer = format!("{pattern}x");
    let (mut view, _dir) = viewing_lines(&["first", &format!("{as_pattern}x"), &longer]);
    open(&mut view, "forward");
    insert(&mut view, &pattern);
    assert_eq!(matched(&mut view), [2, 3]);

    insert(&mut view, "x");
    assert_eq!(matched(&mut view), [3], "text");

    ok(&mut view, "prompt.edit", json!({ "action": "delete_char" }));
    assert_eq!(matched(&mut view), [2, 3], "a pattern again");
}
