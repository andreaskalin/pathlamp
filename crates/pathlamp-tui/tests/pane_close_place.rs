//! Closing the directory pane and leaving the help give the reader back
//! the place they left (pane-close-place, release 2): with the cursor
//! on the fourth row of a line that wraps, `pane.open` and `pane.close`
//! of the directory pane, and F1 then `q` for the help, leave the
//! cursor on that row, the top where it was and the screen as it was
//! (`docs/configuration.md`, "Files that change": the reader's place is
//! the text under the cursor and the row of the screen it is on). When
//! the terminal was resized meanwhile it is the same text on the same
//! row of the screen, as it is for a viewer that had the same resize and
//! never opened the pane or the help.
//!
//! The cursor mode is left by giving a pane the focus and by a jump such
//! as the help (`docs/configuration.md`, "Selecting with the keyboard"),
//! so the column is compared only where nothing ends the mode: a pane
//! opened with `focus=false`.
//!
//! Every viewer watches nothing, and keys are typed as keys.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod pane_close_common;

use mouse_select_common::*;
use pane_close_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

#[test]
fn the_pane_opened_and_closed_by_command_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, BY_COMMAND, false);
    }
}

#[test]
fn the_pane_opened_and_closed_by_the_dash_key_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, BY_KEYS, false);
    }
}

#[test]
fn the_pane_given_back_the_focus_by_escape_and_closed_by_the_dash_key_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, BY_KEYS_VIA_THE_DOCUMENT, false);
    }
}

#[test]
fn a_motion_in_the_pane_between_does_not_move_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, WITH_A_MOTION, false);
    }
}

#[test]
fn a_screen_that_begins_in_the_middle_of_a_wrapped_line_is_given_back() {
    for md in FIXTURES {
        round_trip(md, Top::Middle, false, None, BY_COMMAND, false);
        round_trip(md, Top::Middle, false, None, BY_KEYS, false);
    }
}

#[test]
fn the_row_is_given_back_in_the_cursor_mode_after_the_pane_had_the_focus() {
    for md in FIXTURES {
        round_trip(md, Top::Line, true, None, BY_KEYS, false);
        round_trip(md, Top::Middle, true, None, BY_COMMAND, false);
    }
}

#[test]
fn the_same_text_is_on_the_same_row_after_the_terminal_was_made_narrower_meanwhile() {
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            round_trip(md, top, false, Some(22), BY_COMMAND, false);
            round_trip(md, top, false, Some(22), BY_KEYS, false);
        }
    }
}

#[test]
fn the_same_text_is_on_the_same_row_after_the_terminal_was_made_wider_meanwhile() {
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            round_trip(md, top, false, Some(44), BY_COMMAND, false);
            round_trip(md, top, false, Some(44), BY_KEYS, false);
        }
    }
}

#[test]
fn a_motion_in_the_pane_and_a_resize_keep_the_text_on_its_row() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, Some(22), WITH_A_MOTION, false);
        round_trip(md, Top::Line, false, Some(44), WITH_A_MOTION, false);
    }
}

#[test]
fn the_help_by_f1_and_q_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, F1_Q, false);
    }
}

#[test]
fn the_help_left_by_the_same_key_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, F1_F1, false);
        round_trip(md, Top::Line, false, None, G_QUESTION, false);
    }
}

#[test]
fn the_help_opened_and_left_by_command_keeps_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, COMMAND_AND_BACK, false);
    }
}

#[test]
fn scrolling_in_the_help_does_not_move_the_place() {
    for md in FIXTURES {
        round_trip(md, Top::Line, false, None, SCROLLED, false);
    }
}

#[test]
fn the_help_keeps_a_screen_that_begins_in_the_middle_of_a_wrapped_line() {
    for md in FIXTURES {
        round_trip(md, Top::Middle, false, None, F1_Q, false);
        round_trip(md, Top::Middle, false, None, SCROLLED, false);
    }
}

#[test]
fn the_help_in_the_emacs_and_less_profiles_keeps_the_place() {
    fn emacs(view: &mut EventLoop) {
        ok(view, "keys.profile", json!({ "name": "emacs" }));
    }
    fn less(view: &mut EventLoop) {
        ok(view, "keys.profile", json!({ "name": "less" }));
    }
    fn h(view: &mut EventLoop) {
        key(view, "h");
    }
    fn capital_h(view: &mut EventLoop) {
        key(view, "H");
    }
    fn emacs_there(view: &mut EventLoop) {
        emacs(view);
        f1(view);
    }
    fn less_there(view: &mut EventLoop) {
        less(view);
        h(view);
    }
    for md in FIXTURES {
        round_trip(
            md,
            Top::Line,
            false,
            None,
            (emacs_there, nothing, f1),
            false,
        );
        round_trip(
            md,
            Top::Line,
            false,
            None,
            (less_there, nothing, capital_h),
            false,
        );
        round_trip(md, Top::Line, false, None, (less_there, nothing, h), false);
    }
}

#[test]
fn the_same_text_is_on_the_same_row_after_the_terminal_was_made_narrower_while_the_help_was_shown()
{
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            round_trip(md, top, false, Some(22), F1_Q, false);
            round_trip(md, top, false, Some(22), SCROLLED, false);
        }
    }
}

#[test]
fn the_same_text_is_on_the_same_row_after_the_terminal_was_made_wider_while_the_help_was_shown() {
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            round_trip(md, top, false, Some(44), F1_Q, false);
            round_trip(md, top, false, Some(44), SCROLLED, false);
        }
    }
}
