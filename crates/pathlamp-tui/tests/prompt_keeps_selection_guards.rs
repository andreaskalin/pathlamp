//! What is right already around a selection and a prompt, and must stay
//! (release 5, prompt-keeps-the-selection).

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

/// A project of `doc.md` ([`HEADED`]), `other.md` and `third.md`, in the
/// mode with a selection.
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

/// Turns the loop until `done` holds.
fn until(view: &mut EventLoop, what: &str, done: impl Fn(&mut EventLoop) -> bool) {
    let give_up = Instant::now() + Duration::from_secs(20);
    while !done(view) {
        assert!(Instant::now() < give_up, "{what}: {:#?}", screen(view));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn mode_has_ended(view: &mut EventLoop, what: &str) {
    for _ in 0..3 {
        ok(view, "view.info", json!({}));
    }
    assert!(!column_is_on(view), "{what}: the column is off");
    assert_eq!(selected(view), None, "{what}: nothing is selected");
}

// ---- the search prompt ------------------------------------------------

#[test]
fn the_search_prompt_extends_the_selection() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, char_keys(profile));

        key(&mut view, "/");
        chars(&mut view, "two");
        key(&mut view, "enter");

        assert_eq!(
            selected(&mut view).as_deref(),
            Some("alpha one\nbravo t"),
            "{profile}"
        );
        assert!(column_is_on(&mut view), "{profile}");
    }
}

#[test]
fn escape_from_the_search_prompt_gives_back_the_selection() {
    assert_every_way(nothing, |view, _| {
        key(view, "/");
        chars(view, "delta");
        key(view, "esc");
    });
}

// ---- going somewhere --------------------------------------------------

#[test]
fn the_file_finder_going_to_a_file_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = selecting_in_a_project(profile);
        ok(&mut view, "prompt.open", json!({ "kind": "files" }));
        chars(&mut view, "other");
        until(&mut view, "the file", |v| {
            screen(v).iter().any(|row| row.contains("other.md"))
        });

        key(&mut view, "enter");

        until(&mut view, "the jump", |v| current(v) == "other.md");
        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn the_heading_finder_going_to_a_heading_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = selecting_in_a_project(profile);
        ok(&mut view, "prompt.open", json!({ "kind": "headings" }));
        chars(&mut view, "Two");
        until(&mut view, "the heading", |v| {
            screen(v).iter().skip(10).any(|row| row.contains("Two"))
        });

        key(&mut view, "enter");

        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn the_project_prompt_showing_its_results_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = selecting_in_a_project(profile);
        ok(&mut view, "prompt.open", json!({ "kind": "project" }));
        chars(&mut view, "body");

        key(&mut view, "enter");

        until(&mut view, "the results", |v| current(v) != "doc.md");
        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn showing_only_the_matching_lines_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = selecting_in_a_project(profile);
        ok(&mut view, "prompt.open", json!({ "kind": "lines" }));
        chars(&mut view, "bravo");

        key(&mut view, "enter");

        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn a_command_that_goes_to_another_document_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, dir) = viewer(profile);
        keys(&mut view, line_keys(profile));
        let other = dir.path().join("other.md");

        typed(&mut view, &format!("nav.goto path={}", other.display()));

        assert_eq!(current(&mut view), "other.md", "{profile}");
        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn a_command_that_turns_the_column_off_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, line_keys(profile));

        typed(&mut view, "view.column enabled=false");

        mode_has_ended(&mut view, profile);
    }
}

#[test]
fn a_command_that_gives_a_pane_the_focus_ends_the_mode() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        keys(&mut view, line_keys(profile));

        typed(&mut view, "pane.open name=toc");

        assert_eq!(focus(&mut view), "toc", "{profile}");
        mode_has_ended(&mut view, profile);
    }
}

// ---- a selection made without the column cursor -----------------------

#[test]
fn a_selection_set_by_a_command_stays_over_the_command_prompt() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        set(&mut view, 0, 14);
        let before = snapshot(&mut view);

        key(&mut view, ":");
        assert_eq!(snapshot(&mut view), before, "{profile}");
        key(&mut view, "esc");
        assert_eq!(snapshot(&mut view), before, "{profile}");

        typed(&mut view, "sel.yank target=selection");
        assert_eq!(copied(), ["alpha one\nbrav"], "{profile}");
    }
}

#[test]
fn a_selection_dragged_with_the_mouse_stays_over_the_command_prompt() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer(profile);
        let from = cell_of(&mut view, "alpha", 0);
        let to = cell_of(&mut view, "bravo", 2);
        drag(&mut view, from, to);
        let before = snapshot(&mut view);
        assert_ne!(sel_range(&mut view), None, "{profile}");
        let copies = copied().len();

        key(&mut view, ":");
        key(&mut view, "esc");

        assert_eq!(snapshot(&mut view), before, "{profile}");
        assert_eq!(copied().len(), copies, "{profile}");
    }
}
