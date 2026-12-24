//! After a resize of the terminal the session is still on the match of
//! the search, not at the start of its line, so `n` and `N` go on from it
//! (resize-keeps-match, release 2).
//!
//! The cursor mode is off here; `resize_keeps_match_guards.rs` has it on,
//! which is right already.

mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use mouse_select_common::*;
use pathlamp_tui::{Event, Size};
use resize_match_common::*;
use serde_json::json;

/// Match `n` of the text stays the session's place at every size.
#[track_caller]
fn stays(n: usize) {
    let text = text();
    for size in SIZES {
        for then in [Then::Job, Then::Command] {
            let (mut view, _dir) = on_match(&text, "a.txt", false, n);
            resize(&mut view, size, then);
            let at = offset(&mut view);
            assert_eq!(at, match_at(&text, n), "match {n}, {size:?}, {then:?}");
        }
    }
}

/// `step` after the resize goes from match 2 to match `wanted`.
#[track_caller]
fn goes_on(step: &str, wanted: usize) {
    let text = text();
    for size in SIZES {
        for then in [Then::Job, Then::Command] {
            let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
            resize(&mut view, size, then);
            key(&mut view, step);
            let at = offset(&mut view);
            assert_eq!(at, match_at(&text, wanted), "{step}, {size:?}, {then:?}");
        }
    }
}

#[test]
fn a_resize_keeps_the_first_match_of_a_line() {
    stays(1);
}

#[test]
fn a_resize_keeps_a_match_on_a_later_row_of_a_wrapped_line() {
    stays(2);
}

#[test]
fn a_resize_keeps_the_second_match_of_a_line_of_one_row() {
    stays(5);
}

#[test]
fn a_resize_keeps_the_match_that_enter_went_to() {
    let text = text();
    let (mut view, _dir) = selecting(&text, "a.txt", WIDTH, HEIGHT);
    search(&mut view, "word iota");
    assert_eq!(offset(&mut view), match_at(&text, 2), "the fixture");
    resize(&mut view, (40, 16), Then::Job);
    assert_eq!(offset(&mut view), match_at(&text, 2));
}

#[test]
fn n_after_a_resize_goes_to_the_match_after() {
    goes_on("n", 3);
}

#[test]
fn shift_n_after_a_resize_goes_to_the_match_before() {
    goes_on("N", 1);
}

/// The job finished after the resize and before the key, and the loop
/// takes all three in one turn.
#[test]
fn n_in_the_turn_of_the_resize_and_of_a_finished_job_goes_to_the_match_after() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
    let (width, height) = (40, 16);
    send(&mut view, Event::Resize(Size { width, height }));
    send(&mut view, Event::JobFinished);
    key(&mut view, "n");
    assert_eq!(offset(&mut view), match_at(&text, 3));
}

/// The command tells the session at once: no job has to finish.
#[test]
fn view_resize_keeps_the_match() {
    let text = text();
    for (width, height) in SIZES {
        let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
        ok(
            &mut view,
            "view.resize",
            json!({ "width": width, "height": height }),
        );
        assert_eq!(offset(&mut view), match_at(&text, 2), "{width}x{height}");
    }
}

/// Two source lines that are one paragraph: the match is on the second.
#[test]
fn a_resize_keeps_a_match_in_a_markdown_paragraph() {
    let text = format!(
        "# Title\n\n{}alpha beta gamma delta\nepsilon zeta word eta word theta\n",
        "Some filler text.\n\n".repeat(12)
    );
    for size in [(40, 16), (70, 18)] {
        let (mut view, _dir) = on_match(&text, "a.md", false, 1);
        resize(&mut view, size, Then::Job);
        assert_eq!(offset(&mut view), match_at(&text, 1), "{size:?}");
    }
}

/// Another new layout that is no motion of the reader.
#[test]
fn lines_that_no_longer_wrap_keep_the_match() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
    ok(&mut view, "config.toggle", json!({ "name": "view.wrap" }));
    assert_eq!(offset(&mut view), match_at(&text, 2));
}

/// The file changes before the session has heard of the resize: the
/// reload is what tells it.
#[test]
fn a_resize_and_then_a_reload_keep_the_match() {
    let text = text();
    for size in SIZES {
        let (mut view, dir) = on_match(&text, "a.txt", false, 2);
        let path = dir.path().join("a.txt");
        std::fs::write(&path, format!("{text}one more line\n")).unwrap();
        let (width, height) = size;
        send(&mut view, Event::Resize(Size { width, height }));
        ok(&mut view, "doc.reload", json!({ "path": path }));
        assert_eq!(offset(&mut view), match_at(&text, 2), "{size:?}");
    }
}
