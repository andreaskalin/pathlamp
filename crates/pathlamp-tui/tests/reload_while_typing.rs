//! A reload while a search is typed leaves the cursor where typing left
//! it (reload-while-typing, release 2). While the prompt is open the
//! cursor does not go to the match; a reload does not put it there
//! either, whatever the new text is: the viewer is as one that had the
//! new text from the start and had the same typed (`docs/configuration.md`,
//! "Files that change"). Then one more typed character, Enter and Escape
//! do what they do in that viewer.
//!
//! The match is off the screen (`zebra`, which scrolls it) or on it
//! (`plain 5`); the cursor is on the second row of a wrapped line. With
//! the cursor mode off the tests are pins of what a reload does.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use reload_while_typing_common::*;

#[test]
fn cursor_zebra_reload_same() {
    after_reload(true, ZEBRA, Reload::Same);
}

#[test]
fn cursor_zebra_reload_above() {
    after_reload(true, ZEBRA, Reload::Above);
}

#[test]
fn cursor_zebra_reload_gone() {
    after_reload(true, ZEBRA, Reload::Gone);
}

#[test]
fn cursor_zebra_reload_gone_then_enter() {
    then_key(true, ZEBRA, ZEBRA, Reload::Gone, "enter");
}

#[test]
fn cursor_zebra_reload_nearer() {
    after_reload(true, ZEBRA, Reload::Nearer);
}

#[test]
fn cursor_zebra_reload_nearer_then_enter() {
    then_key(true, ZEBRA, ZEBRA, Reload::Nearer, "enter");
}

#[test]
fn cursor_plain5_reload_same() {
    after_reload(true, PLAIN, Reload::Same);
}

#[test]
fn cursor_plain5_reload_same_then_enter() {
    then_key(true, PLAIN, PLAIN, Reload::Same, "enter");
}

#[test]
fn cursor_plain5_reload_above() {
    after_reload(true, PLAIN, Reload::Above);
}

#[test]
fn cursor_plain5_reload_above_then_enter() {
    then_key(true, PLAIN, PLAIN, Reload::Above, "enter");
}

#[test]
fn cursor_plain5_reload_gone() {
    after_reload(true, PLAIN, Reload::Gone);
}

#[test]
fn cursor_plain5_reload_gone_then_enter() {
    then_key(true, PLAIN, PLAIN, Reload::Gone, "enter");
}

#[test]
fn cursor_plain5_reload_nearer() {
    after_reload(true, PLAIN, Reload::Nearer);
}

#[test]
fn cursor_plain5_reload_nearer_then_enter() {
    then_key(true, PLAIN, PLAIN, Reload::Nearer, "enter");
}

#[test]
fn cursor_zebra_reload_same_is_literally_nothing() {
    literally_the_same(ZEBRA);
}

#[test]
fn cursor_zebra_reload_above_keeps_text_and_row_of_screen() {
    literally_above(ZEBRA);
}

#[test]
fn cursor_plain5_reload_same_is_literally_nothing() {
    literally_the_same(PLAIN);
}

#[test]
fn cursor_plain5_reload_above_keeps_text_and_row_of_screen() {
    literally_above(PLAIN);
}
