//! The status line says `follow` while `user.follow` is on and
//! `follow paused` while it is paused, in the indicator area beside
//! `indexing…` and the mouse state. Nothing when it is off.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

fn viewer(width: u16, mouse: bool) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = file("doc.md", "one\n\ntwo\n\nthree\n");
    std::fs::create_dir_all(path.parent().unwrap().join(".git")).unwrap();
    let view = viewing_path(&path, Size { width, height: 8 }, mouse);
    (view, tmp)
}

fn follow(view: &mut EventLoop, state: &str) {
    ok(view, "user.follow", json!({ "state": state }));
}

#[test]
fn the_status_line_follows_the_state_of_follow_mode() {
    let (mut view, _tmp) = viewer(60, true);
    assert!(!status(&mut view).contains("follow"));
    follow(&mut view, "start");
    let row = status(&mut view);
    assert!(
        row.contains("follow  mouse") && !row.contains("paused"),
        "{row:?}"
    );
    ok(&mut view, "keys.feed", json!({ "keys": "j" }));
    let row = status(&mut view);
    assert!(row.contains("follow paused  mouse"), "{row:?}");
    follow(&mut view, "resume");
    let row = status(&mut view);
    assert!(
        row.contains("follow  mouse") && !row.contains("paused"),
        "{row:?}"
    );
    follow(&mut view, "stop");
    assert!(!status(&mut view).contains("follow"));
}

#[test]
fn the_ascii_and_no_mouse_tiers_say_the_same_words() {
    let (mut view, _tmp) = viewer(60, false);
    follow(&mut view, "start");
    let row = status(&mut view);
    assert!(row.contains("follow  no mouse"), "{row:?}");
    follow(&mut view, "pause");
    let row = status(&mut view);
    assert!(row.contains("follow paused  no mouse"), "{row:?}");
}

#[test]
fn a_narrow_window_drops_the_indicator_before_it_touches_the_path() {
    let mut shown_at = None;
    for width in 20..70 {
        let (mut view, _tmp) = viewer(width, true);
        follow(&mut view, "start");
        let row = status(&mut view);
        assert!(row.contains("1/5"), "{width}: {row:?}");
        match row.find("follow") {
            Some(byte) => {
                // The path keeps its minimum, and nothing overlaps it.
                assert!(row[..byte].chars().count() >= 18, "{width}: {row:?}");
                shown_at.get_or_insert(width);
            }
            None => assert!(shown_at.is_none(), "{width}: {row:?}"),
        }
    }
    assert!(shown_at.is_some());
}

/// A viewer whose config declares `[commands.follow]`: a program that
/// leaves a marker file when it runs.
#[cfg(unix)]
fn declared() -> (EventLoop, tempfile::TempDir) {
    use pathlamp_tui::Viewing;
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-declared-")
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let program = dir.join("follow-program");
    let marker = dir.join("marker");
    std::fs::write(&program, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        format!("[commands.follow]\nrun = \"{}\"\n", program.display()),
    )
    .unwrap();
    let document = dir.join("doc.md");
    std::fs::write(&document, "one\n\ntwo\n\nthree\n").unwrap();
    let mut session = pathlamp_core::Session::with_config(
        &[pathlamp_tui::register],
        pathlamp_core::config_files::load(pathlamp_core::config_files::ConfigSpec {
            file: Some(dir.join("config.toml")),
            ..Default::default()
        }),
    );
    session.set_cache_dir(None);
    assert_eq!(session.config_issues(), []);
    let mut view = EventLoop::new(
        session,
        pathlamp_tui::Client::new_virtual(caps(true)),
        Size {
            width: 60,
            height: 8,
        },
    );
    view.open(document.to_str().unwrap(), pathlamp_layout::Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    (view, tmp)
}

/// A user's `[commands.follow]` replaces `user.follow`. The status
/// line reads the follow state from the session, it does not run the
/// command: a declared program never runs for it, and as the
/// declaration replaced the built-in nothing follows, so the line says
/// nothing about it.
#[cfg(unix)]
#[test]
fn the_status_line_does_not_run_a_declared_follow_command() {
    let (mut view, tmp) = declared();
    for notation in ["j", "j", "k", "g", "G"] {
        key(&mut view, notation);
        assert!(!status(&mut view).contains("follow"));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    key(&mut view, "j");
    assert!(
        !tmp.path().join("marker").exists(),
        "the declared program ran"
    );
}
