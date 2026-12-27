//! A viewer made by the tests' shared constructors reaches no pane
//! somebody works in (release 5, tests-reach-no-real-pane): with the
//! names of a real zellij or tmux pane in the environment, the send key
//! `S`, and `enter` on the list it would open, start no program. A test
//! of sending has fakes of its own (`view_send_common`).
//!
//! Each test runs again in a process of its own with invented names set
//! and stand-ins, which write down that they were called, as the whole
//! of `PATH`. The random walks over the shipped keys are in
//! `keys_feed_sequence.rs`, with the same test on their own walk.

#![cfg(unix)]

mod from_a_pane_common;
mod mouse_common;
mod mouse_select_common;

use from_a_pane_common::{MUXES, from_a_pane};
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const TEXT: &str = "one two three\nsecond line\nthird\n";

/// Selects the whole text, presses `S`, waits for what that started, and
/// picks what a list would have on its first row.
fn select_and_send(view: &mut EventLoop) {
    mouse_common::ok(view, "keys.profile", json!({ "name": "vi" }));
    for key in ["v", "v", "G", "$"] {
        mouse_common::key(view, key);
    }
    let selected = mouse_common::ok(view, "sel.get", json!({}));
    assert!(selected.to_string().contains("second line"), "{selected}");
    mouse_common::key(view, "S");
    from_a_pane_common::no_job_runs(view);
    mouse_common::key(view, "enter");
    from_a_pane_common::no_job_runs(view);
}

#[test]
fn the_send_key_in_a_viewer_of_mouse_common_starts_no_program() {
    from_a_pane(
        "the_send_key_in_a_viewer_of_mouse_common_starts_no_program",
        &MUXES,
        || {
            let (_dir, path) = mouse_common::file("three.txt", TEXT);
            let size = Size {
                width: 100,
                height: 20,
            };
            select_and_send(&mut mouse_common::viewing_path(&path, size, true));
        },
    );
}

#[test]
fn the_send_key_in_a_viewer_of_mouse_select_common_starts_no_program() {
    from_a_pane(
        "the_send_key_in_a_viewer_of_mouse_select_common_starts_no_program",
        &MUXES,
        || {
            let (_dir, path) = mouse_common::file("three.txt", TEXT);
            select_and_send(&mut mouse_select_common::selecting_path(&path, 100, 20));
        },
    );
}
