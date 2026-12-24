//! The cases of `reload_while_typing` with the search held
//! (keys-never-wait-for-a-search, release 2): the list of cases is that
//! file's and `reload_while_typing_pins`'s, and the shared helpers hold
//! the search in this program (`HELD`).
#![allow(clippy::duplicate_mod)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

#[path = "reload_while_typing.rs"]
mod cases;
#[path = "reload_while_typing_pins.rs"]
mod pins;
