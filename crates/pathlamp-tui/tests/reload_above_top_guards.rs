//! Text and code, where a source line begins a row whatever is above it:
//! the cursor already stays on its character (reload-character-above-top,
//! release 2). The lines are wrapped.

mod above_top_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use above_top_common::*;

#[test]
fn text_keeps_the_cursor_on_its_character() {
    zeta("a.txt", &[], false);
    zeta("a.txt", &["head"], false);
}

#[test]
fn code_keeps_the_cursor_on_its_character() {
    zeta("a.rs", &[], false);
    zeta("a.rs", &["head"], false);
}

#[test]
fn text_and_code_keep_it_with_a_selection_begun() {
    zeta("a.txt", &[], true);
    zeta("a.rs", &["head"], true);
}
