//! The resizes of typed-place-after-resize (release 2) that already keep
//! the screen over a reload.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use typed_place_common::*;

/// The story's screen and search: 80x24, the cursor at 45:75 scrolled
/// three rows up, `gamma d`, line 43 changed.
fn story(sizes: &[(u16, u16)]) {
    let from = From::Cursor(45, 75, -3);
    stays((80, 24), from, "gamma d", sizes, 43);
}

#[test]
fn a_wider_screen_keeps_the_screen() {
    story(&[(100, 24)]);
}

#[test]
fn a_wider_and_taller_screen_keeps_the_screen() {
    story(&[(100, 30)]);
}

#[test]
fn a_narrower_screen_keeps_the_screen() {
    story(&[(70, 24)]);
}

#[test]
fn a_taller_screen_keeps_the_screen() {
    story(&[(80, 30)]);
}

#[test]
fn a_wider_screen_and_back_keeps_the_screen() {
    story(&[(100, 24), (80, 24)]);
}

#[test]
fn a_narrower_screen_and_back_keeps_the_screen() {
    story(&[(40, 24), (80, 24)]);
}

#[test]
fn a_taller_screen_and_back_keeps_the_screen() {
    story(&[(80, 30), (80, 24)]);
}

#[test]
fn a_wider_screen_keeps_the_screen_with_the_mode_off() {
    stays((40, 12), From::Scrolled(5), "short 59", &[(60, 12)], 19);
}
