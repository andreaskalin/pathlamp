//! The rooms of a document's pictures on a rendered screen.
//!
//! Where the room of a block is follows from the layout
//! ([`ViewState::rooms_on_screen`]): its lines say which row of the picture
//! they are (`Line::picture`).
//!
//! Each cell of a room gets a mark in the place of the text there
//! ([`Rooms::mark`]). Whatever is drawn over it later (the label of a hint,
//! a prompt, a finder, a message) takes the mark away and need not know of
//! pictures. Last, [`Rooms::cut`] gathers the cells that still have it into
//! rectangles, one [`Placement`] each, and makes them blanks: a text in a
//! cell under a picture shows through it. What is painted on the cells of a
//! source offset leaves the marked ones alone ([`is_marked`]), so a selection
//! and the cursor are seen at the blank columns beside a picture, and on all
//! of a room whose picture is not there. The focus of an image's link is seen
//! at the two columns beside the picture alone, there or not.
//!
//! A picture within a line of text ([`crate::inline_pictures`]) has cells here
//! as well, with a mark of their own ([`is_in_line`]): it has no blank column
//! beside it, so a selection, the cursor and the focus of its link underline
//! its cells ([`underline`]), and that is left on the blanks.

use std::ops::Range;

use pathlamp_layout::Drawing;
use pathlamp_term::pictures::{Part, Picture, Placement};
use ratatui::buffer::{Buffer, Cell, CellWidth};
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;

use crate::inline_pictures::InLine;
use crate::view::ViewState;
use crate::{Room, Screen};

/// The symbol of a cell of a room: a control character, which a buffer
/// takes from no text. One column wide.
const MARK: &str = "\u{80}";

/// The symbol of a cell of a picture within a line of text, as [`MARK`] is.
const MARK_IN_LINE: &str = "\u{81}";

/// Whether `cell` is of a picture within a line, and nothing was drawn over
/// it.
pub(crate) fn is_in_line(cell: &Cell) -> bool {
    cell.symbol() == MARK_IN_LINE
}

/// Underlines the cells of pictures within a line among the cells `columns` of
/// row `y`.
pub(crate) fn underline(buffer: &mut Buffer, y: u16, columns: Range<u16>) {
    for x in columns {
        let cell = &mut buffer[(x, y)];
        if is_in_line(cell) {
            cell.modifier.insert(Modifier::UNDERLINED);
        }
    }
}

/// Whether `cell` is of a room, and nothing was drawn over it.
pub(crate) fn is_marked(cell: &Cell) -> bool {
    cell.symbol() == MARK
}

impl ViewState {
    /// The rooms with a picture that have a line on the first `rows` rows of
    /// the document area, whose text has `avail` columns, and those that were
    /// given ([`ViewState::rooms`]).
    pub(crate) fn rooms_on_screen(&self, rows: u16, avail: usize) -> Vec<Room> {
        let area = self.area();
        let lines = area.layout.lines.iter().skip(area.top);
        let found = (0..rows).zip(lines).filter_map(|(y, line)| {
            let on = line.picture.as_ref()?;
            // The first line of a room that is on the screen tells it all.
            if y > 0 && on.row > 0 {
                return None;
            }
            let Some(Drawing::Picture(size)) = area.options.drawings.get(&on.of) else {
                return None;
            };
            let [_, scrolled] = area.shown_columns(line, avail);
            let size = size.bounded();
            let from = if scrolled.is_empty() {
                0
            } else {
                scrolled.start
            };
            let cells = |at: usize| i32::try_from(at).unwrap_or(i32::MAX);
            Some(Room {
                picture: self.picture_of(&on.of)?,
                x: cells(on.col) - cells(from),
                y: i32::from(y) - cells(on.row),
                cols: size.cols,
                rows: size.rows,
            })
        });
        found.chain(self.rooms().iter().cloned()).collect()
    }
}

/// The rooms that are seen on a screen.
pub(crate) struct Rooms<'a> {
    seen: Vec<Seen<'a>>,
    /// The cells of the screen the document's text has.
    area: Rect,
    /// The mark of each cell of `area`, row by row, so that no piece of text
    /// goes through all the rooms; nothing at all without a room.
    marks: Vec<Option<&'static str>>,
}

struct Seen<'a> {
    picture: &'a Picture,
    /// The cells of the screen it has in the document area.
    cells: Rect,
    /// The columns and rows of the picture that are left and above of them.
    from: (u16, u16),
    /// The symbol its cells are marked with.
    mark: &'static str,
}

impl<'a> Seen<'a> {
    /// What is seen in `area` of `room`, which is placed from the top left
    /// cell of the document's text, `origin`.
    fn of(room: &'a Room, origin: Position, area: Rect, mark: &'static str) -> Option<Self> {
        let (x, left) = clip(origin.x, room.x, room.cols, area.left()..area.right())?;
        let (y, above) = clip(origin.y, room.y, room.rows, area.top()..area.bottom())?;
        Some(Seen {
            picture: &room.picture,
            cells: Rect::new(x.start, y.start, x.end - x.start, y.end - y.start),
            from: (left, above),
            mark,
        })
    }
}

impl<'a> Rooms<'a> {
    /// Those of `rooms` that are seen in `area`, the cells of the screen the
    /// document's text has.
    pub(crate) fn new(rooms: &'a [Room], area: Rect) -> Rooms<'a> {
        let origin = area.as_position();
        let seen = rooms.iter();
        let seen = seen.filter_map(|room| Seen::of(room, origin, area, MARK));
        let none = Rooms {
            seen: Vec::new(),
            area,
            marks: Vec::new(),
        };
        none.with(seen)
    }

    /// These and `more`, which have the cells that are of both.
    fn with(mut self, more: impl Iterator<Item = Seen<'a>>) -> Rooms<'a> {
        let width = usize::from(self.area.width);
        for seen in more {
            let cells = width * usize::from(self.area.height);
            self.marks.resize(cells, None);
            let left = usize::from(seen.cells.x - self.area.x);
            for y in seen.cells.top()..seen.cells.bottom() {
                let first = usize::from(y - self.area.y) * width + left;
                let cells = first..first + usize::from(seen.cells.width);
                self.marks[cells].fill(Some(seen.mark));
            }
            self.seen.push(seen);
        }
        self
    }

    /// The mark of the cell at column `x` of row `y` of the screen.
    fn mark_at(&self, x: u16, y: u16) -> Option<&'static str> {
        let area = self.area;
        if !area.contains(Position { x, y }) {
            return None;
        }
        let row = usize::from(y - area.y) * usize::from(area.width);
        self.marks[row + usize::from(x - area.x)]
    }

    /// These and the pictures `in_lines` that are seen there too, each in its
    /// columns.
    pub(crate) fn with_in_lines(self, in_lines: &'a [InLine]) -> Rooms<'a> {
        let area = self.area;
        let seen = in_lines.iter().filter_map(|(room, columns)| {
            let x = area.x.saturating_add(columns.start);
            let within = Rect::new(x, area.y, columns.end - columns.start, area.height);
            let within = within.intersection(area);
            Seen::of(room, area.as_position(), within, MARK_IN_LINE)
        });
        self.with(seen)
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
        if self.marks.is_empty() {
            return;
        }
        let mut is_marked = false;
        for x in columns.clone() {
            let mark = self.mark_at(origin.0 + x, origin.1 + y);
            if let Some(mark) = mark {
                if !is_marked && x > columns.start && buffer[(x - 1, y)].cell_width() > 1 {
                    buffer[(x - 1, y)].set_symbol(" ");
                }
                let cell = &mut buffer[(x, y)];
                cell.reset();
                cell.set_symbol(mark);
            }
            is_marked = mark.is_some();
        }
    }

    /// Makes the marked cells of `screen` blanks, and has it show the parts
    /// of the pictures that belong there.
    pub(crate) fn cut(&self, screen: &mut Screen) {
        for seen in &self.seen {
            for part in take_marked(screen, seen.cells, seen.mark) {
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
/// `from`, counted from the cell `origin`, and how many of them are before it;
/// `None` when nothing is.
fn clip(origin: u16, from: i32, length: u16, within: Range<u16>) -> Option<(Range<u16>, u16)> {
    let first = i64::from(origin) + i64::from(from);
    let start = first.max(within.start.into());
    let end = (first + i64::from(length)).min(within.end.into());
    let cell = |at: i64| u16::try_from(at).ok();
    (start < end).then_some(())?;
    Some((cell(start)?..cell(end)?, cell(start - first)?))
}

/// The cells of `screen` in `area` that are marked with `mark`, as rectangles,
/// and blanks now, underlined where those of a picture within a line were.
/// Equal runs of them on rows that follow each other are one rectangle.
fn take_marked(screen: &mut Screen, area: Rect, mark: &str) -> Vec<Rect> {
    let mut parts: Vec<Rect> = Vec::new();
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            let start = x;
            while x < area.right() && screen.buffer[(x, y)].symbol() == mark {
                let line = screen.buffer[(x, y)].modifier & Modifier::UNDERLINED;
                screen.blank(x, y);
                screen.buffer[(x, y)].modifier = line;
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
