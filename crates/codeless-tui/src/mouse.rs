//! The mouse: what is at a cell of the screen.
//!
//! [`hit`] is the one function that knows where things are drawn: it
//! maps a cell to the chrome, a pane's entry or a cell of the document
//! with its source line and, where the layout's position map has one,
//! its source offset and link. It follows
//! [`crate::view::render_screen`] and the panes' own `draw` functions.

use codeless_layout::{Cell, Line};

use crate::view::{DocView, ViewState, line_width, run_width};
use crate::{dir_pane, history};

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

/// What is at the cell (`col`, `row`) of the screen `view` renders
/// ([`crate::view::render_screen`]); 1-based, as the terminal counts.
/// Pure: the same view and cell give the same answer, and any cell has
/// one.
pub fn hit(view: &ViewState, col: u16, row: u16) -> Hit {
    let Some(size) = view.size() else {
        return Hit::Outside;
    };
    let (Some(x), Some(y)) = (col.checked_sub(1), row.checked_sub(1)) else {
        return Hit::Outside;
    };
    if x >= size.width || y >= size.height {
        return Hit::Outside;
    }
    // The first row is the breadcrumbs bar and the last the status row.
    if y == 0 || y == size.height.saturating_sub(1) {
        return Hit::Chrome;
    }
    // The rows between show the panes and the document: `rows` of them,
    // this one the `body`th from 0.
    let rows = usize::from(size.height).saturating_sub(2);
    let body = usize::from(y).saturating_sub(1);
    let x = usize::from(x);
    let mut left = 0;
    for (name, width, focused) in view.panes.placed(size.width) {
        let width = usize::from(width);
        if x < left + width {
            // The pane's last column is its divider, its first row its title.
            let listed = x + 1 < left + width && body > 0;
            let entry = listed
                .then(|| pane_entry(view, name, body - 1, rows.saturating_sub(1)))
                .flatten();
            return Hit::Pane {
                name: name.to_owned(),
                focused,
                entry,
            };
        }
        left += width;
    }
    Hit::Document(doc_cell(view, x - left, body))
}

/// The source offset the cell (`col`, `row`) shows, 1-based as for
/// [`hit`]: `None` for a cell that is not in the document area, and for
/// one there that shows nothing of the source (a gutter, a frame, the
/// blank space after a line, a row below the end).
pub fn source_offset(view: &ViewState, col: u16, row: u16) -> Option<usize> {
    match hit(view, col, row) {
        Hit::Document(Some(cell)) => cell.offset,
        _ => None,
    }
}

/// The entry the pane `name` lists on row `row` of its body (0 is the
/// row below the title), which has `body` rows.
fn pane_entry(view: &ViewState, name: &str, row: usize, body: usize) -> Option<PaneEntry> {
    match name {
        "toc" => crate::toc::line_at(view, row, body).map(|line| PaneEntry::Toc { line }),
        dir_pane::NAME => {
            let shown = view.dir();
            let line = shown.layout.lines.get(shown.top.checked_add(row)?)?;
            Some(PaneEntry::Dir {
                line: line.source.start.line,
            })
        }
        history::NAME => view
            .history
            .listed_at(row, body)
            .map(|index| PaneEntry::History { index }),
        _ => None,
    }
}

/// The cell `x` columns from the left edge of the document area on its
/// row `row`, both from 0; `None` when the row shows no line of the
/// document (it is below the end, or the record view is shown).
fn doc_cell(view: &ViewState, x: usize, row: usize) -> Option<DocCell> {
    let area = view.area();
    if area.record_view().is_some() {
        return None;
    }
    let index = area.top.checked_add(row)?;
    let line = area.layout.lines.get(index)?;
    // The columns the lines have right of the line-number gutter.
    let avail = usize::from(view.document_width()).saturating_sub(area.gutter);
    let col = x
        .checked_sub(area.gutter)
        .and_then(|x| layout_col(area, line, x, avail));
    Some(DocCell {
        line: index,
        source_line: line.source.start.line,
        offset: col.and_then(|col| area.layout.map.to_source(Cell { line: index, col })),
        link: col.and_then(|col| link_at(line, col)).map(str::to_owned),
    })
}

/// The column of `line` drawn `x` columns right of the gutter, as
/// [`crate::view::render_screen`] draws a line: from its start, or,
/// when it is wider than the `avail` columns and the view is scrolled
/// sideways, its frozen columns in place and the rest from the scroll
/// offset on. `None` right of the line's end.
fn layout_col(area: &DocView, line: &Line, x: usize, avail: usize) -> Option<usize> {
    let width = line_width(line);
    let scrolled = area.hscroll != 0 && width > avail;
    let frozen = area.frozen_width(line).min(avail);
    let col = if !scrolled || x < frozen {
        x
    } else {
        x.checked_add(area.hscroll)?
    };
    (col < width).then_some(col)
}

/// The id of the link whose run covers column `col` of `line`.
fn link_at(line: &Line, col: usize) -> Option<&str> {
    let mut end = 0usize;
    for run in &line.runs {
        end = end.saturating_add(run_width(run));
        if col < end {
            return run.link.as_deref();
        }
    }
    None
}
