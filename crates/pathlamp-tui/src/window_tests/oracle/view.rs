//! The view: what a client shows, and the `view.*` commands on it.
//!
//! View state belongs to the client (`docs/architecture.md`, "Views and
//! clients"), but the view commands are dispatched by the session like
//! every other command, so the state lives in a registry slot of type
//! [`ViewState`] that [`register`] inserts. It starts detached: until a
//! client attaches with its size, every view command is error `1006`,
//! kind `view.no_client` (as under `pathlamp run`).
//!
//! The document area shows one document: its layout (`pathlamp-layout`)
//! at the area's width, laid out again whenever the width changes, from
//! a top line on. A `DocView` holds one document laid out at a width,
//! with its top line and cursor; the view has two, the area's and the
//! directory pane's, and the motions act on the one that shows the
//! session's current document (`ViewState::active`). Each run is drawn in the style the view's theme resolves for
//! its class; degrading that style to the terminal is the client's, in
//! `pathlamp_term::frame`. Nothing here wraps, styles or sanitises text
//! itself: runs arrive sanitised from the layout.
//!
//! A line wider than the document area is cut at its right edge until
//! the view scrolls sideways (`view.hscroll`, [`crate::window_tests::oracle::hscroll`]):
//! then the cells from the offset on are drawn after the line's frozen
//! cells, the first column of a table in the scroll stage or the frame
//! and gutter of a numbered code block, which stay where they are.
//!
//! The first row of the screen is the breadcrumbs bar
//! ([`crate::window_tests::oracle::breadcrumbs`]) and the last the status line
//! ([`crate::window_tests::oracle::status`]); the rows between, `height - 2` of them, show
//! the document. The view has
//! a cursor line ([`crate::window_tests::oracle::cursor`]) in the layout, separate from the
//! top line, drawn with the `cursor.line` overlay of the theme: its
//! modifiers are merged on top of the style each run of the line has.
//! The column cursor ([`crate::window_tests::oracle::column`]), while it is on, is drawn over
//! the cells of one character of that line.
//!
//! [`render`] is the one renderer: the terminal client and the virtual
//! client both draw its buffer, and `view.render` returns its text.
//! The clients take it as a [`Screen`] ([`render_screen`]): the buffer,
//! and for the cells of a link's runs the candidate URI of the link, so
//! that `pathlamp-term` can write them as a hyperlink.

use std::collections::HashMap;
use std::path::Path;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::{BlockMode, Glyphs, Layout, LayoutOptions, Line, Run, TableStage, layout};
use pathlamp_term::Background;
use pathlamp_term::mouse::Reporting;
use pathlamp_theme::{Style, Theme};
use ratatui::buffer::{Buffer, Cell, CellWidth};
use ratatui::layout::Rect;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::window_tests::oracle::breadcrumbs::Crumbs;
use crate::window_tests::oracle::hints::{DEFAULT_ALPHABET, Hints};
use crate::window_tests::oracle::history::History;
use crate::window_tests::oracle::motion::percent_of_line;
use crate::window_tests::oracle::pane::{PaneInfo, Panes};
use crate::window_tests::oracle::screen::Screen;
use crate::window_tests::oracle::style::{cell_style, overlaid};
use crate::window_tests::oracle::toc::Toc;

/// A client's size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

/// Lays a document out at a width in columns.
type Relayout = Box<dyn Fn(usize, &LayoutOptions) -> Layout + Send>;

/// Lays out the record view of the table row a line is on: the id of
/// the line's block, the table row the line shows (the header being
/// 0), the width in columns and the columns between tab stops. `None`
/// when the block is not a table.
type RecordLayout = Box<dyn Fn(&str, usize, usize, usize) -> Option<RecordRow> + Send>;

/// The record view of one table row.
struct RecordRow {
    /// The table row, the header being 0.
    row: usize,
    layout: Layout,
}

/// Makes `$view` show `$document` (of `pathlamp-model`'s type, which the
/// crate table does not let this crate name: it is inferred from the
/// uses): how to lay it out, and how to lay out the record view of a
/// table row of it. The row is the one the layout drew on the line
/// (`Line::row`), not worked out from source lines: a markdown table's
/// divider shows the header's record, a delimited file has no divider
/// line and its records may span lines or be separated by blank ones.
/// Each link of a markdown document that is not a footnote gets its
/// candidate URI: the target itself when it has a scheme, the `file://`
/// URI of the path it names otherwise, a relative one taken from the
/// document's directory. In the other kinds of document a target is not
/// written that way (a search hit is `path:line`), and no link has
/// one.
macro_rules! show_document {
    ($view:expr, $document:expr, $glyphs:expr) => {{
        let document = std::sync::Arc::new($document);
        let glyphs = $glyphs;
        let whole = std::sync::Arc::clone(&document);
        $view.document = Some(Box::new(move |width, options: &LayoutOptions| {
            layout(&whole, width, options, glyphs)
        }));
        $view.document_lines = document.text.line_count();
        let kind = serde_json::to_value(document.kind).unwrap_or_default();
        $view.own_tab_width = document.tab_width.map(usize::from);
        $view.source = kind == "source" || kind == "text";
        $view.help = kind == "help";
        $view.text = Some(crate::window_tests::oracle::selection::Source::new(
            document.text.text(),
        ));
        let directory = std::path::absolute(&document.path)
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let host = pathlamp_term::hyperlink::hostname();
        $view.uris = document
            .links()
            .filter(|link| {
                let link = serde_json::to_value(link.kind).unwrap_or_default();
                kind == "markdown"
                    && (link == "explicit"
                        || link == "reference"
                        || link == "autolink"
                        || link == "implicit-path")
            })
            .filter_map(|link| {
                let uri = pathlamp_term::hyperlink::candidate(&link.target, &directory, host)?;
                Some((link.id.clone(), uri))
            })
            .collect();
        $view.record_layout = Some(Box::new(
            move |block: &str, row: usize, width: usize, tab_width: usize| {
                let mut stack: Vec<_> = document.blocks.iter().collect();
                let table = loop {
                    let found = stack.pop()?;
                    if found.id == block {
                        break found;
                    }
                    stack.extend(found.children.iter());
                };
                if table.rows.is_empty() {
                    return None;
                }
                let layout = pathlamp_layout::layout_record(
                    &document,
                    block,
                    row,
                    width,
                    &LayoutOptions {
                        tab_width,
                        ..LayoutOptions::default()
                    },
                    glyphs,
                );
                Some(RecordRow { row, layout })
            },
        ));
    }};
}

/// One document laid out at a width: what it is, its layout, and where
/// the reader is in it. The client has two ([`ViewState`]): the
/// document area's, and the directory pane's (`docs/decisions.md`,
/// P29).
#[derive(Default)]
pub(crate) struct DocView {
    /// The document, as the function that lays it out; `None` while
    /// there is none.
    document: Option<Relayout>,
    /// The document's line count in its source text, known without
    /// laying it out: what the gutter is measured for.
    document_lines: usize,
    /// The record view of a table row of the document, as the function
    /// that lays it out; `None` while there is no document.
    record_layout: Option<RecordLayout>,
    /// Whether the record view is on: the table row under the cursor is
    /// shown as field and value lines, while the cursor is in a table.
    pub(crate) record: bool,
    /// How the document is laid out apart from its width: the wrap or
    /// scroll override of each table and code block (`view.wrap`),
    /// kept while the same revision of the document is shown.
    pub(crate) options: LayoutOptions,
    /// The columns between tab stops that the document asks for itself
    /// (its `tab_width`, from the file's `.editorconfig`); `None` when
    /// it has none, and `options.tab_width` decides, which is the
    /// option `tabs.width`.
    own_tab_width: Option<usize>,
    /// The columns the layout is made for, the gutter included; 0
    /// without a client.
    width: usize,
    /// Whether the document is source code or plain text, a document of
    /// line blocks: those have line numbers. (`doc.open` makes every file
    /// that is not markdown `text` until `pathlamp-source` exists.)
    pub(crate) source: bool,
    /// Whether the document is the generated help (kind `help`).
    help: bool,
    /// Whether line numbers are on (`view.line_numbers`).
    pub(crate) numbered: bool,
    /// The columns of the line-number gutter the layout was made
    /// without: 0 unless the document is source and numbered.
    pub(crate) gutter: usize,
    /// The document as the session told it, `id` and `revision`;
    /// `None` for one a client opened itself, or none.
    identity: Option<(String, u64)>,
    /// The document's layout at the view's width.
    pub(crate) layout: Layout,
    /// The document's line count in its source text, as
    /// `pathlamp-text` counts it.
    pub(crate) source_lines: usize,
    /// The first layout line on screen, counted from 0. The motions of
    /// [`crate::window_tests::oracle::motion`] move it.
    pub(crate) top: usize,
    /// How many columns the over-wide lines are scrolled to the left;
    /// `view.hscroll` moves it, and it stays at most
    /// [`DocView::max_hscroll`].
    pub(crate) hscroll: usize,
    /// How far the widest line of the layout reaches past the width it
    /// was laid out at: the last offset `view.hscroll` can reach.
    pub(crate) max_hscroll: usize,
    /// The current line, as a layout line counted from 0. The cursor
    /// commands and the motions move it.
    pub(crate) cursor: usize,
    /// The column cursor, while it is on: the source offset it was last
    /// placed at ([`crate::window_tests::oracle::column`]).
    pub(crate) column: Option<usize>,
    /// The character the cursor mode was on when the place shown was left,
    /// until the view moves: the mode begins there. Added after the freeze
    /// ([`DocView::show_rows`]).
    pub(crate) left: Option<usize>,
    /// The path the document was opened with, for the status line.
    pub(crate) path: Option<String>,
    /// The candidate URI of each of the document's links that has one,
    /// by the link's id as `Run.link` carries it: what the link's cells
    /// may be a hyperlink to (`pathlamp_term::hyperlink::candidate`).
    /// Made once, when the document is shown.
    pub(crate) uris: HashMap<String, String>,
    /// The id of the focused link, as `Run.link` carries it; cleared
    /// when the document is laid out again.
    pub(crate) focus: Option<String>,
    /// The link hints shown, if any; they end when the document is laid
    /// out again.
    pub(crate) hints: Option<Hints>,
    /// The source text of the document, for the selection.
    pub(crate) text: Option<crate::window_tests::oracle::selection::Source>,
    /// The selection, if any ([`crate::window_tests::oracle::selection`]); it ends when the
    /// view shows another document or revision.
    pub(crate) selection: Option<crate::window_tests::oracle::selection::Selection>,
}

impl DocView {
    /// Opens the document `doc.parse` returned (its whole result,
    /// `{ document }`), to be laid out with `glyphs`, from the top. It
    /// is laid out at the next [`DocView::lay_out`].
    ///
    /// # Errors
    ///
    /// `1000 view.bad_document` when `parsed` holds no document.
    pub(crate) fn open(&mut self, parsed: Value, glyphs: Glyphs) -> Result<(), Error> {
        let mut parsed = parsed;
        let document = serde_json::from_value(parsed["document"].take()).map_err(|error| {
            Error::internal(
                "view.bad_document",
                format!("not a document from doc.parse: {error}"),
            )
        })?;
        show_document!(self, document, glyphs);
        self.identity = None;
        self.options.block_modes.clear();
        self.column = None;
        self.restart();
        Ok(())
    }

    /// The record view of the table row the cursor is on; `None` when
    /// the cursor's line is not in a table.
    fn record_row(&self) -> Option<RecordRow> {
        let line = self.layout.lines.get(self.cursor)?;
        (self.record_layout.as_ref()?)(&line.block, line.row?, self.width, self.tab_width())
    }

    /// The layout of the record view, when it is on and the cursor is in
    /// a table: what is drawn in place of the document.
    pub(crate) fn record_view(&self) -> Option<Layout> {
        self.record
            .then(|| self.record_row())
            .flatten()
            .map(|record| record.layout)
    }

    /// Turns the record view on or off, or flips it without `enabled`;
    /// returns whether it is on and the table row (the header being 0)
    /// the cursor is in, `None` when it is not in a table.
    ///
    /// # Errors
    ///
    /// `1002 view.no_table` when asked to turn it on with the cursor
    /// outside a table.
    pub(crate) fn set_record(&mut self, enabled: Option<bool>) -> Result<Option<usize>, Error> {
        let on = enabled.unwrap_or(!self.record);
        let row = self.record_row().map(|record| record.row);
        if on && row.is_none() {
            return Err(Error::nothing_to_do(
                "view.no_table",
                "the cursor is not on a table row: there is no record to show",
            ));
        }
        self.record = on;
        Ok(row)
    }

    /// The table or code block the cursor is in: its id, whether it is a
    /// table and whether it is laid out wrapped (a table that does not
    /// scroll, a code block that is not scrolled); `None` outside both.
    pub(crate) fn wrap_target(&self) -> Option<(String, bool, bool)> {
        let line = self.layout.lines.get(self.cursor)?;
        let id = &line.block;
        if let Some(table) = self.layout.tables.iter().find(|t| &t.block == id) {
            return Some((id.clone(), true, table.stage != TableStage::Scroll));
        }
        let code = line
            .runs
            .iter()
            .any(|r| matches!(r.class.as_str(), "code.block" | "code.frame" | "code.lang"));
        code.then(|| {
            let scrolled = self.options.block_modes.get(id) == Some(&BlockMode::Scroll);
            (id.clone(), false, !scrolled)
        })
    }

    /// Shows the document from the top, with the record view off; it is
    /// laid out at the next [`DocView::lay_out`]. [`show_document!`]
    /// has set the document.
    fn restart(&mut self) {
        self.record = false;
        self.top = 0;
        self.hscroll = 0;
        self.cursor = 0;
    }

    /// The id of the session's document shown, if any.
    pub(crate) fn id(&self) -> Option<&str> {
        self.identity.as_ref().map(|(id, _)| id.as_str())
    }

    /// The revision of the session's document shown, if any.
    pub(crate) fn revision(&self) -> Option<u64> {
        self.identity.as_ref().map(|(_, revision)| *revision)
    }

    /// Shows no document.
    fn clear(&mut self) {
        self.document = None;
        self.document_lines = 0;
        self.record_layout = None;
        self.record = false;
        self.source = false;
        self.help = false;
        self.own_tab_width = None;
        self.options.block_modes.clear();
        self.identity = None;
        self.text = None;
        self.selection = None;
        self.column = None;
        self.path = None;
        self.uris.clear();
        self.top = 0;
        self.hscroll = 0;
        self.cursor = 0;
    }

    /// The columns between tab stops the document is laid out with: its
    /// own when it has one, else the option's.
    fn tab_width(&self) -> usize {
        self.own_tab_width.unwrap_or(self.options.tab_width)
    }

    /// Lays the document out at `width` columns; empty without a width
    /// (no client) or a document. The focused link and the hints end.
    pub(crate) fn lay_out(&mut self, width: Option<u16>) {
        self.focus = None;
        self.hints = None;
        self.width = usize::from(width.unwrap_or(0));
        let options = LayoutOptions {
            tab_width: self.tab_width(),
            ..self.options.clone()
        };
        self.gutter = 0;
        (self.layout, self.source_lines) = match (&self.document, width) {
            (Some(document), Some(width)) => {
                let mut text = usize::from(width);
                if self.numbered && self.source {
                    self.gutter = crate::window_tests::oracle::gutter::width(self.document_lines);
                    text = text.saturating_sub(self.gutter).max(1);
                }
                (document(text, &options), self.document_lines)
            }
            _ => (Layout::default(), 0),
        };
        let widest = self.layout.lines.iter().map(line_width).max().unwrap_or(0);
        self.max_hscroll = widest.saturating_sub(self.width.saturating_sub(self.gutter));
    }

    /// The columns at the start of `line` that stay in place when the
    /// view scrolls sideways: the first column of a table laid out in
    /// the scroll stage, or the frame and gutter of a numbered code
    /// block; 0 for every other line.
    pub(crate) fn frozen_width(&self, line: &Line) -> usize {
        let table = self
            .layout
            .tables
            .iter()
            .filter(|table| table.block == line.block)
            .find_map(|table| table.frozen)
            .map(|frozen| frozen.first_column_width);
        let code = || {
            self.layout
                .code_blocks
                .iter()
                .find(|code| code.block == line.block)
                .map(|code| code.frozen_width)
        };
        table.or_else(code).unwrap_or(0)
    }

    /// The last top line that fills `rows` rows.
    pub(crate) fn last_top(&self, rows: usize) -> usize {
        self.layout.lines.len().saturating_sub(rows)
    }

    /// Scrolls just far enough for the cursor to be `margin` lines from
    /// the edges of `rows` rows, but not past the last full screen; a top
    /// already past it (a heading near the end) is left where it is.
    pub(crate) fn reveal_cursor(&mut self, rows: usize, margin: usize) {
        let highest = self.cursor.saturating_sub(margin);
        let lowest = (self.cursor + margin + 1)
            .saturating_sub(rows)
            .min(self.last_top(rows));
        self.top = self.top.min(highest).max(lowest);
    }

    /// Brings the top and the cursor back inside the document and `rows`
    /// rows, after the layout or the screen changed: the view never shows
    /// past the end of the document.
    pub(crate) fn settle(&mut self, rows: usize) {
        let lines = self.layout.lines.len();
        self.hscroll = self.hscroll.min(self.max_hscroll);
        self.top = self.top.min(self.last_top(rows));
        let last = self
            .top
            .saturating_add(rows.max(1) - 1)
            .min(lines.saturating_sub(1));
        self.cursor = self.cursor.clamp(self.top, last.max(self.top));
    }

    /// Puts the top and the cursor on the first layout line that starts
    /// at or after source line `line` (from 1), the top on `top_line`'s
    /// when given, and settles in `rows` rows.
    pub(crate) fn show_line(&mut self, line: usize, top_line: Option<usize>, rows: usize) {
        let first_from = |line: usize| {
            self.layout
                .lines
                .iter()
                .position(|l| l.source.start.line >= line)
                .unwrap_or(0)
        };
        let index = first_from(line);
        self.top = top_line.map_or(index, first_from);
        self.cursor = index;
        self.settle(rows);
    }

    /// [`Self::show_line`] with the cursor on the layout line that holds
    /// source `offset` of line `line`, not the first that starts at or
    /// after the line, when there is an offset. Added after the freeze,
    /// as the window view has it: the oracle is the reference for
    /// windowing, not for where a jump lands on a wrapped line.
    pub(crate) fn show_place(
        &mut self,
        line: usize,
        offset: Option<usize>,
        top_line: Option<usize>,
        rows: usize,
    ) {
        let Some(offset) = offset else {
            return self.show_line(line, top_line, rows);
        };
        let held = self
            .layout
            .lines
            .iter()
            .rposition(|l| l.source.start.offset <= offset && l.source.start.line <= line)
            .filter(|&index| self.layout.lines[index].source.end.line >= line);
        let Some(index) = held else {
            return self.show_line(line, top_line, rows);
        };
        let first_from = |line: usize| {
            self.layout
                .lines
                .iter()
                .position(|l| l.source.start.line >= line)
                .unwrap_or(0)
        };
        self.top = top_line.map_or(index, first_from);
        self.cursor = index;
        self.settle(rows);
    }

    /// Shows a place that was left again, with the cursor on `offset` of
    /// source line `line`: the top is `top_row` rows below the first of
    /// `top_line`, and the cursor `cursor_row` rows below that, or on the
    /// row that draws the character at `offset` when the place was left in
    /// the cursor mode, which has no such row. The rows of the whole layout
    /// are the same as when it was left: no step of the window tests that
    /// is compared with the oracle changes the width. Added after the
    /// freeze, as the window view has it: the oracle is the reference for
    /// windowing, not for what a history place holds.
    pub(crate) fn show_rows(
        &mut self,
        (line, offset): (usize, usize),
        (top_line, top_row, cursor_row): Rows,
        rows: usize,
    ) {
        self.show_place(line, Some(offset), Some(top_line), rows);
        self.top = self.first_from(top_line) + top_row;
        if let Some(row) = cursor_row {
            self.cursor = self.top + row;
        } else {
            if let Some(cell) = self.layout.map.to_cell(offset) {
                self.cursor = cell.line;
            }
            self.left = Some(offset);
        }
    }

    /// The first layout line that starts at or after source line `line`.
    fn first_from(&self, line: usize) -> usize {
        let mut lines = self.layout.lines.iter();
        let found = lines.position(|l| l.source.start.line >= line);
        found.unwrap_or(0)
    }

    /// Where the reader is, as `nav.update` takes it; `None` without a
    /// document. With the column cursor on, the character it stands on
    /// is part of it.
    pub(crate) fn position(&self) -> Option<Position> {
        let place = self.column_place();
        let drawn = place.as_ref().is_some_and(|place| place.drawn);
        let top_line = self.top_source_line();
        Some(Position {
            line: self.cursor_source_line()?,
            offset: place.map(|place| place.offset),
            top_line,
            top_row: self.top - self.first_from(top_line),
            cursor_row: self.cursor.checked_sub(self.top).filter(|_| !drawn),
            hscroll: self.hscroll,
        })
    }

    /// The source line the top layout line starts on, 1 without one.
    pub(crate) fn top_source_line(&self) -> usize {
        self.layout
            .lines
            .get(self.top)
            .map_or(1, |line| line.source.start.line)
    }

    /// The source line, from 1, that the cursor's layout line starts on;
    /// `None` while there is no document.
    pub(crate) fn cursor_source_line(&self) -> Option<usize> {
        self.layout
            .lines
            .get(self.cursor)
            .map(|line| line.source.start.line)
    }

    /// The cursor's position in the document in percent: what
    /// `view.goto target=percent` would go back to; see
    /// [`crate::window_tests::oracle::motion::percent_of_line`]. 0 with no document.
    pub(crate) fn percent(&self) -> u8 {
        self.cursor_source_line()
            .map_or(0, |line| percent_of_line(line, self.source_lines))
    }
}

/// What a client reports of its view with `nav.update`: the cursor's
/// source line, the top line's and the horizontal scroll, and with the
/// column cursor on the source offset of its character, which is then
/// the session's cursor (`sym.definition` reads the name there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub(crate) line: usize,
    /// The column cursor's source offset; `None` while it is off.
    pub(crate) offset: Option<usize>,
    pub(crate) top_line: usize,
    /// The rows of the top line above the screen, and the cursor's row on
    /// it, left out on a character of the cursor mode. Added after the
    /// freeze ([`DocView::show_rows`]).
    pub(crate) top_row: usize,
    pub(crate) cursor_row: Option<usize>,
    pub(crate) hscroll: usize,
}

/// The top line, the rows of it above the screen and the cursor's row, as
/// a location holds them.
type Rows = (usize, usize, Option<usize>);

impl Position {
    /// The parameters of `nav.update`: the offset alone says where
    /// the cursor is when there is one, since its line need not be the
    /// one the cursor's layout line starts on.
    pub(crate) fn params(self) -> Value {
        let mut params = self.view_params();
        match self.offset {
            Some(offset) => params["offset"] = json!(offset),
            None => params["line"] = json!(self.line),
        }
        params
    }

    /// The parameters of `nav.update` for a move by rows within the same
    /// lines, which leaves the session's column alone.
    pub(crate) fn view_params(self) -> Value {
        let mut params = json!({
            "top_line": self.top_line, "top_row": self.top_row, "hscroll": self.hscroll,
        });
        if let Some(row) = self.cursor_row {
            params["cursor_row"] = json!(row);
        }
        params
    }

    /// Whether the session's place in its line, told here, holds at `now`:
    /// until the cursor leaves the line. Added after the freeze.
    pub(crate) fn same_place(self, now: Position) -> bool {
        self.same_lines(now) || (now.offset.is_none() && self.line == now.line)
    }

    /// Whether `other` differs in the rows at most.
    pub(crate) fn same_lines(self, other: Position) -> bool {
        let lines = |p: Position| (p.line, p.offset, p.top_line, p.hscroll);
        lines(self) == lines(other)
    }
}

/// The display width of a layout line in columns.
pub(crate) fn line_width(line: &Line) -> usize {
    line.runs.iter().map(run_width).sum()
}

/// The display width of a run in columns.
pub(crate) fn run_width(run: &Run) -> usize {
    ratatui::text::Span::raw(run.text.as_str()).width()
}

/// The rows of the screen that are not the document's: the breadcrumbs
/// bar on top and the status line at the bottom.
const CHROME_ROWS: usize = 2;

/// The view of the client attached to the session.
pub struct ViewState {
    /// The attached client's size; `None` while no client is attached.
    size: Option<Size>,
    /// The document area's view, laid out at [`ViewState::document_width`].
    area: DocView,
    /// The directory pane's view, laid out at [`ViewState::dir_width`].
    dir: DocView,
    /// How many lines the cursor keeps from the top and the bottom of
    /// the document rows, while the viewport can still scroll.
    margin: usize,
    pub(crate) glyphs: Glyphs,
    /// The open side panes and which has focus.
    pub(crate) panes: Panes,
    /// The outline of the area's document, for the `toc` pane.
    pub(crate) toc: Toc,
    /// The entries of `nav.history`, for the `history` pane.
    pub(crate) history: History,
    /// What the breadcrumbs bar shows ([`crate::window_tests::oracle::breadcrumbs`]).
    pub(crate) crumbs: Crumbs,
    /// The keys typed and not yet resolved, as the keymap shows them.
    pub(crate) pending: String,
    /// Whether the `hints` context is on the session's key stack.
    pub(crate) hints_applied: bool,
    /// Whether the `ask` context is on the session's key stack.
    pub(crate) ask_applied: bool,
    /// Whether the `select` context is on the session's key stack.
    pub(crate) select_applied: bool,
    /// Whether the `cursor` context is on the session's key stack: the
    /// cursor mode was in effect when the contexts were last synced.
    pub(crate) cursor_applied: bool,
    /// The search matches among the visible lines, as source ranges
    /// ([`crate::window_tests::oracle::search_marks`]).
    pub(crate) marks: Vec<std::ops::Range<usize>>,
    /// What the history was when the location last moved.
    pub(crate) search: crate::window_tests::oracle::search_mode::Moves,
    /// The open prompt, as the status row draws it.
    pub(crate) prompt: Option<crate::window_tests::oracle::prompt::PromptLine>,
    /// The keys hint labels are made of.
    pub(crate) hint_alphabet: Vec<char>,
    /// The message the status line shows: sanitised when it is set,
    /// and again when drawn.
    pub(crate) message: Option<String>,
    /// The question of `nav.external_open = ask`, while it waits for
    /// its answer ([`crate::window_tests::oracle::external`]).
    pub(crate) question: Option<crate::window_tests::oracle::external::Question>,
    /// What the mouse is doing, as the client last said; `None` until
    /// it has.
    pub(crate) mouse: Option<Reporting>,
    pub(crate) theme: Theme,
    /// The generation of the session's location the view last showed,
    /// `None` to show it again; see [`follow`]. It starts at the
    /// session's first, 0: a document a client opened itself is not
    /// replaced until the session moves.
    shown: Option<u64>,
    /// Whether the session's current document is a directory, as
    /// [`follow`] last saw it.
    dir_current: bool,
    /// The position the session was last told of, or
    /// found in the location it showed ([`DocView::position`]).
    pub(crate) reported: Option<Position>,
    /// Whether `view.resize` ran since the front end last looked; it
    /// asks for a full redraw.
    pub(crate) resized: bool,
    /// The help this client asked for last ([`crate::window_tests::oracle::help`]).
    pub(crate) help_asked: Option<crate::window_tests::oracle::help::Asked>,
    /// The token spans of the documents shown lately, for colouring
    /// their code ([`crate::window_tests::oracle::tokens`]).
    pub(crate) tokens: crate::window_tests::oracle::tokens::Tokens,
    /// Whether a `sym.index` job runs ([`crate::window_tests::oracle::indexing`]).
    pub(crate) indexing: crate::window_tests::oracle::indexing::Indexing,
    /// The implicit links asked for ([`crate::window_tests::oracle::implicit`]).
    pub(crate) implicit: crate::window_tests::oracle::implicit::Implicit,
}

/// How many lines a cursor keeps from the edges of the viewport unless
/// a client says otherwise.
pub const DEFAULT_MARGIN: usize = 2;

impl Default for ViewState {
    /// Detached, with no document, in the built-in `dark` theme.
    fn default() -> Self {
        ViewState {
            size: None,
            area: DocView::default(),
            dir: DocView::default(),
            margin: DEFAULT_MARGIN,
            glyphs: Glyphs::default(),
            panes: Panes::default(),
            toc: Toc::default(),
            history: History::default(),
            crumbs: Crumbs::default(),
            pending: String::new(),
            hints_applied: false,
            ask_applied: false,
            select_applied: false,
            cursor_applied: false,
            marks: Vec::new(),
            search: crate::window_tests::oracle::search_mode::Moves::default(),
            prompt: None,
            hint_alphabet: DEFAULT_ALPHABET.chars().collect(),
            message: None,
            question: None,
            mouse: None,
            theme: Theme::builtin("dark").expect("`dark` is a built-in theme"),
            shown: Some(0),
            dir_current: false,
            reported: None,
            resized: false,
            help_asked: None,
            tokens: crate::window_tests::oracle::tokens::Tokens::default(),
            indexing: crate::window_tests::oracle::indexing::Indexing::default(),
            implicit: crate::window_tests::oracle::implicit::Implicit::default(),
        }
    }
}

impl ViewState {
    /// The attached client's size, or `None` when there is no client.
    pub fn size(&self) -> Option<Size> {
        self.size
    }

    /// The view that shows the session's current document, which the
    /// motions, the cursor, links, hints and the view report act on:
    /// the directory pane's while it has focus and the current document
    /// is a directory, else the document area's (P29).
    pub(crate) fn active(&self) -> &DocView {
        if self.dir_shown() {
            &self.dir
        } else {
            &self.area
        }
    }

    /// The view that shows the session's current document, to move in;
    /// see [`ViewState::active`].
    pub(crate) fn active_mut(&mut self) -> &mut DocView {
        if self.dir_shown() {
            &mut self.dir
        } else {
            &mut self.area
        }
    }

    /// Whether the directory pane shows the session's current document:
    /// the view commands then act on its listing, not on the area's
    /// document.
    pub(crate) fn dir_shown(&self) -> bool {
        self.dir_current
            && self
                .panes
                .is_focused(crate::window_tests::oracle::dir_pane::NAME)
    }

    /// The document area's view, whatever is current.
    pub(crate) fn area(&self) -> &DocView {
        &self.area
    }

    /// The document area's view, to change, whatever is current.
    pub(crate) fn area_mut(&mut self) -> &mut DocView {
        &mut self.area
    }

    /// The directory pane's view: the current directory while the pane
    /// has focus, else the last one it showed.
    pub(crate) fn dir(&self) -> &DocView {
        &self.dir
    }

    /// Whether the document area shows the help document: its keys
    /// resolve in the `help` context while it has focus (P43), which
    /// `Panes::context` decides.
    pub(crate) fn help_focused(&self) -> bool {
        self.area.help
    }

    /// Whether the session's current document is a directory.
    pub(crate) fn dir_current(&self) -> bool {
        self.dir_current
    }

    /// The file the document area shows, as the path and the position
    /// in it; `None` when the area shows no document of the session's.
    pub(crate) fn area_file(&self) -> Option<(String, Position)> {
        self.area.id()?;
        Some((self.area.path.clone()?, self.area.position()?))
    }

    /// Empties the document area: the directory it showed moves to the
    /// directory pane at the next [`follow`].
    pub(crate) fn clear_area(&mut self) {
        self.area.clear();
        self.refollow();
    }

    /// Makes the next [`follow`] lay the session's current document out
    /// again in the active view, though the session has not moved.
    pub(crate) fn refollow(&mut self) {
        self.shown = None;
    }

    /// Attaches a client of `size`, or changes the size of the attached
    /// one. A view whose width changed is laid out again.
    pub fn attach(&mut self, size: Size) {
        let old = self.size.map(|_| (self.document_width(), self.dir_width()));
        self.size = Some(size);
        if old.map(|(area, _)| area) != Some(self.document_width()) {
            self.area.lay_out(Some(self.document_width()));
        }
        if old.map(|(_, dir)| dir) != Some(self.dir_width()) {
            let width = self.dir_width();
            self.dir.lay_out(width);
        }
        self.settle();
    }

    /// The columns the document is laid out in: the client's width less
    /// the open panes'; 0 while no client is attached.
    pub(crate) fn document_width(&self) -> u16 {
        self.size
            .map_or(0, |size| self.panes.document_width(size.width))
    }

    /// The columns the directory pane's view is laid out in: the pane's
    /// width less its divider; `None` while the pane is closed or no
    /// client is attached.
    pub(crate) fn dir_width(&self) -> Option<u16> {
        let size = self.size?;
        self.panes
            .placed(size.width)
            .into_iter()
            .find(|(name, _, _)| *name == "dir")
            .map(|(_, width, _)| width.saturating_sub(1))
    }

    /// Lays the documents out again after a pane opened, closed or
    /// changed its width.
    pub(crate) fn panes_changed(&mut self) {
        if self.size.is_some() {
            self.relayout();
            self.settle();
        }
    }

    /// Whether a resize was asked for by `view.resize` since the last
    /// call; clears the flag.
    pub(crate) fn take_resized(&mut self) -> bool {
        std::mem::take(&mut self.resized)
    }

    /// Sets how many lines the cursor keeps from the top and the bottom
    /// of the viewport (the client option `margin`, default
    /// [`DEFAULT_MARGIN`]). A margin too big for the screen is kept
    /// below half of its document rows.
    pub fn set_margin(&mut self, margin: usize) {
        self.margin = margin;
    }

    /// Sets the path the status line shows, or none. [`follow`] sets
    /// the path it opened; a client that opens a document itself, with
    /// [`ViewState::open`], says what to show.
    pub fn set_path(&mut self, path: Option<String>) {
        self.area.path = path;
    }

    /// Sets the message the status line shows, or clears it. One
    /// message at a time. The text is sanitised here, so that the view
    /// never holds a control character it was handed, and again when
    /// drawn.
    pub fn set_message(&mut self, message: Option<String>) {
        self.message = message
            .as_deref()
            .map(crate::window_tests::oracle::status::clean);
    }

    /// Sets what the mouse is doing, which the status line shows.
    pub(crate) fn set_mouse(&mut self, mouse: Reporting) {
        self.mouse = Some(mouse);
    }

    /// The keys pending, as shown in the status line. The loop sets it
    /// after every key and command.
    /// Puts the active view back where `position` was, and has the
    /// session told of it.
    pub(crate) fn restore(&mut self, position: Position) {
        if let Ok(rows) = self.active_rows() {
            let shown = self.active_mut();
            shown.hscroll = position.hscroll;
            shown.show_line(position.line, Some(position.top_line), rows);
        }
        self.reported = None;
    }

    pub(crate) fn set_pending(&mut self, pending: String) {
        self.pending = pending;
    }

    /// The rows the document has on the attached client's screen: all
    /// but the breadcrumbs bar and the status line.
    pub(crate) fn doc_rows(&self) -> Result<usize, Error> {
        let height = usize::from(self.client_size()?.height);
        Ok(height.saturating_sub(CHROME_ROWS))
    }

    /// The rows the active view has: the document rows, less the
    /// directory pane's title while that pane shows the current
    /// document.
    pub(crate) fn active_rows(&self) -> Result<usize, Error> {
        let rows = self.doc_rows()?;
        Ok(if self.dir_shown() {
            rows.saturating_sub(1)
        } else {
            rows
        })
    }

    /// The margin in effect on `rows` rows of document.
    pub(crate) fn effective_margin(&self, rows: usize) -> usize {
        self.margin.min(rows.saturating_sub(1) / 2)
    }

    /// Scrolls the active view just far enough for the cursor to be
    /// `margin` lines from the edges of its `rows` rows; see
    /// [`DocView::reveal_cursor`].
    pub(crate) fn reveal_cursor(&mut self, rows: usize) {
        let margin = self.effective_margin(rows);
        self.active_mut().reveal_cursor(rows, margin);
    }

    /// Brings both views back inside their documents and rows: the
    /// area's in the document rows, the directory pane's in the rows
    /// below the pane's title.
    fn settle(&mut self) {
        let Some(size) = self.size else { return };
        let rows = usize::from(size.height).saturating_sub(CHROME_ROWS);
        self.area.settle(rows);
        self.dir.settle(rows.saturating_sub(1));
    }

    /// Opens the document `doc.parse` returned (its whole result,
    /// `{ document }`) in the document area, to be laid out with
    /// `glyphs`, and shows it from the top.
    ///
    /// This is the layout step of [`follow`], which opens what the
    /// session's `doc.open` made current.
    ///
    /// # Errors
    ///
    /// `1000 view.bad_document` when `parsed` holds no document.
    pub fn open(&mut self, parsed: Value, glyphs: Glyphs) -> Result<(), Error> {
        self.area.open(parsed, glyphs)?;
        self.glyphs = glyphs;
        self.relayout();
        self.settle();
        Ok(())
    }

    /// Shows every class in `theme`'s styles from the next frame on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Shows the built-in theme for a light or a dark terminal
    /// background from the next frame on.
    pub fn set_background(&mut self, background: Background) {
        let name = match background {
            Background::Dark => "dark",
            Background::Light => "light",
        };
        self.set_theme(Theme::builtin(name).expect("`dark` and `light` are built-in themes"));
    }

    /// Lays both views out at the attached client's widths.
    fn relayout(&mut self) {
        let width = self.size.map(|_| self.document_width());
        self.area.lay_out(width);
        let width = self.dir_width();
        self.dir.lay_out(width);
    }

    /// Lays the block `id` of the active view out in `mode` and puts the
    /// view back on the source lines it showed, with the horizontal
    /// scroll at 0.
    pub(crate) fn set_block_mode(&mut self, id: String, mode: BlockMode) -> Result<(), Error> {
        let rows = self.active_rows()?;
        let shown = self.active_mut();
        let position = shown.position();
        shown.options.block_modes.insert(id, mode);
        self.relayout();
        let shown = self.active_mut();
        shown.hscroll = 0;
        if let Some(position) = position {
            shown.show_line(position.line, Some(position.top_line), rows);
        }
        Ok(())
    }

    /// Lays both views out joining soft breaks or not
    /// (`view.join_lines`), when that changes, and puts the active view
    /// back on the source lines it showed.
    pub(crate) fn set_join_lines(&mut self, join: bool) {
        if self.area.options.join_lines == join {
            return;
        }
        self.area.options.join_lines = join;
        self.dir.options.join_lines = join;
        self.relayout_in_place();
    }

    /// Lays both views out with tab stops every `width` columns
    /// (`tabs.width`), when that changes, and puts the active view back
    /// on the source lines it showed. A document that has a tab width
    /// of its own keeps it.
    pub(crate) fn set_tab_width(&mut self, width: usize) {
        if self.area.options.tab_width == width {
            return;
        }
        self.area.options.tab_width = width;
        self.dir.options.tab_width = width;
        self.relayout_in_place();
    }

    /// Lays both views out with the line-number gutter on or off
    /// (`view.line_numbers`), when that changes, and puts the active
    /// view back on the source lines it showed.
    pub(crate) fn set_line_numbers(&mut self, numbered: bool) {
        if self.area.numbered == numbered {
            return;
        }
        self.area.numbered = numbered;
        self.dir.numbered = numbered;
        self.relayout_in_place();
    }

    /// Lays both views out with code blocks numbered or not
    /// (`view.code_line_numbers`), when that changes, and puts the
    /// active view back on the source lines it showed.
    pub(crate) fn set_code_line_numbers(&mut self, numbered: bool) {
        if self.area.options.code_line_numbers == numbered {
            return;
        }
        self.area.options.code_line_numbers = numbered;
        self.dir.options.code_line_numbers = numbered;
        self.relayout_in_place();
    }

    /// Lays both views out again and puts the active view back on the
    /// source lines it showed, scrolled sideways as far as it still can.
    fn relayout_in_place(&mut self) {
        let rows = self.active_rows().ok();
        let position = self.active().position();
        self.relayout();
        if let (Some(rows), Some(position)) = (rows, position) {
            let hscroll = self.active().hscroll;
            let shown = self.active_mut();
            shown.show_line(position.line, Some(position.top_line), rows);
            shown.hscroll = hscroll.min(shown.max_hscroll);
        }
    }

    /// The attached client's size, or error `1006` for a view command.
    pub(crate) fn client_size(&self) -> Result<Size, Error> {
        self.size.ok_or_else(|| {
            Error::no_client(
                "view.no_client",
                "no client is attached to this session: view commands need one",
            )
        })
    }
}

/// Brings the view up to date with the session's current location: if
/// its generation (`Session::generation`) differs from the one the view last
/// showed, the session's current document is laid out in the active view and its top and cursor are put at the location;
/// with no current document the view is empty. Otherwise the view is
/// untouched. The document itself belongs to the session (`doc.open`).
///
/// While the directory pane is open, focus follows the document (P29):
/// a directory made current while the area shows a file (`nav.back`
/// into a listing) focuses the pane, and a file made current while the
/// pane has focus (`dir.enter` on a file) returns focus to the
/// document.
///
/// The document is the session's (`Session::current_document`): it is
/// not read again, so a deleted file or standard input still shows.
/// The outline for the `toc` pane is not read here but after the
/// highlighting is started ([`crate::window_tests::oracle::toc::refresh`]).
///
/// # Panics
///
/// When `session` was built without [`register`].
pub fn follow(session: &mut Session) {
    let generation = session.generation();
    if view_state(session).shown == Some(generation) {
        return;
    }
    if view_state(session)
        .panes
        .is_open(crate::window_tests::oracle::history::NAME)
    {
        let list = session.dispatch("nav.history", json!({})).ok();
        view_state(session).history.load(list.as_ref());
    }
    let moved = crate::window_tests::oracle::search_mode::classify(session);
    let back = crate::window_tests::oracle::search_mode::back(session, moved);
    let document = session
        .current_document()
        .map(|document| (*document).clone());
    let location = session.current_location();
    let line = location.map_or(1, |l| l.pos.line);
    let offset = location.map(|l| l.pos.offset);
    let top_line = location.and_then(|l| l.view.as_ref()).map(|v| v.top_line);
    let left = location.and_then(|l| l.view.as_ref()).and_then(|v| {
        let top_row = v.top_row?;
        Some((v.top_line, top_row, v.cursor_row))
    });
    let hscroll = location
        .and_then(|l| l.view.as_ref())
        .map_or(0, |v| v.hscroll);
    let at = location.map_or((1, 1), |l| (l.pos.line, l.pos.col));
    let mut kept = None;
    let view = view_state(session);
    view.shown = Some(generation);
    view.dir_current = document
        .as_ref()
        .is_some_and(|d| serde_json::to_value(d.kind).is_ok_and(|kind| kind == "directory"));
    if let Some(document) = &document {
        crate::window_tests::oracle::dir_pane::follow_focus(view, &document.id);
    }
    match document {
        Some(document) => {
            let glyphs = view.glyphs;
            let identity = Some((document.id.clone(), document.revision));
            let path = Some(document.path.clone());
            let shown = view.active_mut();
            let another = shown.identity != identity;
            if another {
                shown.options.block_modes.clear();
            }
            if !another {
                kept = shown.keep_for_search(moved);
            }
            // A jump leaves the cursor mode, and its selection with it;
            // a search within the document does not.
            if another || (shown.column.is_some() && kept.is_none()) {
                shown.selection = None;
                shown.column = None;
            }
            show_document!(shown, document, glyphs);
            shown.restart();
            shown.left = None;
            shown.identity = identity;
            shown.path = path;
            if another {
                // A question is about a link of the document left.
                view.question = None;
            }
        }
        None => {
            view.active_mut().clear();
            view.question = None;
        }
    }
    view.relayout();
    if let Some(back) = back {
        let turned = view.active_mut().back_at(back);
        let on = view.active().column.is_some();
        // A mode turned on since tells its character. Turned off, it leaves
        // the session on the character the search began at, and only the
        // rows are told, as after a move (added after the freeze).
        let now = view.active().position().filter(|_| !(turned && on));
        view.reported = now.map(|now| Position {
            top_row: if turned { usize::MAX } else { now.top_row },
            ..now
        });
        return;
    }
    if let Ok(rows) = view.active_rows() {
        view.active_mut().hscroll = hscroll;
        match left.zip(offset).filter(|_| kept.is_none()) {
            Some((left, offset)) => view.active_mut().show_rows((line, offset), left, rows),
            None => view.active_mut().show_place(line, offset, top_line, rows),
        }
        if let Some(kept) = kept {
            view.active_mut().land(kept, at, top_line.is_some(), rows);
            // The location does not say the rows the search left: they are
            // told, as after a move.
            view.reported = view.active().position().map(|now| Position {
                top_row: usize::MAX,
                ..now
            });
            return;
        }
    }
    view.reported = view.active().position();
}

/// Lays the area's document out again from the session's current
/// one, which has more links woven in ([`crate::window_tests::oracle::implicit`]): the top
/// line, the cursor line, the horizontal scroll, the column cursor, the
/// selection and the focused link stay; the hints end.
///
/// # Panics
///
/// When `session` was built without [`register`].
pub(crate) fn reweave(session: &mut Session) {
    let Some(document) = session
        .current_document()
        .map(|document| (*document).clone())
    else {
        return;
    };
    let view = view_state(session);
    let glyphs = view.glyphs;
    let rows = view.active_rows().ok();
    let before = view.area.layout.lines.len();
    let (top, cursor, hscroll) = (view.area.top, view.area.cursor, view.area.hscroll);
    let position = view.area.position();
    let focus = view.area.focus.clone();
    show_document!(view.area, document, glyphs);
    view.relayout();
    let shown = &mut view.area;
    shown.focus = focus.filter(|id| {
        let mut runs = shown.layout.lines.iter().flat_map(|line| line.runs.iter());
        runs.any(|run| run.link.as_ref() == Some(id))
    });
    if shown.layout.lines.len() == before {
        shown.top = top;
        shown.cursor = cursor;
    } else if let (Some(rows), Some(position)) = (rows, position) {
        shown.show_line(position.line, Some(position.top_line), rows);
    }
    shown.hscroll = hscroll.min(shown.max_hscroll);
    view.reported = view.active().position();
}

/// Brings the view's layout options up to date with the session's
/// configuration: `view.join_lines`, `view.line_numbers`,
/// `view.code_line_numbers` and `tabs.width`, as they stand at start and
/// after `config.set`, `config.toggle` or `config.reload`.
///
/// # Panics
///
/// When `session` was built without [`register`].
pub(crate) fn follow_config(session: &mut Session) {
    let join = session
        .dispatch("config.get", json!({ "name": "view.join_lines" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    view_state(session).set_join_lines(join);
    let numbered = session
        .dispatch("config.get", json!({ "name": "view.line_numbers" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    view_state(session).set_line_numbers(numbered);
    let code = session
        .dispatch("config.get", json!({ "name": "view.code_line_numbers" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    view_state(session).set_code_line_numbers(code);
    let tab_width = session
        .dispatch("config.get", json!({ "name": "tabs.width" }))
        .ok()
        .and_then(|value| value.as_u64())
        .and_then(|width| usize::try_from(width).ok())
        .unwrap_or(LayoutOptions::default().tab_width);
    view_state(session).set_tab_width(tab_width);
}

fn view_state(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Renders the view at `size`: the breadcrumbs bar on the first row, the
/// layout lines from the top line on, one per row between it and the
/// status line, each run in its class's style
/// (the cursor line with the `cursor.line` overlay on top), and the
/// status line on the last row. Pure: the same state gives the same
/// buffer, whichever client draws it.
pub fn render(view: &ViewState, size: Size) -> Buffer {
    render_screen(view, size).buffer
}

/// The view at `size` as [`render`] renders it, with the cells of each
/// link's runs marked with the link's candidate URI: what a client
/// presents.
pub fn render_screen(view: &ViewState, size: Size) -> Screen {
    let mut screen = Screen::empty(Rect::new(0, 0, size.width, size.height));
    if size.height > 0 {
        crate::window_tests::oracle::breadcrumbs::draw(view, &mut screen.buffer, 0);
    }
    let body = render_body(
        view,
        Size {
            height: size.height.saturating_sub(1),
            ..size
        },
    );
    for (y, row) in (1..size.height).zip(0..body.buffer.area.height) {
        for x in 0..size.width {
            screen.buffer[(x, y)] = body.buffer[(x, row)].clone();
            screen.copy_link(x, y, &body, (x, row));
        }
    }
    screen
}

/// The screen below the breadcrumbs bar: the panes and the document on
/// all rows but the last, the status line on the last.
fn render_body(view: &ViewState, size: Size) -> Screen {
    let mut screen = Screen::empty(Rect::new(0, 0, size.width, size.height));
    let rows = size.height.saturating_sub(1);
    let overlay = view.theme.resolve("cursor.line");
    // The focused link is its `link` class, reversed.
    let focused = Style {
        reverse: true,
        ..Style::default()
    };
    let area = view.area();
    let record = area.record_view();
    let (layout, top, hscroll) = match &record {
        Some(record) => (record, 0, 0),
        None => (&area.layout, area.top, area.hscroll),
    };
    let lines = layout.lines.iter().enumerate().skip(top);
    let pane = size.width - view.panes.document_width(size.width);
    let gutter = if record.is_none() { area.gutter } else { 0 };
    let left = pane + u16::try_from(gutter).unwrap_or(0);
    let hint_style = cell_style(&Style {
        bold: true,
        reverse: true,
        ..Style::default()
    });
    let mut labelled: Vec<String> = Vec::new();
    crate::window_tests::oracle::pane::draw(view, &mut screen.buffer, rows);
    let mut paint = |target: &mut Screen, x0: u16, y: u16, index: usize, line: &Line| {
        let mut x = x0;
        for run in &line.runs {
            let mut style = view.theme.resolve_run(&run.class, run.link.is_some());
            if record.is_none() && run.link.is_some() && run.link == area.focus {
                style = overlaid(style, &focused);
            }
            if record.is_none() && index == area.cursor {
                style = overlaid(style, &overlay);
            }
            let style = cell_style(&style);
            let start = x;
            (x, _) = target
                .buffer
                .set_stringn(x, y, &run.text, usize::MAX, style);
            if let Some(uri) = run.link.as_ref().and_then(|id| area.uris.get(id)) {
                target.link(start, y, x - start, uri);
            }
            let hint = run
                .link
                .as_deref()
                .filter(|id| record.is_none() && !labelled.iter().any(|seen| seen == id))
                .and_then(|id| Some((id, area.hints.as_ref()?.remaining(id)?)));
            if let Some((id, label)) = hint {
                labelled.push(id.to_owned());
                target.buffer.set_string(start, y, label, hint_style);
            }
        }
    };
    let avail = usize::from(size.width - left);
    for (y, (index, line)) in (0..rows).zip(lines) {
        if gutter > 0 {
            let previous = index.checked_sub(1).and_then(|i| layout.lines.get(i));
            let place = (pane, y, gutter);
            crate::window_tests::oracle::gutter::draw(
                &mut screen.buffer,
                &view.theme,
                place,
                line,
                previous,
            );
        }
        let width = line_width(line);
        if hscroll == 0 || width <= avail {
            paint(&mut screen, left, y, index, line);
            continue;
        }
        let reach = u16::try_from(width).unwrap_or(u16::MAX);
        let mut row = Screen::empty(Rect::new(0, 0, reach, 1));
        paint(&mut row, 0, 0, index, line);
        let frozen = area.frozen_width(line).min(avail);
        copy_cells(&row, 0, &mut screen, left, y, frozen);
        copy_cells(
            &row,
            frozen + hscroll,
            &mut screen,
            left + u16::try_from(frozen).unwrap_or(0),
            y,
            avail - frozen,
        );
    }
    let buffer = &mut screen.buffer;
    crate::window_tests::oracle::tokens::paint(view, buffer, left, size.height.saturating_sub(1));
    crate::window_tests::oracle::search_marks::paint(
        view,
        buffer,
        left,
        size.height.saturating_sub(1),
    );
    crate::window_tests::oracle::selection::paint(
        view,
        buffer,
        left,
        size.height.saturating_sub(1),
    );
    crate::window_tests::oracle::column::paint(view, buffer, left, size.height.saturating_sub(1));
    if size.height > 0 {
        crate::window_tests::oracle::status::draw(view, buffer, size.height - 1);
        crate::window_tests::oracle::external::draw(view, buffer, size.height - 1);
        crate::window_tests::oracle::prompt::draw(view, buffer, size.height - 1);
    }
    screen
}

/// Copies `count` cells of `row`'s only row, from column `from`, to
/// row `y` of `target` from column `x`. A wide character cut by either
/// end of the window is blanked: half of one is never drawn. Each cell
/// keeps the link it had.
fn copy_cells(row: &Screen, from: usize, target: &mut Screen, x: u16, y: u16, count: usize) {
    for i in 0..count {
        let Some((column, cell)) = u16::try_from(from + i)
            .ok()
            .and_then(|column| Some((column, row.buffer.cell((column, 0))?)))
        else {
            return;
        };
        // The cell after a wide character is blank already (ratatui
        // resets it), so only the right edge can show half of one.
        let cut = cell.cell_width() > 1 && i + 1 >= count;
        let Some(at) = u16::try_from(i).ok().map(|i| x + i) else {
            return;
        };
        target.copy_link(at, y, row, (column, 0));
        let Some(to) = target.buffer.cell_mut((at, y)) else {
            return;
        };
        *to = if cut {
            let mut blank = Cell::default();
            blank.set_style(cell.style());
            blank
        } else {
            cell.clone()
        };
    }
}

/// The text of each row of `buffer`, trailing blanks trimmed. A wide
/// character is taken once, not with the cells it covers.
pub fn text_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            let mut line = String::new();
            let mut x = area.left();
            while x < area.right() {
                let cell = &buffer[(x, y)];
                line.push_str(cell.symbol());
                x = x.saturating_add(cell.cell_width().max(1));
            }
            line.trim_end_matches(' ').to_owned()
        })
        .collect()
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct RenderResult {
    /// The screen, one string per row from the top, trailing blanks
    /// trimmed.
    lines: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct InfoSize {
    /// Columns.
    cols: u16,
    /// Rows.
    rows: u16,
}

#[derive(Serialize, JsonSchema)]
struct InfoResult {
    /// The attached client's size in cells.
    size: InfoSize,
    /// The first line of the document's layout on screen, counted from 0.
    top: usize,
    /// How many columns the over-wide lines are scrolled to the left;
    /// see `view.hscroll`.
    hscroll: usize,
    /// The cursor line, the source line from 1 that the current layout
    /// line starts on; null while no document is open.
    cursor: Option<usize>,
    /// The cursor's position in percent of the document, as
    /// `view.goto target=percent` would go back to it: 0 on the first
    /// line, 100 on the last.
    percent: u8,
    /// The rows and columns the document is shown in: the screen less the
    /// breadcrumbs bar, the status line and the open panes.
    document: InfoSize,
    /// The open panes, left to right, as `pane.list` reports them.
    panes: Vec<PaneInfo>,
}

/// Inserts the detached [`ViewState`] and registers the view commands.
/// A client passes this to `Session::with_extensions`.
pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(ViewState::default())?;
    crate::window_tests::oracle::motion::register(registry)?;
    crate::window_tests::oracle::hscroll::register(registry)?;
    crate::window_tests::oracle::record::register(registry)?;
    crate::window_tests::oracle::wrap::register(registry)?;
    crate::window_tests::oracle::redraw::register(registry)?;
    crate::window_tests::oracle::cursor::register(registry)?;
    crate::window_tests::oracle::column::register(registry)?;
    crate::window_tests::oracle::selection::register(registry)?;
    crate::window_tests::oracle::yank::register(registry)?;
    crate::window_tests::oracle::link::register(registry)?;
    crate::window_tests::oracle::hints::register(registry)?;
    crate::window_tests::oracle::external::register(registry)?;
    crate::window_tests::oracle::resize::register(registry)?;
    crate::window_tests::oracle::pane::register(registry)?;
    crate::window_tests::oracle::toc::register(registry)?;
    crate::window_tests::oracle::prompt::register(registry)?;
    registry.register_with_state(
        CommandSpec::new(
            "view.render",
            Layer::View,
            Stability::Unstable,
            "Returns the attached client's screen as text: one line per row, \
             trailing blanks trimmed. Error 1006 (view.no_client) when no \
             client is attached.",
        ),
        |view: &mut ViewState, _: NoParams| {
            let size = view.client_size()?;
            Ok::<_, Error>(RenderResult {
                lines: text_lines(&render(view, size)),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "view.info",
            Layer::View,
            Stability::Unstable,
            "Returns the attached client's view: its size, the top line \
             (counted from 0), the horizontal scroll (`hscroll`, in columns), the cursor's source line (from 1; null \
             while no document is open), the cursor's position in percent \
             (what `view.goto target=percent` goes back to), the rows and \
             columns the document is shown in (`document`: less the breadcrumbs \
             bar, the status line and the open panes), and the open panes (`panes`, as \
             `pane.list` reports them). Error 1006 (view.no_client) when no client is \
             attached.",
        ),
        |view: &mut ViewState, _: NoParams| {
            let size = view.client_size()?;
            Ok::<_, Error>(InfoResult {
                size: InfoSize {
                    cols: size.width,
                    rows: size.height,
                },
                top: view.active().top,
                hscroll: view.active().hscroll,
                cursor: view.active().cursor_source_line(),
                percent: view.active().percent(),
                document: InfoSize {
                    cols: view.document_width(),
                    rows: u16::try_from(view.doc_rows()?).unwrap_or(u16::MAX),
                },
                panes: view.pane_infos(),
            })
        },
    )
}
