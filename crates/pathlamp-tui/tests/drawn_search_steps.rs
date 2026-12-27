//! The next and the previous match over drawn diagrams (markdown 6,
//! mermaid-source): the same matches in the same order as in a viewer that
//! never draws, with the cursor mode on and off, the blocks opened by the
//! search, drawn again by a clear, or passed.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Where a step has led: the session's place, the cursor's line, and what
/// the status line says.
fn at(view: &mut EventLoop) -> ((u64, u64), u64, String) {
    (location(view), cursor(view), said(view))
}

/// Two matches in each block on lines of their own, one in the fence, some
/// around; the matches are fewer than the steps.
const PATTERN: &str = "flowchart|Alpha|Beta|Delta|paragraph [12]3|mermaid";

fn walk(on: bool, clears: bool, keys: &[&str]) {
    let mut twins = [sized(&two(), 60, 24), plain(&two(), 60, 24)];
    for v in &mut twins {
        let view = &mut v.view;
        cursor_mode(view, on);
        key(view, "/");
        typed(view, PATTERN);
        key(view, "enter");
    }
    let [v, never] = &mut twins;
    let count = run(&mut v.view, "search.matches")["matches"]
        .as_array()
        .unwrap()
        .len();
    for keys in keys {
        for step in 0..count + 2 {
            if clears {
                run(&mut v.view, "search.clear");
                run(&mut never.view, "search.clear");
                let places = [&mut v.view, &mut never.view].map(location);
                assert_eq!(places[0], places[1], "{keys} {step}, {on}: cleared");
            }
            for part in keys.chars() {
                key(&mut v.view, &part.to_string());
                key(&mut never.view, &part.to_string());
            }
            let what = format!("{keys}, step {step}, the cursor mode {on}, clears {clears}");
            assert_eq!(at(&mut v.view), at(&mut never.view), "{what}");
            let opened = cursor_on_text(&mut v.view);
            assert!(opened, "{what}: {:#?}", body(&mut v.view));
        }
    }
}

/// Whether the row the cursor is on is none of a drawing: it is the text of
/// the match.
fn cursor_on_text(view: &mut EventLoop) -> bool {
    let row = usize::try_from(screen_row(view)).unwrap();
    let shown = body(view)[row].clone();
    let text = ["paragraph", "flowchart", "[", "┌ mermaid"];
    text.iter().any(|text| shown.contains(text))
}

#[test]
fn the_steps_forwards_and_backwards_are_those_of_the_source() {
    for on in [false, true] {
        walk(on, false, &["n", "N", "n"]);
        walk(on, false, &["2n", "3N"]);
    }
}

/// After a clear the cursor is on a drawing, all of whose rows show all of
/// the block: the step is from the match that was there.
#[test]
fn a_step_after_a_clear_goes_on_from_the_match_the_cursor_was_on() {
    for on in [false, true] {
        walk(on, true, &["n", "N"]);
    }
}

/// The steps of a search in progress, by a script.
#[test]
fn the_steps_of_a_search_in_progress_are_those_of_the_source() {
    for on in [false, true] {
        let mut twins = [sized(&two(), 60, 24), plain(&two(), 60, 24)];
        for v in &mut twins {
            cursor_mode(&mut v.view, on);
            find(&mut v.view, PATTERN);
        }
        let [v, never] = &mut twins;
        for step in ["search.next", "search.next", "search.next", "search.prev"] {
            for _ in 0..3 {
                let params = json!({"count": 1});
                let found = ok(&mut v.view, step, params.clone());
                let expected = ok(&mut never.view, step, params);
                assert_eq!(found["pos"], expected["pos"]);
                assert!(found["pos"]["offset"].is_u64(), "{found}");
                assert_eq!(found["wrapped"], expected["wrapped"]);
                assert_eq!(at(&mut v.view), at(&mut never.view), "{on} {step}");
            }
        }
    }
}
