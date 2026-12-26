//! What a command and an accepted prompt do to the cursor mode: what they
//! do to it without a prompt (release 5, prompt-keeps-the-selection).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;

use std::time::{Duration, Instant};

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use prompt_keeps_selection_common::*;
use serde_json::json;

const HEADED: &str = "# One\n\nalpha one\n\n## Two\n\nbravo body\n";

/// A project of `doc.md` ([`HEADED`]), in the mode with a selection on its
/// first line.
fn selecting_in_a_project(profile: &str) -> (EventLoop, tempfile::TempDir) {
    let (dir, path) = file("doc.md", HEADED);
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    let mut view = selecting_path(&path, 100, 20);
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    let before = if profile == "less" {
        "esc v v l l"
    } else {
        "v v l l"
    };
    keys(&mut view, before);
    assert!(selected(&mut view).is_some(), "{profile}");
    (view, dir)
}

/// Waits for a row of the finder's list with `listed` in it.
fn wait_listed(view: &mut EventLoop, listed: &str) {
    let give_up = Instant::now() + Duration::from_secs(20);
    while !screen(view).iter().skip(10).any(|row| row.contains(listed)) {
        assert!(Instant::now() < give_up, "{:#?}", screen(view));
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Opens a prompt of `kind`, presses Enter on the empty line, and expects
/// the mode and the selection as they were.
fn assert_empty_accept_keeps(kind: &str) {
    for profile in PROFILES {
        let (mut view, _dir) = selecting_in_a_project(profile);
        let before = snapshot(&mut view);

        ok(&mut view, "prompt.open", json!({ "kind": kind }));
        key(&mut view, "enter");

        assert!(status(&mut view).contains("doc.md"), "{profile} {kind}");
        assert_eq!(snapshot(&mut view), before, "{profile} {kind}");
        assert!(column_is_on(&mut view), "{profile} {kind}");
    }
}

#[test]
fn the_prompt_for_matching_lines_accepted_empty_leaves_the_mode_on() {
    assert_empty_accept_keeps("lines");
}

#[test]
fn the_project_prompt_accepted_empty_leaves_the_mode_on() {
    assert_empty_accept_keeps("project");
}

/// The finder goes by `nav.goto`, so choosing the file shown does what
/// that command does without a prompt.
#[test]
fn the_file_finder_choosing_the_file_shown_leaves_the_mode_on() {
    for profile in PROFILES {
        let (mut control, dir) = selecting_in_a_project(profile);
        let path = dir.path().join("doc.md");
        ok(&mut control, "nav.goto", json!({ "path": path }));
        let wanted = snapshot(&mut control);

        let (mut view, _dir) = selecting_in_a_project(profile);
        ok(&mut view, "prompt.open", json!({ "kind": "files" }));
        chars(&mut view, "doc");
        wait_listed(&mut view, "doc.md");
        key(&mut view, "enter");

        assert!(status(&mut view).contains("doc.md"), "{profile}");
        assert_eq!(snapshot(&mut view), wanted, "{profile}");
        assert!(column_is_on(&mut view), "{profile}");
        assert!(selected(&mut view).is_some(), "{profile}");
    }
}

#[test]
fn a_jump_typed_as_a_command_ends_the_mode_in_the_same_document() {
    for profile in PROFILES {
        let (mut view, dir) = viewer(profile);
        keys(&mut view, line_keys(profile));
        let shown = dir.path().join("doc.txt");

        typed(
            &mut view,
            &format!("nav.goto path={} line=4", shown.display()),
        );

        assert_eq!(snapshot(&mut view)["cursor"]["line"], 4, "{profile}");
        assert_eq!(selected(&mut view), None, "{profile}");
        assert!(!column_is_on(&mut view), "{profile}");
    }
}
