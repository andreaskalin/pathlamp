//! A selection made with the keyboard is there while the `:` prompt, or
//! another prompt, is open and after it (release 5,
//! prompt-keeps-the-selection). The list of panes, which needs a
//! multiplexer, is in `prompt_keeps_selection_send.rs`; what is right
//! already is in `prompt_keeps_selection_guards.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;

use mouse_select_common::*;
use prompt_keeps_selection_common::*;
use serde_json::{Value, json};

// ---- a command gets the selection -------------------------------------

#[test]
fn sel_yank_typed_in_the_command_prompt_copies_the_selection_and_leaves_as_y_does() {
    for profile in PROFILES {
        for (before, text) in [(line_keys(profile), LINES), (char_keys(profile), CHARS)] {
            let (mut control, _dir) = viewer(profile);
            keys(&mut control, before);
            key(&mut control, "y");
            assert_eq!(copied(), [text], "the control, {profile} {before}");
            let wanted = snapshot(&mut control);

            let (mut view, _dir) = viewer(profile);
            keys(&mut view, before);
            typed(&mut view, "sel.yank target=selection");

            assert_eq!(copied(), [text], "{profile} {before}");
            assert!(!column_is_on(&mut view), "{profile} {before}");
            assert_eq!(snapshot(&mut view), wanted, "{profile} {before}");
        }
    }
}
