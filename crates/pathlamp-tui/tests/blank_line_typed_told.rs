//! A typed number of a blank line without a row, from a line that has the
//! same row (one-row-for-a-blank-line, release 5): the cursor stays where it
//! is, and the session is told of it all the same, as after a jump.

mod blank_line_typed_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use blank_line_typed_common::*;

#[test]
fn the_session_is_told_the_line_when_the_cursor_was_on_its_row() {
    // The link definition, line 5, has no row: a jump to it leaves the cursor
    // on `one` and the session on line 5.
    let (mut view, _tmp) = viewer("one\n\n\n\n[l]: x.md\n\n", "doc.md", SCREENS[0]);
    for mode in [false, true] {
        brought(&mut view, mode, 5, Way::Jump, 3);
        let jumped = at(&mut view);
        assert_eq!((jumped.row, jumped.session), (0, 1), "premise");
        for way in TYPED {
            brought(&mut view, mode, 5, way, 3);
            assert_eq!(at(&mut view), jumped, "mode {mode} {way:?}");
        }
    }
}
