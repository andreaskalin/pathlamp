//! A rendered screen: the cells, which of them are a link's, and the parts
//! of pictures over them.
//!
//! A ratatui cell has a symbol and a style and nothing else, so the
//! hyperlink a cell belongs to travels beside the buffer: for each cell
//! the candidate URI of its link, if it has one. The view marks the
//! cells of a link's runs when it renders
//! ([`crate::view::render_screen`]); the
//! client groups cells into runs of one style and one link, and hands
//! each to `pathlamp_term::frame`, which decides whether the URI may be
//! a hyperlink and writes it. A URI here is a candidate only, and is
//! never written by this crate. The parts of pictures travel beside the
//! buffer too; the view cuts them out of the rooms of the document
//! ([`crate::rooms`]).

use pathlamp_term::pictures::Placement;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// A buffer of cells with the link of each; see the module
/// documentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// The cells.
    pub buffer: Buffer,
    /// For each cell of `buffer`, in its order: 0, or one more than the
    /// index in `uris` of the cell's link.
    links: Vec<usize>,
    /// The URIs of the links on the screen, each once.
    uris: Vec<String>,
    /// The parts of pictures that are seen.
    pictures: Vec<Placement>,
}

impl Screen {
    /// A screen of blank cells without links.
    pub fn empty(area: Rect) -> Screen {
        Screen::from(Buffer::empty(area))
    }

    /// Makes the `width` cells from column `x` of row `y` on cells of a
    /// link to `uri`. Cells outside the screen are left out.
    pub fn link(&mut self, x: u16, y: u16, width: u16, uri: &str) {
        let known = self.uris.iter().position(|seen| seen == uri);
        let link = 1 + known.unwrap_or_else(|| {
            self.uris.push(uri.to_owned());
            self.uris.len() - 1
        });
        for column in x..x.saturating_add(width) {
            self.set(column, y, link);
        }
    }

    /// Shows a part of a picture. The cells it covers are to be blank.
    pub fn show_picture(&mut self, placement: Placement) {
        self.pictures.push(placement);
    }

    /// The parts of pictures that are seen, none over another.
    pub fn pictures(&self) -> &[Placement] {
        &self.pictures
    }

    /// Shows no picture any more.
    pub(crate) fn drop_pictures(&mut self) {
        self.pictures.clear();
    }

    /// The URI of the link the cell at column `x` of row `y` belongs
    /// to; `None` when it belongs to none, or is outside the screen.
    pub fn link_at(&self, x: u16, y: u16) -> Option<&str> {
        let link = *self.links.get(self.index(x, y)?)?;
        self.uris.get(link.checked_sub(1)?).map(String::as_str)
    }

    /// Gives the cell at (`x`, `y`) the link the cell at `from` of
    /// `source` has, or none.
    pub(crate) fn copy_link(&mut self, x: u16, y: u16, source: &Screen, from: (u16, u16)) {
        match source.link_at(from.0, from.1) {
            Some(uri) => self.link(x, y, 1, uri),
            None => self.set(x, y, 0),
        }
    }

    /// Makes the cell at (`x`, `y`), which is on the screen, a blank without
    /// a link.
    pub(crate) fn blank(&mut self, x: u16, y: u16) {
        self.buffer[(x, y)].reset();
        self.set(x, y, 0);
    }

    fn set(&mut self, x: u16, y: u16, link: usize) {
        if let Some(index) = self.index(x, y) {
            self.links[index] = link;
        }
    }

    fn index(&self, x: u16, y: u16) -> Option<usize> {
        let area = self.buffer.area;
        (area.x..area.right()).contains(&x).then_some(())?;
        (area.y..area.bottom()).contains(&y).then_some(())?;
        Some(usize::from(y - area.y) * usize::from(area.width) + usize::from(x - area.x))
    }
}

impl From<Buffer> for Screen {
    /// `buffer` as a screen without links and pictures.
    fn from(buffer: Buffer) -> Screen {
        Screen {
            links: vec![0; buffer.content.len()],
            buffer,
            uris: Vec::new(),
            pictures: Vec::new(),
        }
    }
}
