//! Copies that leave the reader at the start of the selection already
//! (`copy_place.rs` has those that do not): the cursor is there when the
//! selection was made backward.

mod copy_place_common;
mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use copy_place_common::*;
use mouse_select_common::*;
use resize_match_common::offset;

#[test]
fn a_selection_made_backward_is_left_at_its_start() {
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "three");
        presses_of(&mut view, &["v", "b", "k"]);
        let start = offset(&mut view);
        assert!(start < offset_of(WORDS, "one"), "the fixture: line 1");
        copy(&mut view);
        assert_eq!(offset(&mut view), start, "{name}");
        assert_eq!(cursor(&mut view), 1, "the view, {name}");
    }
}

/// vim keeps the column there; which one it is here is not asked.
#[test]
fn a_selection_of_rows_made_upward_is_left_on_its_first_line() {
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "words");
        presses_of(&mut view, &["V", "k"]);
        copy(&mut view);
        assert_eq!(copied(), ["one two three\nlast words\n"], "{name}");
        let first = offset_of(WORDS, "one")..offset_of(WORDS, "last");
        assert!(first.contains(&offset(&mut view)), "{name}");
        assert_eq!(cursor(&mut view), 2, "the view, {name}");
    }
}
