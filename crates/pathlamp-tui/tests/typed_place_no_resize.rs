//! A reload that leaves the match typed the same and on the screen moves
//! nothing, also without a resize (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use typed_place_common::*;

/// The match scrolled the cursor's row away: the cursor is on the nearest
/// row of the screen, in the column it had.
#[test]
fn the_column_stays_over_a_reload_without_a_resize() {
    stays((80, 24), From::Cursor(45, 75, -3), "gamma d", &[], 43);
}
