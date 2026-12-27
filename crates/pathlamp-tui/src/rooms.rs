//! The rooms of a document's pictures on a rendered screen.
//!
//! Each cell of a room gets a mark in the place of the text there
//! ([`Rooms::mark`]). Whatever is drawn over it later (the label of a hint,
//! a prompt, a finder, a message) takes the mark away and need not know of
//! pictures. Last, [`Rooms::cut`] gathers the cells that still have it into
//! rectangles, one [`Placement`] each, and makes them blanks: a text in a
//! cell under a picture shows through it.

use std::ops::Range;

use pathlamp_term::pictures::{Part, Picture, Placement};
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;

use crate::{Room, Screen};

/// The symbol of a cell of a room: a control character, which a buffer
/// takes from no text. One column wide.
const MARK: &str = "\u{80}";

/// The rooms that are seen on a screen.
pub(crate) struct Rooms<'a>(Vec<Seen<'a>>);

struct Seen<'a> {
    picture: &'a Picture,
    /// The cells of the screen it has in the document area.
    cells: Rect,
    /// The columns and rows of the picture that are left and above of them.
    from: (u16, u16),
}

impl<'a> Rooms<'a> {
    /// Those of `rooms` that are seen in `area`, the cells of the screen the
    /// document's text has.
    pub(crate) fn new(rooms: &'a [Room], area: Rect) -> Rooms<'a> {
        let seen = rooms.iter().filter_map(|room| {
            let (x, left) = clip(room.x, room.cols, area.left()..area.right())?;
            let (y, above) = clip(room.y, room.rows, area.top()..area.bottom())?;
            Some(Seen {
                picture: &room.picture,
                cells: Rect::new(x.start, y.start, x.end - x.start, y.end - y.start),
                from: (left, above),
            })
        });
        Rooms(seen.collect())
    }

    /// Marks the cells of rooms among the cells `columns` of row `y` of
    /// `buffer`, whose top left cell is the cell `origin` of the screen. Of
    /// a wide character that is half in a room nothing is left.
    pub(crate) fn mark(
        &self,
        buffer: &mut Buffer,
        origin: (u16, u16),
        y: u16,
        columns: Range<u16>,
    ) {
        for Seen { cells, .. } in &self.0 {
            if !(cells.top()..cells.bottom()).contains(&(origin.1 + y)) {
                continue;
            }
            let first = cells.left().saturating_sub(origin.0).max(columns.start);
            let end = cells.right().saturating_sub(origin.0).min(columns.end);
            for x in first..end {
                let cell = &mut buffer[(x, y)];
                cell.reset();
                cell.set_symbol(MARK);
            }
            if first < end && first > columns.start && buffer[(first - 1, y)].cell_width() > 1 {
                buffer[(first - 1, y)].set_symbol(" ");
            }
        }
    }

    /// Makes the marked cells of `screen` blanks, and has it show the parts
    /// of the pictures that belong there.
    pub(crate) fn cut(&self, screen: &mut Screen) {
        for seen in &self.0 {
            for part in take_marked(screen, seen.cells) {
                screen.show_picture(Placement {
                    picture: seen.picture.clone(),
                    x: part.x,
                    y: part.y,
                    part: Part {
                        x: seen.from.0 + (part.x - seen.cells.x),
                        y: seen.from.1 + (part.y - seen.cells.y),
                        cols: part.width,
                        rows: part.height,
                    },
                });
            }
        }
    }
}

/// What is seen between the edges `within` of `length` cells that begin at
/// `from`, counted from the first edge, and how many of them are before it;
/// `None` when nothing is.
fn clip(from: i32, length: u16, within: Range<u16>) -> Option<(Range<u16>, u16)> {
    let first = i64::from(within.start) + i64::from(from);
    let start = first.max(within.start.into());
    let end = (first + i64::from(length)).min(within.end.into());
    let cell = |at: i64| u16::try_from(at).ok();
    (start < end).then_some(())?;
    Some((cell(start)?..cell(end)?, cell(start - first)?))
}

/// The marked cells of `screen` in `area`, as rectangles, and blanks now.
/// Equal runs of them on rows that follow each other are one rectangle.
fn take_marked(screen: &mut Screen, area: Rect) -> Vec<Rect> {
    let mut parts: Vec<Rect> = Vec::new();
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            let start = x;
            while x < area.right() && screen.buffer[(x, y)].symbol() == MARK {
                screen.blank(x, y);
                x += 1;
            }
            if x == start {
                x += 1;
                continue;
            }
            let width = x - start;
            let above = parts
                .iter_mut()
                .find(|part| (part.x, part.width, part.bottom()) == (start, width, y));
            match above {
                Some(part) => part.height += 1,
                None => parts.push(Rect::new(start, y, width, 1)),
            }
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use pathlamp_core::Session;
    use pathlamp_layout::Glyphs;
    use pathlamp_term::{Overrides, detect};
    use serde_json::json;

    use super::*;
    use crate::view::render_screen;
    use crate::{Client, Event, EventLoop, Size, Viewing};

    fn room(x: i32, y: i32, cols: u16, rows: u16) -> Room {
        Room {
            picture: Picture::new(vec![7], u32::from(cols) * 10, u32::from(rows) * 20),
            x,
            y,
            cols,
            rows,
        }
    }

    /// Half a character cannot be drawn, and the terminal would draw the
    /// whole of it over the picture's first cell.
    #[test]
    fn a_wide_character_that_is_half_in_a_room_is_a_blank() {
        let mut buffer = Buffer::with_lines(["a漢漢b"]);
        let area = buffer.area;
        Rooms::new(&[room(2, 0, 2, 1)], area).mark(&mut buffer, (0, 0), 0, 0..6);
        let symbols: Vec<&str> = buffer.content.iter().map(|cell| cell.symbol()).collect();
        assert_eq!(symbols, ["a", " ", MARK, MARK, " ", "b"]);
    }

    /// Such a line is drawn on a row of its own first.
    #[test]
    fn a_room_beside_a_line_scrolled_sideways_is_seen_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("a.txt");
        let tens = |count| "abcdefghij".repeat(count);
        std::fs::write(&path, format!("{}\n{}\n", tens(8), tens(9))).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        session.set_cache_dir(None);
        let caps = detect(&|_| None, &Overrides::default()).caps;
        let size = Size {
            width: 20,
            height: 6,
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        for (method, params) in [
            ("config.set", json!({"name": "view.wrap", "value": false})),
            ("view.hscroll", json!({"offset": 70})),
        ] {
            let command = Event::Command {
                method: method.into(),
                params,
                reply: None,
            };
            view.sender().send(command).unwrap();
            view.turn().unwrap();
        }
        // Ends right of the text, which has ten columns left there.
        view.view_mut().set_rooms(vec![room(5, 0, 10, 2)]);
        let screen = render_screen(view.view_mut(), size);
        let row: String = (0..20).map(|x| screen.buffer[(x, 1)].symbol()).collect();
        assert_eq!(row.trim_end(), "abcde");
        let [placement] = screen.pictures() else {
            panic!("{:?}", screen.pictures());
        };
        let part = placement.part;
        assert_eq!((placement.x, placement.y), (5, 1));
        assert_eq!((part.x, part.y, part.cols, part.rows), (0, 0, 10, 2));
    }
}
