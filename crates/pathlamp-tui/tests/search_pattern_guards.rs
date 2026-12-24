//! What a pattern at `/` and `?` leaves as it was: a search by command is
//! plain unless it says otherwise, the project search and the find and
//! filter of a pane take text, and a line with no special character finds
//! what the plain search finds.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use pathlamp_tui::EventLoop;
use search_pattern_common::*;
use serde_json::{Value, json};
use std::thread;
use std::time::Duration;

fn ranges(view: &mut EventLoop) -> Value {
    ok(view, "search.matches", json!({}))["matches"].clone()
}

#[test]
fn search_start_without_a_mode_is_plain() {
    for (pattern, lines) in [("foo.bar", &[16][..]), ("foo(", &[35][..]), ("a.b", &[9])] {
        let (mut view, _dir) = viewer();

        ok(&mut view, "search.start", json!({ "pattern": pattern }));

        assert_eq!(matched(&mut view), lines, "{pattern}");
    }
}

#[test]
fn a_plain_search_by_command_repeated_by_an_empty_line_stays_plain() {
    for how in ["/", "?"] {
        let (mut view, _dir) = viewer();
        ok(
            &mut view,
            "search.start",
            json!({ "pattern": "a.b", "mode": "plain" }),
        );
        ok(&mut view, "search.accept", json!({}));
        go(&mut view, 1);

        key(&mut view, how);
        key(&mut view, "enter");

        assert_eq!(line(&mut view), 9, "{how}");
        assert_eq!(matched(&mut view), [9], "{how}");
        key(&mut view, "n");
        assert_eq!(line(&mut view), 9, "{how}: the only match");
    }
}

#[test]
fn a_line_with_no_special_character_finds_what_the_plain_search_finds() {
    let odd = "Zebra zebra ZEBRA a,b a-b a_b x=y <tag> &amp; 'q' \"r\" #1 50% ~/x a:b; hi! @me `c`";
    let text = format!("{odd}\nnone\n{odd}\nåäö ÅÄÖ straße\n");
    for pattern in [
        "zebra", "Zebra", "a,b", "a-b", "a_b", "x=y", "<tag>", "&amp;", "'q'", "\"r\"", "#1",
        "50%", "~/x", "a:b;", "hi!", "@me", "`c`", "b a", "åäö", "ÅÄ", "straße",
    ] {
        let (mut view, _dir) = selecting_wide(&text, "a.txt");
        ok(&mut view, "search.start", json!({ "pattern": pattern }));
        let plain = ranges(&mut view);
        ok(&mut view, "search.abort", json!({}));
        assert_ne!(plain, json!([]), "{pattern}");

        open(&mut view, "forward");
        insert(&mut view, pattern);

        assert_eq!(ranges(&mut view), plain, "{pattern}");
    }
}

#[test]
fn the_project_prompt_takes_text_unless_its_mode_preset_says_regex() {
    for (preset, pattern, found) in [
        (None, "main() {}", true),
        (None, "f. main", false),
        (Some("regex"), "f. main", true),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
        std::fs::write(tmp.path().join("main.rs"), "fn main() {}\n").unwrap();
        let path = std::fs::canonicalize(tmp.path().join("main.rs")).unwrap();
        let mut view = selecting_path(&path, 80, 14);
        let mut params = json!({ "kind": "project" });
        if let Some(mode) = preset {
            params["mode"] = json!(mode);
        }
        ok(&mut view, "prompt.open", params);
        insert(&mut view, pattern);

        ok(&mut view, "prompt.accept", json!({}));

        settle(&mut view);
        let listed = screen(&mut view)
            .iter()
            .any(|row| row.contains("1: fn main"));
        assert_eq!(listed, found, "{preset:?} {pattern}");
    }
}

/// Turns until no job runs.
fn settle(view: &mut EventLoop) {
    loop {
        let jobs = ok(view, "job.list", json!({}))["jobs"].clone();
        if jobs
            .as_array()
            .unwrap()
            .iter()
            .all(|job| job["state"] != "running")
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

const HEADINGS: &str = "# Top\n\n## aXb\n\nx\n\n## a.b\n\ny\n";

/// The rows of the table of contents pane, at the left of the screen.
fn pane(view: &mut EventLoop) -> String {
    screen(view)
        .iter()
        .skip(2)
        .take(10)
        .map(|row| row.chars().take(20).collect::<String>() + "\n")
        .collect()
}

#[test]
fn the_filter_of_a_pane_takes_text() {
    let (mut view, _dir) = selecting(HEADINGS, "a.md", 80, 14);
    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    ok(&mut view, "prompt.open", json!({ "kind": "filter" }));

    insert(&mut view, "a.b");

    let listed = pane(&mut view);
    assert!(listed.contains("a.b"), "{listed}");
    assert!(!listed.contains("aXb"), "{listed}");
}

#[test]
fn the_find_of_a_pane_takes_text() {
    let (mut view, _dir) = selecting(HEADINGS, "a.md", 80, 14);
    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    ok(&mut view, "prompt.open", json!({ "kind": "find" }));
    insert(&mut view, "a.b");

    ok(&mut view, "prompt.accept", json!({}));

    // The heading `a.b` on line 7, and not `aXb` above it.
    let at = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(at["line"], 7, "{at}");
}
