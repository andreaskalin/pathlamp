//! The view: what a client shows, and the `view.*` commands on it.
//!
//! View state belongs to the client (`docs/architecture.md`, "Views and
//! clients"), but the view commands are dispatched by the session like
//! every other command, so the state lives in a registry slot of type
//! [`ViewState`] that [`register`] inserts. It starts detached: until a
//! client attaches with its size, every view command is error `1006`,
//! kind `view.no_client` (as under `codeless run`).
//!
//! The view shows one document: its layout (`codeless-layout`) at the
//! client's width, laid out again whenever the width changes, from a top
//! line on. Each run is drawn in the style the view's theme resolves for
//! its class; degrading that style to the terminal is the client's, in
//! `codeless_term::frame`. Nothing here wraps, styles or sanitises text
//! itself: runs arrive sanitised from the layout.
//!
//! The last row of the screen is the status line ([`crate::status`]); the
//! rows above it, `height - 1` of them, show the document. The view has
//! a cursor line ([`crate::cursor`]) in the layout, separate from the
//! top line, drawn with the `cursor.line` overlay of the theme: its
//! modifiers are merged on top of the style each run of the line has.
//!
//! [`render`] is the one renderer: the terminal client and the virtual
//! client both draw its buffer, and `view.render` returns its text.

use codeless_core::Session;
use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::{Glyphs, Layout, LayoutOptions, layout};
use codeless_theme::{Style, Theme};
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::hints::{DEFAULT_ALPHABET, Hints};
use crate::motion::percent_of_line;
use crate::pane::{PaneInfo, Panes};
use crate::style::{cell_style, overlaid};
use crate::toc::Toc;

/// A client's size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

/// Lays the open document out at a width in columns, and says how many
/// lines its source text has.
type Relayout = Box<dyn Fn(usize) -> (Layout, usize) + Send>;

/// The view of the client attached to the session.
pub struct ViewState {
    /// The attached client's size; `None` while no client is attached.
    size: Option<Size>,
    /// The open document, as the function that lays it out; `None`
    /// while no document is open.
    document: Option<Relayout>,
    /// The open document's layout at `size`'s width.
    pub(crate) layout: Layout,
    /// The open document's line count in its source text, as
    /// `codeless-text` counts it.
    pub(crate) source_lines: usize,
    /// The first layout line on screen, counted from 0. The motions of
    /// [`crate::motion`] move it.
    pub(crate) top: usize,
    /// The current line, as a layout line counted from 0. The cursor
    /// commands and the motions move it.
    pub(crate) cursor: usize,
    /// How many lines the cursor keeps from the top and the bottom of
    /// the document rows, while the viewport can still scroll.
    margin: usize,
    /// The path the document was opened with, for the status line.
    pub(crate) path: Option<String>,
    pub(crate) glyphs: Glyphs,
    /// The open side panes and which has focus.
    pub(crate) panes: Panes,
    /// The outline of the open document, for the `toc` pane.
    pub(crate) toc: Toc,
    /// The keys typed and not yet resolved, as the keymap shows them.
    pub(crate) pending: String,
    /// The id of the focused link, as `Run.link` carries it; cleared
    /// when the document is laid out again.
    pub(crate) focus: Option<String>,
    /// The link hints shown, if any; they end when the document is laid
    /// out again.
    pub(crate) hints: Option<Hints>,
    /// Whether the `hints` context is on the session's key stack.
    pub(crate) hints_applied: bool,
    /// The keys hint labels are made of.
    pub(crate) hint_alphabet: Vec<char>,
    /// The message the status line shows; sanitised when drawn.
    pub(crate) message: Option<String>,
    pub(crate) theme: Theme,
    /// The generation of the session's location the view last showed;
    /// see [`follow`].
    shown: u64,
    /// The cursor line and top line the session was last told of, or
    /// found in the location it showed ([`ViewState::position`]).
    pub(crate) reported: Option<(usize, usize)>,
    /// Whether `view.resize` ran since the front end last looked; it
    /// asks for a full redraw.
    pub(crate) resized: bool,
}

/// How many lines a cursor keeps from the edges of the viewport unless
/// a client says otherwise.
pub const DEFAULT_MARGIN: usize = 2;

impl Default for ViewState {
    /// Detached, with no document, in the built-in `dark` theme.
    fn default() -> Self {
        ViewState {
            size: None,
            document: None,
            layout: Layout::default(),
            source_lines: 0,
            top: 0,
            cursor: 0,
            margin: DEFAULT_MARGIN,
            path: None,
            glyphs: Glyphs::default(),
            panes: Panes::default(),
            toc: Toc::default(),
            pending: String::new(),
            focus: None,
            hints: None,
            hints_applied: false,
            hint_alphabet: DEFAULT_ALPHABET.chars().collect(),
            message: None,
            theme: Theme::builtin("dark").expect("`dark` is a built-in theme"),
            shown: 0,
            reported: None,
            resized: false,
        }
    }
}

impl ViewState {
    /// The attached client's size, or `None` when there is no client.
    pub fn size(&self) -> Option<Size> {
        self.size
    }

    /// Attaches a client of `size`, or changes the size of the attached
    /// one. A new width lays the document out again.
    pub fn attach(&mut self, size: Size) {
        let old = self.size.map(|_| self.document_width());
        self.size = Some(size);
        if old != Some(self.document_width()) {
            self.relayout();
        }
        self.settle();
    }

    /// The columns the document is laid out in: the client's width less
    /// the open panes'; 0 while no client is attached.
    pub(crate) fn document_width(&self) -> u16 {
        self.size
            .map_or(0, |size| self.panes.document_width(size.width))
    }

    /// Lays the document out again after a pane opened, closed or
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
        self.path = path;
    }

    /// Sets the message the status line shows, or clears it. One
    /// message at a time; the text is sanitised when drawn.
    pub fn set_message(&mut self, message: Option<String>) {
        self.message = message;
    }

    /// The keys pending, as shown in the status line. The loop sets it
    /// after every key and command.
    pub(crate) fn set_pending(&mut self, pending: String) {
        self.pending = pending;
    }

    /// The rows the document has on the attached client's screen: all
    /// but the status line.
    pub(crate) fn doc_rows(&self) -> Result<usize, Error> {
        let height = usize::from(self.client_size()?.height);
        Ok(height.saturating_sub(1))
    }

    /// The margin in effect on `rows` rows of document.
    pub(crate) fn effective_margin(&self, rows: usize) -> usize {
        self.margin.min(rows.saturating_sub(1) / 2)
    }

    /// The last top line that fills the document rows.
    pub(crate) fn last_top(&self, rows: usize) -> usize {
        self.layout.lines.len().saturating_sub(rows)
    }

    /// Scrolls the viewport just far enough for the cursor to be `margin`
    /// lines from its edges, but not past the last full screen; a top
    /// already past it (a heading near the end) is left where it is.
    pub(crate) fn reveal_cursor(&mut self, rows: usize) {
        let margin = self.effective_margin(rows);
        let highest = self.cursor.saturating_sub(margin);
        let lowest = (self.cursor + margin + 1)
            .saturating_sub(rows)
            .min(self.last_top(rows));
        self.top = self.top.min(highest).max(lowest);
    }

    /// Brings the top and the cursor back inside the document and the
    /// document rows, after the layout or the screen changed: the view
    /// never shows past the end of the document.
    fn settle(&mut self) {
        let Some(size) = self.size else { return };
        let rows = usize::from(size.height).saturating_sub(1);
        let lines = self.layout.lines.len();
        self.top = self.top.min(self.last_top(rows));
        let last = self
            .top
            .saturating_add(rows.max(1) - 1)
            .min(lines.saturating_sub(1));
        self.cursor = self.cursor.clamp(self.top, last.max(self.top));
    }

    /// The cursor's source line and the top line's, `None` without a
    /// document.
    pub(crate) fn position(&self) -> Option<(usize, usize)> {
        Some((self.cursor_source_line()?, self.top_source_line()))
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

    /// Opens the document `doc.parse` returned (its whole result,
    /// `{ document }`), to be laid out with `glyphs`, and shows it from
    /// the top.
    ///
    /// This is the layout step of [`follow`], which opens what the
    /// session's `doc.open` made current.
    ///
    /// # Errors
    ///
    /// `1000 view.bad_document` when `parsed` holds no document.
    pub fn open(&mut self, parsed: Value, glyphs: Glyphs) -> Result<(), Error> {
        let mut parsed = parsed;
        // The document's type is `codeless-model`'s, which the crate table
        // does not let this crate name: it is inferred from `layout`'s
        // parameter, and kept inside the function that lays it out.
        let document = serde_json::from_value(parsed["document"].take()).map_err(|error| {
            Error::internal(
                "view.bad_document",
                format!("not a document from doc.parse: {error}"),
            )
        })?;
        let options = LayoutOptions::default();
        self.document = Some(Box::new(move |width| {
            (
                layout(&document, width, &options, glyphs),
                document.text.line_count(),
            )
        }));
        self.glyphs = glyphs;
        self.top = 0;
        self.cursor = 0;
        self.relayout();
        self.settle();
        Ok(())
    }

    /// Makes `document` the one shown, laid out by `lay_out`, from the
    /// top. The document's type is `codeless-model`'s, which the crate
    /// table does not let this crate name: it is inferred from
    /// `lay_out`'s use of `layout`.
    fn install<D: Send + 'static>(
        &mut self,
        document: D,
        lay_out: impl Fn(&D, usize) -> (Layout, usize) + Send + 'static,
    ) {
        self.document = Some(Box::new(move |width| lay_out(&document, width)));
        self.top = 0;
        self.cursor = 0;
        self.relayout();
        self.settle();
    }

    /// Shows an empty document.
    fn clear(&mut self) {
        self.document = None;
        self.path = None;
        self.top = 0;
        self.cursor = 0;
        self.relayout();
    }

    /// Puts the top and the cursor on the first layout line that starts
    /// at or after source line `line` (from 1).
    fn show_line(&mut self, line: usize, top_line: Option<usize>) {
        let first_from = |view: &Self, line: usize| {
            view.layout
                .lines
                .iter()
                .position(|l| l.source.start.line >= line)
                .unwrap_or(0)
        };
        let index = first_from(self, line);
        self.top = top_line.map_or(index, |top_line| first_from(self, top_line));
        self.cursor = index;
        self.settle();
    }

    /// Shows every class in `theme`'s styles from the next frame on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Lays the open document out at the attached client's width.
    fn relayout(&mut self) {
        self.focus = None;
        self.hints = None;
        (self.layout, self.source_lines) = match (&self.document, self.size) {
            (Some(document), Some(_)) => document(usize::from(self.document_width())),
            _ => (Layout::default(), 0),
        };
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

    /// The cursor's position in the document in percent: what
    /// `view.goto target=percent` would go back to; see
    /// [`crate::motion::percent_of_line`]. 0 with no document.
    pub(crate) fn percent(&self) -> u8 {
        self.cursor_source_line()
            .map_or(0, |line| percent_of_line(line, self.source_lines))
    }
}

/// Brings the view up to date with the session's current location: if
/// its generation (`Session::generation`) differs from the one the view last
/// showed, the session's current document is laid out and its top and cursor are put at the location;
/// with no current document the view is empty. Otherwise the view is
/// untouched. The document itself belongs to the session (`doc.open`).
///
/// The document is the session's (`Session::current_document`): it is
/// not read again, so a deleted file or standard input still shows.
///
/// # Panics
///
/// When `session` was built without [`register`].
pub fn follow(session: &mut Session) {
    let generation = session.generation();
    if view_state(session).shown == generation {
        return;
    }
    let document = session.current_document().cloned();
    let location = session.current_location();
    let line = location.map_or(1, |l| l.pos.line);
    let top_line = location.and_then(|l| l.view.as_ref()).map(|v| v.top_line);
    let view = view_state(session);
    view.shown = generation;
    match document {
        Some(document) => {
            let options = LayoutOptions::default();
            let glyphs = view.glyphs;
            view.path = Some(document.path.clone());
            view.install(document, move |document, width| {
                (
                    layout(document, width, &options, glyphs),
                    document.text.line_count(),
                )
            });
            view.show_line(line, top_line);
        }
        None => view.clear(),
    }
    view.reported = view.position();
    let path = view.path.clone();
    let outline = session.dispatch("doc.outline", json!({})).ok();
    view_state(session).toc.load(path, outline.as_ref());
}

fn view_state(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
}

/// Renders the view at `size`: the layout lines from the top line on,
/// one per row above the status line, each run in its class's style
/// (the cursor line with the `cursor.line` overlay on top), and the
/// status line on the last row. Pure: the same state gives the same
/// buffer, whichever client draws it.
pub fn render(view: &ViewState, size: Size) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, size.width, size.height));
    let rows = size.height.saturating_sub(1);
    let overlay = view.theme.resolve("cursor.line");
    // The focused link is its `link` class, reversed.
    let focused = Style {
        reverse: true,
        ..Style::default()
    };
    let lines = view.layout.lines.iter().enumerate().skip(view.top);
    let left = size.width - view.panes.document_width(size.width);
    let hint_style = cell_style(&Style {
        bold: true,
        reverse: true,
        ..Style::default()
    });
    let mut labelled: Vec<&str> = Vec::new();
    crate::pane::draw(view, &mut buffer, rows);
    for (y, (index, line)) in (0..rows).zip(lines) {
        let mut x = left;
        for run in &line.runs {
            let mut style = view.theme.resolve(&run.class);
            if run.link.is_some() && run.link == view.focus {
                style = overlaid(style, &focused);
            }
            if index == view.cursor {
                style = overlaid(style, &overlay);
            }
            let style = cell_style(&style);
            let start = x;
            (x, _) = buffer.set_stringn(x, y, &run.text, usize::from(size.width - x), style);
            let hint = run
                .link
                .as_deref()
                .filter(|id| !labelled.contains(id))
                .and_then(|id| Some((id, view.hints.as_ref()?.remaining(id)?)));
            if let Some((id, label)) = hint {
                labelled.push(id);
                let room = usize::from(x - start).max(label.chars().count());
                buffer.set_stringn(
                    start,
                    y,
                    label,
                    room.min(usize::from(size.width - start)),
                    hint_style,
                );
            }
        }
    }
    if size.height > 0 {
        crate::status::draw(view, &mut buffer, size.height - 1);
    }
    buffer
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
    /// The cursor line, the source line from 1 that the current layout
    /// line starts on; null while no document is open.
    cursor: Option<usize>,
    /// The cursor's position in percent of the document, as
    /// `view.goto target=percent` would go back to it: 0 on the first
    /// line, 100 on the last.
    percent: u8,
    /// The rows and columns the document is shown in: the screen less the
    /// status line and the open panes.
    document: InfoSize,
    /// The open panes, left to right, as `pane.list` reports them.
    panes: Vec<PaneInfo>,
}

/// Inserts the detached [`ViewState`] and registers the view commands.
/// A client passes this to `Session::with_extensions`.
pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(ViewState::default())?;
    crate::motion::register(registry)?;
    crate::redraw::register(registry)?;
    crate::cursor::register(registry)?;
    crate::link::register(registry)?;
    crate::hints::register(registry)?;
    crate::resize::register(registry)?;
    crate::pane::register(registry)?;
    crate::toc::register(registry)?;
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
             (counted from 0), the cursor's source line (from 1; null \
             while no document is open), the cursor's position in percent \
             (what `view.goto target=percent` goes back to), the rows and \
             columns the document is shown in (`document`: less the status \
             line and the open panes), and the open panes (`panes`, as \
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
                top: view.top,
                cursor: view.cursor_source_line(),
                percent: view.percent(),
                document: InfoSize {
                    cols: view.document_width(),
                    rows: u16::try_from(view.doc_rows()?).unwrap_or(u16::MAX),
                },
                panes: view.pane_infos(),
            })
        },
    )
}
