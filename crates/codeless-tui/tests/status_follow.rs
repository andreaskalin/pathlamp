//! The status line says `follow` while `user.follow` is on and
//! `follow paused` while it is paused, in the indicator area beside
//! `indexing…` and the mouse state. Nothing when it is off.

mod mouse_common;

use codeless_tui::{EventLoop, Size};
use mouse_common::*;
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
