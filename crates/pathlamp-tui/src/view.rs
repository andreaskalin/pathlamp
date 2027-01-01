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
//! the view scrolls sideways (`view.hscroll`, [`crate::hscroll`]):
//! then the cells from the offset on are drawn after the line's frozen
//! cells, the first column of a table in the scroll stage or the frame
//! and gutter of a numbered code block, which stay where they are. A
//! first column that would leave the others almost no room moves with
//! them, so that its own end can be reached.
//!
//! The first row of the screen is the breadcrumbs bar
//! ([`crate::breadcrumbs`]) and the last the status line
//! ([`crate::status`]); the rows between, `height - 2` of them, show
//! the document. The view has
//! a cursor line ([`crate::cursor`]) in the layout, separate from the
//! top line, drawn with the `cursor.line` overlay of the theme: its
//! modifiers are merged on top of the style each run of the line has.
//! The column cursor ([`crate::column`]), while it is on, is drawn over
//! the cells of one character of that line.
//!
//! [`render`] is the one renderer: the terminal client and the virtual
//! client both draw its buffer, and `view.render` returns its text.
//! The clients take it as a [`Screen`] ([`render_screen`]): the buffer,
//! and for the cells of a link's runs the candidate URI of the link, so
//! that `pathlamp-term` can write them as a hyperlink.

use std::collections::HashMap;
use std::path::Path;

use pathlamp_core::command::{
    CommandSpec, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_core::{Edition, Session};
use pathlamp_layout::{BlockMode, Glyphs, Layout, LayoutOptions, Line, Run, TableStage, layout};
use pathlamp_platform::paths;
use pathlamp_term::Background;
use pathlamp_term::mouse::Reporting;
use pathlamp_term::pictures::{Picture, Placement};
use pathlamp_theme::{Style, Theme};
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

use crate::breadcrumbs::Crumbs;
use crate::far_hit::Columns;
use crate::held::{Anchor, Character, HeldPlace};
use crate::hints::{DEFAULT_ALPHABET, Hints};
use crate::history::History;
use crate::motion::percent_of_line;
use crate::pane::{PaneInfo, Panes};
use crate::place::{LeftOn, Rows, Screens};
use crate::record::{Landing, row_step};
use crate::rooms::Rooms;
use crate::screen::Screen;
use crate::style::{cell_style, overlaid};
use crate::toc::Toc;
use crate::written::{Left, Other};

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
pub(crate) struct RecordRow {
    /// The table row, the header being 0.
    pub(crate) row: usize,
    pub(crate) layout: Layout,
    /// The source of each field's value, in the order the record shows
    /// them; `None` for an empty value.
    pub(crate) values: Vec<Option<std::ops::Range<usize>>>,
}

/// What a record view is laid out for: the table's block id, the table
/// row (the header being 0), the width in columns and the columns
/// between tab stops.
pub(crate) type RecordKey = (String, usize, usize, usize);

/// Makes `$view` show `$document` (of `pathlamp-model`'s type, which the
/// crate table does not let this crate name: it is inferred from the
/// uses): how to lay it out, and how to lay out the record view of a
/// table row of it. The row is the one the layout drew on the line
/// (`Line::row`), not worked out from source lines: a markdown table's
/// divider shows the header's record, a delimited file has no divider
/// line and its records may span lines or be separated by blank ones.
/// `$document` is in an `Arc`, which the view keeps without a copy.
macro_rules! show_document {
    ($view:expr, $document:expr, $glyphs:expr) => {{
        let document: std::sync::Arc<_> = $document;
        let glyphs = $glyphs;
        let whole = std::sync::Arc::clone(&document);
        #[cfg(test)]
        let probe = $view.probe.clone();
        #[cfg(test)]
        let source_probe = $view.source_probe.clone();
        $view.document = Some(Box::new(move |width, options: &LayoutOptions| {
            let laid_out = layout(&whole, width, options, glyphs);
            #[cfg(test)]
            if let Some(probe) = &probe {
                probe(0..whole.blocks.len());
            }
            #[cfg(test)]
            if let Some(probe) = &source_probe {
                probe(0..whole.text.text().len());
            }
            laid_out
        }));
        let windowed = std::sync::Arc::clone(&document);
        #[cfg(test)]
        let probe = $view.probe.clone();
        #[cfg(test)]
        let source_probe = $view.source_probe.clone();
        $view.window_layout = Some(Box::new(
            move |pieces: &pathlamp_layout::Pieces,
                  width,
                  options: &LayoutOptions,
                  range: std::ops::Range<usize>,
                  previous: Option<(Layout, std::ops::Range<usize>)>| {
                #[cfg(test)]
                if let Some(probe) = &source_probe {
                    let kept = previous.as_ref().map_or(0..0, |(_, kept)| kept.clone());
                    let ends = |run: std::ops::Range<usize>| {
                        let first = pieces.piece(&windowed, run.start)?;
                        let last = pieces.piece(&windowed, run.end - 1)?;
                        Some(first.bytes.start..last.bytes.end)
                    };
                    crate::window::fresh(range.clone(), kept)
                        .filter_map(ends)
                        .for_each(|bytes| probe(bytes));
                }
                #[cfg(test)]
                if let Some(probe) = &probe {
                    let kept = previous.as_ref().map_or(0..0, |(_, kept)| kept.clone());
                    for run in crate::window::fresh(range.clone(), kept) {
                        probe(run);
                    }
                }
                pathlamp_layout::layout_pieces(
                    &windowed, pieces, width, options, glyphs, range, previous,
                )
            },
        ));
        let cut = std::sync::Arc::clone(&document);
        $view.cutter = Some(Box::new(
            move |had: Option<&pathlamp_layout::Pieces>, width, options: &LayoutOptions| {
                let fits = had.is_some_and(|had| had.are_for(width, options, glyphs));
                (!fits).then(|| pathlamp_layout::pieces_with_tables(&cut, width, options, glyphs))
            },
        ));
        let measured = std::sync::Arc::clone(&document);
        #[cfg(test)]
        let probe = $view.measure_probe.clone();
        $view.measurer = Some(Box::new(
            move |pieces: &pathlamp_layout::Pieces,
                  width,
                  options: &LayoutOptions,
                  range: std::ops::Range<usize>| {
                #[cfg(test)]
                if let Some(probe) = &probe {
                    probe(range.clone());
                }
                pathlamp_layout::heights_pieces(&measured, pieces, width, options, glyphs, range)
            },
        ));
        $view.cut = None;
        $view.pieces = pathlamp_layout::Pieces::default();
        $view.aside.get_mut().clear();
        $view.blocks = 0;
        $view.document_lines = document.text.line_count();
        let kind = serde_json::to_value(document.kind).unwrap_or_default();
        $view.own_tab_width = document.tab_width.map(usize::from);
        $view.reach = None;
        $view.source = kind == "source" || kind == "text" || kind == "blame";
        $view.diff = kind == "diff";
        $view.delimited = kind == "table";
        $view.has_lines = $view.written || !(kind == "table" || kind == "markdown");
        $view.help = kind == "help";
        $view.results = kind == "results";
        $view.list = $view.results || kind == "directory";
        // A reweave shows the same text: finding its line starts again
        // took 1.6 ms of the turn in a release build.
        $view.text = Some(crate::selection::Source::renewed(
            $view.text.take(),
            document.text.text(),
        ));
        $view.shown = Some(std::sync::Arc::clone(&document));
        $view.entries.clear();
        if kind == "directory" {
            let mut stack: Vec<_> = document.blocks.iter().collect();
            while let Some(block) = stack.pop() {
                if let Some(entry) = &block.entry {
                    let folder =
                        serde_json::to_value(entry.role).is_ok_and(|role| role == "directory");
                    $view.entries.insert(
                        block.id.clone(),
                        crate::dir_pane::Item {
                            depth: entry.depth,
                            folder: folder.then_some(entry.expanded),
                            error: entry.error.clone(),
                            path: block
                                .spans
                                .iter()
                                .find_map(|span| span.link.as_ref())
                                .map(|link| std::path::PathBuf::from(&link.target)),
                        },
                    );
                }
                stack.extend(block.children.iter());
            }
        }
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
                let columns = table.rows.first().map_or(0, Vec::len);
                let cells = table.rows.get(row).map_or(&[][..], Vec::as_slice);
                let values = (0..columns)
                    .map(|c| {
                        let spans = cells.get(c)?;
                        Some(spans.first()?.source.start.offset..spans.last()?.source.end.offset)
                    })
                    .collect();
                Some(RecordRow {
                    row,
                    layout,
                    values,
                })
            },
        ));
        $view.record_cache.get_mut().take();
        $view.record_line = None;
    }};
}

/// What the tests are told of each run of consecutive top-level blocks
/// the layout function lays out (indices into the document's blocks):
/// a block in a run was laid out, not reused. Set on a [`DocView`]
/// before a document is shown, it is called by every layout of every
/// document the view shows after.
#[cfg(test)]
pub(crate) type Probe = std::sync::Arc<dyn Fn(std::ops::Range<usize>) + Send + Sync>;

/// One document laid out at a width: what it is, its layout, and where
/// the reader is in it. The client has two ([`ViewState`]): the
/// document area's, and the directory pane's (`docs/decisions.md`,
/// P29).
#[derive(Default)]
pub(crate) struct DocView {
    /// The document, as the function that lays it out; `None` while
    /// there is none.
    pub(crate) document: Option<Relayout>,
    /// The document's line count in its source text, known without
    /// laying it out: what the gutter is measured for.
    document_lines: usize,
    /// The record view of a table row of the document, as the function
    /// that lays it out; `None` while there is no document.
    record_layout: Option<RecordLayout>,
    /// The record view last laid out, and what for: the motions and the
    /// painting of the column cursor ask for it often. Emptied when
    /// another document is shown.
    record_cache: std::cell::RefCell<Option<(RecordKey, std::sync::Arc<RecordRow>)>>,
    /// The line of the record view the column cursor was last moved to,
    /// and the record it is a line of ([`crate::record`]); `None` before
    /// a motion in a record. A line of another record is not this one's.
    pub(crate) record_line: Option<(RecordKey, usize)>,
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
    /// Whether the reader asked for the document to be shown formatted
    /// (`view.format`); `options.format` holds the plan while it is.
    /// Kept over a reload; a document shown again starts as
    /// [`crate::format::start`] says.
    pub(crate) format_asked: bool,
    /// Why a document that was asked for formatted is not: the message
    /// line's words, for an invalid text.
    pub(crate) format_invalid: Option<String>,
    /// Why, as `view.format` says it (`invalid`, `too_long`): the words
    /// of `reason` while the rows are not shown; `pending` is the job's.
    pub(crate) format_reason: Option<&'static str>,
    /// The job making the plan of a large document, while it runs; the
    /// view shows the file as written until it is done
    /// ([`crate::format::refresh`]).
    pub(crate) format_pending: Option<String>,
    /// Whether that job was started by a reload of a document shown
    /// formatted, not by the reader or at the open: its end is then no
    /// change the reader asked for, and keeps the place and the sideways
    /// scroll ([`ViewState::resume_document_format`]).
    pub(crate) format_renewed: bool,
    /// The job that still parses the document shown, which is the text of
    /// a large file ([`crate::reading::refresh`]).
    pub(crate) reading: Option<pathlamp_core::Reading>,
    /// The job that reads the file of the document shown again, which is
    /// whole meanwhile ([`crate::reading::refresh`]).
    pub(crate) reading_again: Option<String>,
    /// The place kept over the last new layout of the text, with where
    /// the view stood after it ([`crate::held`]). Ends at a jump or a
    /// goto, also to where the view stands, or when another document is
    /// shown.
    pub(crate) held: Option<(Anchor, HeldPlace)>,
    /// Where the line typed in the search prompt left the view, in the
    /// cursor mode; `None` when no line is typed.
    pub(crate) typed: Option<crate::search_mode::Typed>,
    /// How often `view.wrap` has changed how a block is laid out: part of
    /// what decides where the lines break into rows.
    pub(crate) block_mode_changes: usize,
    /// The widest line of the document chopped, for the layout width
    /// and options (with `wrap_lines` off) it was measured for: what
    /// `view.hscroll` may reach. Ends when another document is shown.
    pub(crate) reach: Option<(usize, LayoutOptions, usize)>,
    /// What the option `view.wrap` says; `None` until it is read, which
    /// is wrapping. The document shown, unless it is a list, starts with
    /// it (`options.wrap_lines`), and `view.wrap` outside a block changes
    /// that for as long as the same revision is shown.
    wrap_default: Option<bool>,
    /// The columns the layout is made for, the gutter included; 0
    /// without a client.
    pub(crate) width: usize,
    /// Whether the document is source code or plain text, a document of
    /// line blocks: those have line numbers. (`doc.open` makes every file
    /// that is not markdown `text` until `pathlamp-source` exists.)
    pub(crate) source: bool,
    /// Whether the document is a `diff`: its outline is its hunks, which
    /// `view.goto` steps between. (Not `source`: that turns on the
    /// line-number gutter, which would number the diff's own lines.)
    pub(crate) diff: bool,
    /// Whether the document may have `line` blocks, the only ones that wrap or
    /// are chopped as `wrap_lines` says ([`DocView::chops`]): a table file and
    /// rendered markdown have none. `written` is set before the document is.
    pub(crate) has_lines: bool,
    /// Whether the document is a delimited file, whose blank lines are no
    /// records.
    pub(crate) delimited: bool,
    /// Whether the document is the generated help (kind `help`).
    help: bool,
    /// Whether the document is a list, results or a directory: a step of
    /// a line is a step of an entry ([`crate::entries`]).
    pub(crate) list: bool,
    /// Whether the document is a list of results: it starts wrapped, and
    /// the option `view.wrap` is not about it.
    results: bool,
    /// Whether line numbers are on (`view.line_numbers`).
    pub(crate) numbered: bool,
    /// The columns of the gutter the layout was made without: the mark
    /// column's and the line numbers'; 0 unless the document has marks
    /// or is source and numbered.
    pub(crate) gutter: usize,
    /// The columns of the mark column, the first of the gutter: 0 unless
    /// [`DocView::marks`] are for the edition shown.
    pub(crate) mark_width: usize,
    /// The change marks to draw ([`crate::marks`]), for the path and
    /// edition they were computed for.
    pub(crate) marks: Option<crate::marks::FileMarks>,
    /// The document as the session told it, `id` and edition; `None` for
    /// one a client opened itself, or none.
    identity: Option<(String, Edition)>,
    /// The document's layout at the view's width.
    pub(crate) layout: Layout,
    /// The document's line count in its source text, as
    /// `pathlamp-text` counts it.
    pub(crate) source_lines: usize,
    /// The first layout line on screen, counted from 0. The motions of
    /// [`crate::motion`] move it.
    pub(crate) top: usize,
    /// How many columns the over-wide lines are scrolled to the left;
    /// `view.hscroll` moves it, and it stays at most
    /// [`DocView::max_hscroll`].
    pub(crate) hscroll: usize,
    /// The current line, as a layout line counted from 0. The cursor
    /// commands and the motions move it.
    pub(crate) cursor: usize,
    /// The column cursor, while it is on: the source offset it was last
    /// placed at ([`crate::column`]).
    pub(crate) column: Option<usize>,
    /// The source offset the cursor was placed at (a goto, a search
    /// match) and the global layout line it was placed on: the line of
    /// that offset is the cursor's while it lies inside that row, which
    /// shows more than one source line when lines are joined. A motion
    /// that moves the row drops it.
    pub(crate) placed: Option<(usize, usize)>,
    /// The path the document was opened with, for the status line.
    pub(crate) path: Option<String>,
    /// The candidate URI of each link that was drawn, by the link's id as
    /// `Run.link` carries it: what the link's cells may be a hyperlink to
    /// ([`DocView::uri_of`]). `None` for a link that has none.
    uris: std::cell::RefCell<HashMap<String, Option<String>>>,
    /// The document shown, as it was laid out, the implicit links woven
    /// in as they were then: a [`reweave`] to the same document lays
    /// nothing out again.
    pub(crate) shown: Option<std::sync::Arc<pathlamp_core::Document>>,
    /// Whether the document is shown as it is written ([`crate::written`]):
    /// `shown` is then the one made of the session's, which is `other`.
    pub(crate) written: bool,
    /// The markdown document in the view it is not shown in: always there
    /// while it is shown as it is written, and else once it has been.
    pub(crate) other: Option<Other>,
    /// Where the last switch between the two put the view.
    pub(crate) switched: Option<Anchor>,
    /// What each entry of a directory document is, by the id of its
    /// `line` block ([`crate::dir_pane`] draws the listing from it);
    /// empty for any other document.
    pub(crate) entries: HashMap<String, crate::dir_pane::Item>,
    /// The id of the focused link, as `Run.link` carries it; cleared
    /// when the document is laid out again.
    pub(crate) focus: Option<String>,
    /// The link hints shown, if any; they end when the document is laid
    /// out again.
    pub(crate) hints: Option<Hints>,
    /// The source text of the document, for the selection.
    pub(crate) text: Option<crate::selection::Source>,
    /// The place the wheel took the screen from ([`crate::remembered`]).
    pub(crate) remembered: Option<crate::remembered::Remembered>,
    /// The selection, if any ([`crate::selection`]); it ends when the
    /// view shows another document or revision.
    pub(crate) selection: Option<crate::selection::Selection>,
    /// Where a drag that goes on was pressed.
    pub(crate) press: Option<crate::mouse::Press>,
    /// How often a document was made as it is written; for tests.
    #[cfg(test)]
    pub(crate) made: usize,
    /// How often the pieces of a document were made; for tests.
    #[cfg(test)]
    pub(crate) cuts: usize,
    /// Whether the view lays out the whole document though it has rows
    /// ([`DocView::wants_wide`]); for tests that compare a window with it.
    #[cfg(test)]
    pub(crate) whole: bool,
    /// Told of every run of blocks laid out ([`Probe`]); for tests.
    #[cfg(test)]
    pub(crate) probe: Option<Probe>,
    /// Told of the source of every run of pieces laid out ([`Probe`]), in
    /// bytes, from the next time a document is shown on; for tests.
    #[cfg(test)]
    pub(crate) source_probe: Option<Probe>,
    /// Told of every run of blocks the height pass measures, from the
    /// next time a document is shown on ([`Probe`]); for tests.
    #[cfg(test)]
    pub(crate) measure_probe: Option<Probe>,
    /// The number of pieces of the document shown
    /// ([`DocView::pieces`]): what the window counts.
    pub(crate) blocks: usize,
    /// The document's top-level blocks as pieces, a long source line and a
    /// long table cut into several (`pathlamp_layout::Pieces`), as the layout
    /// options lay them out: made at the first layout of a document,
    /// again when the options start or stop formatting it, and with a table
    /// that is cut also for another width or options its cells are measured
    /// by ([`DocView::cut_pieces`]).
    pub(crate) pieces: pathlamp_layout::Pieces,
    /// Whether [`DocView::pieces`] was made for options without a plan
    /// (`view.format` off); `None` before it is made.
    pub(crate) cut: Option<bool>,
    /// Pieces outside the window laid out alone, at the layout's width
    /// and options, for what is asked about an offset there
    /// ([`DocView::aside`]); emptied when the view is laid out again.
    pub(crate) aside: std::cell::RefCell<Vec<(usize, Layout)>>,
    /// Lays out a window of the document's pieces ([`crate::window`]);
    /// `None` while there is no document.
    pub(crate) window_layout: Option<crate::window::WindowLayout>,
    /// Makes the document's pieces; `None` while there is no document.
    pub(crate) cutter: Option<crate::window::Cutter>,
    /// Measures a range of the document's pieces (the height pass);
    /// `None` while there is no document.
    pub(crate) measurer: Option<crate::window::Measurer>,
    /// What the height pass has measured at the layout's width.
    pub(crate) measure: crate::window::Measure,
    /// Whether [`DocView::layout`] is a window of pieces; else it is the
    /// whole document, and [`DocView::window`] every piece.
    pub(crate) windowed: bool,
    /// The pieces the layout holds, in order.
    pub(crate) window: std::ops::Range<usize>,
    /// The layout line of the whole document that the layout's first
    /// line is: what `top` and `cursor` are counted from.
    pub(crate) base: usize,
    /// The rows the view is shown in, when it may lay out a window;
    /// `None` for a view that always lays out the whole document.
    pub(crate) rows: Option<usize>,
    /// The columns of the text the layout was made at, the gutter left
    /// out.
    pub(crate) text_width: usize,
    /// The drawings there are of the document. The layout options have those
    /// of the blocks that are not open and that do not wait
    /// ([`crate::waiting`]).
    pub(crate) drawings: pathlamp_layout::Drawings,
    /// Those of them that are not laid out.
    pub(crate) waiting: crate::waiting::Waiting,
    /// The [`text_width`](DocView::text_width) they are for
    /// ([`crate::drawings`]).
    pub(crate) drawn_for: usize,
    /// The blocks that a search has shown as their source.
    pub(crate) opened: crate::opened::Opened,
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
        let document = std::sync::Arc::new(document);
        let document = self.take_document(document, false);
        show_document!(self, document, glyphs);
        self.identity = None;
        self.options.block_modes.clear();
        self.take_drawings(Default::default(), 0);
        self.opened.forget();
        self.options.wrap_lines = self.wrap_default();
        self.reset_format();
        self.column = None;
        self.remembered = None;
        self.restart();
        Ok(())
    }

    /// What the record view of the table row the cursor is on is laid
    /// out for; `None` when the cursor's line is not on a table row.
    pub(crate) fn record_key(&self) -> Option<RecordKey> {
        let line = self.layout.lines.get(self.cursor)?;
        Some((line.block.clone(), line.row?, self.width, self.tab_width()))
    }

    /// The record view of the table row the cursor is on; `None` when
    /// the cursor's line is not in a table. Laid out once for a record,
    /// a width and a tab width ([`DocView::record_cache`]).
    fn record_row(&self) -> Option<std::sync::Arc<RecordRow>> {
        let key = self.record_key()?;
        if let Some((cached, record)) = self.record_cache.borrow().as_ref()
            && *cached == key
        {
            return Some(std::sync::Arc::clone(record));
        }
        let (block, row, width, tab_width) = &key;
        let record = std::sync::Arc::new((self.record_layout.as_ref()?)(
            block, *row, *width, *tab_width,
        )?);
        *self.record_cache.borrow_mut() = Some((key, std::sync::Arc::clone(&record)));
        Some(record)
    }

    /// Moves the cursor `count` table rows on, by the number of the row in a
    /// table that is cut ([`DocView::row_steps_on`]), else with the record
    /// view's step ([`crate::record::row_step`]) over the lines of the layout,
    /// and scrolls just far enough to keep it in `rows` rows with
    /// `margin`. Whether it moved: not when the cursor is not on a table
    /// row or `count` is 0.
    pub(crate) fn step_record_row(&mut self, count: i64, rows: usize, margin: usize) -> bool {
        let top = self.global_top();
        let target = self.row_steps_on(count).or_else(|| self.row_steps(count));
        let Some(target) = target else {
            return false;
        };
        self.reveal_at(top, target, rows, margin);
        if self.column.is_some() {
            self.column_to_first_value();
        }
        true
    }

    /// The global layout line that a step of `count` table rows from the
    /// cursor's goes to, over the lines of the layout.
    fn row_steps(&self, count: i64) -> Option<usize> {
        let lines = &self.layout.lines;
        let step = row_step(
            lines.len(),
            |at| (lines[at].block.as_str(), lines[at].row),
            self.cursor,
            count,
            self.windowed && self.window.end < self.blocks,
            self.windowed && self.base > 0,
        );
        Some(match step? {
            Landing::Line(stepped) => self.base + stepped.line,
            Landing::After => self.base + lines.len(),
            Landing::Before => self.base - 1,
        })
    }

    /// The table row the cursor's line shows, the header being 0; `None`
    /// when the line is no table row.
    pub(crate) fn cursor_row(&self) -> Option<usize> {
        self.layout.lines.get(self.cursor)?.row
    }

    /// The record view, when it is on and the cursor is in a table: its
    /// layout is what is drawn in place of the document. None while the wheel
    /// has the screen: it scrolls no record, so the place it left is in none.
    pub(crate) fn record_view(&self) -> Option<std::sync::Arc<RecordRow>> {
        let shows = self.record && !self.free_is_remembered();
        shows.then(|| self.record_row()).flatten()
    }

    /// Turns the record view on or off, or flips it without `enabled`;
    /// returns whether it is on and the table row (the header being 0)
    /// the cursor is in, `None` when it is not in a table. Turned off,
    /// the column cursor stays on its character
    /// ([`DocView::record_off_keeping_column`]).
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
        if !on && self.column.is_some() {
            self.record_off_keeping_column();
        } else {
            self.record = on;
        }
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

    /// Where the reader is and the source offset to come back to: the
    /// column cursor's character, else where the cursor's layout line
    /// starts.
    fn cursor_place(&self) -> Option<(Position, usize)> {
        let position = self.own_position()?;
        let offset = position
            .offset
            .or_else(|| Some(self.line_source(self.cursor)?.bytes.start))?;
        Some((position, offset))
    }

    /// The document shown, as it was laid out.
    pub(crate) fn document_shown(&self) -> Option<std::sync::Arc<pathlamp_core::Document>> {
        self.shown.clone()
    }

    /// The document is shown as written, and the reader has not asked
    /// otherwise.
    pub(crate) fn reset_format(&mut self) {
        self.format_asked = false;
        self.clear_format();
    }

    /// Whether formatting is on: asked for, and not given up because the
    /// job that was to make the rows ended without them.
    pub(crate) fn format_on(&self) -> bool {
        self.format_asked && (self.options.format.is_some() || self.format_reason.is_some())
    }

    /// The rows are not shown, and nothing says why.
    pub(crate) fn clear_format(&mut self) {
        self.options.format = None;
        self.format_invalid = None;
        self.format_reason = None;
        self.format_pending = None;
        self.format_renewed = false;
    }

    /// Takes `document`, as the session has it now, to be shown as it is
    /// `written` or not, and returns the one to show. When it is the
    /// document shown already, with other links perhaps, the lines of the
    /// one made of it are not made again.
    fn take_document(
        &mut self,
        document: std::sync::Arc<pathlamp_core::Document>,
        written: bool,
    ) -> std::sync::Arc<pathlamp_core::Document> {
        self.uris.get_mut().clear();
        let shown = self.shown.as_deref();
        let same = shown.is_some_and(|shown| {
            shown.path == document.path
                && (shown.text.is_same(&document.text) || shown.text.text() == document.text.text())
        });
        let mut other = self
            .other
            .take()
            .filter(|_| same && self.written == written);
        self.written = written;
        if !written {
            if let Some(made) = &mut other {
                made.stale = true;
            }
            self.other = other;
            return document;
        }
        let made = other.as_ref().and_then(|_| self.shown_relinked(&document));
        let made = made.unwrap_or_else(|| self.make_written(&document));
        self.other = Some(match other {
            // Its rows may be others with other links.
            Some(other) => Other {
                document,
                kept: None,
                ..other
            },
            None => Other::unseen(document),
        });
        made
    }

    /// The document shown, which is one as it is written, with the links of
    /// `document`, which has the same text. Nothing is shown then. `None`
    /// when something else holds it too.
    fn shown_relinked(
        &mut self,
        document: &pathlamp_core::Document,
    ) -> Option<std::sync::Arc<pathlamp_core::Document>> {
        // What lays it out holds it.
        self.document = None;
        self.window_layout = None;
        self.cutter = None;
        self.measurer = None;
        self.record_layout = None;
        relinked(self.shown.take()?, document)
    }

    /// `document`, the session's, as it is written.
    fn make_written(
        &mut self,
        document: &pathlamp_core::Document,
    ) -> std::sync::Arc<pathlamp_core::Document> {
        #[cfg(test)]
        {
            self.made += 1;
        }
        std::sync::Arc::new(pathlamp_core::as_written(document))
    }

    /// How many URIs of links are known; for tests.
    #[cfg(test)]
    pub(crate) fn uris_known(&self) -> usize {
        self.uris.borrow().len()
    }

    /// The candidate URI of the link `id` on `line`, of a markdown document:
    /// the target itself when it has a scheme, the `file://` URI of the path
    /// it names otherwise, a relative one taken from the document's
    /// directory. A footnote has none, and no link of another kind of
    /// document: a target is not written that way there (a search hit is
    /// `path:line`). Asked for what is drawn, and worked out once.
    fn uri_of(&self, line: &Line, id: &str) -> Option<String> {
        if let Some(known) = self.uris.borrow().get(id) {
            return known.clone();
        }
        let uri = self.make_uri(line, id);
        let mut known = self.uris.borrow_mut();
        known.insert(id.to_owned(), uri.clone());
        uri
    }

    fn make_uri(&self, line: &Line, id: &str) -> Option<String> {
        if !self.is_markdown() {
            return None;
        }
        let document = self.shown.as_deref()?;
        let link = document.link_near(&line.block, id)?;
        let kind = serde_json::to_value(link.kind).ok()?;
        let named = ["explicit", "reference", "autolink", "implicit-path"];
        if !named.iter().any(|name| kind == *name) {
            return None;
        }
        let path = std::path::absolute(pathlamp_core::place_of(Path::new(&document.path))).ok();
        let directory = path.and_then(|path| path.parent().map(Path::to_path_buf));
        let host = pathlamp_term::hyperlink::hostname();
        pathlamp_term::hyperlink::candidate(&link.target, &directory.unwrap_or_default(), host)
    }

    /// Puts the markdown document shown aside for the switch, and returns it
    /// in the view to show now: the one shown before the last switch, or
    /// made. `rows` are those of the screen. `None` without a document.
    fn put_aside(&mut self, rows: usize) -> Option<Other> {
        let document = self.shown.clone()?;
        let left = self.leaves_by_switch(rows);
        let mut next = self.other.take();
        if let Some(made) = next.take_if(|made| made.stale) {
            next = relinked(made.document, &document).map(|document| Other {
                document,
                stale: false,
                ..made
            });
        }
        let next = next.unwrap_or_else(|| Other::unseen(self.make_written(&document)));
        self.other = Some(Other {
            document,
            stale: false,
            kept: self.kept_as_is(),
            drawings: std::mem::take(&mut self.drawings),
            drawn_for: self.drawn_for,
            left,
        });
        Some(next)
    }

    /// Whether the document is markdown, rendered or as it is written.
    pub(crate) fn is_markdown(&self) -> bool {
        let rendered = || self.shown.as_deref().map(kind_of);
        self.written || rendered().is_some_and(|kind| kind == "markdown")
    }

    /// What kind of data the document is, if it is a `source` or `text`
    /// document that looks like JSON, JSON Lines or XML.
    pub(crate) fn data_kind(&self) -> Option<pathlamp_data::Kind> {
        let document = self.shown.as_deref()?;
        let kind = serde_json::to_value(document.kind).ok()?;
        if kind != "source" && kind != "text" {
            return None;
        }
        pathlamp_data::Kind::of(
            &document.path,
            document.language.as_deref(),
            document.text.text(),
        )
    }

    /// Takes what the session made of the document, another one or a new
    /// revision, which is to be formatted: the rows to show, or the
    /// message of an invalid text.
    pub(crate) fn renew_format(&mut self, made: &pathlamp_core::Format) {
        let is_data = !matches!(made, pathlamp_core::Format::NotData);
        self.choose_format(is_data, made);
    }

    /// Shows the document formatted as `made` says when `asked`, or as
    /// written.
    fn choose_format(&mut self, asked: bool, made: &pathlamp_core::Format) {
        self.format_asked = asked;
        if asked {
            self.take_format(made);
        } else {
            self.clear_format();
        }
    }

    /// Holds what the session made of the document: the plan to lay it
    /// out with, the job making it, or why it is shown as written.
    pub(crate) fn take_format(&mut self, made: &pathlamp_core::Format) {
        use pathlamp_core::Format;
        self.clear_format();
        match made {
            Format::Ready(plan) => self.options.format = Some(plan.clone()),
            Format::Pending { job, .. } => {
                self.format_pending = Some(job.clone());
                self.format_reason = Some("pending");
            }
            Format::TooLong { .. } => {
                self.format_invalid = Some(crate::format::invalid_message(made));
                self.format_reason = Some("too_long");
            }
            Format::Invalid { .. } | Format::NotData => {
                self.format_invalid = Some(crate::format::invalid_message(made));
                self.format_reason = Some("invalid");
            }
        }
    }

    /// Whether the lines of the document wrap: the option's choice or
    /// `view.wrap`'s, not whether the view is scrolled sideways.
    pub(crate) fn wraps_lines(&self) -> bool {
        self.options.wrap_lines
    }

    /// Shows the document from the top, with the record view off; it is
    /// laid out at the next [`DocView::lay_out`]. [`show_document!`]
    /// has set the document.
    fn restart(&mut self) {
        self.record = false;
        self.base = 0;
        self.top = 0;
        self.hscroll = 0;
        self.cursor = 0;
        self.placed = None;
        self.held = None;
    }

    /// The id of the session's document shown, if any.
    pub(crate) fn id(&self) -> Option<&str> {
        self.identity.as_ref().map(|(id, _)| id.as_str())
    }

    /// The revision of the session's document shown, if any.
    pub(crate) fn revision(&self) -> Option<u64> {
        self.edition().map(|edition| edition.revision)
    }

    /// The edition of the session's document shown, if any: which text it
    /// is, also when the file was closed and opened again.
    pub(crate) fn edition(&self) -> Option<Edition> {
        self.identity.as_ref().map(|(_, edition)| *edition)
    }

    /// Shows no document.
    fn clear(&mut self) {
        self.document = None;
        self.written = false;
        self.other = None;
        self.document_lines = 0;
        self.record_layout = None;
        self.record_cache.get_mut().take();
        self.record_line = None;
        self.record = false;
        self.source = false;
        self.diff = false;
        self.has_lines = false;
        self.delimited = false;
        self.help = false;
        self.list = false;
        self.results = false;
        self.own_tab_width = None;
        self.reach = None;
        self.options.block_modes.clear();
        self.take_drawings(Default::default(), 0);
        self.opened.forget();
        self.options.wrap_lines = self.wrap_default();
        self.reset_format();
        self.identity = None;
        self.text = None;
        self.selection = None;
        self.press = None;
        self.column = None;
        self.remembered = None;
        self.path = None;
        self.marks = None;
        self.uris.get_mut().clear();
        self.entries.clear();
        self.window_layout = None;
        self.cutter = None;
        self.measurer = None;
        self.blocks = 0;
        self.pieces = pathlamp_layout::Pieces::default();
        self.cut = None;
        self.aside.get_mut().clear();
        self.base = 0;
        self.top = 0;
        self.hscroll = 0;
        self.cursor = 0;
        self.placed = None;
        self.held = None;
    }

    /// The change marks of the document shown, when they are for its
    /// path and edition.
    pub(crate) fn shown_marks(&self) -> Option<&crate::marks::FileMarks> {
        self.marks
            .as_ref()
            .filter(|marks| Some(&marks.path) == self.path.as_ref())
            .filter(|marks| Some(marks.edition) == self.edition())
    }

    /// The columns between tab stops the document is laid out with: its
    /// own when it has one, else the option's.
    pub(crate) fn tab_width(&self) -> usize {
        self.own_tab_width.unwrap_or(self.options.tab_width)
    }

    /// Lays the document out at `width` columns; empty without a width
    /// (no client) or a document. The focused link and the hints end.
    /// The top and the cursor stay on the layout lines of the whole
    /// document they were on, counted anew at the width: a view that may
    /// lay out a window lays out the one around them
    /// ([`crate::window`]), else the whole document.
    pub(crate) fn lay_out(&mut self, width: Option<u16>) {
        self.lay_out_keeping(width, None);
    }

    /// [`DocView::lay_out`], keeping the height pass `kept` of the text
    /// shown before if it was measured at the same width and options
    /// ([`DocView::kept`]).
    pub(crate) fn lay_out_keeping(
        &mut self,
        width: Option<u16>,
        mut kept: Option<crate::window::Kept>,
    ) {
        self.focus = None;
        self.hints = None;
        self.width = usize::from(width.unwrap_or(0));
        if kept.is_none() {
            self.bring_all();
        }
        let mut options = self.layout_options();
        let (top, cursor) = (self.base + self.top, self.base + self.cursor);
        self.gutter = 0;
        self.mark_width = 0;
        self.base = 0;
        self.measure = crate::window::Measure::default();
        self.aside.get_mut().clear();
        self.windowed = false;
        self.window = 0..0;
        self.layout = Layout::default();
        self.source_lines = 0;
        if let (Some(_), Some(width)) = (&self.document, width) {
            let numbered = self.numbered && self.source;
            if self.shown_marks().is_some() {
                self.mark_width = crate::marks::width(numbered);
            }
            self.gutter = self.mark_width;
            if numbered {
                self.gutter += crate::gutter::width(self.document_lines);
            }
            let text = usize::from(width).saturating_sub(self.gutter).max(1);
            self.text_width = text;
            if self.drawn_for != text {
                self.drop_drawings();
                options.drawings.clear();
            }
            self.source_lines = self.document_lines;
            self.cut_pieces(&options, kept.as_mut());
            if let Some(document) = self.document.as_ref().filter(|_| self.wants_wide()) {
                self.layout = document(text, &options);
                self.window = 0..self.blocks;
            } else {
                self.windowed = true;
                if let Some(kept) = kept {
                    self.keep(kept);
                }
                self.slide(top, cursor, true);
            }
        }
        self.top = top.saturating_sub(self.base);
        self.cursor = cursor.saturating_sub(self.base);
    }

    /// The options the document is laid out with: the view's, with the
    /// document's own tab width.
    pub(crate) fn layout_options(&self) -> LayoutOptions {
        LayoutOptions {
            tab_width: self.tab_width(),
            wrap_lines: !self.chops(),
            ..self.options.clone()
        }
    }

    /// Whether the lines of a source or text document, or the entries of
    /// a list, are laid out chopped: wrapping is off, or the view is scrolled sideways, as
    /// less shows a wrapping file once the reader scrolls right.
    pub(crate) fn chops(&self) -> bool {
        self.chops_at(self.hscroll)
    }

    /// [`Self::chops`] when the view is scrolled sideways to `hscroll`. A
    /// document without such lines is laid out alike whatever is said, so it
    /// is never of another shape for it, nor laid out again.
    pub(crate) fn chops_at(&self, hscroll: usize) -> bool {
        self.has_lines && (!self.options.wrap_lines || hscroll > 0)
    }

    /// What the option `view.wrap` says, the wrapping a document starts
    /// with.
    pub(crate) fn wrap_default(&self) -> bool {
        self.wrap_default.unwrap_or(true)
    }

    /// The columns at the start of `line` that stay in place when the
    /// view scrolls sideways in `avail` columns: the first column of a
    /// table laid out in the scroll stage, unless it leaves fewer than
    /// [`BESIDE_FIRST_COLUMN`] for the others, or the frame and gutter of
    /// a numbered code block; 0 for every other line.
    pub(crate) fn frozen_width(&self, line: &Line, avail: usize) -> usize {
        let table = self
            .layout
            .tables
            .iter()
            .filter(|table| table.block == line.block)
            .find_map(|table| table.frozen)
            .map(|frozen| frozen.first_column_width)
            .map(|width| match avail.checked_sub(width) {
                Some(BESIDE_FIRST_COLUMN..) => width,
                _ => 0,
            });
        let code = || {
            self.layout
                .code_blocks
                .iter()
                .find(|code| code.block == line.block)
                .map(|code| code.frozen_width)
        };
        table.or_else(code).unwrap_or(0).min(avail)
    }

    /// Whether `line` is drawn from the scroll offset on in `avail` columns,
    /// but for its frozen ones.
    fn moves_sideways(&self, line: &Line, avail: usize) -> bool {
        self.hscroll != 0 && self.is_wide(line, avail)
    }

    /// Whether `line` moves when the view scrolls sideways in `avail` columns:
    /// it is wider than they are, or it is a row that ends early in a table
    /// that is wider, so that its cells stay under their columns.
    pub(crate) fn is_wide(&self, line: &Line, avail: usize) -> bool {
        let in_wider_table = || {
            let mut tables = self.layout.tables.iter();
            tables.any(|table| table.block == line.block && table.width > avail)
        };
        is_wider(line, avail) || in_wider_table()
    }

    /// The columns of `line` that the `avail` columns right of the gutter
    /// show, `avail` of them, also past the line's end: its first ones, or
    /// in a line that moves sideways ([`DocView::moves_sideways`]) the
    /// frozen ones and those from the scroll offset on.
    pub(crate) fn shown_columns(&self, line: &Line, avail: usize) -> [std::ops::Range<usize>; 2] {
        if !self.moves_sideways(line, avail) {
            return [0..avail, avail..avail];
        }
        let frozen = self.frozen_width(line, avail);
        [0..frozen, frozen + self.hscroll..avail + self.hscroll]
    }

    /// Whether the `avail` columns right of the gutter show a character of
    /// the link `id` on layout line `index`: one that is there whole, as the
    /// body is painted ([`render_body`]). Reads the line no further than
    /// they do.
    pub(crate) fn draws_link(&self, id: &str, index: usize, avail: usize) -> bool {
        if self
            .empty_entry(index)
            .is_some_and(|entry| entry.link == id)
        {
            return avail > 0;
        }
        let Some(line) = self.layout.lines.get(index) else {
            return false;
        };
        let is_of_link = |run: &Run| run.link.as_deref() == Some(id);
        if !line.runs.iter().any(is_of_link) {
            return false;
        }
        self.shown_columns(line, avail).into_iter().any(|cols| {
            let mut col = 0;
            for run in &line.runs {
                if col >= cols.end {
                    break;
                }
                if is_of_link(run) && has_whole_character(&run.text, col, &cols) {
                    return true;
                }
                col += from_column(&run.text, cols.end - col).1;
            }
            false
        })
    }

    /// The columns that the link `id` has on layout line `index`, measured as
    /// [`DocView::draws_link`] does; `None` when it has none there.
    pub(crate) fn columns_of_link(&self, id: &str, index: usize) -> Option<Columns> {
        let line = self.layout.lines.get(index)?;
        let avail = self.width.saturating_sub(self.gutter);
        let (mut col, mut first) = (0, 0);
        let mut hit = 0..0;
        for run in &line.runs {
            // No character has more columns than bytes.
            let end = col + from_column(&run.text, run.text.len()).1;
            if run.link.as_deref() == Some(id) && col < end {
                if hit.is_empty() {
                    (hit.start, first) = (col, from_column(&run.text, 1).1);
                }
                hit.end = end;
            } else if hit.end > 0 && col < end {
                break;
            }
            col = end;
        }
        (!hit.is_empty()).then(|| Columns {
            hit,
            first,
            frozen: self.frozen_width(line, avail),
            avail,
        })
    }

    /// Scrolls just far enough for the cursor to be `margin` lines from
    /// the edges of `rows` rows, but not past the last full screen; a top
    /// already past it (a heading near the end) is left where it is.
    pub(crate) fn reveal_cursor(&mut self, rows: usize, margin: usize) {
        let (top, cursor) = (self.global_top(), self.global_cursor());
        self.reveal_at(top, cursor, rows, margin);
    }

    /// Brings the top and the cursor back inside the document and `rows`
    /// rows, after the layout or the screen changed: the view never shows
    /// past the end of the document.
    pub(crate) fn settle(&mut self, rows: usize) {
        self.hscroll = self.hscroll_within(self.hscroll);
        let (top, cursor) = (self.global_top(), self.global_cursor());
        self.settle_at(top, cursor, rows);
    }

    /// Puts the top and the cursor on the first layout line that starts
    /// at or after source line `line` (from 1), the top on `top_line`'s
    /// when given, and settles in `rows` rows.
    pub(crate) fn show_line(&mut self, line: usize, top_line: Option<usize>, rows: usize) {
        self.held = None;
        // The top first: the window is placed for the screen from there.
        let top = top_line.map(|top_line| self.locate_from(top_line));
        let index = self.locate_from(line);
        let top = top.unwrap_or(index);
        self.hscroll = self.hscroll_within(self.hscroll);
        self.settle_at(top, index, rows);
    }

    /// [`Self::show_line`] with the cursor on the layout line that holds
    /// source `offset` of line `line`, not the first that starts at or
    /// after the line, when there is an offset.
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
        self.held = None;
        let top = top_line.map(|top_line| self.locate_from(top_line));
        let index = self.locate_holding(line, offset);
        let top = top.unwrap_or(index);
        self.hscroll = self.hscroll_within(self.hscroll);
        self.settle_at(top, index, rows);
        self.placed = Some((self.global_cursor(), offset));
    }

    /// The source line the session has the cursor on once it is told of
    /// `position` ([`Position::params`]): the offset's, when there is one.
    pub(crate) fn told_line(&self, position: Position) -> usize {
        let offset = position.offset.zip(self.text.as_ref());
        offset.map_or(position.line, |(at, text)| text.line_of(at..at))
    }

    /// Where the cursor of this view is in `new`, the text the document
    /// it shows was reloaded to: found as the session finds its location
    /// again, but not by the headings.
    fn re_anchored(&self, new: &pathlamp_core::Document) -> Option<pathlamp_text::Pos> {
        let old = self.shown.as_deref()?;
        let position = self.position()?;
        let offset = position
            .offset
            .unwrap_or_else(|| pathlamp_nav::line_start(old, position.line).offset);
        let (found, _) = pathlamp_nav::re_anchor(&old.text, &new.text, &[], &[], offset);
        new.text.offset_to_pos(found).ok()
    }

    /// Where the reader is, as `nav.update` takes it; `None` without a
    /// document. With the column cursor on, the character it stands on
    /// is part of it. A place that the wheel left is told as it was.
    pub(crate) fn position(&self) -> Option<Position> {
        let told = self.told().map(|told| told.position);
        told.or_else(|| self.own_position())
    }

    /// [`Self::position`] of the view's own cursor, which is on the screen.
    pub(crate) fn own_position(&self) -> Option<Position> {
        let place = self.column_place();
        let on_character = place.as_ref().is_some_and(|place| place.drawn);
        Some(Position {
            line: self.row_source_line()?,
            offset: place.map(|place| place.offset),
            rows: self.rows_shown(on_character),
            hscroll: self.hscroll,
        })
    }

    /// The source line the top layout line starts on, 1 without one.
    pub(crate) fn top_source_line(&self) -> usize {
        self.line_source(self.top).map_or(1, |shown| shown.line)
    }

    /// The window: the pieces (indices into [`DocView::pieces`], in
    /// order) whose lines [`DocView::layout`] holds, and only theirs.
    /// Empty while nothing is laid out.
    #[cfg(test)]
    pub(crate) fn window(&self) -> std::ops::Range<usize> {
        if self.layout.lines.is_empty() {
            0..0
        } else {
            self.window.clone()
        }
    }

    /// The source line, from 1, that the reader's cursor is on
    /// ([`Self::position`]); `None` while there is no document.
    pub(crate) fn cursor_source_line(&self) -> Option<usize> {
        let told = self.told().map(|told| told.position.line);
        told.or_else(|| self.row_source_line())
    }

    /// The source line, from 1, that the layout line of the view's own cursor
    /// starts on; `None` while there is no document.
    pub(crate) fn row_source_line(&self) -> Option<usize> {
        let row = self.layout.lines.get(self.cursor)?;
        let first = self.line_source(self.cursor)?.line;
        if let Some(place) = self.column_place().filter(|place| place.drawn) {
            return Some(match row.row {
                Some(_) => place.line,
                None => place.line.clamp(first, row.source.end.line.max(first)),
            });
        }
        let held = self.placed_in_row();
        let line = held.and_then(|offset| Some(self.text.as_ref()?.line_col(offset).0));
        Some(line.unwrap_or(first))
    }

    /// Whether the cursor's row shows source line `line`.
    fn cursor_row_shows(&self, line: usize) -> bool {
        self.row_shows(self.cursor, line)
    }

    /// [`Self::cursor_row_shows`] for the row `at` of the layout.
    pub(crate) fn row_shows(&self, at: usize, line: usize) -> bool {
        self.lines().is_some_and(|lines| lines.shows_line(at, line))
    }

    /// Whether source line `line` is blank and the cursor on the row of
    /// another, as it is when the blank one has none.
    pub(crate) fn is_beside_blank(&self, line: usize) -> bool {
        self.lines()
            .is_some_and(|lines| lines.is_beside_blank(self.cursor, line))
    }

    /// The source range of the layout line the cursor is on, while the
    /// document is shown formatted (`view.format`); `None` otherwise.
    pub(crate) fn cursor_row_source(&self) -> Option<std::ops::Range<usize>> {
        self.options.format.as_ref()?;
        let row = self.layout.lines.get(self.cursor)?;
        Some(row.source.start.offset..row.source.end.offset)
    }

    /// The rows of the formatted document that `range` touches, as the
    /// view shows them and sanitised as `doc.text` sanitises text
    /// (`format.copy = shown`), without the file's byte order mark; `None`
    /// while the document is not shown formatted.
    pub(crate) fn formatted_text(&self, range: &std::ops::Range<usize>) -> Option<String> {
        let plan = self.options.format.as_ref()?;
        let text = self.text.as_ref()?.text();
        let rows = pathlamp_data::shown(text, plan, range.clone());
        let mark = &text[..self.file_mark_len(range)];
        let rows = rows.strip_prefix(mark).unwrap_or(&rows);
        Some(pathlamp_text::sanitise(rows).into_owned())
    }

    /// Where the cursor is for the outline: its source line and the
    /// source offset it has reached. That is the column cursor's
    /// character, or the offset it was placed at while that lies in
    /// the cursor's row, else the last offset its row shows, so that a
    /// row that shows the start of an entry is in it. `None` while
    /// there is no document.
    pub(crate) fn outline_place(&self) -> Option<(usize, usize)> {
        if let Some(told) = self.told() {
            return told.outline;
        }
        let line = self.cursor_source_line()?;
        let row = self.line_source(self.cursor)?.bytes;
        let offset = self
            .column_place()
            .map(|place| place.offset)
            .or(self.placed_in_row())
            .unwrap_or_else(|| row.end.saturating_sub(1).max(row.start));
        Some((line, offset))
    }

    /// The cursor's position in the document in percent: what
    /// `view.goto target=percent` would go back to; see
    /// [`crate::motion::percent_of_line`]. 0 with no document.
    pub(crate) fn percent(&self) -> u8 {
        self.cursor_source_line()
            .map_or(0, |line| percent_of_line(line, self.source_lines))
    }
}

/// What a client reports of its view with `nav.update`: the cursor's
/// source line, the rows ([`crate::place`]) and the horizontal scroll, and with the
/// column cursor on the source offset of its character, which is then
/// the session's cursor (`sym.definition` reads the name there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub(crate) line: usize,
    /// The column cursor's source offset; `None` while it is off.
    pub(crate) offset: Option<usize>,
    pub(crate) rows: Rows,
    pub(crate) hscroll: usize,
}

/// The display width of a layout line in columns.
pub(crate) fn line_width(line: &Line) -> usize {
    line.runs.iter().map(run_width).sum()
}

/// The display width of a run in columns.
pub(crate) fn run_width(run: &Run) -> usize {
    ratatui::text::Span::raw(run.text.as_str()).width()
}

/// The columns that a table's first column leaves for the others if it
/// stays in place when the view scrolls sideways: one more than the keys
/// scroll by, so that a character of two columns cut on one screen is whole
/// on the next.
const BESIDE_FIRST_COLUMN: usize = 9;

/// Whether [`line_width`] is more than `columns`: known, for a line much
/// wider, without its whole width.
pub(crate) fn is_wider(line: &Line, columns: usize) -> bool {
    let mut left = columns;
    let mut pieces = line.runs.iter().flat_map(|run| measured_apart(&run.text));
    pieces.any(|piece| {
        let width = ratatui::text::Span::raw(piece).width();
        let wider = width > left;
        left = left.saturating_sub(width);
        wider
    })
}

/// `text` in pieces of a thousand characters or so, whose widths add up to
/// its own: cut between two characters that change no other's width (of
/// ASCII, of frames, or Chinese). Text without such a place is one piece.
fn measured_apart(text: &str) -> impl Iterator<Item = &str> {
    let alone = |c| matches!(c, ' '..='~' | '\u{2500}'..='\u{257f}' | '\u{4e00}'..='\u{9fff}');
    let mut rest = text;
    std::iter::from_fn(move || {
        let mut before = false;
        let mut chars = rest.char_indices().skip(1000);
        let cut = chars.find(|&(_, c)| std::mem::replace(&mut before, alone(c)) && alone(c));
        let (piece, after) = rest.split_at(cut.map_or(rest.len(), |(at, _)| at));
        rest = after;
        (!piece.is_empty()).then_some(piece)
    })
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
    /// What the breadcrumbs bar shows ([`crate::breadcrumbs`]).
    pub(crate) crumbs: Crumbs,
    /// The project root of the last directory document shown, for the
    /// status line's path of the entry under the pane's cursor.
    pub(crate) project_root: Option<std::path::PathBuf>,
    /// The keys typed and not yet resolved, as the keymap shows them.
    pub(crate) pending: String,
    /// Whether the `hints` context is on the session's key stack.
    pub(crate) hints_applied: bool,
    /// Whether the `ask` context is on the session's key stack.
    pub(crate) ask_applied: bool,
    /// Whether the `select` context is on the session's key stack.
    pub(crate) select_applied: bool,
    /// Whether the `record` context is on the session's key stack: the
    /// record view was on when the contexts were last synced.
    pub(crate) record_applied: bool,
    /// Whether the `cursor` context is on the session's key stack: the
    /// cursor mode was in effect when the contexts were last synced.
    pub(crate) cursor_applied: bool,
    /// Whether the `link` context is on the session's key stack: there was
    /// something to follow when the contexts were last synced.
    pub(crate) link_applied: bool,
    /// The search matches in the cells on the screen, as source ranges
    /// ([`crate::search_marks`]).
    pub(crate) marks: Vec<std::ops::Range<usize>>,
    /// The text they were found in.
    pub(crate) marked: Option<crate::search_marks::Marked>,
    /// What the history was when the location last moved.
    pub(crate) search: crate::search_mode::Moves,
    /// The place to come back to from the directory pane or the help.
    pub(crate) away: crate::away::Away,
    /// The screens the places gone back to were left on ([`crate::place`]).
    pub(crate) screens: Screens,
    /// The open prompt, as the status row draws it.
    pub(crate) prompt: Option<crate::prompt::PromptLine>,
    /// The keys hint labels are made of.
    pub(crate) hint_alphabet: Vec<char>,
    /// The message the status line shows: sanitised when it is set,
    /// and again when drawn.
    pub(crate) message: Option<String>,
    /// Whether a key's command waits for the search worker, which the status
    /// line says in the place of the message.
    pub(crate) searching: bool,
    /// The question of `nav.external_open = ask`, while it waits for
    /// its answer ([`crate::external`]).
    pub(crate) question: Option<crate::external::Question>,
    /// What the mouse is doing, as the client last said; `None` until
    /// it has.
    pub(crate) mouse: Option<Reporting>,
    pub(crate) theme: Theme,
    /// The generation of the session's location the view last showed,
    /// `None` to show it again; see [`follow`]. It starts at the
    /// session's first, 0: a document a client opened itself is not
    /// replaced until the session moves.
    pub(crate) shown: Option<u64>,
    /// Whether the session's current document is a directory, as
    /// [`follow`] last saw it.
    dir_current: bool,
    /// Whether the session's current document is a results document, as
    /// [`follow`] last saw it.
    results_current: bool,
    /// The position the session was last told of, or
    /// found in the location it showed ([`DocView::position`]).
    pub(crate) reported: Option<Position>,
    /// The source line the session has the cursor on, as of the last
    /// [`follow`] or report: not the one of [`ViewState::reported`] after
    /// a jump to a line that shows nothing.
    pub(crate) session_line: usize,
    /// Whether `view.resize` ran since the front end last looked; it
    /// asks for a full redraw.
    pub(crate) resized: bool,
    /// A redraw or resize was met between two commands of one request,
    /// or two keys of one `keys.feed` call: its end owes a full present.
    pub(crate) owes_full: bool,
    /// What the view last caught up with ([`crate::front_end`]).
    pub(crate) caught_up: Option<crate::front_end::Seen>,
    /// The help this client asked for last ([`crate::help`]).
    pub(crate) help_asked: Option<crate::help::Asked>,
    /// The token spans of the documents shown lately, for colouring
    /// their code ([`crate::tokens`]).
    pub(crate) tokens: crate::tokens::Tokens,
    /// Whether a `sym.index` job runs ([`crate::indexing`]).
    pub(crate) indexing: crate::indexing::Indexing,
    /// Whether the session follows an agent ([`crate::following`]).
    pub(crate) following: crate::following::Following,
    /// The implicit links asked for ([`crate::implicit`]).
    pub(crate) implicit: crate::implicit::Implicit,
    /// The reloads to tell ([`crate::reload`]).
    pub(crate) reload: crate::reload::Reload,
    /// The `doc.closed` events: see [`crate::closed`].
    pub(crate) closed: crate::closed::Closed,
    /// What finished user commands and hooks said ([`crate::user_output`]).
    pub(crate) user_output: crate::user_output::UserOutput,
    /// The jobs that the reader started ([`crate::failed_jobs`]).
    pub(crate) failed_jobs: crate::failed_jobs::FailedJobs,
    /// The settings files left out that the status line has not named
    /// yet ([`crate::left_out`]).
    pub(crate) left_out: Vec<pathlamp_core::LeftOut>,
    /// How many it has named.
    pub(crate) left_out_named: usize,
    /// The change marks of the files shown ([`crate::marks`]).
    pub(crate) change_marks: crate::marks::Marks,
    /// How the reader chose to see each document ([`crate::format`]).
    pub(crate) choices: crate::format::Choices,
    /// `format.auto` as the last turn found it
    /// ([`crate::format::follow_auto`]).
    pub(crate) format_auto: Option<crate::format::Auto>,
    /// What this turn has done for drawings ([`crate::drawings`]).
    pub(crate) paced: crate::drawings::Paced,
    /// Where the reader was when the core was asked for drawings last.
    pub(crate) asked_from: Option<crate::drawings::AskedFrom>,
    /// The rooms of a document, by its id, that a test gave it.
    rooms: (Option<String>, Vec<Room>),
    /// The pictures of the formulas ([`crate::formulas`]).
    pub(crate) formulas: crate::formulas::Formulas,
}

/// Where a picture stands in the document area: a room of `cols` by `rows`
/// cells, as many as the picture has. Column 0 is that of the first
/// character of the text, right of the panes and the gutter, and row 0 the
/// one under the breadcrumbs; a room may begin before either and end past
/// the area, as one that is scrolled half out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub picture: Picture,
    pub x: i32,
    pub y: i32,
    pub cols: u16,
    pub rows: u16,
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
            dir: {
                let mut dir = DocView::default();
                dir.options.entry_lead = usize::from(crate::dir_pane::NAME_COLUMN);
                dir
            },
            margin: DEFAULT_MARGIN,
            glyphs: Glyphs::default(),
            panes: Panes::default(),
            toc: Toc::default(),
            history: History::default(),
            crumbs: Crumbs::default(),
            project_root: None,
            pending: String::new(),
            hints_applied: false,
            ask_applied: false,
            select_applied: false,
            record_applied: false,
            cursor_applied: false,
            link_applied: false,
            marks: Vec::new(),
            marked: None,
            search: crate::search_mode::Moves::default(),
            away: crate::away::Away::default(),
            screens: Screens::default(),
            prompt: None,
            hint_alphabet: DEFAULT_ALPHABET.chars().collect(),
            message: None,
            searching: false,
            question: None,
            mouse: None,
            theme: Theme::builtin("dark").expect("`dark` is a built-in theme"),
            shown: Some(0),
            dir_current: false,
            results_current: false,
            reported: None,
            session_line: 1,
            resized: false,
            owes_full: false,
            caught_up: None,
            help_asked: None,
            tokens: crate::tokens::Tokens::default(),
            indexing: crate::indexing::Indexing::default(),
            following: crate::following::Following::default(),
            implicit: crate::implicit::Implicit::default(),
            reload: crate::reload::Reload::default(),
            closed: crate::closed::Closed::default(),
            user_output: crate::user_output::UserOutput::default(),
            failed_jobs: crate::failed_jobs::FailedJobs::default(),
            left_out: Vec::new(),
            left_out_named: 0,
            change_marks: crate::marks::Marks::default(),
            choices: crate::format::Choices::default(),
            format_auto: None,
            paced: crate::drawings::Paced::default(),
            asked_from: None,
            rooms: (None, Vec::new()),
            formulas: crate::formulas::Formulas::default(),
        }
    }
}

impl ViewState {
    /// The attached client's size, or `None` when there is no client.
    pub fn size(&self) -> Option<Size> {
        self.size
    }

    /// Gives the document in the document area `rooms`, in the place of
    /// those it had. They stand where its text stands, in the place of the
    /// text in their cells; what is drawn over the text, as the label of a
    /// hint, is drawn over them. None overlaps another. Another document
    /// shown there does not have them.
    #[doc(hidden)]
    pub fn set_rooms(&mut self, rooms: Vec<Room>) {
        self.rooms = (self.area.id().map(str::to_owned), rooms);
    }

    /// The rooms the document in the document area was given
    /// ([`ViewState::set_rooms`]).
    #[doc(hidden)]
    pub fn rooms(&self) -> &[Room] {
        let (of, rooms) = &self.rooms;
        if of.as_deref() == self.area.id() {
            rooms
        } else {
            &[]
        }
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
        self.dir_current && self.panes.is_focused(crate::dir_pane::NAME)
    }

    /// The path of the entry under the directory pane's cursor, relative
    /// to the project root, while the pane shows the directory.
    pub(crate) fn dir_entry_path(&self) -> Option<String> {
        if !self.dir_shown() {
            return None;
        }
        let shown = self.dir();
        let block = &shown.layout.lines.get(shown.cursor)?.block;
        let path = shown.entries.get(block)?.path.as_deref()?;
        let relative = self
            .project_root
            .as_deref()
            .and_then(|root| paths::below(path, root))
            .unwrap_or(path);
        Some(relative.to_string_lossy().into_owned())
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

    pub(crate) fn dir_mut(&mut self) -> &mut DocView {
        &mut self.dir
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

    /// Whether the session's current document is a results document.
    pub(crate) fn results_current(&self) -> bool {
        self.results_current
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

    /// Whether the session, whose location was last moved at `generation`
    /// (`Session::moved_generation`), was moved since the view followed it.
    pub(crate) fn moved_since_shown(&self, generation: u64) -> bool {
        self.shown.is_none_or(|last| generation > last)
    }

    /// Attaches a client of `size`, or changes the size of the attached
    /// one. A view whose width changed is laid out again, on the place it
    /// showed ([`crate::held`]); with other rows only, the top stays and
    /// the cursor is brought back on the screen.
    pub fn attach(&mut self, size: Size) {
        let old = self.size.map(|_| (self.document_width(), self.dir_width()));
        let [mut area, mut dir] = self.places_to_keep();
        self.size = Some(size);
        self.area.rows = Some(usize::from(size.height).saturating_sub(CHROME_ROWS));
        if old.map(|(area, _)| area) == Some(self.document_width()) {
            area = None;
        } else {
            self.area.lay_out(Some(self.document_width()));
        }
        if old.map(|(_, dir)| dir) == Some(self.dir_width()) {
            dir = None;
        } else {
            self.dir.lay_out(self.dir_width());
        }
        self.show_again([area, dir]);
        self.settle();
    }

    /// The columns the document is laid out in: the client's width less
    /// the open panes'; 0 while no client is attached.
    pub(crate) fn document_width(&self) -> u16 {
        self.size
            .map_or(0, |size| self.panes.document_width(size.width))
    }

    /// The columns of the document area right of the gutter.
    pub(crate) fn text_columns(&self) -> usize {
        usize::from(self.document_width()).saturating_sub(self.area.gutter)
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
            self.lay_out_in_place(|_| ());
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

    /// What the reader chose for the document of the area
    /// (`view.format`); `None` when nothing was, and `format.auto` decides.
    pub(crate) fn choice(&self) -> Option<bool> {
        self.choices.of(&self.area.document_shown()?.path)
    }

    /// Remembers that the reader chose `enabled` for the document of the
    /// area.
    pub(crate) fn keep_choice(&mut self, enabled: bool) {
        if let Some(document) = self.area.document_shown() {
            self.choices.keep(document.path.clone(), enabled);
        }
    }

    /// What the message slot of the status line shows.
    pub(crate) fn message_shown(&self) -> Option<String> {
        if self.searching {
            return Some(format!("searching{}", crate::status::ellipsis(self.glyphs)));
        }
        self.message.as_deref().map(crate::status::clean)
    }

    /// Sets the message the status line shows, or clears it. One
    /// message at a time. The text is sanitised here, so that the view
    /// never holds a control character it was handed, and again when
    /// drawn.
    pub fn set_message(&mut self, message: Option<String>) {
        self.message = message.as_deref().map(crate::status::clean);
    }

    /// Clears `message` from the status line; another one stays.
    pub(crate) fn take_back(&mut self, message: Option<String>) {
        if self.message == message.as_deref().map(crate::status::clean) {
            self.message = None;
        }
    }

    /// Sets what the mouse is doing, which the status line shows.
    pub(crate) fn set_mouse(&mut self, mouse: Reporting) {
        self.mouse = Some(mouse);
    }

    /// The keys pending, as shown in the status line. The loop sets it
    /// after every key and command.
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

    /// Brings both views back inside their documents and rows: the
    /// area's in the document rows, the directory pane's in the rows
    /// below the pane's title.
    fn settle(&mut self) {
        let Some(size) = self.size else { return };
        let rows = usize::from(size.height).saturating_sub(CHROME_ROWS);
        for (view, rows) in [
            (&mut self.area, rows),
            (&mut self.dir, rows.saturating_sub(1)),
        ] {
            let typed = view.stands_typed();
            view.settle(rows);
            view.still_typed(typed);
        }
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
        self.relayout_keeping(None);
    }

    /// [`ViewState::relayout`], the area keeping the height pass `kept`
    /// ([`DocView::kept`]).
    pub(crate) fn relayout_keeping(&mut self, kept: Option<crate::window::Kept>) {
        let width = self.size.map(|_| self.document_width());
        self.area.lay_out_keeping(width, kept);
        self.dir.lay_out(self.dir_width());
    }

    /// Makes `change` to what the views are laid out from, lays both out
    /// again and puts each back on the place it showed
    /// ([`crate::held`]), scrolled sideways as far as it still can.
    fn lay_out_in_place(&mut self, change: impl FnOnce(&mut Self)) {
        let held = self.places_to_keep();
        change(self);
        self.relayout();
        self.show_again(held);
    }

    /// The places of the area and of the directory pane, to be shown in
    /// their next layout ([`ViewState::show_again`]), which is made with
    /// the sideways scroll of the place.
    pub(crate) fn places_to_keep(&mut self) -> [Option<HeldPlace>; 2] {
        self.note_screen();
        let line = self.line_to_keep();
        let (area, dir) = if self.dir_shown() {
            (None, line)
        } else {
            (line, None)
        };
        [(&mut self.area, area), (&mut self.dir, dir)].map(|(view, line)| {
            let place = view.place_to_keep(line);
            if let Some(place) = &place {
                view.hscroll = place.hscroll();
            }
            place
        })
    }

    /// Puts the views back on the places [`ViewState::places_to_keep`] took.
    pub(crate) fn show_again(&mut self, [area, dir]: [Option<HeldPlace>; 2]) {
        let Ok(rows) = self.doc_rows() else { return };
        if let Some(place) = area {
            self.area.show_again(place, rows);
        }
        if let Some(place) = dir {
            self.dir.show_again(place, rows.saturating_sub(1));
        }
    }

    /// The source line the session has the active view's cursor on, or
    /// will have once it is told of a motion it has not heard of. While a
    /// search is typed the session is at its match, so it is the line the
    /// view has the cursor on.
    pub(crate) fn session_line_now(&self) -> Option<usize> {
        let position = self.active().position()?;
        let elsewhere = stepped(self.reported, Some(position)) || self.active().stands_typed();
        Some(if elsewhere {
            self.active().told_line(position)
        } else {
            self.session_line
        })
    }

    /// The source line that the place to keep over a new layout is counted
    /// from: the session's, but where that is of a place the wheel left.
    fn line_to_keep(&self) -> Option<usize> {
        let left = self.active().told().is_some();
        self.session_line_now().filter(|_| !left)
    }

    /// What the session is to be told of the place shown (`nav.update`), and
    /// has been from now on: a search begins there. The line is the one the
    /// session has if the cursor's row shows it (a table's divider shows the
    /// line above and the line below), else the row's own: the view may have
    /// brought the cursor onto the screen, off the session's line. With it
    /// whether the session has that place already.
    pub(crate) fn tell_place_shown(&mut self) -> Option<(Position, bool)> {
        self.go_back_to_move();
        let position = self.active().position()?;
        let line = self
            .session_line_now()
            .filter(|&line| self.active().cursor_row_shows(line))
            .unwrap_or_else(|| self.active().told_line(position));
        let known = self.reported == Some(position) && self.session_line == line;
        self.reported = Some(position);
        self.session_line = line;
        let shown = self.active();
        // No row of a drawing shows a character of its own, so the cursor
        // mode has none to tell: the session has its place in the line, as
        // without the mode.
        let position = if shown.is_drawn(shown.cursor) {
            position.without_character()
        } else {
            position
        };
        Some((Position { line, ..position }, known))
    }

    /// Lays the block `id` of the active view out in `mode`, the view
    /// staying on the place it showed, with the horizontal scroll at 0.
    pub(crate) fn set_block_mode(&mut self, id: String, mode: BlockMode) -> Result<(), Error> {
        self.active_rows()?;
        self.lay_out_in_place(|view| {
            let shown = view.active_mut();
            shown.options.block_modes.insert(id, mode);
            shown.block_mode_changes += 1;
            shown.hscroll = 0;
        });
        Ok(())
    }

    /// Makes the lines of the active document, or the entries of a list,
    /// wrap or be chopped
    /// (`view.wrap` outside a table or code block), with the horizontal
    /// scroll at 0, the view staying on the place it showed. Kept while
    /// the same revision is shown.
    pub(crate) fn set_document_wrap(&mut self, enabled: bool) -> Result<(), Error> {
        self.active_rows()?;
        self.lay_out_in_place(|view| {
            let shown = view.active_mut();
            shown.options.wrap_lines = enabled;
            shown.hscroll = 0;
        });
        Ok(())
    }

    /// Shows the document area formatted (`view.format`) or as written,
    /// as `made` says it can be, from the left edge, and puts the view
    /// back on the source line it showed: the reader asked for other
    /// rows, so this is not a place to keep ([`crate::held`]). When the
    /// rows stay as they are, so does the view.
    pub(crate) fn set_document_format(
        &mut self,
        asked: bool,
        made: &pathlamp_core::Format,
    ) -> Result<(), Error> {
        let rows = self.doc_rows()?;
        let place = self.area.cursor_place();
        let (shown, renewed) = (self.area.options.format.clone(), self.area.format_renewed);
        self.area.choose_format(asked, made);
        if self.area.options.format == shown {
            // A plan that is made after a reload still is.
            self.area.format_renewed = renewed && self.area.format_pending.is_some();
            return Ok(());
        }
        self.area.hscroll = 0;
        self.relayout();
        self.area.held = None;
        if let Some((position, offset)) = place {
            // The top of a source line the cursor is on is not the place
            // to keep when the line gives many rows (or fewer): the
            // cursor's row is.
            let top_line =
                (position.rows.top_line != position.line).then_some(position.rows.top_line);
            self.area
                .show_place(position.line, Some(offset), top_line, rows);
        }
        Ok(())
    }

    /// Shows the markdown document of the area as it is `written` or
    /// rendered, from the left edge and on the place it showed, or on the
    /// screen it was left on when the reader has not moved since
    /// ([`crate::written`]). The record view ends, the focused link stays.
    /// When it is shown so already, nothing changes.
    pub(crate) fn set_document_written(&mut self, written: bool) -> Result<(), Error> {
        let rows = self.doc_rows()?;
        let margin = self.effective_margin(rows);
        if self.area.written == written {
            return Ok(());
        }
        self.note_screen();
        let glyphs = self.glyphs;
        let shown = &mut self.area;
        let before = shown.before_switch();
        let stands = shown.stands_switched();
        let focus = shown.focus.take();
        let Some(Other {
            document,
            drawings,
            drawn_for,
            kept,
            left,
            ..
        }) = shown.put_aside(rows)
        else {
            return Ok(());
        };
        // The links are the same, by the same ids, so their URIs stay.
        shown.written = written;
        show_document!(shown, document, glyphs);
        shown.take_drawings(drawings, drawn_for);
        let kept = kept.zip(shown.shown.as_deref());
        let kept = kept.map(|(kept, document)| {
            // Blocks were opened or closed meanwhile.
            kept.but_drawings(document, &shown.options.drawings)
        });
        // From the top: how far down the place is in the new rows is not
        // known, and the old rows would have too much of it measured.
        shown.restart();
        let left = left.filter(|_| stands);
        shown.hscroll = left.as_ref().map_or(0, Left::hscroll);
        self.relayout_keeping(kept);
        if !left.is_some_and(|left| self.area.show_left_by_switch(&left, rows)) {
            if self.area.hscroll > 0 {
                self.area.hscroll = 0;
                self.relayout();
            }
            if let Some(before) = before {
                self.area.show_switched(&before, rows, margin);
            }
        }
        self.area.switched = Some(self.area.anchor());
        self.area.focus = focus;
        if !self.dir_shown() {
            // The rows the session has are those of the other view, and its
            // line may be one that had no row there.
            let now = self.area.position().map(|now| self.area.told_line(now));
            let told = self.reported.filter(|_| now == Some(self.session_line));
            self.reported = told.map(Position::rows_untold);
            self.screens.place_told();
        }
        Ok(())
    }

    /// [`Self::set_document_format`] for the end of the job that made
    /// the plan. After a reload the reader asked for nothing: the view
    /// stays on its place, the one it had before the reload unless the
    /// reader has moved since. So does the selection.
    pub(crate) fn resume_document_format(
        &mut self,
        asked: bool,
        made: &pathlamp_core::Format,
    ) -> Result<(), Error> {
        let free_end = self.area.free_end();
        self.area.keep_press();
        if self.area.format_renewed {
            self.doc_rows()?;
            self.lay_out_in_place(|view| view.area.choose_format(asked, made));
        } else {
            self.set_document_format(asked, made)?;
        }
        if let Some(free_end) = free_end {
            self.area.put_free_end(free_end, false);
        }
        Ok(())
    }

    /// Scrolls the active view sideways to `target` columns, or as far
    /// as the lines reach; a wrapping document is laid out chopped
    /// while the offset is above 0 and wrapped again at 0, the view
    /// staying on the place it showed. Returns the offset.
    pub(crate) fn scroll_sideways(&mut self, target: usize) -> usize {
        let (offset, again) = self.sideways(target);
        if again {
            self.lay_out_in_place(|view| view.active_mut().hscroll = offset);
        } else {
            self.active_mut().scroll_held(offset);
        }
        self.active().hscroll
    }

    /// [`Self::scroll_sideways`] for a caller that puts the view on its
    /// place after. Whether the lines were laid out again.
    pub(crate) fn lay_out_sideways(&mut self, target: usize) -> bool {
        let (offset, again) = self.sideways(target);
        self.active_mut().hscroll = offset;
        if again {
            self.relayout();
        }
        again
    }

    /// The sideways scroll the active view has when asked for `target`,
    /// and whether its lines are laid out again for it.
    fn sideways(&mut self, target: usize) -> (usize, bool) {
        let shown = self.active_mut();
        let offset = shown.hscroll_within(target);
        let again = shown.chops_at(offset) != shown.chops();
        (offset, again)
    }

    /// Lays both views out joining soft breaks or not
    /// (`view.join_lines`), when that changes, each on the place it
    /// showed ([`ViewState::lay_out_in_place`]).
    pub(crate) fn set_join_lines(&mut self, join: bool) {
        if self.area.options.join_lines == join {
            return;
        }
        self.lay_out_in_place(|view| {
            view.area.options.join_lines = join;
            view.dir.options.join_lines = join;
        });
    }

    /// Lays both views out with tab stops every `width` columns
    /// (`tabs.width`), when that changes, each on the place it showed. A
    /// document that has a tab width of its own keeps it.
    pub(crate) fn set_tab_width(&mut self, width: usize) {
        if self.area.options.tab_width == width {
            return;
        }
        self.lay_out_in_place(|view| {
            view.area.options.tab_width = width;
            view.dir.options.tab_width = width;
        });
    }

    /// Lays the area out with the change marks `marks` (none: no mark
    /// column), on the place it showed.
    pub(crate) fn set_area_marks(&mut self, marks: Option<crate::marks::FileMarks>) {
        self.lay_out_in_place(|view| view.area.marks = marks);
    }

    /// Lays both views out with the line-number gutter on or off
    /// (`view.line_numbers`), when that changes, each on the place it
    /// showed.
    pub(crate) fn set_line_numbers(&mut self, numbered: bool) {
        if self.area.numbered == numbered {
            return;
        }
        self.lay_out_in_place(|view| {
            view.area.numbered = numbered;
            view.dir.numbered = numbered;
        });
    }

    /// Lays both views out wrapping the lines of source and text
    /// documents or not (`view.wrap`), when that changes, each on the
    /// place it showed. A list of results stays as it is.
    pub(crate) fn set_wrap_lines(&mut self, wrap: bool) {
        if self.area.wrap_default() == wrap && self.dir.wrap_default() == wrap {
            return;
        }
        self.lay_out_in_place(|view| {
            for view in [&mut view.area, &mut view.dir] {
                view.wrap_default = Some(wrap);
                if !view.results {
                    view.options.wrap_lines = wrap;
                }
            }
        });
    }

    /// Lays both views out with code blocks numbered or not
    /// (`view.code_line_numbers`), when that changes, each on the place
    /// it showed.
    pub(crate) fn set_code_line_numbers(&mut self, numbered: bool) {
        if self.area.options.code_line_numbers == numbered {
            return;
        }
        self.lay_out_in_place(|view| {
            view.area.options.code_line_numbers = numbered;
            view.dir.options.code_line_numbers = numbered;
        });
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

/// Whether the cursor of a view at `position` was moved since the session
/// was told of `told`: the top alone differs after a new layout too.
pub(crate) fn stepped(told: Option<Position>, position: Option<Position>) -> bool {
    let cursor = |p: Position| (p.line, p.offset, p.hscroll);
    told.map(cursor) != position.map(cursor)
}

/// What [`follow`] reads of the session's current document before it
/// knows whether the document is to be laid out.
pub(crate) struct Current {
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) revision: u64,
    edition: Edition,
    /// The kind as the protocol names it.
    kind: String,
}

impl Current {
    /// [`is_generated`] of the document.
    pub(crate) fn is_generated(&self) -> bool {
        generated(&self.kind)
    }
}

/// The kind of `document` as the protocol names it.
fn kind_of(document: &pathlamp_core::Document) -> String {
    let kind = serde_json::to_value(document.kind).ok();
    let name = kind.as_ref().and_then(Value::as_str);
    name.unwrap_or_default().to_owned()
}

fn generated(kind: &str) -> bool {
    matches!(kind, "directory" | "help")
}

/// Whether `document` is made by the session, which says itself what line is
/// current when it makes it anew: a listing or the help.
pub(crate) fn is_generated(document: &pathlamp_core::Document) -> bool {
    generated(&kind_of(document))
}

/// Brings the view up to date with the session's current location: if
/// its generation (`Session::generation`) differs from the one the view last
/// showed, the session's current document is laid out in the active view and its top and cursor are put at the location;
/// with no current document the view is empty. Otherwise the view is
/// untouched. The document itself belongs to the session (`doc.open`).
/// A document the area shows already, in the same edition and with the
/// same change marks, keeps its layout: only the top and the cursor move
/// (and the link hints and focus end, as at a layout), so a search on a
/// long document does not lay it out at every key.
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
/// highlighting is started ([`crate::toc::refresh`]).
///
/// Nothing is followed while the view waits for the match being typed in a
/// reloaded text ([`crate::search_mode::waits`]).
///
/// # Panics
///
/// When `session` was built without [`register`].
pub fn follow(session: &mut Session) {
    if crate::search_mode::waits(session) {
        return;
    }
    let generation = session.generation();
    let last = view_state(session).shown;
    if last == Some(generation) {
        return;
    }
    if view_state(session).panes.is_open(crate::history::NAME) {
        let list = session.dispatch("nav.history", json!({})).ok();
        view_state(session).history.load(list.as_ref());
    }
    // The session is where the reader's cursor is, which the wheel may have
    // left.
    let screen = view_state(session).leave_screen();
    // A line typed in the search prompt leaves no place.
    if !view_state(session).active().stands_typed() {
        view_state(session).note_screen();
    }
    let once = last.is_some_and(|last| session.moved_generation() == last + 1);
    let entry = view_state(session).search.entry();
    let document = session.current_plain().zip(session.current_edition());
    let current = document.map(|(d, edition)| Current {
        id: d.id.clone(),
        path: d.path.clone(),
        revision: d.revision,
        edition,
        kind: kind_of(d),
    });
    let leaves = current
        .as_ref()
        .is_some_and(|c| c.is_generated() && view_state(session).area.id() != Some(c.id.as_str()));
    if leaves {
        crate::away::depart(session, entry, once);
    }
    let mut moved = crate::search_mode::classify(session);
    if let Some(current) = &current {
        crate::search_mode::took_over_reload(session, moved.as_mut(), current);
    }
    let typed_at = current
        .as_ref()
        .and_then(|current| crate::search_mode::over_reload(session, moved, current));
    let generation = session.generation();
    // Whether a command moved the location since the view last caught up:
    // a reload does not, and a jump after it in the same catch-up (the
    // jump of `user.follow`, two moves of one command) is shown as the
    // jump alone, also one to the line the cursor was on.
    let moved_generation = session.moved_generation();
    let jumped = view_state(session).moved_since_shown(moved_generation);
    if jumped {
        view_state(session).go_back();
    }
    let back = crate::search_mode::is_back(session, moved);
    // The place of before the search, as the session had it.
    let given_back = back
        && moved
            .and_then(|moved| moved.origin)
            .zip(current.as_ref())
            .is_some_and(|(origin, current)| origin.is_in(current.revision));
    let here = crate::away::location(session);
    let root = current
        .as_ref()
        .filter(|c| c.kind == "directory")
        .and_then(|c| session.dispatch("fs.root", json!({ "path": c.path })).ok())
        .and_then(|answer| answer["root"].as_str().map(std::path::PathBuf::from));
    let location = session.current_location();
    let mut line = location.map_or(1, |l| l.pos.line);
    let mut offset = location.map(|l| l.pos.offset);
    let top_line = location.and_then(|l| l.view.as_ref()).map(|v| v.top_line);
    let left_at = location.and_then(|l| l.view.as_ref()).map(|v| Rows {
        top_line: v.top_line,
        top_row: v.top_row.unwrap_or(0),
        cursor_row: v.cursor_row,
    });
    let restored = location.and_then(|l| l.view.as_ref()).map(|v| v.hscroll);
    let mut hscroll = restored.unwrap_or(0);
    let mut at = location.map_or((1, 1), |l| (l.pos.line, l.pos.col));
    let start = session.search_start().or(location).map(|l| l.pos);
    let gone_to = crate::far_hit::Hit::gone_to(session);
    let hit = gone_to.filter(|_| jumped);
    if hit.is_some() {
        let before = crate::far_hit::scrolled_before(session, moved, current.as_ref());
        hscroll = before.unwrap_or(hscroll);
    }
    let mut kept = None;
    let mut placed = false;
    let mut held = None;
    let mut on_text = false;
    // The text of a reload before it, where the cursor was in it, and the
    // line `held` is counted from.
    let mut was = None;
    let mut untold = false;
    // Whether the view shows other rows than it told, on the place it told.
    let mut rows_moved = false;
    // Whether the screen was kept, in rows the location may not say.
    let mut stayed = false;
    let generated = current.as_ref().is_some_and(Current::is_generated);
    let mut searched_from = None;
    let mut began = None;
    let mut free_end = None;
    let marks = current
        .as_ref()
        .and_then(|c| crate::marks::wanted(session, Some(&c.path), Some(c.edition)));
    let view = view_state(session);
    view.shown = Some(generation);
    let mut told = view.reported;
    let mut session_line = view.session_line;
    if root.is_some() {
        view.project_root = root;
    }
    let kind_is = |name: &str| current.as_ref().is_some_and(|c| c.kind == name);
    view.dir_current = kind_is("directory");
    view.results_current = kind_is("results");
    if let Some(current) = &current {
        crate::dir_pane::follow_focus(view, &current.id);
    }
    view.away.aside = kind_is("help") || view.dir_shown();
    let entry = view.search.entry().unwrap_or(0);
    // The way back from the directory pane or the help ends the place
    // left there, whether it leads to it or not.
    let mut left = (!view.away.aside).then(|| view.away.left.take()).flatten();
    // Back from the directory pane the area stands on the place still:
    // no jump, but maybe a reload it has not seen.
    let edition = current.as_ref().map(|c| c.edition);
    let shows = view.area.id() == current.as_ref().map(|c| c.id.as_str());
    let mut came_from = left
        .take_if(|left| left.kept.is_none())
        .filter(|left| shows && left.is_at(entry, &here, edition, once));
    let jumped = jumped && came_from.is_none();
    let stands = came_from.as_ref().is_some_and(|left| left.is_of(edition));
    if let Some((left, now)) = came_from.as_ref().zip(view.area.position()) {
        told = Some(left.told(now));
        session_line = left.line;
        moved = None;
    }
    if kind_is("help") && view.area.id() != current.as_ref().map(|c| c.id.as_str()) {
        view.put_aside();
    }
    // A move within the document the area shows, in the edition it
    // shows and with its change marks (a search as it is typed, `n`, a
    // mark): the layout and its height pass stay, and only the place
    // changes, after what a layout ends. Laying a long document out
    // anew at such a move cost each key typed
    // into `/` most of a second.
    let still = stands
        || current.as_ref().is_some_and(|c| {
            let shown = view.active();
            !view.dir_shown()
                && shown.id() == Some(c.id.as_str())
                && shown.edition() == Some(c.edition)
                && !shown.record
                && shown.marks == marks
        });
    let document = if still {
        None
    } else {
        session.current_document()
    };
    // Back from the help the place was put aside.
    let mut again = None;
    let returned = left.filter(|_| document.is_some()).and_then(|mut left| {
        let (place, text) = left
            .kept
            .take()
            .filter(|_| left.is_at(entry, &here, edition, once))?;
        let same = left.is_of(edition);
        Some((left, place, text, same))
    });
    // The text shown is the new document's too: it has been parsed.
    let parsed = current
        .as_ref()
        .zip(document.as_ref())
        .is_some_and(|(c, d)| {
            let shown = view_state(session).active();
            shown.id() == Some(c.id.as_str())
                && shown.edition() != Some(c.edition)
                && shown
                    .shown
                    .as_ref()
                    .is_some_and(|shown| shown.text.is_same(&d.text))
        });
    // A reload of a document to be formatted has its plan made again; the
    // reader's choice holds when the text was no data meanwhile.
    let renewed = current
        .as_ref()
        .filter(|c| {
            let view = view_state(session);
            let shown = view.active();
            !parsed
                && view.choices.of(&c.path).unwrap_or(shown.format_asked)
                && shown.id() == Some(c.id.as_str())
                && shown.edition() != Some(c.edition)
        })
        .map(|_| session.format());
    // A markdown document is shown as the reader chose, whatever was shown
    // since, and in every edition.
    let written = current.as_ref().is_some_and(|c| {
        c.kind == "markdown" && view_state(session).choices.of(&c.path) == Some(false)
    });
    // A document shown before has the drawings it had, before its place is
    // looked for.
    let (drawings, drawn_for) = match &document {
        Some(document) if !generated && !written => {
            crate::drawings::known(session, document, marks.is_some())
        }
        _ => Default::default(),
    };
    // A document that is not the one shown, or has been parsed now, starts as
    // the reader chose for it, else as `format.auto` says.
    let started = current
        .as_ref()
        .filter(|c| {
            let another = view_state(session).active().id() != Some(c.id.as_str());
            c.kind != "directory" && (another || parsed)
        })
        .map(|_| crate::format::start(session));
    // What the searches have done, and the match the last one led to, if the
    // view has not seen that and nothing has moved the location since. Where
    // nothing is drawn nothing is opened.
    let trail = session.search_trail();
    let new = view_state(session).area.opened.is_led(&trail);
    let led = (new && trail.led == Some(moved_generation) && !written).then_some(trail.led_to);
    let led = led.filter(|_| crate::drawings::are_wanted(session));
    let led = led.and_then(|at| crate::drawings::drawable_at(session, document.as_deref(), at));
    let mut looked = None;
    let view = view_state(session);
    let in_area = !view.dir_shown();
    if !in_area {
        view.area.opened.advance(trail, None);
    }
    let reason = view.area.format_invalid.clone();
    match current {
        Some(current) => {
            let glyphs = view.glyphs;
            let (is_directory, is_results) = (view.dir_current, view.results_current);
            let shown = view.active_mut();
            // A reload is the same document in another edition; so is a
            // file closed and opened again behind the directory pane.
            let same = shown.id() == Some(current.id.as_str());
            let revised = same && shown.edition() != Some(current.edition);
            let another = !same;
            if another {
                if !shown.options.block_modes.is_empty() {
                    shown.options.block_modes.clear();
                    shown.block_mode_changes += 1;
                }
                // Whatever the option `view.wrap` says, a directory
                // document starts cut (one row to an entry), and a list of
                // results wrapped.
                shown.options.wrap_lines = is_results || (shown.wrap_default() && !is_directory);
                shown.reset_format();
                shown.press = None;
                if let Some(Some(made)) = &started {
                    shown.renew_format(made);
                }
                // A place come back to is kept over the job that makes its
                // plan again, as over a reload.
                let back_to = returned.is_some() || left_at.is_some();
                shown.format_renewed = back_to && shown.format_pending.is_some();
                if let Some((left, place, text, same)) = returned {
                    hscroll = place.hscroll();
                    shown.text = Some(text);
                    if same {
                        again = Some(place);
                    } else {
                        let lines = place.line.cast_signed() - left.line.cast_signed();
                        held = Some((place.held, lines));
                    }
                    came_from = Some(left);
                }
            } else if revised {
                // The screen as the reader left it, before the layout goes.
                if parsed {
                    free_end = shown.free_end();
                    shown.keep_press();
                }
                if !jumped {
                    // A motion in the same catch-up as the reload was made
                    // in the text the view shows still, and the session has
                    // not heard of it: it is the reader's last, wherever
                    // the session found its own location again. (The top
                    // alone differs after a resize too; `held_place` has
                    // it.) A directory listed again and a help made again
                    // say themselves what line is current.
                    let position = shown.position();
                    let same = told
                        .zip(position)
                        .filter(|(told, position)| told.same_place(*position));
                    untold = told.is_some() && same.is_none();
                    rows_moved = same.is_some_and(|(told, position)| !told.same_lines(position));
                    if rows_moved {
                        hscroll = shown.hscroll;
                    }
                    let stepped = same.is_none() && stepped(told, position);
                    let elsewhere = untold && stepped && !current.is_generated();
                    let moved_to = typed_at.map(|stays| stays.at).or_else(|| {
                        let document = document.as_ref().filter(|_| elsewhere)?;
                        shown.re_anchored(document)
                    });
                    if let Some(pos) = moved_to {
                        (line, offset, at) = (pos.line, Some(pos.offset), (pos.line, pos.col));
                        hscroll = shown.hscroll;
                    }
                    // Counted from the line that is found again.
                    let from = position
                        .filter(|_| stepped || moved_to.is_some())
                        .map_or(session_line, |position| shown.told_line(position));
                    // In the cursor mode the session is at the start of a
                    // drawing's code, wherever in it the place is held.
                    let on_drawing = shown.column.is_some() && shown.is_drawn(shown.cursor);
                    held = match shown.standing().filter(|_| !on_drawing) {
                        Some(place) => {
                            hscroll = place.hscroll();
                            // The session may have been told another line
                            // of the same row since (a table's divider).
                            Some((place.held, place.line.cast_signed() - from.cast_signed()))
                        }
                        None => shown.held_place(from).map(|held| (held, 0)),
                    };
                    let old = shown.shown.as_ref().map(|old| old.text.clone());
                    let at = old.zip(shown.text_at_cursor());
                    let counted = held.map(|(_, lines)| from.saturating_add_signed(lines));
                    was = at.zip(counted);
                    on_text = if shown.column.is_some() {
                        shown.column_place().is_some_and(|place| place.drawn)
                    } else {
                        typed_at.is_some() && shown.draws_text_at_cursor()
                    };
                } else if let Some(origin) = shown.search_origin(moved, back) {
                    began = Some(origin);
                } else if shown.keep_for_search(moved).is_some() {
                    // A search in the cursor mode starts from the screen,
                    // which is shown in the new text first.
                    let pos = document.as_ref().and_then(|d| shown.re_anchored(d));
                    let hscroll = shown.hscroll;
                    let from = shown.position().map(|position| shown.told_line(position));
                    let held = from.and_then(|from| shown.held_place(from));
                    searched_from = pos.zip(held).map(|from| (from, hscroll));
                }
                if let Some(made) = started
                    .as_ref()
                    .and_then(Option::as_ref)
                    .or(renewed.as_ref())
                {
                    shown.renew_format(made);
                    shown.format_renewed = shown.format_pending.is_some();
                }
                // Block ids are index paths: a mode stays with its id
                // for as long as the new text has a block of it.
                if !shown.options.block_modes.is_empty() {
                    let mut ids = std::collections::HashSet::new();
                    let blocks = document.as_ref().map_or(&[][..], |d| &d.blocks[..]);
                    let mut stack: Vec<_> = blocks.iter().collect();
                    while let Some(block) = stack.pop() {
                        ids.insert(block.id.clone());
                        stack.extend(block.children.iter());
                    }
                    shown.options.block_modes.retain(|id, _| ids.contains(id));
                }
                // It has its places in the text, which is the same.
                if !parsed {
                    shown.selection = None;
                    shown.press = None;
                }
                placed = shown.column.is_some() && !jumped;
            } else {
                began = shown.search_origin(moved, back);
                kept = shown.keep_for_search(moved);
            }
            // A jump leaves the cursor mode, and its selection with it;
            // a search within the document, and a reload, do not.
            let stays = placed || kept.is_some() || began.is_some() || searched_from.is_some();
            if another || (shown.column.is_some() && !stays) {
                shown.selection = None;
                if stands {
                    shown.end_column();
                } else {
                    shown.column = None;
                }
            }
            if in_area {
                if another {
                    shown.opened.forget();
                } else if let Some(new) = document.as_ref().filter(|_| revised) {
                    shown.reopen_in(new);
                }
                let stood = (still && led.is_some()).then(|| shown.stood());
                looked = Some((shown.opened.advance(trail, led), stood));
            }
            match document {
                Some(document) => {
                    let document = shown.take_document(document, written);
                    let old = shown.shown.clone();
                    show_document!(shown, document, glyphs);
                    // Mostly the last of it but the session's.
                    pathlamp_core::drop_aside(old);
                    shown.take_drawings(drawings, drawn_for);
                    shown.restart();
                    shown.identity = Some((current.id, current.edition));
                    shown.path = Some(current.path);
                    shown.marks = marks;
                }
                None => {
                    shown.focus = None;
                    shown.hints = None;
                    if !stands {
                        shown.placed = None;
                    }
                }
            }
            if another {
                // A question is about a link of the document left.
                view.question = None;
            }
        }
        None => {
            view.active_mut().clear();
            if in_area {
                view.area.opened.advance(trail, None);
            }
            view.question = None;
        }
    }
    if still {
        view.dir.lay_out(view.dir_width());
    } else {
        view.relayout();
    }
    let rows = view.active_rows().ok();
    let mut lead = crate::opened::Lead::default();
    let looked = looked.zip(rows).map(|((looked, stood), rows)| {
        let going = crate::opened::Going {
            moved: &mut moved,
            began: &mut began,
            kept: &mut kept,
            start,
        };
        lead = view.follow_opened(&looked, stood, going, rows);
        looked
    });
    if let (Some(rows), Some((origin, hscroll)), Some(start)) = (rows, began, start) {
        let again = view.lay_out_sideways(hscroll);
        if back || again || lead.changed || !view.active().counts(&origin) {
            let origin = if view.area.opened.has_more() {
                // The rows it is counted in are those without what the search
                // has opened.
                view.show_place_of(origin, start, hscroll, rows)
            } else {
                view.show_origin(origin, start, hscroll, rows)
            };
            if let Some(moved) = &mut moved {
                moved.origin = Some(origin);
            }
            // The cursor mode was turned on since: the session is told its
            // character. Turned off, it leaves the session where it is, and
            // only the rows are told, which the mode's place did not have.
            untold |= !origin.has_column() && view.active().column.is_some();
            rows_moved |= origin.has_column() && view.active().column.is_none();
            kept = view.active().keep_for_search(moved);
        }
    }
    if let Some(rows) = rows.filter(|_| !back && !stands) {
        if let Some(((pos, from), hscroll)) = searched_from {
            view.lay_out_sideways(hscroll);
            let shown = view.active_mut();
            shown.show_held(pos.line, Some(pos.offset), from, rows);
            kept = shown.keep_for_search(moved);
        }
        let left_on = left_at.map_or_else(Vec::new, |at| view.left_on(line, at));
        if again.is_none() && held.is_none() {
            hscroll = LeftOn::sideways(&left_on, hscroll, view.active());
        }
        // A search that keeps the mode lands on rows of the layout it
        // left, so the document is laid out in that shape first (chopped
        // if the view was scrolled sideways) and scrolled to where the
        // search wants it once it has landed.
        let shape = kept
            .as_ref()
            .map_or(hscroll, crate::search_mode::Kept::hscroll);
        view.lay_out_sideways(shape);
        let shown = view.active_mut();
        if let Some(place) = again {
            shown.hscroll = hscroll;
            shown.show_again(place, rows);
            // The cursor mode ended when the document was left.
            shown.come_back();
        } else if let Some((mut held, lines)) = held {
            // A listing or a help made anew has a location without a view.
            stayed = left_at.is_some() || generated;
            // The column cursor of a reloaded document stays on.
            let pos = pathlamp_text::Pos {
                offset: offset.unwrap_or(0),
                line: at.0,
                col: at.1,
            };
            shown.hscroll = hscroll;
            let from = line.saturating_add_signed(lines);
            // The cursor mode ended when the document was left: the place
            // is the one of a reload in the mode, and then it ends.
            let ended = came_from.as_ref().is_some_and(|left| left.in_cursor_mode)
                && shown.column.is_none();
            // A line typed with the mode off left the cursor on a text, the
            // match's: it is found as a character of the mode is.
            let typed_off = on_text && shown.column.is_none();
            if ended {
                shown.column = Some(pos.offset);
                on_text = held.on_character;
            } else if typed_off {
                shown.column = Some(pos.offset);
            } else if shown.column.is_none() {
                // It ended before: the row is the place, `pos` is in its line.
                held.on_character = false;
            }
            let (texts, counted) = was.unzip();
            let character = |shown: &DocView| {
                let texts = texts.zip(shown.shown.as_ref());
                texts.map_or(Character::At(pos.offset), |((old, at), new)| {
                    let places = pathlamp_nav::ReAnchor::new(&old, &new.text, &[], &[]);
                    Character::of(&places, at)
                })
            };
            let was = (counted.unwrap_or(from), character);
            shown.show_reloaded(held, from, pos, on_text, was, rows);
            if typed_off {
                shown.end_column();
            }
            if came_from.is_some() && shown.column.is_some() {
                shown.come_back();
                untold |= shown.cursor_source_line() != Some(line);
            }
        } else {
            // A jump, also one to where the view stands, ends the place.
            if let Some((at, offset)) = left_at.zip(offset) {
                shown.show_left(line, offset, at, &left_on, rows);
                // On another screen it is in other rows. A character left
                // stays one: it says its row on any screen.
                stayed = at.cursor_row.is_some();
            } else {
                shown.show_place(line, offset, top_line, rows);
                let top = looked.as_ref().zip(lead.top);
                let top = top.and_then(|(looked, top)| shown.top_kept(looked, top, rows));
                match (top, &mut kept) {
                    (Some(top), Some(kept)) => kept.keep_top(top),
                    (Some(top), None) => {
                        let cursor = shown.global_cursor();
                        shown.settle_at(top, cursor, rows);
                    }
                    (None, _) => {}
                }
            }
            if placed {
                shown.place_column(at.0, at.1);
                shown.settle(rows);
            }
        }
        if let Some(kept) = kept {
            let wanted = view
                .active_mut()
                .land(kept, hscroll, at, top_line.is_some(), rows);
            view.scroll_sideways(wanted);
            view.active_mut().held = None;
            // The screen stayed where the match was on it. A line being
            // typed has no place yet.
            stayed = moved.is_some_and(|moved| !moved.typing);
        }
        if let Some(hit) = hit {
            view.bring_into_view(hit, rows);
            // The location does not say how the view is scrolled for it.
            let typing = moved.is_some_and(|moved| moved.typing);
            stayed |= !typing && view.active().hscroll != restored.unwrap_or(0);
        }
    }
    if let Some(free_end) = free_end {
        view.active_mut().put_free_end(free_end, jumped);
    }
    if view.area.format_invalid != reason {
        view.take_back(reason);
    }
    if let Some(Some(
        made @ (pathlamp_core::Format::Invalid { .. } | pathlamp_core::Format::TooLong { .. }),
    )) = &started
    {
        view.set_message(Some(crate::format::invalid_message(made)));
    }
    crate::search_mode::give_back(session);
    let view = view_state(session);
    // The session is told the line the cursor is on instead of a blank one
    // that has no row. A search goes on from its match, wherever that is, and
    // one given up gives the place back as it was.
    let searches = given_back
        || moved.is_some_and(|moved| moved.typing)
        || gone_to.is_some_and(|hit| view.active().is_on_line(hit, line));
    let beside = rows.is_some() && !searches && view.active().is_beside_blank(line);
    // Rendered, blank lines alone have no row, and the view no place to report.
    let rowless = beside && view.active().layout.lines.is_empty();
    if beside {
        untold = true;
        // The place is counted from the blank line, which may get a text.
        let shown = view.active_mut();
        (shown.held, shown.placed) = (None, None);
    }
    // A place the session does not know is left for the client to report.
    let shown = view.active().position();
    view.reported = match came_from.filter(|_| stands || again.is_some()) {
        Some(left) => shown.map(|now| left.told(now)),
        None => shown.filter(|_| !untold).map(|now| {
            let known = !rows_moved && (!stayed || left_at == Some(now.rows));
            if known { now } else { now.rows_untold() }
        }),
    };
    view.session_line = if rowless { 1 } else { line };
    view.screens.place_told();
    if rowless {
        let _ = session.dispatch("nav.update", json!({ "line": 1 }));
    }
    crate::search_mode::keep_typed(session, moved, jumped, typed_at.is_some());
    if let (Some(rows), true) = (rows, typed_at.is_some_and(|stays| stays.shows))
        && view_state(session).active().shows_match(rows) == Some(false)
    {
        crate::search_mode::type_again(session);
    }
    if let Some(screen) = screen.filter(|_| !jumped) {
        view_state(session).show_screen(screen);
    }
    crate::away::agree(session);
}

/// Lays the area's document out again from the session's current
/// one, which has more links woven in ([`crate::implicit`]): the top
/// line, the cursor line, the horizontal scroll, the column cursor, the
/// selection and the focused link stay; the hints end.
///
/// # Panics
///
/// When `session` was built without [`register`].
pub(crate) fn reweave(session: &mut Session) {
    let area = &view_state(session).area;
    let written = area.written;
    // The session's, whichever way it is shown.
    let old = if written {
        area.other.as_ref().map(|other| other.document.clone())
    } else {
        area.shown.clone()
    };
    // The same document with the same links woven in lays out the same:
    // laying out a large document again took seconds in a debug build.
    // Mostly it is the very one, which costs no look into it.
    let Some(document) = session.current_document() else {
        return;
    };
    let is_shown = |old: &std::sync::Arc<pathlamp_core::Document>| {
        std::sync::Arc::ptr_eq(old, &document) || *old == document
    };
    if old.as_ref().is_some_and(is_shown) {
        return;
    }
    let view = view_state(session);
    let glyphs = view.glyphs;
    let rows = view.active_rows().ok();
    let (top, cursor) = (view.area.global_top(), view.area.global_cursor());
    // The layout lines down to the screen's last and the cursor's, which
    // is what the view is put back on; a window measures them, never
    // the whole of a large document. It is counted to the end of the
    // block that holds `reach`, which is exact whatever the height pass
    // measured past it: `lines_upto` is only some count past `reach`,
    // which differed for no reason and slid the window twice.
    let reach = top.max(cursor).saturating_add(rows.unwrap_or(0));
    let before = view.area.lines_through(reach);
    let hscroll = view.area.hscroll;
    let line = view.line_to_keep().filter(|_| !view.dir_shown());
    let held = view.area.place_to_keep(line);
    // The focused link stays if the document still has it, however far
    // the view is from it: links come from the document, not the window.
    let focus = view
        .area
        .focus
        .clone()
        .filter(|id| document.links().any(|link| &link.id == id));
    let began = view.origin_rows();
    // The height pass stays, but for the blocks the links fall in:
    // measuring every block above a reader far down again took seconds
    // in a debug build. As it is written no link changes a row.
    let kept = old.as_deref().and_then(|old| {
        if !written {
            view.area.bring_relinked(old, &document);
            return view.area.kept(old, &document);
        }
        let same = old.text.text() == document.text.text();
        same.then(|| view.area.kept_as_is()).flatten()
    });
    let document = view.area.take_document(document, written);
    show_document!(view.area, document, glyphs);
    view.relayout_keeping(kept);
    view.recount_origin(began);
    let shown = &mut view.area;
    shown.focus = focus;
    if shown.lines_through(reach) == before {
        shown.place(top, cursor);
    } else if let (Some(rows), Some(held)) = (rows, held) {
        shown.show_again(held, rows);
    }
    shown.hscroll = 0;
    if hscroll > 0 {
        shown.hscroll = shown.hscroll_within(hscroll);
    }
    view.reported = view.active().position();
    // The view held the last of the replaced document but this.
    pathlamp_core::drop_aside(old);
}

/// `written`, a document as it is written, with the links of `document`,
/// which has the same text. `None` when something else holds it too.
fn relinked(
    mut written: std::sync::Arc<pathlamp_core::Document>,
    document: &pathlamp_core::Document,
) -> Option<std::sync::Arc<pathlamp_core::Document>> {
    pathlamp_core::relink(std::sync::Arc::get_mut(&mut written)?, document);
    Some(written)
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
    let wrap = session
        .dispatch("config.get", json!({ "name": "view.wrap" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    view_state(session).set_wrap_lines(wrap);
    crate::format::follow_auto(session);
    let tab_width = session
        .dispatch("config.get", json!({ "name": "tabs.width" }))
        .ok()
        .and_then(|value| value.as_u64())
        .and_then(|width| usize::try_from(width).ok())
        .unwrap_or(LayoutOptions::default().tab_width);
    view_state(session).set_tab_width(tab_width);
}

pub(crate) fn view_state(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Renders the view at `size`: the breadcrumbs bar on the first row, the
/// layout lines from the top line on, one per row between it and the
/// status line, each run in its class's style
/// (the cursor line with its overlay on top: `cursor.line`, or
/// `cursor.entry` on a listing's entry), and the
/// status line on the last row. Pure: the same state gives the same
/// buffer, whichever client draws it.
pub fn render(view: &ViewState, size: Size) -> Buffer {
    render_screen(view, size).buffer
}

/// The view at `size` as [`render`] renders it, with the cells of each
/// link's runs marked with the link's candidate URI, and with the parts of
/// pictures that are seen: what a client presents.
pub fn render_screen(view: &ViewState, size: Size) -> Screen {
    let mut screen = Screen::empty(Rect::new(0, 0, size.width, size.height));
    if size.height > 0 {
        crate::breadcrumbs::draw(view, &mut screen.buffer, 0);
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
    for placement in body.pictures() {
        screen.show_picture(Placement {
            y: placement.y + 1,
            ..placement.clone()
        });
    }
    screen
}

/// The screen below the breadcrumbs bar: the panes and the document on
/// all rows but the last, the status line on the last.
fn render_body(view: &ViewState, size: Size) -> Screen {
    let mut screen = Screen::empty(Rect::new(0, 0, size.width, size.height));
    let rows = size.height.saturating_sub(1);
    let overlay = crate::cursor::row_overlay(view);
    // The focused link is its `link` class, reversed.
    let focused = Style {
        reverse: true,
        ..Style::default()
    };
    let area = view.area();
    let record = area.record_view();
    let (layout, top) = match &record {
        Some(record) => (&record.layout, 0),
        None => (&area.layout, area.top),
    };
    let lines = layout.lines.iter().enumerate().skip(top);
    let pane = size.width - view.panes.document_width(size.width);
    let gutter = if record.is_none() { area.gutter } else { 0 };
    let marks = area.shown_marks().filter(|_| record.is_none());
    let mark_width = if marks.is_some() { area.mark_width } else { 0 };
    let left = pane + u16::try_from(gutter).unwrap_or(0);
    let hint_style = cell_style(&Style {
        bold: true,
        reverse: true,
        ..Style::default()
    });
    let mut labelled: Vec<String> = Vec::new();
    // A record has rows of its own.
    let colours = match &record {
        Some(_) => None,
        None => crate::tokens::Colours::of(view),
    };
    let cursor_line = area.cursor_line_drawn();
    crate::pane::draw(view, &mut screen.buffer, rows);
    let text = Rect::new(left, 0, size.width.saturating_sub(left), rows);
    let shown_rooms = match &record {
        Some(_) => Vec::new(),
        None => view.rooms_on_screen(rows, text.width.into()),
    };
    let in_lines = match &record {
        Some(_) => Vec::new(),
        None => view.pictures_in_lines(rows, text.width.into()),
    };
    let rooms = Rooms::new(&shown_rooms, text).with_in_lines(&in_lines);
    for y in 0..rows {
        rooms.mark(&mut screen.buffer, (0, 0), y, 0..size.width);
    }
    // Draws the columns `cols` of `line` from column `x0` of `target` on,
    // to its right edge; `origin` is the cell of the screen its first cell
    // comes to. A room has its cells before the text and after each run.
    // Returns the labels of the hints there, each with the first cell of its
    // link that is seen.
    let mut paint = |target: &mut Screen,
                     origin: (u16, u16),
                     (x0, y): (u16, u16),
                     (index, line): (usize, &Line),
                     cols: std::ops::Range<usize>| {
        let x_of = |col: usize| {
            let x = u16::try_from(col.saturating_sub(cols.start)).unwrap_or(u16::MAX);
            x0.saturating_add(x)
        };
        let mut hints = Vec::new();
        let mut col = 0;
        // The one cell of an empty entry shows only that its link has the
        // focus; a hint is drawn over it as over any link.
        let entry = area.empty_entry(index).filter(|_| record.is_none());
        let cell = entry.map(|entry| {
            let on = area.focus.as_deref() == Some(entry.link);
            Run {
                text: if on { " " } else { "" }.to_owned(),
                class: entry.class.to_owned(),
                link: Some(entry.link.to_owned()),
                style: None,
            }
        });
        for run in line.runs.iter().chain(&cell) {
            let first = col;
            if first >= cols.end {
                break;
            }
            let (text, left_of) = from_column(&run.text, cols.start.saturating_sub(first));
            col += left_of;
            if text.is_empty() && first < cols.start && col <= cols.start {
                continue;
            }
            // Of the link that the room of an image has nothing is drawn here:
            // what the terminal does with a hyperlink, and the looks, are for
            // text. Its focus is seen beside the picture, below.
            let is_link = run.link.is_some() && line.picture.is_none();
            let mut style = view.theme.resolve_run(&run.class, is_link);
            if let Some(span) = &run.style {
                style = crate::style::with_span_style(style, span);
            }
            let over = |mut style: Style| {
                if record.is_none() && is_link && run.link == area.focus {
                    style = overlaid(style, &focused);
                }
                if record.is_none() && Some(index) == cursor_line {
                    style = overlaid(style, &overlay);
                }
                style
            };
            let style = cell_style(&over(style));
            let (start, x) = (x_of(first), x_of(col));
            let (mut end, _) = target.buffer.set_stringn(x, y, text, usize::MAX, style);
            col += usize::from(end - x);
            let right = target.buffer.area.right();
            if end < right && is_cut(text, usize::from(end - x)) {
                // Half a wide character is never drawn: its cells are
                // blank, and no run after it is drawn in them.
                let blank = " ".repeat(usize::from(right - end));
                (end, _) = target.buffer.set_stringn(end, y, blank, usize::MAX, style);
                col = cols.end;
            }
            if let Some(colours) = &colours {
                for x in start..end {
                    let col = cols.start + usize::from(x - x0);
                    if let Some(style) = colours.at(index, col, run.link.is_some()) {
                        crate::tokens::set_style(&mut target.buffer[(x, y)], &over(style));
                    }
                }
            }
            let link = run.link.as_ref().filter(|_| is_link);
            if let Some(uri) = link.and_then(|id| area.uri_of(line, id)) {
                target.link(start, y, end - start, &uri);
            }
            rooms.mark(&mut target.buffer, origin, y, start..end);
            if record.is_none() && is_link && run.link == area.focus {
                crate::rooms::underline(&mut target.buffer, y, start..end);
            }
            let hint = run
                .link
                .as_deref()
                .filter(|id| record.is_none() && !labelled.iter().any(|seen| seen == id))
                .and_then(|id| Some((id, area.hints.as_ref()?.remaining(id)?)));
            if let Some((id, label)) = hint {
                labelled.push(id.to_owned());
                hints.push((start, label));
            }
        }
        // The focus of a room's link reverses the two columns beside the
        // picture, as a selection does: its own cells would not show it.
        let focused_link = record.is_none() && area.focus.is_some();
        if let Some(picture) = line.picture.as_ref().filter(|_| focused_link)
            && let Some(run) = line.runs.iter().find(|run| run.link == area.focus)
        {
            // Its run is the blanks under the picture, one a column.
            let beside = [
                picture.col.checked_sub(1),
                Some(picture.col + run.text.len()),
            ];
            for col in beside
                .into_iter()
                .flatten()
                .filter(|col| cols.contains(col))
            {
                if let Some(cell) = target.buffer.cell_mut((x_of(col), y)) {
                    cell.modifier.insert(ratatui::style::Modifier::REVERSED);
                }
            }
        }
        hints
    };
    let avail = usize::from(size.width.saturating_sub(left));
    for (y, (index, line)) in (0..rows).zip(lines) {
        let previous = index.checked_sub(1).and_then(|i| layout.lines.get(i));
        if let Some(marks) = marks {
            let place = (pane, y);
            crate::marks::draw(
                &mut screen.buffer,
                &view.theme,
                place,
                marks,
                line,
                previous,
                area.lines_of(layout)
                    .and_then(|lines| lines.starting_on(index)),
            );
        }
        if gutter > mark_width {
            let x = pane + u16::try_from(mark_width).unwrap_or(0);
            let place = (x, y, gutter - mark_width);
            crate::gutter::draw(&mut screen.buffer, &view.theme, place, line, previous);
        }
        let [frozen, scrolled] = match &record {
            Some(_) => [0..avail, avail..avail],
            None => area.shown_columns(line, avail),
        };
        let row = Rect::new(left, y, text.width, 1);
        if scrolled.is_empty() {
            let hints = paint(&mut screen, (0, 0), (left, y), (index, line), frozen);
            crate::hints::draw(&mut screen.buffer, row, &hints, hint_style);
            continue;
        }
        let mut hints = Vec::new();
        let mut x = left;
        for cols in [frozen, scrolled] {
            let count = u16::try_from(cols.len()).unwrap_or(u16::MAX);
            let mut part = Screen::empty(Rect::new(0, 0, count, 1));
            rooms.mark(&mut part.buffer, (x, y), 0, 0..count);
            let seen = paint(&mut part, (x, y), (0, 0), (index, line), cols);
            hints.extend(seen.into_iter().map(|(at, label)| (x + at, label)));
            copy_cells(&part, &mut screen, (x, y));
            x += count;
        }
        crate::hints::draw(&mut screen.buffer, row, &hints, hint_style);
    }
    let buffer = &mut screen.buffer;
    crate::cursor::paint(view, buffer, left, size.height.saturating_sub(1));
    crate::search_marks::paint(view, buffer, left, size.height.saturating_sub(1));
    crate::selection::paint(view, buffer, left, size.height.saturating_sub(1));
    crate::column::paint(view, buffer, left, size.height.saturating_sub(1));
    if size.height > 0 {
        crate::status::draw(view, buffer, size.height - 1);
        crate::external::draw(view, buffer, size.height - 1);
        crate::prompt::draw(view, buffer, size.height - 1);
    }
    rooms.cut(&mut screen);
    screen
}

/// `text` from its first character that starts at column `columns` or
/// right of it, and the columns of what is before, each character as wide
/// as a buffer draws it.
fn from_column(text: &str, columns: usize) -> (&str, usize) {
    let (mut rest, mut col) = (text, 0);
    while col < columns && !rest.is_empty() {
        // A column a byte, but for the last, which a mark may follow.
        let plain = |byte: &u8| matches!(byte, b' '..=b'~');
        let ahead = rest.bytes().take(columns - col + 1);
        let sure = ahead.take_while(plain).count().saturating_sub(1);
        let (bytes, width) = if sure > 0 {
            (sure, sure)
        } else {
            let next = pathlamp_text::graphemes(rest).next().unwrap_or(rest);
            let drawn = !next.contains(char::is_control);
            (next.len(), if drawn { next.cell_width() } else { 0 }.into())
        };
        rest = &rest[bytes..];
        col += width;
    }
    (rest, col)
}

/// Whether a character of `text`, which starts at column `first`, is whole
/// in the columns `cols`.
fn has_whole_character(text: &str, first: usize, cols: &std::ops::Range<usize>) -> bool {
    let (rest, before) = from_column(text, cols.start.saturating_sub(first));
    let width = from_column(rest, 1).1;
    width > 0 && first + before + width <= cols.end
}

/// Whether `text`, of which a buffer drew `columns` columns before its
/// right edge, goes on with a character that did not fit there.
fn is_cut(text: &str, columns: usize) -> bool {
    let (rest, _) = from_column(text, columns);
    // What has no width is not drawn, and is not cut.
    from_column(rest, 1).1 > 0
}

/// Copies the cells of `row`'s only row to `target` from the cell
/// (`x`, `y`) on, each with the link it has.
fn copy_cells(row: &Screen, target: &mut Screen, (x, y): (u16, u16)) {
    for i in 0..row.buffer.area.width {
        target.copy_link(x + i, y, row, (i, 0));
        if let Some(to) = target.buffer.cell_mut((x + i, y)) {
            *to = row.buffer[(i, 0)].clone();
        }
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
    /// The cursor line, the source line from 1: the one the cursor was
    /// placed at while it lies inside the current layout line (a goto,
    /// a search match, the column cursor's character), else the one the
    /// layout line starts on; 1 in an open document with no lines, and null
    /// while no document is open.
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
    /// For a document of JSON, JSON Lines, XML or markdown, what
    /// `view.format` returns: its `kind`, whether it is `enabled`, whether
    /// the view shows the rows, or the markdown rendered (`formatted`), and
    /// `reason` it does not when it was asked for. Absent for any other
    /// document.
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<crate::format::FormatInfo>,
}

/// Inserts the detached [`ViewState`] and registers the view commands.
/// A client passes this to `Session::with_extensions`.
pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(ViewState::default())?;
    crate::motion::register(registry)?;
    crate::hscroll::register(registry)?;
    crate::record::register(registry)?;
    crate::wrap::register(registry)?;
    crate::format::register(registry)?;
    crate::redraw::register(registry)?;
    crate::cursor::register(registry)?;
    crate::column::register(registry)?;
    crate::selection::register(registry)?;
    crate::yank::register(registry)?;
    crate::link::register(registry)?;
    crate::hints::register(registry)?;
    crate::external::register(registry)?;
    crate::resize::register(registry)?;
    crate::pane::register(registry)?;
    crate::toc::register(registry)?;
    crate::repeats::register(registry)?;
    crate::prompt::register(registry)?;
    crate::send::register(registry)?;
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
             while no document is open; the line the cursor was placed at while it lies inside the cursor's row, \
             else the first line the row shows), the cursor's position in percent \
             (what `view.goto target=percent` goes back to), the rows and \
             columns the document is shown in (`document`: less the breadcrumbs \
             bar, the status line and the open panes), and the open panes (`panes`, as \
             `pane.list` reports them), and, for a document of JSON, JSON Lines or XML, \
             `format` (what `view.format` returns). Error 1006 (view.no_client) when \
             no client is attached.",
        ),
        |view: &mut ViewState, _: NoParams| {
            let size = view.client_size()?;
            Ok::<_, Error>(InfoResult {
                size: InfoSize {
                    cols: size.width,
                    rows: size.height,
                },
                top: view.active().global_top(),
                hscroll: view.active().hscroll,
                cursor: view
                    .active()
                    .cursor_source_line()
                    .or(view.active().document.is_some().then_some(1)),
                percent: view.active().percent(),
                document: InfoSize {
                    cols: view.document_width(),
                    rows: u16::try_from(view.doc_rows()?).unwrap_or(u16::MAX),
                },
                panes: view.pane_infos(),
                format: crate::format::info(view),
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(name: &str) -> Value {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/markdown");
        Session::new()
            .dispatch("doc.parse", json!({ "path": format!("{dir}/{name}") }))
            .expect("the fixture parses")
    }

    fn line_of(texts: &[String]) -> Line {
        let (mut view, _) = counted_view("cjk.txt", false);
        view.lay_out(Some(80));
        let mut line = view.layout.lines[0].clone();
        let run = Run {
            text: String::new(),
            class: String::new(),
            link: None,
            style: None,
        };
        let of = |text: &String| Run {
            text: text.clone(),
            ..run.clone()
        };
        line.runs = texts.iter().map(of).collect();
        line
    }

    #[test]
    fn a_long_text_is_measured_in_pieces() {
        // A row of code, of a frame, and of Chinese.
        for unit in ["ab ", "─", "日本"] {
            let text = unit.repeat(3000);
            let pieces: Vec<&str> = measured_apart(&text).collect();
            assert_eq!(pieces.concat(), text);
            let longest = pieces.iter().map(|piece| piece.chars().count()).max();
            assert!(longest < Some(1100), "{unit:?}: {longest:?}");
        }
        // Accents count with the letter before them.
        let text = format!("{}e", "e\u{301}".repeat(3000));
        assert_eq!(measured_apart(&text).collect::<Vec<_>>(), [&text]);
        assert_eq!(measured_apart("").count(), 0);
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

        /// A text drawn from a column on has the cells the whole text has
        /// there; of a character that starts before it nothing is drawn.
        #[test]
        fn a_text_from_a_column_on_is_drawn_as_in_the_whole(
            text in proptest::collection::vec(
                proptest::sample::select(vec![
                    "ab", "1", "#", " ", "é", "日", "日本", "──", "\u{301}", "\u{fe0f}", "\u{200d}",
                    "\u{20e3}", "👨\u{200d}👩", "\u{644}", "\u{627}", "\u{ff76}\u{ff9e}", "\u{1f1f8}",
                ]),
                0..40,
            ),
            columns in 0..60_usize,
        ) {
            let text = text.concat();
            let mut whole = Buffer::empty(Rect::new(0, 0, 200, 1));
            let (end, _) = whole.set_stringn(0, 0, &text, usize::MAX, ratatui::style::Style::new());
            let (rest, before) = from_column(&text, columns);
            proptest::prop_assert!(text.ends_with(rest));
            proptest::prop_assert!(before >= columns || rest.is_empty());
            let first = u16::try_from(before).unwrap();
            let mut part = Buffer::empty(Rect::new(0, 0, 200, 1));
            let (to, _) = part.set_stringn(first, 0, rest, usize::MAX, ratatui::style::Style::new());
            proptest::prop_assert_eq!(to, end);
            for x in first..end {
                proptest::prop_assert_eq!(&part[(x, 0)], &whole[(x, 0)], "column {}", x);
            }
            // No character of the rest could have been drawn earlier.
            if before > columns {
                proptest::prop_assert!(whole[(first - 1, 0)].symbol() == " ");
            }
        }

        /// Characters whose width depends on the ones beside them too.
        #[test]
        fn a_line_is_wider_than_the_columns_below_its_width(
            texts in proptest::collection::vec(
                proptest::collection::vec(
                    proptest::sample::select(vec![
                        "ab", "1", "#", " ", "é", "日", "日本", "──", "\u{301}", "\u{fe0f}", "\u{200d}",
                        "\u{20e3}", "👨\u{200d}👩", "\u{644}", "\u{627}",
                    ]),
                    0..1500,
                ),
                0..4,
            ),
            less in 0..3_usize,
        ) {
            let texts: Vec<String> = texts.iter().map(|text| text.concat()).collect();
            let line = line_of(&texts);
            let width = line_width(&line);
            for columns in [0, width / 2, width.saturating_sub(less), width, width + 1] {
                proptest::prop_assert_eq!(is_wider(&line, columns), width > columns);
            }
        }
    }

    fn state(view: &DocView) -> (Layout, usize, usize) {
        (view.layout.clone(), view.top, view.cursor)
    }

    #[test]
    fn a_second_view_at_a_pane_width_keeps_its_own_layout_top_and_cursor() {
        let mut session = Session::with_extensions(&[register]);
        let parsed = parsed("idea-review.md");
        let view = view_state(&mut session);
        view.attach(Size {
            width: 100,
            height: 20,
        });
        view.open(parsed.clone(), Glyphs::Unicode).unwrap();
        view.dir.open(parsed, Glyphs::Unicode).unwrap();
        session
            .dispatch("pane.open", json!({"name": "dir", "focus": false}))
            .unwrap();
        let view = view_state(&mut session);
        assert_eq!(view.dir_width(), Some(31), "the pane less its divider");
        assert_eq!(view.document_width(), 68);
        view.area.show_line(40, None, 19);
        let area = state(&view.area);

        view.dir.show_line(10, None, 18);
        let dir = state(&view.dir);
        assert!(
            dir.0.lines.len() > area.0.lines.len(),
            "the narrower wraps more"
        );
        assert_eq!(view.dir.top_source_line(), 10);
        assert_eq!(state(&view.area), area);

        view.area.show_line(1, None, 19);
        assert_eq!(state(&view.dir), dir);
        assert_eq!(view.active().top, 0, "the active view is the area's");
    }

    #[test]
    fn a_held_place_returns_the_cursor_to_its_row_of_a_wrapped_line_and_its_screen_row() {
        let (mut view, _) = counted_view("cjk.txt", false);
        view.lay_out(Some(20));
        let (rows, wrapped) = (10, view.locate_from(4));
        assert!(view.locate_from(5) > wrapped + 2, "line 4 wraps to rows");
        view.place(wrapped + 1, wrapped + 2);
        let held = view.held_place(4).expect("a cursor on a line");
        assert_eq!((held.row, held.screen_row), (2, 1));
        view.show_line(1, None, rows);
        view.show_held(4, None, held, rows);
        assert_eq!(
            (view.global_top(), view.global_cursor()),
            (wrapped + 1, wrapped + 2)
        );
    }

    #[test]
    fn a_held_place_stays_within_the_line_when_the_line_got_shorter() {
        let (mut view, _) = counted_view("cjk.txt", false);
        view.lay_out(Some(20));
        let (rows, last) = (10, view.locate_from(4));
        view.place(last, last + 2);
        let held = view.held_place(4).unwrap();
        // Line 2 has one row, not the third that was held.
        view.show_held(2, None, held, rows);
        assert_eq!(view.cursor_source_line(), Some(2));
    }

    #[test]
    fn the_column_cursor_moving_along_its_row_changes_where_the_view_stands() {
        let (mut view, _) = counted_view("cjk.txt", false);
        view.lay_out(Some(20));
        view.column = Some(0);
        let before = view.anchor();
        view.column = Some(1);
        assert_ne!(view.anchor(), before);
        view.column = None;
        assert_ne!(view.anchor(), before, "the column cursor off is a motion");
    }

    /// A view of the text fixture `name`, numbered or not, whose layout
    /// function counts its calls in the returned counter.
    fn counted_view(
        name: &str,
        numbered: bool,
    ) -> (DocView, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/text");
        let parsed = Session::new()
            .dispatch("doc.parse", json!({ "path": format!("{dir}/{name}") }))
            .expect("the fixture parses");
        let mut view = DocView::default();
        view.open(parsed, Glyphs::Unicode).unwrap();
        assert!(view.source, "a text document has line numbers");
        view.numbered = numbered;
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let inner = view.document.take().expect("the document is shown");
        view.document = Some(Box::new(move |width, options: &LayoutOptions| {
            counter.fetch_add(1, Ordering::SeqCst);
            inner(width, options)
        }));
        (view, calls)
    }

    #[test]
    fn a_numbered_document_is_laid_out_once_per_lay_out() {
        use std::sync::atomic::Ordering;
        let (mut view, calls) = counted_view("cjk.txt", true);
        view.lay_out(Some(80));
        assert_eq!(calls.load(Ordering::SeqCst), 1, "laid out once, not twice");
        assert_eq!(view.source_lines, 39, "the fixture's lines");
        assert_eq!(view.gutter, crate::gutter::width(39));

        // The same layout as the text column alone gets.
        let (mut plain, _) = counted_view("cjk.txt", false);
        plain.lay_out(Some(80 - 3));
        assert_eq!(view.layout, plain.layout);

        view.lay_out(Some(60));
        assert_eq!(calls.load(Ordering::SeqCst), 2, "once more per lay_out");
    }

    #[test]
    fn a_document_without_numbers_is_laid_out_once_per_lay_out() {
        use std::sync::atomic::Ordering;
        let (mut view, calls) = counted_view("cjk.txt", false);
        view.lay_out(Some(80));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(view.gutter, 0);
    }
}
