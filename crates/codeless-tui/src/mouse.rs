//! The mouse: what is at a cell of the screen.

use crate::view::ViewState;

/// What is at a cell of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// The cell is not on the screen, or there is no client.
    Outside,
    /// The breadcrumbs bar or the status row.
    Chrome,
    /// A side pane.
    Pane {
        /// The pane's name.
        name: String,
        /// Whether it has focus.
        focused: bool,
        /// The entry on the cell's row; `None` on the title row, on the
        /// divider and on a row that lists nothing.
        entry: Option<PaneEntry>,
    },
    /// The document area; `None` on a row that shows no line.
    Document(Option<DocCell>),
}

/// An entry of a pane's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneEntry {
    /// A line of the directory listing: its source line, from 1.
    Dir { line: usize },
    /// A heading of the outline: the source line, from 1, it starts on.
    Toc { line: usize },
    /// A history entry: its place among the listed ones, from 0, as
    /// `pane.move index` counts.
    History { index: usize },
}

/// A cell of a row of the document area that shows a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocCell {
    /// The layout line the row shows, from 0.
    pub line: usize,
    /// The source line, from 1, that layout line starts on.
    pub source_line: usize,
    /// The source offset the cell shows; `None` for a cell that shows
    /// nothing of the source.
    pub offset: Option<usize>,
    /// The id of the link the cell belongs to.
    pub link: Option<String>,
}

/// What is at the cell (`col`, `row`), 1-based, of the screen `view` renders.
pub fn hit(_view: &ViewState, _col: u16, _row: u16) -> Hit {
    Hit::Outside
}

/// The source offset the cell (`col`, `row`), 1-based, shows.
pub fn source_offset(_view: &ViewState, _col: u16, _row: u16) -> Option<usize> {
    None
}
