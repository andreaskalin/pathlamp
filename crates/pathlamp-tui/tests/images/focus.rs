//! The focus on the link of an image's room is seen at the two columns beside
//! the picture, reversed on every row of the room, with the picture there or
//! not yet. Nothing of the picture's own cells is marked.

use pathlamp_core::ImageStep::Picture;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::style::Modifier;
use serde_json::json;

use crate::draw_common::*;
use crate::drawn_search_common::paragraphs;
use crate::image_common::*;

const SCREEN: (u16, u16) = (60, 24);

/// Two images between two links that are words, the first of the images
/// within a link of its own.
const TWO: &str = "[one](doc.md)\n\n\
                   [![a](green.png)](https://example.org/b)\n\n\
                   ![b](green.png)\n\n\
                   [two](doc.md)\n";

/// 10 by 4 cells.
fn green() -> [(&'static str, Vec<u8>); 1] {
    [("green.png", image("green.png", (100, 80)))]
}

/// The reversed cells of the screen but those of its first and last row,
/// row by row.
fn reversed(view: &mut EventLoop) -> Vec<(u16, u16)> {
    let size = view.view_mut().size().unwrap();
    let screen = render_screen(view.view_mut(), size);
    let cells = (1..size.height - 1).flat_map(|y| (0..size.width).map(move |x| (x, y)));
    let is = |at: &(u16, u16)| screen.buffer[*at].modifier.contains(Modifier::REVERSED);
    cells.filter(is).collect()
}

/// The cells left and right of a picture, or of its room, that has the columns
/// `cols` on the rows `rows`.
fn edges(cols: (u16, u16), rows: std::ops::Range<u16>) -> Vec<(u16, u16)> {
    let at = |y| [(cols.0 - 1, y), (cols.0 + cols.1, y)];
    rows.flat_map(at).collect()
}

/// [`edges`] of the picture `nth` on the screen.
fn edges_of(view: &mut EventLoop, nth: usize) -> Vec<(u16, u16)> {
    let shown = images_on(view).remove(nth);
    let [_, _, cols, rows] = shown.part;
    let (x, y) = shown.at;
    edges((x, cols), y..y + rows)
}

fn tabbed(view: &mut EventLoop, times: usize) {
    for _ in 0..times {
        key(view, "tab");
    }
}

#[test]
fn it_is_seen_on_an_empty_room_and_beside_the_picture() {
    let door = Door::default();
    door.hold("green.png", Picture);
    let mut v = viewer_of(TWO, &green(), SCREEN, &door);
    let view = &mut v.view;
    turn_until(view, "the rooms", |view| {
        !rows(view).iter().any(|row| row.contains("[image"))
    });
    tabbed(view, 2);
    assert_eq!(images_on(view), [], "the premise");
    // Under the word, a blank row and the room of 10 by 4 cells.
    let right = edges((1, 10), 3..7);
    assert_eq!(reversed(view), right, "the room");
    door.let_all_go();
    settle(view);
    assert_eq!(edges_of(view, 0), right, "the premise");
    assert_eq!(reversed(view), right, "the picture");
}

#[test]
fn only_the_picture_that_has_it_is_marked_and_nothing_is_left_behind() {
    let mut v = showing(TWO, &green(), SCREEN);
    let view = &mut v.view;
    for nth in [0, 1] {
        tabbed(view, if nth == 0 { 2 } else { 1 });
        let right = edges_of(view, nth);
        assert_eq!(reversed(view), right, "picture {nth}");
    }
    tabbed(view, 1);
    let word = reversed(view);
    let row = word.first().unwrap().1;
    assert_eq!(word, [(0, row), (1, row), (2, row)], "the word alone");
}

#[test]
fn it_is_beside_the_picture_in_a_quote_and_a_list_and_beside_a_pane() {
    for text in [
        "> above\n> [![a](green.png)](doc.md)\n> below\n",
        "- ![a](green.png)\n",
    ] {
        let mut v = showing(text, &green(), SCREEN);
        let view = &mut v.view;
        for pane in [false, true] {
            if pane {
                ok(view, "pane.open", json!({"name": "toc", "focus": false}));
                settle(view);
            }
            if reversed(view).is_empty() {
                tabbed(view, 1);
            }
            let right = edges_of(view, 0);
            assert_eq!(reversed(view), right, "{text:?}, pane: {pane}");
        }
    }
}

#[test]
fn it_is_beside_the_rows_of_a_picture_that_is_seen_in_part() {
    let text = format!(
        "{}![a](green.png)\n\n{}",
        paragraphs(0..3),
        paragraphs(3..30)
    );
    // It is on the rows 6 to 9 of the document; the screen has 22.
    for (top_row, height, seen) in [(7, 24, 3), (0, 10, 2)] {
        let mut v = showing(&text, &green(), (60, height));
        let view = &mut v.view;
        scroll_to(view, top_row);
        tabbed(view, 1);
        let right = edges_of(view, 0);
        assert_eq!(right.len(), 2 * seen, "the premise: {top_row}");
        assert_eq!(reversed(view), right, "{top_row} rows down");
    }
}
