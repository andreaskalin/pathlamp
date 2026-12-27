//! Where the rooms of a document's pictures are on a rendered screen.

use pathlamp_term::pictures::{Part, Placement};
use pathlamp_tui::{Room, Size, Viewing};
use serde_json::json;

use crate::viewer::{FILL, dispatch, project, rendered, room, row, viewer};

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

fn placement(room: &Room, (x, y): (u16, u16), part: [u16; 4]) -> Placement {
    let [left, top, cols, rows] = part;
    Placement {
        picture: room.picture.clone(),
        x,
        y,
        part: Part {
            x: left,
            y: top,
            cols,
            rows,
        },
    }
}

fn fill(count: usize) -> String {
    FILL.to_string().repeat(count)
}

/// What the tests of this directory build on.
#[test]
fn the_text_fills_the_document_area() {
    let dir = project();
    for size in [
        SIZE,
        Size {
            width: 80,
            height: 24,
        },
        Size {
            width: 7,
            height: 3,
        },
    ] {
        let screen = rendered(&mut viewer(dir.path(), size));
        for y in 1..size.height - 1 {
            assert_eq!(row(&screen, y), fill(size.width.into()), "row {y}");
        }
        assert_eq!(screen.pictures(), []);
    }
}

/// The first row of the document area is under the breadcrumbs.
#[test]
fn a_picture_is_shown_whole_in_its_room() {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    let room = room((3, 2), (10, 4));
    view.view_mut().set_rooms(vec![room.clone()]);
    let screen = rendered(&mut view);
    assert_eq!(screen.pictures(), [placement(&room, (3, 3), [0, 0, 10, 4])]);
}

/// Text in a cell under a picture shows through it.
#[test]
fn view_render_has_blanks_where_a_picture_is() {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    view.view_mut().set_rooms(vec![room((3, 2), (10, 4))]);
    let rendered = dispatch(&mut view, "view.render", json!({})).unwrap();
    let lines: Vec<&str> = rendered["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect();
    for (y, line) in lines.iter().enumerate().take(11).skip(1) {
        let seen = if (3..7).contains(&y) {
            format!("{}{}{}", fill(3), " ".repeat(10), fill(17))
        } else {
            fill(30)
        };
        assert_eq!(*line, seen, "row {y}");
    }
}

#[test]
fn a_room_that_is_scrolled_half_out_shows_the_part_of_its_picture_that_is_in() {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    let rooms = [
        room((-2, -3), (10, 5)),
        // The text has ten rows and thirty columns.
        room((25, 8), (9, 6)),
    ];
    view.view_mut().set_rooms(rooms.to_vec());
    let screen = rendered(&mut view);
    let mut seen = screen.pictures().to_vec();
    seen.sort_by_key(|placement| placement.y);
    assert_eq!(
        seen,
        [
            placement(&rooms[0], (0, 1), [2, 3, 8, 2]),
            placement(&rooms[1], (25, 9), [0, 0, 5, 2]),
        ]
    );
}

#[test]
fn a_room_outside_the_document_area_is_not_seen() {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    let rooms = [(-4, 0), (30, 0), (3, -4), (3, 10)].map(|at| room(at, (4, 4)));
    view.view_mut().set_rooms(rooms.to_vec());
    let screen = rendered(&mut view);
    assert_eq!(screen.pictures(), []);
    // The one beside them is.
    view.view_mut().set_rooms(vec![room((3, 9), (4, 4))]);
    assert_eq!(rendered(&mut view).pictures().len(), 1);
}

/// The pane is not the document's, and the room moves with the text.
#[test]
fn a_pane_and_line_numbers_move_a_room_with_the_text() {
    let dir = project();
    let mut view = viewer(
        dir.path(),
        Size {
            width: 60,
            height: 12,
        },
    );
    let room = room((-1, 1), (10, 4));
    view.view_mut().set_rooms(vec![room.clone()]);
    for (method, params) in [
        ("pane.open", json!({"name": "dir"})),
        (
            "config.set",
            json!({"name": "view.line_numbers", "value": true}),
        ),
    ] {
        dispatch(&mut view, method, params).unwrap();
        let screen = rendered(&mut view);
        let left = row(&screen, 1).chars().position(|c| c == FILL).unwrap() as u16;
        assert!(left > 0);
        assert_eq!(
            screen.pictures(),
            [placement(&room, (left, 2), [1, 0, 9, 4])],
            "after {method}"
        );
    }
}

/// What is told of the pictures is the document's own: the help has none.
#[test]
fn another_document_does_not_show_the_pictures_and_the_first_has_them_again() {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    view.view_mut().set_rooms(vec![room((3, 2), (10, 4))]);
    dispatch(&mut view, "help.open", json!({})).unwrap();
    assert_eq!(rendered(&mut view).pictures(), []);
    dispatch(&mut view, "nav.back", json!({})).unwrap();
    assert_eq!(rendered(&mut view).pictures().len(), 1);
}

/// Whatever marks the cells of a room, no text of a file is taken for it:
/// not the characters for private use, nor those that are none.
#[test]
fn no_text_is_taken_for_a_picture() {
    let suspects = ('\u{1}'..='\u{9f}')
        .chain('\u{2000}'..='\u{206f}')
        .chain('\u{d7f0}'..='\u{f8ff}')
        .chain('\u{fdd0}'..='\u{fdef}')
        .chain('\u{fff0}'..='\u{ffff}')
        .chain('\u{1fff0}'..='\u{1ffff}')
        .chain('\u{e0000}'..='\u{e01ff}')
        .chain('\u{efff0}'..='\u{f00ff}')
        .chain('\u{10ff00}'..='\u{10ffff}')
        .filter(|c| !['\n', '\r'].contains(c));
    let suspects: Vec<char> = suspects.collect();
    let dir = project();
    let size = Size {
        width: 60,
        height: 22,
    };
    let mut seen = 0;
    // Each character on its own between two others, a screen at a time.
    for some in suspects.chunks(300) {
        let lines: Vec<String> = some
            .chunks(15)
            .map(|line| line.iter().map(|c| format!("a{c}b")).collect())
            .collect();
        std::fs::write(dir.path().join("doc.md"), lines.join("\\\n")).unwrap();
        let mut view = viewer(dir.path(), size);
        let plain = rendered(&mut view);
        let room = room((50, 1), (10, 19));
        view.view_mut().set_rooms(vec![room.clone()]);
        let screen = rendered(&mut view);
        assert_eq!(
            screen.pictures(),
            [placement(&room, (50, 2), [0, 0, 10, 19])]
        );
        // The text beside the room is what it was.
        for y in 0..size.height {
            for x in 0..50 {
                assert_eq!(screen.buffer[(x, y)], plain.buffer[(x, y)], "({x}, {y})");
            }
            seen += row(&plain, y).matches('b').count();
        }
    }
    assert!(seen > suspects.len() / 2, "only {seen} on the screen");
}
