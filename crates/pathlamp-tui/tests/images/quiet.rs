//! What a terminal is told of the cells of a room is that they are blanks: no
//! hyperlink, which it would underline under the pointer, and no mark for the
//! focus, which would be a block of colour for as long as the picture is made.

use pathlamp_core::ImageStep::Picture;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::style::Modifier;

use crate::draw_common::*;
use crate::image_common::*;

const TEXT: &str = "a [word](https://example.org/a)\n\n\
                    [![a](green.png)](https://example.org/b)\n\nbelow\n";

/// The rows and the columns of its picture, 10 by 4 cells.
const ROOM: (std::ops::Range<u16>, std::ops::Range<u16>) = (3..7, 1..11);

/// A viewer whose image has its room and not its picture.
fn with_an_empty_room(door: &Door) -> Viewer {
    door.hold("green.png", Picture);
    let files = [("green.png", image("green.png", (100, 80)))];
    let mut v = viewer_of(TEXT, &files, (60, 24), door);
    turn_until(&mut v.view, "the room", |view| {
        !rows(view).iter().any(|row| row.contains("[image"))
    });
    assert_eq!(rows(&mut v.view)[7], "below", "the premise");
    v
}

/// The cells of the room with a hyperlink, and those that are reversed or
/// underlined.
fn marked(view: &mut EventLoop) -> [Vec<(u16, u16)>; 2] {
    let size = view.view_mut().size().unwrap();
    let screen = render_screen(view.view_mut(), size);
    let is_linked = |x| screen.link_at(x, 1).is_some();
    assert!((0..60).any(is_linked), "the premise: a word is a hyperlink");
    let cells = || ROOM.0.flat_map(|y| ROOM.1.map(move |x| (x, y)));
    let marks = Modifier::REVERSED | Modifier::UNDERLINED;
    [
        cells()
            .filter(|c| screen.link_at(c.0, c.1).is_some())
            .collect(),
        cells()
            .filter(|c| screen.buffer[*c].modifier.intersects(marks))
            .collect(),
    ]
}

#[test]
fn neither_an_empty_room_nor_a_picture_is_a_hyperlink_or_shows_the_focus() {
    let door = Door::default();
    let mut v = with_an_empty_room(&door);
    let view = &mut v.view;
    assert_eq!(marked(view), [[], []], "without the focus");
    key(view, "tab");
    key(view, "tab");
    assert_eq!(images_on(view), [], "the premise");
    assert_eq!(marked(view), [[], []], "with the focus on an empty room");
    door.let_all_go();
    settle(view);
    let place = all_of("green.png", (1, 3), (10, 4));
    assert_eq!(images_on(view), [place]);
    assert_eq!(marked(view), [[], []], "with the focus on a picture");
}
