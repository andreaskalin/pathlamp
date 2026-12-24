//! `pathlamp caps` in a Windows console: with no `TERM` it knows from the
//! console what it can do, and says where each value is from. These tests
//! only exist on Windows, and run on the Windows CI job.
#![cfg(windows)]

mod pseudo_console;

use pathlamp_ptytest::Screen;
use pseudo_console::{after, start, wait_shell_end};

fn caps(env: &[(&str, &str)]) -> Screen {
    let terminal = start(&["caps"], env, None);
    let screen = wait_shell_end(&terminal);
    assert_eq!(after(&screen, "status:"), "0", "{screen}");
    assert_eq!(
        after(&screen, "modes-after:"),
        after(&screen, "modes-before:"),
        "asking what the console can do changed it:\n{screen}"
    );
    screen
}

#[track_caller]
fn assert_lines(screen: &Screen, lines: &[&str]) {
    for line in lines {
        assert!(
            screen.rows().iter().any(|row| row == line),
            "no `{line}` in\n{screen}"
        );
    }
}

#[test]
fn a_console_without_term_is_named_field_by_field() {
    let screen = caps(&[]);
    assert_lines(
        &screen,
        &[
            "color: rgb (env)",
            "mouse: true (env)",
            "alternate_screen: true (env)",
            "bracketed_paste: true (env)",
            "title: true (env)",
            "unicode: utf8 (env)",
            "glyphs: unicode (env)",
            "underline: single (env)",
            "italic: false (default)",
            "osc8: false (default)",
        ],
    );
}

#[test]
fn windows_terminal_is_known_by_its_variable() {
    let screen = caps(&[("WT_SESSION", "0a1b2c3d-0000-4000-8000-000000000000")]);
    assert_lines(
        &screen,
        &[
            "italic: true (env)",
            "strikethrough: true (env)",
            "osc8: true (env)",
            "color: rgb (env)",
        ],
    );
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
