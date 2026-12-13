//! A mouse gesture that did something pauses follow mode: the viewer
//! dispatches `user.follow state=pause` for it, as a key does through
//! the session. A gesture that did nothing (a right click, a click on
//! the status row, a wheel tick with nowhere to scroll) leaves it be.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::runtime::MouseButton;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

fn text() -> String {
    (1..=60)
        .map(|n| format!("line {n}\n\n"))
        .collect::<String>()
}

/// A viewer on a long document in a project of its own (a `.git`
/// directory), following.
fn following() -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = file("doc.md", &text());
    std::fs::create_dir_all(path.parent().unwrap().join(".git")).unwrap();
    let mut view = viewing_path(
        &path,
        Size {
            width: 40,
            height: 12,
        },
        true,
    );
    let started = ok(&mut view, "user.follow", json!({"state": "start"}));
    assert_eq!(started["following"], true, "{started}");
    (view, tmp)
}

fn paused(view: &mut EventLoop) -> bool {
    ok(view, "user.follow", json!({}))["paused"]
        .as_bool()
        .unwrap()
}

#[test]
fn a_wheel_tick_that_scrolls_pauses_following() {
    let (mut view, _tmp) = following();
    assert!(!paused(&mut view));
    wheel(&mut view, true, 5, 3);
    assert!(paused(&mut view));
}

#[test]
fn a_click_that_moves_the_cursor_pauses_following() {
    let (mut view, _tmp) = following();
    let (col, row) = cell_of(&mut view, "line 3", 1);
    click(&mut view, col, row);
    assert!(paused(&mut view));
}

#[test]
fn a_gesture_that_did_nothing_leaves_following_alone() {
    let (mut view, _tmp) = following();
    click_with(&mut view, MouseButton::Right, 5, 3);
    let status_row = u16::try_from(screen(&mut view).len()).unwrap();
    click(&mut view, 5, status_row);
    assert!(!paused(&mut view));
}

#[test]
fn a_gesture_while_not_following_runs_no_follow_command() {
    let (_tmp, path) = file("doc.md", &text());
    let mut view = viewing_path(
        &path,
        Size {
            width: 40,
            height: 12,
        },
        true,
    );
    wheel(&mut view, true, 5, 3);
    let said = ok(&mut view, "user.follow", json!({}));
    assert_eq!(said["following"], false, "{said}");
    assert_eq!(said["paused"], false, "{said}");
}
