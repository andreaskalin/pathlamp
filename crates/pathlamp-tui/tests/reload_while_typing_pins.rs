//! What a reload while a search is typed does today and is right
//! (reload-while-typing, release 2); `reload_while_typing.rs` has the
//! cases it gets wrong. In the cursor mode: a reload leaves the cursor
//! where typing left it, and then one more typed character, Enter and
//! Escape do what they do in a viewer that had the new text from the
//! start (`docs/configuration.md`, "Files that change"). With the cursor
//! mode off the cursor line goes to the match as it is typed, and these
//! tests pin what a reload then does.
//!
//! The match is off the screen (`zebra`, which scrolls it) or on it
//! (`plain 5`); the cursor is on the second row of a wrapped line.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use reload_while_typing_common::*;

#[test]
fn cursor_zebra_reload_same_then_char() {
    then_key(true, "zebr", ZEBRA, Reload::Same, "a");
}

#[test]
fn cursor_zebra_reload_same_then_enter() {
    then_key(true, ZEBRA, ZEBRA, Reload::Same, "enter");
}

#[test]
fn cursor_zebra_reload_same_then_esc() {
    then_key(true, ZEBRA, ZEBRA, Reload::Same, "esc");
}

#[test]
fn cursor_zebra_reload_above_then_char() {
    then_key(true, "zebr", ZEBRA, Reload::Above, "a");
}

#[test]
fn cursor_zebra_reload_above_then_enter() {
    then_key(true, ZEBRA, ZEBRA, Reload::Above, "enter");
}

#[test]
fn cursor_zebra_reload_above_then_esc() {
    then_key(true, ZEBRA, ZEBRA, Reload::Above, "esc");
}

#[test]
fn cursor_zebra_reload_gone_then_char() {
    then_key(true, "zebr", ZEBRA, Reload::Gone, "a");
}

#[test]
fn cursor_zebra_reload_gone_then_esc() {
    then_key(true, ZEBRA, ZEBRA, Reload::Gone, "esc");
}

#[test]
fn cursor_zebra_reload_nearer_then_char() {
    then_key(true, "zebr", ZEBRA, Reload::Nearer, "a");
}

#[test]
fn cursor_zebra_reload_nearer_then_esc() {
    then_key(true, ZEBRA, ZEBRA, Reload::Nearer, "esc");
}

#[test]
fn cursor_plain5_reload_same_then_char() {
    then_key(true, "plain ", PLAIN, Reload::Same, "5");
}

#[test]
fn cursor_plain5_reload_same_then_esc() {
    then_key(true, PLAIN, PLAIN, Reload::Same, "esc");
}

#[test]
fn cursor_plain5_reload_above_then_char() {
    then_key(true, "plain ", PLAIN, Reload::Above, "5");
}

#[test]
fn cursor_plain5_reload_above_then_esc() {
    then_key(true, PLAIN, PLAIN, Reload::Above, "esc");
}

#[test]
fn cursor_plain5_reload_gone_then_char() {
    then_key(true, "plain ", PLAIN, Reload::Gone, "5");
}

#[test]
fn cursor_plain5_reload_gone_then_esc() {
    then_key(true, PLAIN, PLAIN, Reload::Gone, "esc");
}

#[test]
fn cursor_plain5_reload_nearer_then_char() {
    then_key(true, "plain ", PLAIN, Reload::Nearer, "5");
}

#[test]
fn cursor_plain5_reload_nearer_then_esc() {
    then_key(true, PLAIN, PLAIN, Reload::Nearer, "esc");
}

#[test]
fn plain_zebra_reload_same() {
    after_reload(false, ZEBRA, Reload::Same);
}

#[test]
fn plain_zebra_reload_same_then_char() {
    then_key(false, "zebr", ZEBRA, Reload::Same, "a");
}

#[test]
fn plain_zebra_reload_same_then_enter() {
    then_key(false, ZEBRA, ZEBRA, Reload::Same, "enter");
}

#[test]
fn plain_zebra_reload_same_then_esc() {
    then_key(false, ZEBRA, ZEBRA, Reload::Same, "esc");
}

#[test]
fn plain_zebra_reload_above() {
    after_reload(false, ZEBRA, Reload::Above);
}

#[test]
fn plain_zebra_reload_above_then_char() {
    then_key(false, "zebr", ZEBRA, Reload::Above, "a");
}

#[test]
fn plain_zebra_reload_above_then_enter() {
    then_key(false, ZEBRA, ZEBRA, Reload::Above, "enter");
}

#[test]
fn plain_zebra_reload_above_then_esc() {
    then_key(false, ZEBRA, ZEBRA, Reload::Above, "esc");
}

#[test]
fn plain_zebra_reload_gone_then_char() {
    then_key(false, "zebr", ZEBRA, Reload::Gone, "a");
}

#[test]
fn plain_zebra_reload_gone_then_esc() {
    then_key(false, ZEBRA, ZEBRA, Reload::Gone, "esc");
}

#[test]
fn plain_zebra_reload_nearer_then_char() {
    then_key(false, "zebr", ZEBRA, Reload::Nearer, "a");
}

#[test]
fn plain_zebra_reload_nearer_then_enter() {
    then_key(false, ZEBRA, ZEBRA, Reload::Nearer, "enter");
}

#[test]
fn plain_zebra_reload_nearer_then_esc() {
    then_key(false, ZEBRA, ZEBRA, Reload::Nearer, "esc");
}

#[test]
fn plain_plain5_reload_same() {
    after_reload(false, PLAIN, Reload::Same);
}

#[test]
fn plain_plain5_reload_same_then_char() {
    then_key(false, "plain ", PLAIN, Reload::Same, "5");
}

#[test]
fn plain_plain5_reload_same_then_enter() {
    then_key(false, PLAIN, PLAIN, Reload::Same, "enter");
}

#[test]
fn plain_plain5_reload_same_then_esc() {
    then_key(false, PLAIN, PLAIN, Reload::Same, "esc");
}

#[test]
fn plain_plain5_reload_above() {
    after_reload(false, PLAIN, Reload::Above);
}

#[test]
fn plain_plain5_reload_above_then_char() {
    then_key(false, "plain ", PLAIN, Reload::Above, "5");
}

#[test]
fn plain_plain5_reload_above_then_enter() {
    then_key(false, PLAIN, PLAIN, Reload::Above, "enter");
}

#[test]
fn plain_plain5_reload_above_then_esc() {
    then_key(false, PLAIN, PLAIN, Reload::Above, "esc");
}

#[test]
fn plain_plain5_reload_gone_then_char() {
    then_key(false, "plain ", PLAIN, Reload::Gone, "5");
}

#[test]
fn plain_plain5_reload_gone_then_esc() {
    then_key(false, PLAIN, PLAIN, Reload::Gone, "esc");
}

#[test]
fn plain_plain5_reload_nearer_then_char() {
    then_key(false, "plain ", PLAIN, Reload::Nearer, "5");
}

#[test]
fn plain_plain5_reload_nearer_then_enter() {
    then_key(false, PLAIN, PLAIN, Reload::Nearer, "enter");
}

#[test]
fn plain_plain5_reload_nearer_then_esc() {
    then_key(false, PLAIN, PLAIN, Reload::Nearer, "esc");
}
