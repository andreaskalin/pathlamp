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

// ---- escape -----------------------------------------------------------

#[test]
fn escape_from_the_command_prompt_gives_back_the_mode_and_the_selection() {
    assert_every_way(nothing, |view, _| {
        key(view, ":");
        key(view, "esc");
    });
}

#[test]
fn escape_after_typing_in_the_command_prompt_gives_them_back() {
    assert_every_way(nothing, |view, _| {
        key(view, ":");
        chars(view, "jjlv Vy");
        key(view, "esc");
    });
}

#[test]
fn escape_from_the_command_prompt_opened_with_alt_x_gives_them_back() {
    let found = difference("emacs", "V j", nothing, |view, _| {
        key(view, "alt-x");
        key(view, "esc");
    });
    assert_eq!(found, None);
}

/// `prompt.open kind=<kind>` and Escape.
fn assert_escape_from(kind: &str) {
    assert_every_way(nothing, |view, _| {
        ok(view, "prompt.open", json!({ "kind": kind }));
        key(view, "esc");
    });
}

/// Whether the last row is the status line, with the document's name, and
/// not a prompt's.
fn status_is_the_documents(view: &mut pathlamp_tui::EventLoop) -> bool {
    status(view).contains("doc.txt")
}
