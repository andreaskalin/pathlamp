//! Nothing but a search opens a drawn diagram (markdown 6, mermaid-source):
//! no jump, whatever is marked where it leads, and no search where nothing
//! is drawn.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const WHOLE: u16 = 140;

#[track_caller]
fn assert_drawn(view: &mut EventLoop, what: &str) {
    assert_eq!(frames(view), [frame_of(AB, 60), frame_of(CD, 60)], "{what}");
}

/// A jump to a place in a diagram, a mark there and the way back and forth
/// are no search, also with a match of the last one at that very place.
#[test]
fn a_jump_into_a_block_leaves_it_drawn() {
    let mut v = sized(&format!("[to](doc.md:27)\n\n{}", two()), 60, WHOLE);
    let path = v.path.to_str().unwrap().to_owned();
    let view = &mut v.view;
    for searched in [false, true] {
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        if searched {
            // Its matches are marked, and some are in each of the blocks.
            found(view, "paragraph 0|flowchart|Alpha|Gamma");
            assert_drawn(view, "the search is at a paragraph");
        }
        for line in [28, 28, 29, 41, 41, 29, 1] {
            ok(view, "nav.goto", json!({"path": path, "line": line}));
            assert_drawn(view, &format!("line {line}, {searched}"));
        }
        ok(
            view,
            "nav.goto",
            json!({"path": path, "line": 29, "col": 7}),
        );
        assert_drawn(view, "a character");
        ok(view, "mark.set", json!({"name": "a"}));
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        for _ in 0..2 {
            ok(view, "mark.jump", json!({"name": "a"}));
            assert_drawn(view, "a mark");
        }
        for step in ["nav.back", "nav.back", "nav.forward", "nav.forward"] {
            run(view, step);
            assert_drawn(view, step);
        }
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        ok(
            view,
            "view.goto",
            json!({"target": "link", "direction": "next"}),
        );
        key(view, "enter");
        assert_eq!(cursor(view), 27);
        assert_drawn(view, "a link");
    }
}

/// The history leads to the match, which no search does now.
#[test]
fn the_way_forward_to_a_match_after_a_clear_leaves_the_block_drawn() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    found(view, "Beta");
    run(view, "search.clear");
    run(view, "nav.back");
    assert_drawn(view, "back");
    run(view, "nav.forward");
    assert_eq!(cursor(view), 27);
    assert_drawn(view, "forward");
}

/// The results of a search in the project, of which one is in a diagram.
#[test]
fn a_result_of_a_project_search_leaves_the_block_drawn() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    for _ in 0..2 {
        ok(view, "search.filter_lines", json!({"pattern": "Delta"}));
        key(view, "enter");
        assert_eq!(current(view), "doc.md");
        assert_eq!(cursor(view), 40);
        assert_drawn(view, "a result");
        run(view, "nav.back");
        run(view, "nav.back");
        assert_eq!(current(view), "doc.md");
        assert_drawn(view, "back");
    }
}

/// With nothing drawn there is nothing to open: the block is drawn when the
/// document is drawn again, as any other.
#[test]
fn a_search_where_nothing_is_drawn_opens_nothing() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    key(view, "=");
    found(view, "Beta");
    key(view, "=");
    settle(view);
    assert_drawn(view, "as written");
    set_draw(view, false);
    found(view, "Delta");
    set_draw(view, true);
    settle(view);
    assert_drawn(view, "view.draw");
}

/// A clear with nothing opened moves nothing and draws nothing.
#[test]
fn a_clear_with_no_block_open_leaves_the_screen() {
    let mut v = sized(&two(), 60, 24);
    let view = &mut v.view;
    found(view, "paragraph 13");
    let (before, at, jobs) = (body(view), location(view), drawings(view));
    for _ in 0..2 {
        run(view, "search.clear");
        assert_eq!((body(view), location(view)), (before.clone(), at));
        assert_eq!(marks(view), []);
    }
    assert_eq!(drawings(view), jobs);
}
