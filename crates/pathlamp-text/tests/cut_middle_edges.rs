//! The edges of `cut_middle`'s extension rule (tui 12's surviving
//! mutants): an extension exactly as wide as the room left by the
//! mark, and a dot at the first or second character.

use pathlamp_text::{WidthOptions, cut_middle, width_of};

const MARK: &str = "\u{2026}";

fn cut(text: &str, width: usize) -> String {
    cut_middle(text, width, MARK, WidthOptions::default())
}

#[test]
fn an_extension_as_wide_as_the_room_leaves_a_column_for_the_start() {
    // Width 4, the mark 1: 3 columns of room, and `.rs` is 3 wide. The
    // extension would take all of it, so the start and end share it.
    let out = cut("abcdefghijklmnop.rs", 4);
    assert_eq!(out, "ab\u{2026}s");
    assert_eq!(width_of(&out, WidthOptions::default()), 4);
}

#[test]
fn an_extension_one_column_narrower_than_the_room_is_kept_whole() {
    let out = cut("abcdefghijklmnop.rs", 5);
    assert_eq!(out, "a\u{2026}.rs");
}

#[test]
fn a_dot_as_the_first_character_is_not_an_extension() {
    assert_eq!(cut(".bashrc-with-a-long-name", 9), ".bas\u{2026}name");
    assert_eq!(cut(".bashrc", 6), ".ba\u{2026}rc");
}

#[test]
fn a_dot_as_the_second_character_with_no_other_is_cut_like_any_text() {
    // Its "extension" is the whole text but one column: wider than the
    // room, so the start and end share the room.
    assert_eq!(cut("a.bcdef", 6), "a.b\u{2026}ef");
}
