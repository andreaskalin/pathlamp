//! Back from the directory pane to a file that was closed meanwhile and
//! changed on disk (panes-keep-match, release 2): the reader is on the line
//! that was left, as `nav.back` has it, and not where an offset of the old
//! text happens to be in the new. `dir_pane_closed_file_guards.rs` has what
//! keeps the character.

mod dir_pane_left_common;
mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use dir_pane_left_common::*;

/// The old offset is past the end of the new text.
#[test]
fn a_closed_file_that_got_shorter_lines_is_come_back_to_on_the_line_left() {
    let shorter: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    assert_the_line_left_is_come_back_to(&shorter);
}

/// The old offset is on another line of the new text.
#[test]
fn a_closed_file_that_got_lines_at_its_top_is_come_back_to_on_the_line_left() {
    let longer = format!("{}{}", "a new line\n".repeat(12), text());
    assert_the_line_left_is_come_back_to(&longer);
}
