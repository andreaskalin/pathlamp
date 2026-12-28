//! What of a formula in a paragraph is asked of the formula and not of the
//! paragraph (markdown 6, formula-in-a-paragraph): the marks of a search on its
//! room, the place after a clear far down a paragraph, and the kind of what a
//! search has opened.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SUM: &str = "Alpha + Beta";
const PAIR: &str = "Gamma = Delta";

const WIDTH: u16 = 60;

fn shown(text: &str, height: u16) -> Viewer {
    let setup = Setup {
        size: Size {
            width: WIDTH,
            height,
        },
        pictures: Some(Pictures::of([
            (SUM, (14, 6)),
            (PAIR, (9, 3)),
            (AB, (12, 4)),
        ])),
        ..Setup::default()
    };
    let mut v = viewer(text, setup);
    settle(&mut v.view);
    v
}

/// The first row of the only picture, from 0 under the breadcrumbs; all of the
/// picture is on the screen.
#[track_caller]
fn first_row(view: &mut EventLoop) -> u64 {
    let picture = nth_picture(view, 0);
    assert_eq!(picture.part[1], 0, "its first row is on the screen");
    u64::from(picture.at.1) - 1
}

/// The cells at the sides of a picture are blanks, which `marks` does not tell
/// at the end of a row.
#[test]
fn no_cell_of_a_room_is_marked_for_a_match_where_its_source_begins() {
    let text = format!("Red\n$${SUM}$$\nGreen\n$${PAIR}$$\nBlue\n");
    let mut v = shown(&text, 40);
    let view = &mut v.view;
    assert_eq!(pictures_on(view).len(), 2, "the premise");
    find(view, r"\$\$");
    settle(view);
    let shown = nth_picture(view, 0);
    assert_eq!(shown.tex, PAIR, "the other is open");
    let source = row_with(view, "Red $$Alpha");
    assert!(marks(view).contains(&(source, "$$".into())), "the premise");
    for y in shown.at.1..shown.at.1 + shown.part[3] {
        for x in 0..WIDTH {
            let style = view.front_end().style_at(x, y).unwrap();
            assert!(!style.reverse, "({x}, {y}) is marked");
        }
    }
}

/// The rows of the text over it, more than a screen of them, do not count: the
/// picture begins on the row of the screen that its source began on.
#[test]
fn far_down_a_paragraph_the_screen_stays_and_a_clear_goes_to_the_first_row() {
    let above = "some words that are over the formula, one line of many\n".repeat(40);
    let text = format!("{above}$${SUM}$$\nBlue\n\n{}", paragraphs(0..30));
    for on in [false, true] {
        let mut v = shown(&text, 20);
        cursor_mode(&mut v.view, on);
        put(&mut v, 41, 6);
        let view = &mut v.view;
        let at = top(view);
        assert!(at > 20, "the premise: {at}");
        find(view, "Alpha");
        settle(view);
        assert_eq!(pictures_on(view), [], "opened");
        assert_eq!(top(view), at, "the screen stays, the cursor mode {on}");
        let began = screen_row(view);
        run(view, "search.clear");
        settle(view);
        assert_eq!(first_row(view), began, "the cursor mode {on}");
        assert_eq!(screen_row(view), began, "the cursor mode {on}");
    }
}

/// The same lines, first those of a diagram and then of a formula, and the
/// other way round: one that was open is no reason to show the other's source.
#[test]
fn what_is_of_another_kind_after_a_reload_is_not_open() {
    let around = |lines: &str| format!("start\n\nRed\n{lines}Blue\n\n{}", paragraphs(0..5));
    let diagram = around(&fenced(AB));
    let formula = around(&format!("$$\n{AB}$$\n"));
    for (before, after) in [(&diagram, &formula), (&formula, &diagram)] {
        let mut v = shown(before, 40);
        found(&mut v.view, "Beta");
        settle(&mut v.view);
        let rows = body(&mut v.view);
        let open = rows.iter().any(|row| row.contains("b[Beta]"));
        assert!(open, "the premise: {rows:#?}");
        reload(&mut v, after);
        settle(&mut v.view);
        let view = &mut v.view;
        if after == &formula {
            assert_eq!(pictures_on(view).len(), 1, "{:#?}", body(view));
        } else {
            assert_eq!(node(view, "Beta"), As::Drawing);
        }
    }
}

/// In the cursor mode and without.
#[test]
fn the_cursor_keeps_its_row_of_the_picture_over_a_reload() {
    let text = format!(
        "{}Red\n$${SUM}$$\nBlue\n\n{}",
        paragraphs(0..9),
        paragraphs(9..30)
    );
    for on in [false, true] {
        let mut v = shown(&text, 24);
        cursor_mode(&mut v.view, on);
        put(&mut v, 20, 6);
        let view = &mut v.view;
        let mut steps = 0;
        while screen_row(view) < first_row(view) + 3 {
            key(view, "j");
            steps += 1;
            assert!(steps < 10, "the cursor does not come there");
        }
        assert_eq!(screen_row(view), first_row(view) + 3, "the premise");
        reload(&mut v, &format!("new\n\n{text}"));
        settle(&mut v.view);
        let view = &mut v.view;
        assert_eq!(
            screen_row(view),
            first_row(view) + 3,
            "the cursor mode {on}"
        );
    }
}
