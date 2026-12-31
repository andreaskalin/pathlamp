//! What `search.clear` leaves alone (markdown 6, mermaid-source): the screen
//! where no block is open, in any document, and the place in a drawing that
//! was open, for the prompt that is opened there next.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Wide lines scrolled to the right, in a window that was made wider since: the
/// scroll is less than the reader chose, as far as the lines reach.
#[test]
fn a_clear_with_no_block_open_leaves_the_sideways_scroll() {
    let lines: String = (10..40)
        .map(|n| format!("line {n} {}\n", "0123456789".repeat(9)))
        .collect();
    let text = format!("```text\n{lines}```\n\n{}", fenced(AB));
    for by_key in [false, true] {
        let mut v = sized(&text, 60, 20);
        let view = &mut v.view;
        ok(view, "view.wrap", json!({"enabled": false}));
        ok(view, "view.hscroll", json!({"count": 30}));
        assert_eq!(info(view)["hscroll"], 30, "the premise");
        resize(view, 90, 20);
        settle(view);
        let before = all(view);
        assert!(
            before["view"]["hscroll"].as_u64().unwrap() < 30,
            "the premise"
        );
        if by_key {
            key(view, "esc");
        } else {
            run(view, "search.clear");
        }
        assert_eq!(all(view), before, "by key: {by_key}");
    }
}

/// After a clear in the cursor mode the cursor is on a row of the drawing,
/// none of whose rows is the match's. The prompt opened there moves nothing,
/// and `n` goes on from the match.
#[test]
fn the_prompt_opened_after_a_clear_leaves_the_cursor_on_its_row_of_the_drawing() {
    let more: String = (0..5)
        .map(|n| format!("    b --> c{n}[More{n}]\n"))
        .collect();
    let text = format!(
        "{}{}\n{}",
        paragraphs(0..6),
        fenced(&format!("{AB}{more}")),
        paragraphs(6..40)
    );
    for on in [false, true] {
        for pattern in ["Alpha", "More2", "More4"] {
            for prompt in ["/", "?", ":"] {
                for motion in [None, Some("j"), Some("k")] {
                    let what = format!("{pattern}, {motion:?}, {prompt}, the cursor mode {on}");
                    let mut v = sized(&text, 60, 30);
                    let view = &mut v.view;
                    cursor_mode(view, on);
                    key(view, "/");
                    typed(view, pattern);
                    key(view, "enter");
                    run(view, "search.clear");
                    if let Some(motion) = motion {
                        key(view, motion);
                    }
                    let place = |view: &mut EventLoop| (screen_row(view), top(view));
                    let (before, at) = (place(view), all(view));
                    key(view, prompt);
                    assert_eq!(place(view), before, "{what}: opened");
                    key(view, "esc");
                    assert_eq!(all(view), at, "{what}: given up");
                }
            }
        }
    }
}

/// `search.clear` draws the block a search opened again, and ends the choice
/// of a link as it does without one.
#[test]
fn a_clear_with_a_block_open_ends_the_choice_of_a_link() {
    let text = format!("[a](a.md)\n\n{}", fenced(AB));
    let mut v = sized(&text, 60, 30);
    let view = &mut v.view;
    found(view, "Alpha");
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    run(view, "search.clear");
    let error = dispatch(view, "view.follow", json!({})).expect_err("no link is chosen");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
}
