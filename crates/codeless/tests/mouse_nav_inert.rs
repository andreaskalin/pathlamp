//! Mouse input the viewer must leave alone, on a PTY: any-motion
//! reports, a drag, the other buttons, a press that is never released
//! and cells that are nowhere. Each test writes the reports, then types
//! `j` and waits for the cursor to be on line 2: the reports came
//! before the key, so when `j` has been read they have been too, and
//! a report that moved the cursor, scrolled or followed the link
//! would show.
//!
//! Any-motion (mode 1003, SGR button code 35 with no button held) is
//! never requested: the viewer writes `?1000h`, `?1002h` and `?1006h`
//! only, pinned in `mouse.rs` by
//! `starting_turns_on_exactly_modes_1000_1002_and_1006_and_never_1003`,
//! and so such input cannot arrive over a correctly configured terminal.
//! The test here documents the assumption: it also checks the bytes
//! written, and that stray motion reports do nothing if they arrive.

mod mouse_nav_common;

use mouse_nav_common::*;

const LINK_COL: u16 = 9;
const LINK_ROW: u16 = 4;

/// Writes `reports`, then `j`, and expects nothing but the `j`.
fn leaves_alone(session: &str, reports: &[String]) {
    let scratch = Scratch::new();
    let harness = scratch.view(session, "start.md");
    for report in reports {
        harness.send_raw(report.as_bytes()).unwrap();
    }
    harness.send_keys("j").unwrap();
    scratch.until(|| scratch.cursor(session) == 2);
    assert_eq!(scratch.current(session), "start.md");
    assert_eq!(scratch.ctl_result(session, &["view.info"])["top"], 0);
    quit(&harness);
}

#[test]
fn any_motion_reports_with_no_button_held_do_nothing_and_the_mode_is_never_requested() {
    let scratch = Scratch::new();
    let harness = scratch.view("i1", "start.md");
    let bytes = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(!bytes.contains("?1003"), "{bytes:?}");
    drop(harness);
    drop(scratch);

    let motions: Vec<String> = (0..6)
        .map(|n| format!("\x1b[<35;{};{}M", LINK_COL + n, LINK_ROW))
        .collect();
    leaves_alone("i2", &motions);
}

#[test]
fn a_drag_written_to_the_terminal_follows_no_link_and_moves_no_cursor() {
    leaves_alone(
        "i3",
        &[
            format!("\x1b[<0;{LINK_COL};{LINK_ROW}M"),
            format!("\x1b[<32;{};{}M", LINK_COL + 2, LINK_ROW + 2),
            format!("\x1b[<0;{};{}m", LINK_COL + 2, LINK_ROW + 2),
        ],
    );
}

#[test]
fn the_middle_and_right_buttons_written_to_the_terminal_do_nothing() {
    leaves_alone(
        "i4",
        &[
            format!("\x1b[<1;{LINK_COL};{LINK_ROW}M\x1b[<1;{LINK_COL};{LINK_ROW}m"),
            format!("\x1b[<2;{LINK_COL};{LINK_ROW}M\x1b[<2;{LINK_COL};{LINK_ROW}m"),
        ],
    );
}

#[test]
fn a_press_that_is_never_released_leaves_the_keys_working() {
    leaves_alone("i5", &[format!("\x1b[<0;{LINK_COL};{LINK_ROW}M")]);
}

#[test]
fn a_click_on_cells_that_are_nowhere_does_nothing() {
    leaves_alone(
        "i6",
        &[
            "\x1b[<0;65535;65535M\x1b[<0;65535;65535m".to_owned(),
            "\x1b[<0;81;25M\x1b[<0;81;25m".to_owned(),
            "\x1b[<0;0;0M\x1b[<0;0;0m".to_owned(),
            "\x1b[<65;999;999M\x1b[<64;0;4M".to_owned(),
        ],
    );
}
