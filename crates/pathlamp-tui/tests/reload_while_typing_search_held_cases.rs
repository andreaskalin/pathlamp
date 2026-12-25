//! The cases of `reload_while_typing_cases` with the search held over each
//! reload (keys-never-wait-for-a-search, release 2): the list is that
//! file's, and the shared helpers hold the search in this program (`HELD`).
#![allow(clippy::duplicate_mod)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

#[path = "reload_while_typing_cases.rs"]
mod cases;
