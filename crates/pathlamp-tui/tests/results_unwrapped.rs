//! `view.wrap` in a results document, as in a source or text document:
//! with `enabled` false each entry is one row, cut at the right edge,
//! `view.hscroll` shows the rest, and `view.wrap` wraps again.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::json;

/// The widest entry of the list of [`text`] ends here.
const END: usize = 84 - WIDTH as usize;

/// The widest row of the list of `search.tree` ends here: its line
/// number and colon are part of the row, and scroll with it.
const TREE_END: usize = 89 - WIDTH as usize;

// ----- one row an entry

#[test]
fn each_entry_of_a_filtered_list_is_one_row() {
    let (mut view, _dir) = listed();
    cut(&mut view);
    assert_eq!(body(&mut view), shown(&entries(), 0));
}

#[test]
fn each_heading_and_match_of_a_project_search_is_one_row() {
    let (mut view, _dir) = tree_listed();
    cut(&mut view);
    assert_eq!(body(&mut view), shown(&tree_entries(), 0));
}

// ----- sideways

/// Scrolls to the middle, past the end and back.
fn scrolls_to_the_end_and_back(view: &mut EventLoop, lines: &[String], end: usize) {
    cut(view);
    for (params, offset) in [
        (json!({ "offset": 20 }), 20),
        (json!({ "count": 500 }), end),
        (json!({ "count": -500 }), 0),
    ] {
        let answer = ok(view, "view.hscroll", params.clone());
        assert_eq!(answer["offset"], offset, "{params}");
        assert_eq!(body(view), shown(lines, offset), "{params}");
    }
}

#[test]
fn hscroll_shows_the_rest_of_a_long_entry_and_the_start_again() {
    let (mut view, _dir) = listed();
    scrolls_to_the_end_and_back(&mut view, &entries(), END);
}

#[test]
fn hscroll_shows_the_rest_of_a_long_match_of_a_project_search() {
    let (mut view, _dir) = tree_listed();
    scrolls_to_the_end_and_back(&mut view, &tree_entries(), TREE_END);
}

// ----- wrapping again, and what is answered

/// Asks `view.wrap` for one thing after another; each answer says how
/// the rows are then drawn.
fn answers_what_is_shown(view: &mut EventLoop, lines: &[String]) {
    let wrapped = body(view);
    let cut_rows = shown(lines, 0);
    assert_ne!(wrapped, cut_rows, "the premise");
    let asked = [
        (json!({}), false),
        (json!({}), true),
        (json!({ "enabled": true }), true),
        (json!({ "enabled": false }), false),
        (json!({ "enabled": false }), false),
        (json!({ "enabled": true }), true),
    ];
    for (step, (params, enabled)) in asked.into_iter().enumerate() {
        let answer = ok(view, "view.wrap", params);
        assert_eq!(answer, document(enabled), "step {step}");
        let expected = if enabled { &wrapped } else { &cut_rows };
        assert_eq!(&body(view), expected, "step {step}");
    }
}

#[test]
fn view_wrap_flips_a_filtered_list_and_answers_what_is_shown() {
    let (mut view, _dir) = listed();
    answers_what_is_shown(&mut view, &entries());
}

#[test]
fn view_wrap_flips_a_project_search_and_answers_what_is_shown() {
    let (mut view, _dir) = tree_listed();
    answers_what_is_shown(&mut view, &tree_entries());
}

#[test]
fn view_wrap_on_a_list_scrolled_sideways_wraps_it_from_the_left() {
    let (mut view, _dir) = listed();
    let wrapped = body(&mut view);
    cut(&mut view);
    scroll_to(&mut view, 20);
    let answer = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(answer, document(true));
    assert_eq!(body(&mut view), wrapped);
    assert_eq!(ok(&mut view, "view.info", json!({}))["hscroll"], 0);

    cut(&mut view);
    assert_eq!(body(&mut view), shown(&entries(), 0));
}

#[test]
fn with_the_option_false_a_list_starts_wrapped_and_view_wrap_cuts_it() {
    let (mut view, _dir) = selecting(&text(), "lines.txt", WIDTH, HEIGHT);
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": PATTERN, "mode": "regex" }),
    );
    let answer = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(answer, document(false), "it was wrapped");
    assert_eq!(body(&mut view), shown(&entries(), 0));
}

// ----- the choice is kept while the list is shown

#[test]
fn the_rows_stay_cut_while_the_same_list_is_shown() {
    let (mut view, _dir) = listed();
    cut(&mut view);
    let cut_rows = shown(&entries(), 0);

    ok(&mut view, "view.goto", json!({ "target": "line" }));
    ok(&mut view, "view.goto", json!({ "target": "top" }));
    assert_eq!(body(&mut view), cut_rows, "after motions");

    for width in [30, WIDTH] {
        ok(
            &mut view,
            "view.resize",
            json!({ "width": width, "height": HEIGHT }),
        );
        let rows = body(&mut view);
        for (row, expected) in rows.iter().zip(&cut_rows) {
            let narrow: String = expected.chars().take(width.into()).collect();
            assert_eq!(row, narrow.trim_end(), "at width {width}: {rows:#?}");
        }
    }

    for value in [true, false] {
        ok(
            &mut view,
            "config.set",
            json!({ "name": "view.join_lines", "value": value }),
        );
        assert_eq!(body(&mut view), cut_rows, "after an option");
    }
}
