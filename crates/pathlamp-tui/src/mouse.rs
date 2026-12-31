//! The mouse: what is at a cell of the screen, and what a click, a
//! drag and a wheel tick there do.
//!
//! [`hit`] is the one function that knows where things are drawn: it
//! maps a cell to the chrome, a pane's entry or a cell of the document
//! with its source line and, where the layout's position map has one,
//! its source offset and link. It follows
//! [`crate::view::render_screen`] and the panes' own `draw` functions.
//!
//! [`handle`] is the thin layer on top: the loop hands the client a
//! gesture ([`pathlamp_core::runtime::FrontEnd::gesture`]), one
//! function decides whether the mouse may do anything now
//! ([`allowed`]), and what the gesture stands for is dispatched as the
//! commands a key would run. A command that fails is told in the
//! message line, as a key's is; nothing a gesture does is an error of
//! the loop.
//!
//! * **A click on a link** is `nav.follow` on that link, with the link
//!   focused as when `enter` follows it. An external URL then goes
//!   through `view.follow`, the way `enter` goes, so the external URL
//!   policy, and with it the message line, is the keyboard's; so is
//!   the error of a target that is missing. When the view stays on the
//!   document (the target is missing, the URL is external) the cursor
//!   goes to the row clicked.
//! * **A click elsewhere on a line** of the document is `view.cursor`
//!   with the layout line the row shows (`index`), whether the cell shows
//!   text, a gutter or nothing. It scrolls nothing, also deep in a line
//!   that is taller than the screen and in the scroll margin. A row that
//!   shows no line does nothing.
//! * **A click focuses what it is on**: the document (`pane.focus
//!   name=document`) when a pane has the focus, a pane when it has
//!   not.
//! * **A click on a pane's entry** moves that pane's cursor there with
//!   the command the pane's own keys use: `view.cursor` in the
//!   directory pane, whose cursor is the session's, with the layout line of
//!   the listing, as in the document, and it scrolls nothing either: taking
//!   the focus shows the document's place in the listing, so the place the
//!   pane had is told and gone back to after it, and in a listing made anew
//!   the entry clicked keeps its row on the screen ([`back_to_place`]);
//!   `view.goto
//!   target=line` on the heading's line in the table of contents,
//!   whose selection follows the reading position; `pane.move index`
//!   in the history pane. It selects and opens nothing.
//! * **A wheel tick** is `j` or `k` on what is under the pointer:
//!   `view.scroll unit=line` over the document, and the focused pane's
//!   own motion over that pane. It never moves the focus. Over the
//!   document with a selection it only scrolls ([`crate::ends`]):
//!   `view.scroll` with `keep_selection`.
//! * **A drag with the left button** that starts in the document area
//!   selects: every motion of the pointer is `sel.set` on the range
//!   between the press cell and the pointer ([`drag_range`]), and the
//!   release is `sel.set` on the range to the release cell. The
//!   selection stands after the release. With `tui.copy_on_select` on
//!   the release also copies it, by `sel.yank target=selection` and a
//!   `sel.set` of the same range after it, or says in the message line
//!   why it did not copy; with the option off, the default, nothing
//!   is copied and `y` copies it. The document takes the focus first
//!   if a pane has it, as for a click. The gesture carries the press cell.
//!   Kept beside it is the character pressed ([`Press`]): when the parsed
//!   document takes the place of its text while the button is held, that is
//!   where the range begins still. A motion that leaves the range as it is runs
//!   nothing, and so draws nothing. Dragging follows no link, moves no
//!   cursor and scrolls nothing.
//! * **A double click and a triple click** select the word under the
//!   cell and the row it is on ([`click_range`]) with `sel.set`, and
//!   copy as the release of a drag does. A word is selected by
//!   characters, a row as one made by lines (`mode=line`, P48), so that
//!   it is taken as the whole source lines, without the last line end; and
//!   a triple click that is dragged on selects the rows from the one
//!   pressed to the pointer's, the same way ([`drags_rows`]). A click is
//!   the second or third
//!   of a multi-click when the left button clicked the same cell no
//!   more than [`MULTI_CLICK_INTERVAL`] before, by the client's clock
//!   (`Client::now`), so the first click acts at once and nothing
//!   waits for a second. A link followed by a click ends the count: the
//!   next click is a click in the new document. Any other gesture ends
//!   it too, and so does a click anywhere but on a line of the
//!   document: a pane's entry is clicked, not counted.
//! * **A click while a selection is active** is `sel.clear`, wherever
//!   it is, and nothing else: it copies nothing, follows no link and
//!   moves no cursor. Whether it ends the selection at all is asked of
//!   [`crate::ends`]: not inside tmux, nor before the terminal has told of
//!   the focus. There it does nothing.
//! * **A click that brings the focus back** to the viewer's pane does
//!   nothing else, and is not the first of a multi-click. The loop tells of
//!   its press ([`Mouse::Press`]); dragged on, it selects as any drag.
//! * **In the cursor mode** (the column cursor is on,
//!   [`crate::column`]) a click on a line of the document is
//!   `view.cursor` with the line and the column of the character
//!   clicked ([`cursor_target`]); a cell that shows none takes the
//!   nearest one of its row, and a row that draws no text its line's
//!   column 1. It follows no link and leaves the mode on; a selection it
//!   ends first. A double
//!   or triple click selects as outside the mode, the cursor going to
//!   the end of the range; a drag selects as it does, and at its
//!   release anchors the selection at the press and puts the cursor
//!   at the release ([`anchor_drag`]), unless it copies, which leaves
//!   the mode.
//! * **In the record view** (`view.record`) a drag selects the
//!   record's values only, never a label, the separator or the padding
//!   ([`record_range`]). A click on the record moves no cursor and
//!   follows no link, and a double or triple click selects nothing: the
//!   record's cells are no cells of the document ([`hit`]).

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use pathlamp_core::runtime::{FrontEnd, Mouse, MouseButton};
use pathlamp_core::{Ran, SendEnv, Session};
use pathlamp_layout::{Cell, Line, LineUnit};
use pathlamp_term::mouse::Reporting;
use serde_json::{Value, json};

use crate::Client;
use crate::client::LastClick;
use crate::ends::{Did, Effect, effect};
use crate::record::record_places;
use crate::selection::{Mode, Source};
use crate::view::{DocView, Position, ViewState, line_width};
use crate::window::drawing_rows;
use crate::{dir_pane, history};

/// How soon after a click another one on the same cell is part of a
/// double or a triple click.
pub const MULTI_CLICK_INTERVAL: Duration = Duration::from_millis(400);

/// The source range the `count`th click of a multi-click on the cell
/// `at` (column, row), 1-based as for [`hit`], selects: the word under
/// it for 2, the row as drawn for 3 ([`DocView::row_source`]: what the
/// row shows, which is the whole source line when the row is all of
/// it; without the line end). On a drawing, which shows no word and no
/// line, both are the code it is drawn from, and so its block once it is
/// selected ([`crate::selection`]). `None` for any other count and for a
/// cell that shows nothing of the source.
pub fn click_range(view: &ViewState, at: (u16, u16), count: u8) -> Option<Range<usize>> {
    let Hit::Document(Some(cell)) = hit(view, at.0, at.1) else {
        return None;
    };
    let offset = cell.offset?;
    let area = view.area();
    let drawn = area.drawn_source(cell.line);
    let range = match count {
        2 | 3 if drawn.is_some() => drawn?,
        2 => area.text.as_ref()?.word_at(offset)?,
        3 => area.row_source(cell.line)?,
        _ => return None,
    };
    (!range.is_empty()).then_some(range)
}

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
/// one there that shows nothing of the source (a gutter, the blank
/// space after a line, a row below the end). That includes every cell of
/// the top and bottom of a code block's frame and of a table's rule,
/// rows that draw markup only.
pub fn source_offset(view: &ViewState, col: u16, row: u16) -> Option<usize> {
    match hit(view, col, row) {
        Hit::Document(Some(cell)) => cell.offset,
        _ => None,
    }
}

/// The source range a drag from the cell `from` to the cell `to`
/// selects; each (column, row), 1-based as for [`hit`]. `None` for a
/// drag that does not start in the document area, and where there is
/// no text to select. In the record view it is [`record_range`].
///
/// It is the characters between the two cells, the one under each
/// included, whichever way the drag goes: what the keyboard's character
/// selection covers with its ends at the two offsets
/// (`crate::selection`). Two cells of one wide character are that
/// character. A cell that shows nothing of the source stands for the
/// nearest character of its row on the pointer's side ([`nearest`]),
/// so no gutter, line number or separator is in a range, and no
/// character beyond where the pointer is; a drag between two such
/// cells with no character between them has no range. A row that draws
/// markup only (the top or bottom of a code block's frame, a table's
/// rule) stands for the nearest row with text on the side the drag
/// covers ([`beyond`]): the end that comes first looks forward, the
/// other one backward, so a drag with both ends on such a row has no
/// range. Pure, and cheap
/// enough to ask for every motion of the pointer: it reads the layout
/// of the two rows and nothing else.
pub fn drag_range(view: &ViewState, from: (u16, u16), to: (u16, u16)) -> Option<Range<usize>> {
    if !matches!(hit(view, from.0, from.1), Hit::Document(_)) {
        return None;
    }
    let area = view.area();
    if area.record_view().is_some() {
        return record_range(view, from, to);
    }
    let source = area.text.as_ref()?;
    let (a, b) = (place(view, from)?, place(view, to)?);
    let (first, last) = (a.min(b), a.max(b));
    let looks_right = first != last;
    let first = if markup_only(&area.layout.lines[first.0]) {
        (beyond(area, first.0, true)?, 0)
    } else {
        first
    };
    let last = if markup_only(&area.layout.lines[last.0]) {
        (beyond(area, last.0, false)?, usize::MAX)
    } else {
        last
    };
    // The end that comes first on the screen looks right for its
    // character, the other one left; one cell alone looks left.
    let (start, low) = nearest(area, first, looks_right);
    let (end, high) = nearest(area, last, false);
    if start > end {
        return None;
    }
    let range = area.chars_between(source, low, high);
    (!range.is_empty()).then_some(range)
}

/// Where a drag that goes on was pressed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Press {
    cell: (u16, u16),
    /// The offset of the character its range has at that end.
    at: usize,
    /// Whether the text was laid out anew since, by no motion of the reader:
    /// the cell shows another character now.
    pub(crate) kept: bool,
}

/// What a drag selects.
struct Dragged {
    range: Range<usize>,
    /// Whether the press is its last character, not its first.
    backward: bool,
}

impl Dragged {
    /// The offsets of the character pressed and of the one released on.
    fn ends(&self, source: &Source) -> (usize, usize) {
        let (low, high) = (self.range.start, last_char(source, &self.range));
        if self.backward {
            (high, low)
        } else {
            (low, high)
        }
    }
}

/// What a drag from the cell `from` to the cell `to` selects: its
/// [`drag_range`], or, when the character pressed was `kept`, what is
/// between that and the pointer.
fn dragged(
    view: &ViewState,
    from: (u16, u16),
    to: (u16, u16),
    kept: Option<Press>,
) -> Option<Dragged> {
    let press = kept.filter(|_| view.area().record_view().is_none());
    let Some(Press { at, .. }) = press else {
        return Some(Dragged {
            range: drag_range(view, from, to)?,
            backward: screen_order(view, from) > screen_order(view, to),
        });
    };
    let area = view.area();
    let source = area.text.as_ref()?;
    let (line, col) = place(view, to)?;
    // The character under the pointer, or the nearest on the side of the
    // press, as in [`drag_range`].
    let under = |forward: bool| {
        let drawn = if markup_only(&area.layout.lines[line]) {
            (
                beyond(area, line, forward)?,
                if forward { 0 } else { usize::MAX },
            )
        } else {
            (line, col)
        };
        Some(nearest(area, drawn, forward).1)
    };
    let after = under(false).filter(|&under| under >= at);
    let to = after.or_else(|| under(true).filter(|&under| under < at));
    let to = to.unwrap_or(at);
    Some(Dragged {
        range: area.chars_between(source, at, to),
        backward: to < at,
    })
}

/// The source range a drag from the cell `from` to the cell `to`
/// selects in the record view: the record's value characters between
/// the two, as shown, the labels, the separator and the padding never
/// among them. An end on a cell that shows no value character stands
/// for the nearest one on the drag's side: the end that comes first
/// for the next one (on its line, else the line's last when the cell is
/// right of it, else on the lines below), the other for the one before
/// it. A row below the record's last line drawn is past its end, and a
/// cell outside the document area the nearest cell in it, as for
/// [`place`]. `None` when there is no value character between the two.
fn record_range(view: &ViewState, from: (u16, u16), to: (u16, u16)) -> Option<Range<usize>> {
    let area = view.area();
    let source = area.text.as_ref()?;
    let record = area.record_view()?;
    let drawn = record.layout.lines.len().min(view.doc_rows().ok()?);
    let places: Vec<(usize, LineUnit)> = record_places(&record.layout, drawn).collect();
    let (a, b) = (
        record_place(view, from, drawn)?,
        record_place(view, to, drawn)?,
    );
    let (first, last) = (a.min(b), a.max(b));
    let covers = |(line, x): (usize, usize)| {
        places
            .iter()
            .position(|&(at, unit)| at == line && unit.col <= x && x < unit.col + unit.width)
    };
    let start = covers(first).or_else(|| {
        let (line, x) = first;
        let on_line = |&(at, _): &(usize, LineUnit)| at == line;
        let after = places
            .iter()
            .position(|&(at, unit)| at > line || (at == line && unit.col > x));
        let past = places.iter().rposition(on_line);
        match (after, past) {
            (Some(after), Some(past)) if places[after].0 > line => Some(past),
            (after, past) => after.or(past),
        }
    })?;
    let end = covers(last).or_else(|| {
        let (line, x) = last;
        places
            .iter()
            .rposition(|&(at, unit)| at < line || (at == line && unit.col <= x))
    })?;
    (start <= end).then(|| area.chars_between(source, places[start].1.offset, places[end].1.offset))
}

/// The record line and the column on it that the cell (`col`, `row`),
/// 1-based, shows in the record view, which is drawn from its first
/// line with no gutter; a row below the `drawn` lines is `drawn` and
/// the column past every one. A cell outside the document area is the
/// nearest cell in it, as for [`place`].
fn record_place(view: &ViewState, (col, row): (u16, u16), drawn: usize) -> Option<(usize, usize)> {
    let size = view.size()?;
    let width = usize::from(view.document_width());
    let left = usize::from(size.width).saturating_sub(width);
    let rows = usize::from(size.height).saturating_sub(2);
    let line = usize::from(row)
        .saturating_sub(2)
        .min(rows.saturating_sub(1));
    let x = usize::from(col)
        .saturating_sub(left + 1)
        .min(width.saturating_sub(1));
    Some(if line < drawn {
        (line, x)
    } else {
        (drawn, usize::MAX)
    })
}

/// Where the cell (`col`, `row`), 1-based, is in the order the screen
/// is read in, for which end of a drag comes first: its layout line and
/// column ([`place`]), or its record line and column in the record view
/// ([`record_place`]).
fn screen_order(view: &ViewState, cell: (u16, u16)) -> Option<(usize, usize)> {
    match view.area().record_view() {
        Some(record) => {
            let drawn = record.layout.lines.len().min(view.doc_rows().ok()?);
            record_place(view, cell, drawn)
        }
        None => place(view, cell),
    }
}

/// The layout line and the column on it that the cell (`col`, `row`),
/// 1-based, shows; `None` when the document area shows no line at all.
///
/// A cell outside the document area is the nearest cell in it: the
/// breadcrumbs row and above are its first row, the status row and
/// below its last, a pane its first column and what is right of the
/// screen its last. A row below the last line is the end of the last
/// line, and a cell of the line-number gutter the start of its line.
fn place(view: &ViewState, (col, row): (u16, u16)) -> Option<(usize, usize)> {
    let size = view.size()?;
    let area = view.area();
    let last = area.layout.lines.len().checked_sub(1)?;
    let width = usize::from(view.document_width());
    let left = usize::from(size.width).saturating_sub(width);
    let rows = usize::from(size.height).saturating_sub(2);
    let body = usize::from(row)
        .saturating_sub(2)
        .min(rows.saturating_sub(1));
    let x = usize::from(col)
        .saturating_sub(left + 1)
        .min(width.saturating_sub(1));
    let index = area.top.saturating_add(body);
    if index > last {
        return Some((last, usize::MAX));
    }
    let avail = width.saturating_sub(area.gutter);
    let col = x
        .checked_sub(area.gutter)
        .and_then(|x| layout_col(area, &area.layout.lines[index], x, avail));
    Some((index, col.unwrap_or(0)))
}

/// Whether `line` draws markup only: the top or bottom of a code
/// block's frame, or a table's rule. A line of a frame that has code
/// between its borders has a run of the code's class, and an empty line
/// has no run.
pub(crate) fn markup_only(line: &Line) -> bool {
    !line.runs.is_empty()
        && line.runs.iter().all(|run| {
            matches!(
                run.class.as_str(),
                "code.frame" | "code.lang" | "table.border"
            )
        })
}

/// The index of the nearest layout line after (`forward`) or before
/// line `index`, which draws markup only, that does not, if there is
/// one.
fn beyond(area: &DocView, index: usize, forward: bool) -> Option<usize> {
    let lines = &area.layout.lines;
    let shows_text = |i: &usize| !markup_only(&lines[*i]);
    if forward {
        (index..lines.len()).find(shows_text)
    } else {
        (0..index).rev().find(shows_text)
    }
}

/// The place on layout line `index` nearest to column `col` that shows
/// source, and the offset it shows: the column itself if it does, else
/// the nearest one right of it and then left of it (`right`), or left
/// of it and then right of it. So the space after a line is its last
/// character (the line end is not in it) and what is left of its text
/// its first, whichever way is looked first. A line that shows nothing
/// of the source (an empty line) is where its source starts.
fn nearest(area: &DocView, (index, col): (usize, usize), right: bool) -> ((usize, usize), usize) {
    let line = &area.layout.lines[index];
    let shown = |col| {
        let offset = area.layout.map.to_source(Cell { line: index, col })?;
        Some(((index, col), offset))
    };
    let width = line_width(line);
    let from = col.min(width.saturating_sub(1));
    let leftwards = || (0..=from).rev().find_map(shown);
    let rightwards = || (from..width).find_map(shown);
    let found = if right {
        rightwards().or_else(leftwards)
    } else {
        leftwards().or_else(rightwards)
    };
    found.unwrap_or_else(|| {
        let start = area.line_source(index).map_or(0, |shown| shown.bytes.start);
        ((index, 0), start)
    })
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
        source_line: area.line_source(index)?.line,
        offset: col
            .filter(|_| !markup_only(line))
            .and_then(|col| area.layout.map.to_source(Cell { line: index, col })),
        link: col
            .and_then(|col| area.link_at(index, col))
            .map(str::to_owned),
    })
}

/// The column of `line` drawn `x` columns right of the gutter in the
/// `avail` columns there ([`DocView::shown_columns`]). It may be right of
/// the line's end, where the line has nothing: no source and no link.
fn layout_col(area: &DocView, line: &Line, x: usize, avail: usize) -> Option<usize> {
    let [frozen, scrolled] = area.shown_columns(line, avail);
    match x.checked_sub(frozen.len()) {
        Some(beside) => scrolled.start.checked_add(beside),
        None => Some(x),
    }
}

/// Whether `gesture` may do anything now: the one place that decides.
///
/// Nothing while the mouse is released or the session does not use it
/// (a stray report is not a gesture), and nothing while the prompt, a
/// question or the link hints are open: those are the keyboard's until
/// they close, and a click answers no question. Only the left button
/// clicks and drags.
fn allowed(view: &ViewState, reporting: Reporting, gesture: Mouse) -> bool {
    if reporting != Reporting::On {
        return false;
    }
    let modal = view.prompt.is_some()
        || view.question.is_some()
        || view.area().hints.is_some()
        || view.dir().hints.is_some();
    if modal {
        return false;
    }
    match gesture {
        Mouse::Click { button, .. } | Mouse::Drag { button, .. } | Mouse::Motion { button, .. } => {
            button == MouseButton::Left
        }
        Mouse::Wheel { .. } => true,
        // Told by what becomes of it.
        Mouse::Press { .. } => false,
    }
}

/// The terminal told of the focus: a button held is not held any more, and
/// no drag goes on.
pub(crate) fn focus_told(client: &mut Client, session: &mut Session) {
    client.tells_focus = true;
    client.brings_focus = false;
    client.row_drag = None;
    view_of(session).area_mut().press = None;
}

/// Whether the terminal can be relied on to tell of the focus. Inside tmux
/// nobody knows: whether it does is an option of its own.
fn knows_focus(client: &Client, session: &mut Session) -> bool {
    let in_tmux = session
        .state_mut::<SendEnv>()
        .is_some_and(|env| env.get("TMUX").is_some());
    client.tells_focus && !in_tmux
}

/// Does what `gesture` stands for on `client`'s screen, by dispatching
/// commands. Returns `None` when nothing ran, else whether the next
/// present must be a full one
/// ([`pathlamp_core::runtime::FrontEnd::gesture`]).
pub(crate) fn handle(client: &mut Client, session: &mut Session, gesture: Mouse) -> Option<bool> {
    // Any gesture but a motion ends the drag.
    let press = view_of(session).area_mut().press.take();
    let brings_focus = match gesture {
        Mouse::Press { brings_focus, .. } => {
            client.brings_focus = brings_focus;
            return None;
        }
        Mouse::Click { .. } | Mouse::Drag { .. } => std::mem::take(&mut client.brings_focus),
        Mouse::Motion { .. } | Mouse::Wheel { .. } => false,
    };
    if !allowed(view_of(session), client.mouse(), gesture) {
        return None;
    }
    let clicked = match gesture {
        Mouse::Click { col, row, .. } => {
            let dragged = press.is_some_and(|press| press.cell == (col, row));
            let did = Did::Click {
                brings_focus,
                dragged,
            };
            let selected = view_of(session).area().selection.is_some();
            effect(did, selected, knows_focus(client, session))
        }
        _ => Effect::Leaves,
    };
    if brings_focus && clicked == Effect::Nothing {
        client.last_click = None;
        return None;
    }
    if matches!(gesture, Mouse::Click { .. }) && clicked != Effect::Nothing {
        // Where the cursor goes is the click's to say.
        view_of(session).area_mut().forget_place();
    }
    let mut run = Gesture {
        client,
        session,
        ran: Vec::new(),
        full: None,
        left: false,
    };
    let lines = drags_rows(run.client, gesture);
    let count = match gesture {
        Mouse::Click { col, row, .. }
            if matches!(hit(run.view(), col, row), Hit::Document(Some(_))) =>
        {
            counted(run.client, (col, row))
        }
        _ => {
            run.client.last_click = None;
            1
        }
    };
    match gesture {
        Mouse::Click { col, row, .. } if count > 1 => multi_click(&mut run, (col, row), count),
        Mouse::Click { col, row, .. } => {
            if clicked == Effect::Ends {
                run.run("sel.clear", json!({}));
            }
            let goes_on = match clicked {
                Effect::Leaves => true,
                // The cursor of the mode goes where the click was made.
                Effect::Ends => run.view().area().column.is_some(),
                Effect::Nothing | Effect::Stays => false,
            };
            if goes_on {
                click(&mut run, col, row);
            }
        }
        Mouse::Wheel { down, col, row } => wheel(&mut run, down, col, row),
        Mouse::Press { .. } => {}
        Mouse::Motion { from, to, .. } => {
            let kept = press.filter(|press| press.kept && press.cell == from);
            let dragged = select(&mut run, from, to, kept, lines);
            let area = run.view().area_mut();
            area.press = kept.or_else(|| {
                let (at, _) = dragged?.ends(area.text.as_ref()?);
                let (cell, kept) = (from, false);
                Some(Press { cell, at, kept })
            });
        }
        Mouse::Drag { from, to, .. } => {
            let mode = run.view().area().in_cursor_mode();
            let kept = press.filter(|press| press.kept && press.cell == from);
            if let Some(dragged) = select(&mut run, from, to, kept, lines) {
                if copies_on_select(run.session) {
                    copy_selection(&mut run);
                } else if mode {
                    anchor_drag(&mut run, &dragged, lines);
                }
            }
        }
    }
    if run.left {
        run.client.last_click = None;
    }
    if run.full.is_some() {
        pause_following(run.session);
    }
    run.tell();
    run.full
}

/// A gesture that did something pauses follow mode, as a key does; the
/// reader has taken over. Not following, or already paused: nothing is
/// dispatched.
fn pause_following(session: &mut Session) {
    let following = session
        .dispatch("user.follow", json!({}))
        .is_ok_and(|said| said["following"] == true && said["paused"] == false);
    if following {
        let _ = session.dispatch("user.follow", json!({ "state": "pause" }));
    }
}

/// The commands of one gesture, as they run.
struct Gesture<'a> {
    client: &'a mut Client,
    session: &'a mut Session,
    /// What ran and the message line has not been told of yet.
    ran: Vec<Ran>,
    /// `None` until a command ran; then whether a full present is owed.
    full: Option<bool>,
    /// A link was followed and the view left the document it was on.
    left: bool,
}

impl Gesture<'_> {
    fn view(&mut self) -> &mut ViewState {
        view_of(self.session)
    }

    /// Dispatches a command and brings the client up to date, as the
    /// loop does after every command, so that the next one meets the
    /// view that follows the session. Returns its result if it
    /// succeeded.
    fn run(&mut self, method: &str, params: Value) -> Option<Value> {
        let result = self.session.dispatch(method, params);
        let value = result.as_ref().ok().cloned();
        self.ran.push((method.to_owned(), result));
        let full = FrontEnd::dispatched(self.client, self.session);
        self.full = Some(self.full == Some(true) || full);
        value
    }

    /// Runs a command the message line hears of only if it fails.
    fn run_quietly(&mut self, method: &str, params: Value) {
        if self.run(method, params).is_some() {
            self.ran.pop();
        }
    }

    /// Tells the message line how what ran went, as for the commands of
    /// a key (`FrontEnd::keys_ran`).
    fn tell(&mut self) {
        let ran = std::mem::take(&mut self.ran);
        FrontEnd::keys_ran(self.client, self.session, &ran);
    }
}

/// Whether `gesture` drags a triple click on, and so selects rows: its
/// press was the third click on its cell, which is told when it first
/// moves, no more than [`MULTI_CLICK_INTERVAL`] after the second. Remembers
/// it for the motions that follow and the release.
fn drags_rows(client: &mut Client, gesture: Mouse) -> bool {
    let (from, goes_on) = match gesture {
        Mouse::Motion { from, .. } => (from, true),
        Mouse::Drag { from, .. } => (from, false),
        _ => {
            client.row_drag = None;
            return false;
        }
    };
    let at = client.now();
    let third = client.last_click.is_some_and(|last| {
        last.cell == from && last.count == 2 && at.saturating_sub(last.at) <= MULTI_CLICK_INTERVAL
    });
    let rows = third || client.row_drag == Some(from);
    client.row_drag = (rows && goes_on).then_some(from);
    rows
}

/// Which click of a multi-click the left click at `cell` is, from the
/// client's clock: the one after the last if that was at the same cell
/// no longer than [`MULTI_CLICK_INTERVAL`] ago and not the third,
/// else the first. Remembers it. A click is never waited for: the
/// first one acts at once.
fn counted(client: &mut Client, cell: (u16, u16)) -> u8 {
    let at = client.now();
    let count = match client.last_click {
        Some(last)
            if last.cell == cell
                && last.count < 3
                && at.saturating_sub(last.at) <= MULTI_CLICK_INTERVAL =>
        {
            last.count + 1
        }
        _ => 1,
    };
    client.last_click = Some(LastClick { at, cell, count });
    count
}

/// The second and third click of a multi-click select the word under
/// the cell, as a drag selects, and the row it is on ([`click_range`]),
/// as a selection made by lines, and copy it as the release of a drag does. The first click has done
/// its part; a cell that shows nothing of the source changes nothing.
fn multi_click(run: &mut Gesture<'_>, at: (u16, u16), count: u8) {
    let Some(range) = click_range(run.view(), at, count) else {
        return;
    };
    // The first click has forgotten it only where it had an effect.
    run.view().area_mut().forget_place();
    if run.view().area().column.is_some() {
        // The cursor goes to the end of the range first, so that the
        // selection stands with the cursor where its free end is.
        let end = run
            .view()
            .area()
            .text
            .as_ref()
            .map(|source| source.line_col(last_char(source, &range)));
        if let Some((line, col)) = end {
            run.run("view.cursor", json!({ "line": line, "col": col }));
        }
    }
    if set_selection(run, &range, count == 3) && copies_on_select(run.session) {
        copy_selection(run);
    }
}

/// The offset of the last character of the non-empty `range`.
fn last_char(source: &Source, range: &Range<usize>) -> usize {
    source.text()[..range.end]
        .char_indices()
        .next_back()
        .map_or(range.start, |(at, _)| at)
}

/// Makes the selection a drag has made the cursor
/// mode's: anchored at the press, the cursor, and with it the free end,
/// at the release, whichever way the drag went.
fn anchor_drag(run: &mut Gesture<'_>, dragged: &Dragged, lines: bool) {
    let Some(source) = run.view().area().text.as_ref() else {
        return;
    };
    let (press, release) = dragged.ends(source);
    let (press, release) = (source.line_col(press), source.line_col(release));
    let at = |(line, col): (usize, usize)| json!({ "line": line, "col": col });
    run.run("sel.clear", json!({}));
    run.run("view.cursor", at(press));
    let mode = if lines { "line" } else { "char" };
    run.run("sel.start", json!({ "mode": mode }));
    run.run("view.cursor", at(release));
    if lines {
        run.view().area_mut().clicked_here();
    }
}

fn click(run: &mut Gesture<'_>, col: u16, row: u16) {
    match hit(run.view(), col, row) {
        Hit::Document(Some(_)) => document_click(run, col, row),
        Hit::Pane {
            name,
            focused,
            entry: Some(entry),
        } => pane_click(run, &name, focused, entry, row),
        // Chrome, a title row, a divider, a row that shows nothing.
        _ => {}
    }
}

/// A click on a line of the document: the document takes the focus if
/// a pane has it, and then the link under the cell is followed or the
/// cursor placed.
fn document_click(run: &mut Gesture<'_>, col: u16, row: u16) {
    if run.view().panes.focused_context().is_some()
        && run
            .run("pane.focus", json!({ "name": "document" }))
            .is_none()
    {
        return;
    }
    // Leaving the directory pane made the file current again: the cell
    // is asked about in the view as it is now.
    let Hit::Document(Some(cell)) = hit(run.view(), col, row) else {
        return;
    };
    let view = run.view();
    let area = view.area();
    let drawing = drawing_rows(&area.layout, cell.line);
    // All rows of a drawing show the same: a click is on the first that is on
    // the screen.
    let first = drawing.map_or(cell.line, |rows| rows.start);
    let index = area.base + first.max(area.top);
    if area.column.is_some() {
        // Its place is on the row clicked; but of a drawing it is on the very
        // first, and of a row without one, as the rule of a table, on another:
        // that may be off the screen.
        let (line, col) = cursor_target(view, (col, row), &cell);
        let rows = area.top..area.top + view.active_rows().unwrap_or(0);
        let on_row = first == cell.line && area.places(cell.line).next().is_some();
        let on_screen = || area.row_of_character(line, col);
        let place = if on_row || on_screen().is_some_and(|row| rows.contains(&row)) {
            json!({ "line": line, "col": col })
        } else {
            json!({ "index": index })
        };
        run.run("view.cursor", place);
        return;
    }
    match cell.link {
        Some(link) => follow(run, link, index),
        None => {
            run.run("view.cursor", json!({ "index": index }));
        }
    }
}

/// Where a click on `cell` (`col`, `row`) puts the column cursor: the
/// source line and the column of the character the cell shows, else of
/// the nearest one on its row ([`nearest`]); on a row that draws no
/// text, column 1 of the line it shows.
fn cursor_target(view: &ViewState, at: (u16, u16), cell: &DocCell) -> (usize, usize) {
    let area = view.area();
    let shown = area.layout.lines.get(cell.line).filter(|l| !markup_only(l));
    match (area.text.as_ref(), shown, place(view, at)) {
        (Some(source), Some(_), Some(place)) => source.line_col(nearest(area, place, false).1),
        _ => (cell.source_line, 1),
    }
}

/// A click on an entry of the pane `name`, on row `row` of the screen: the
/// pane takes the focus, and its cursor goes to the entry, each pane's with
/// the command its own keys move it with. Nothing is opened: that is
/// `pane.pick`, and `enter`.
fn pane_click(run: &mut Gesture<'_>, name: &str, focused: bool, entry: PaneEntry, row: u16) {
    // Under the breadcrumbs bar and the pane's title.
    let row = usize::from(row).saturating_sub(3);
    let clicked = Clicked::on(run.view().dir(), row);
    if !focused && run.run("pane.focus", json!({ "name": name })).is_none() {
        return;
    }
    match entry {
        PaneEntry::Dir { .. } => {
            if let Some(clicked) = clicked {
                dir_click(run, &clicked, row);
            }
        }
        PaneEntry::Toc { line } => {
            run.run("view.goto", json!({ "target": "line", "value": line }));
        }
        PaneEntry::History { index } => {
            run.run("pane.move", json!({ "name": name, "index": index }));
        }
    }
}

/// What a click in the directory pane is on, and the place the pane had
/// then, with the cursor on the row clicked.
#[derive(PartialEq, Eq)]
struct Clicked {
    /// The listing's document.
    listing: Option<String>,
    /// The entry's path, which finds it in a listing made anew; `None` for
    /// a line that is no entry.
    path: Option<PathBuf>,
    /// The rows of the entry above the row clicked: a wrapped name has
    /// several.
    within: usize,
    place: Position,
}

impl Clicked {
    fn on(dir: &DocView, row: usize) -> Option<Self> {
        let line = dir.layout.lines.get(dir.top + row)?;
        let mut place = dir.position()?.without_character();
        place.line = line.source.start.line;
        place.rows.cursor_row = Some(row);
        let entry = dir.entries.get(&line.block);
        let above = dir.layout.lines[..dir.top + row].iter().rev();
        let within = above.take_while(|above| above.block == line.block).count();
        Some(Self {
            listing: dir.id().map(str::to_owned),
            path: entry.and_then(|entry| entry.path.clone()),
            within,
            place,
        })
    }
}

/// Moves the cursor of the directory pane, which has the focus now, to the
/// entry `clicked` on row `row` of the listing. Focus moving onto the pane
/// shows the document's place in the listing, or the file's entry: then the
/// pane goes back to its own place first. An entry the pane no longer lists
/// is not there to move to: the click has focused the pane, and that is all.
fn dir_click(run: &mut Gesture<'_>, clicked: &Clicked, row: usize) {
    let view = run.view();
    if !view.dir_shown() || view.dir().id() != clicked.listing.as_deref() {
        return;
    }
    if Clicked::on(view.dir(), row).as_ref() == Some(clicked) {
        let index = view.dir().global_top() + row;
        run.run("view.cursor", json!({ "index": index }));
    } else {
        back_to_place(run, clicked, row);
    }
}

/// Puts the directory pane back on the place it had, with the cursor on the
/// entry clicked, on row `row` of the pane: the session is told the place and
/// goes to it, as to any in the history. The entry is found by its path, for the directory may have
/// been listed anew, and the row clicked stays where it was on the screen:
/// the top is as many rows above it, whatever the entries between take.
fn back_to_place(run: &mut Gesture<'_>, clicked: &Clicked, row: usize) {
    let listing = run.session.current_plain();
    let line = listing
        .zip(clicked.path.as_deref())
        .and_then(|(listing, path)| dir_pane::line_of(listing, path));
    let Some(line) = line else {
        return;
    };
    let mut place = clicked.place;
    place.line = line;
    let dir = run.view().active_mut();
    let top = (dir.locate_from(line) + clicked.within).saturating_sub(row);
    let top_line = dir.reach(top).and_then(|at| dir.line_source(at));
    let Some(top_line) = top_line.map(|shown| shown.line) else {
        return;
    };
    place.rows.top_line = top_line;
    place.rows.top_row = top - dir.locate_from(top_line);
    if run.run("nav.update", place.params()).is_none() {
        return;
    }
    let Some(history) = run.run("nav.history", json!({})) else {
        return;
    };
    run.run("nav.jump", json!({ "index": history["index"] }));
    // A place left at the same rows of the document area is shown here from
    // the left edge.
    if run.view().dir().hscroll != place.hscroll {
        run.run("view.hscroll", json!({ "offset": place.hscroll }));
    }
}

/// Selects what a drag from the cell `from` to the cell `to` covers
/// ([`drag_range`]) with `sel.set`, the document taking the focus
/// first if a pane has it, as for a click there. `kept` is the character
/// pressed, when the cell shows another one now. `sel.set` is not run
/// when that is the
/// selection already: a motion inside one character costs no command
/// and no frame. Returns what the drag covers, when it is selected now.
fn select(
    run: &mut Gesture<'_>,
    from: (u16, u16),
    to: (u16, u16),
    kept: Option<Press>,
    lines: bool,
) -> Option<Dragged> {
    dragged(run.view(), from, to, kept)?;
    if run.view().panes.focused_context().is_some()
        && run
            .run("pane.focus", json!({ "name": "document" }))
            .is_none()
    {
        return None;
    }
    // Leaving a pane may have changed what the view shows: the cells
    // are asked about in the view as it is now.
    let mut dragged = dragged(run.view(), from, to, kept)?;
    if lines {
        dragged.range = run.view().area().rows_of(dragged.range);
    }
    // Where the cursor goes is the drag's to say.
    run.view().area_mut().forget_place();
    set_selection(run, &dragged.range, lines).then_some(dragged)
}

/// Makes `range` the selection with `sel.set`, one made by `lines` or by
/// characters, unless it is already. Returns whether it is the selection
/// now.
fn set_selection(run: &mut Gesture<'_>, range: &Range<usize>, lines: bool) -> bool {
    let area = run.view().area();
    let by_lines = area.selecting() == Some(Mode::Line);
    if by_lines == lines && area.selected_ends().as_ref() == Some(range) {
        return true;
    }
    run.run("sel.set", set_params(range, lines)).is_some()
}

/// The parameters of the `sel.set` that selects `range`.
fn set_params(range: &Range<usize>, lines: bool) -> Value {
    let range = json!({ "start": { "offset": range.start }, "end": { "offset": range.end } });
    if lines {
        json!({ "range": range, "mode": "line" })
    } else {
        json!({ "range": range })
    }
}

/// Whether the release of a drag copies the selection
/// (`tui.copy_on_select`).
fn copies_on_select(session: &mut Session) -> bool {
    session
        .dispatch("config.get", json!({ "name": "tui.copy_on_select" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

/// Copies the selection with `sel.yank target=selection`, which ends
/// it, and selects the same range again so that it stands after the
/// release. A copy that fails leaves the selection as it is, and the
/// message line says why.
fn copy_selection(run: &mut Gesture<'_>) {
    let area = run.view().area();
    let lines = area.selecting() == Some(Mode::Line);
    let Some(range) = area.selected_ends() else {
        return;
    };
    if run
        .run("sel.yank", json!({ "target": "selection" }))
        .is_some()
    {
        run.run_quietly("sel.set", set_params(&range, lines));
    }
}

/// A wheel tick scrolls what is under the pointer, by what `j` and `k`
/// do there, and never moves the focus: the document by a line, and
/// the pane that has the focus by an entry. Over a pane without the
/// focus it does nothing, and so it does over the document while the
/// directory pane shows the current directory: `view.scroll` would
/// move the listing.
fn wheel(run: &mut Gesture<'_>, down: bool, col: u16, row: u16) {
    let view = run.view();
    let listing = view.dir_shown();
    // The wheel leaves what is chosen: the selection, and the choice of a
    // link.
    let line = |count: i64| json!({ "unit": "line", "count": count, "keep_selection": true });
    let direction = if down { "next" } else { "prev" };
    match hit(view, col, row) {
        Hit::Document(_) if !listing => {
            let count = if down { 1 } else { -1 };
            let selected = view.area().wheel_leaves();
            let keep = effect(Did::Wheel, selected, false) == Effect::Stays;
            // In the record view a line is a table row, as for `j`.
            if view.area().record_view().is_some() && !keep {
                run.run("view.record_step", json!({ "count": count }));
            } else {
                run.run("view.scroll", line(count));
            }
        }
        Hit::Pane {
            name,
            focused: true,
            ..
        } => match name.as_str() {
            // The focused directory pane shows the current directory:
            // its cursor is the session's.
            dir_pane::NAME => {
                run.run("view.scroll", line(if down { 1 } else { -1 }));
            }
            "toc" => {
                let heading = json!({ "target": "heading", "direction": direction });
                run.run("view.goto", heading);
            }
            history::NAME => {
                run.run("pane.move", json!({ "direction": direction }));
            }
            _ => {}
        },
        _ => {}
    }
}

/// Follows `link`, which was clicked on layout line `index`: the link takes the
/// focus, as it has when `enter` follows it, and `nav.follow` runs. An
/// external URL opens nothing and is `view.follow`'s to deal with, the
/// way `enter` goes: the external URL policy copies it, starts the
/// reader's program or asks. An image opens nothing either, and goes the
/// same way, for `view.follow` says what it is. What the message line says
/// is theirs: the error, or what was told.
fn follow(run: &mut Gesture<'_>, link: String, index: usize) {
    let generation = run.session.generation();
    run.view().active_mut().focus = Some(link.clone());
    let followed = run.run("nav.follow", json!({ "link": link }));
    let not_opened =
        |result: serde_json::Value| result["kind"] == "external" || result["kind"] == "image";
    if followed.is_some_and(not_opened) {
        run.run("view.follow", json!({}));
    }
    run.tell();
    // The view stayed on the document: the cursor goes to the row clicked.
    run.left = run.session.generation() != generation;
    if !run.left {
        run.run_quietly("view.cursor", json!({ "index": index }));
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}
