//! Side panes: the open, close, focus and resize mechanics every pane
//! shares, and the `pane.*` commands on them.
//!
//! Panes are client state: they live in the [`ViewState`] of the client
//! and are registered by this crate with the other client commands. An
//! open pane takes columns from the left of the document area; the
//! document is laid out again at the columns that remain, which
//! `view.info` reports as `document`.
//!
//! A pane opens [`DEFAULT_WIDTH`] columns wide and is never wider than
//! [`DEFAULT_MAX_PERCENT`] percent of the terminal; both are options of
//! the client ([`ViewState::set_pane_options`]). Focus is on the
//! document view or on one open pane. While a pane has focus the keys
//! resolve in its context, [`context_of`]; while the document view has
//! it they resolve in `document`, or in `help` when it shows the help
//! document (and in the contexts of [`crate::selection`]). What a pane shows is not
//! decided here: the framework draws a title and a divider, and later
//! stories draw the body.

use pathlamp_core::Session;
use pathlamp_core::command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use pathlamp_layout::Glyphs;
use ratatui::buffer::Buffer;

use crate::dir_pane;
use crate::history;
use crate::style::cell_style;
use crate::view::ViewState;

/// How wide a pane opens, in columns.
pub const DEFAULT_WIDTH: u16 = 32;

/// The most of the terminal's width a pane may take, in percent.
pub const DEFAULT_MAX_PERCENT: u16 = 40;

/// The names a pane can have (`docs/command-signatures.md`).
const NAMES: [&str; 4] = ["toc", "dir", "history", "results"];

/// The name that focus uses for the document view, and its key context.
const DOCUMENT: &str = "document";

/// The key context of the document view while it shows the help.
const HELP: &str = "help";

/// The key context a pane's keys resolve in: `toc` and `dir` have their
/// own, every other pane (`history`, `results`) uses `results`
/// for now.
pub fn context_of(pane: &str) -> &'static str {
    match pane {
        "toc" => "toc",
        "dir" => "dir",
        _ => "results",
    }
}

/// One open pane.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pane {
    name: String,
    /// The width asked for, before the terminal's limit is applied.
    width: u16,
}

/// The open panes, in the order they were opened (left to right), and
/// which has focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panes {
    opened: Vec<Pane>,
    /// The name of the focused pane; `None` is the document view.
    focus: Option<String>,
    default_width: u16,
    max_percent: u16,
    /// Whether the focused pane's context is on the session's key
    /// context stack, as [`Panes::sync_context`] last left it.
    applied: bool,
    applied_context: Option<&'static str>,
}

impl Default for Panes {
    fn default() -> Self {
        Panes {
            opened: Vec::new(),
            focus: None,
            default_width: DEFAULT_WIDTH,
            max_percent: DEFAULT_MAX_PERCENT,
            applied: false,
            applied_context: None,
        }
    }
}

impl Panes {
    pub(crate) fn set_options(&mut self, default_width: u16, max_percent: u16) {
        self.default_width = default_width;
        self.max_percent = max_percent.min(100);
    }

    /// Makes the session's key contexts follow focus: the focused pane's
    /// context is the one above `document`, or `help` while the document
    /// has focus and shows the help (`help`), none while it shows
    /// anything else. Contexts a later layer pushed on top of it (a
    /// prompt) are not touched; only a change of what is wanted changes
    /// the stack, and this does nothing when it has not.
    pub(crate) fn sync_context(&mut self, session: &mut Session, help: bool) {
        let wanted = self.above_document(help);
        if self.context_synced(help) {
            return;
        }
        let contexts = session.key_contexts_mut();
        if self.applied {
            contexts.pop();
        }
        if let Some(name) = wanted {
            contexts.push(name.parse().expect("a pane's context is a known one"));
        }
        self.applied = wanted.is_some();
        self.applied_context = wanted;
    }

    /// Whether the key stack holds what [`Panes::sync_context`] would
    /// put there: it would change nothing.
    pub(crate) fn context_synced(&self, help: bool) -> bool {
        match (self.applied, self.above_document(help)) {
            (false, None) => true,
            (true, Some(wanted)) => self.applied_context == Some(wanted),
            _ => false,
        }
    }

    pub(crate) fn is_open(&self, name: &str) -> bool {
        self.opened.iter().any(|p| p.name == name)
    }

    pub(crate) fn is_focused(&self, name: &str) -> bool {
        self.focus.as_deref() == Some(name)
    }

    /// The key context of the focused pane; `None` while the document
    /// view has focus.
    pub(crate) fn focused_context(&self) -> Option<&'static str> {
        self.focus.as_deref().map(context_of)
    }

    /// Gives focus to the pane `name`, or with `None` to the document.
    pub(crate) fn set_focus(&mut self, name: Option<&str>) {
        self.focus = name.map(str::to_owned);
    }

    /// The widest one pane may be on a terminal `total` columns wide.
    fn limit(&self, total: u16) -> u16 {
        let limit = u32::from(total) * u32::from(self.max_percent) / 100;
        u16::try_from(limit).unwrap_or(u16::MAX).max(1)
    }

    /// The columns of each open pane, in order, on a terminal `total`
    /// columns wide: the width asked for, at most the limit, and never
    /// so many that the document is left with no column.
    pub(crate) fn widths(&self, total: u16) -> Vec<u16> {
        let mut left = total.saturating_sub(1);
        self.opened
            .iter()
            .map(|pane| {
                let width = pane.width.min(self.limit(total)).min(left);
                left -= width;
                width
            })
            .collect()
    }

    /// The columns the document gets on a terminal `total` columns wide.
    pub(crate) fn document_width(&self, total: u16) -> u16 {
        total - self.widths(total).iter().sum::<u16>()
    }

    /// The open panes with their columns, and whether each has focus.
    pub(crate) fn placed(&self, total: u16) -> Vec<(&str, u16, bool)> {
        self.opened
            .iter()
            .zip(self.widths(total))
            .map(|(pane, width)| (pane.name.as_str(), width, self.is_focused(&pane.name)))
            .collect()
    }

    /// The key context above `document`, if any: the focused pane's, or
    /// `help` while the document view has focus and shows the help.
    fn above_document(&self, help: bool) -> Option<&'static str> {
        self.focus
            .as_deref()
            .map(context_of)
            .or(help.then_some(HELP))
    }

    /// The key context in effect: the focused pane's, or the document
    /// view's, which is `help` while it shows the help (`help`), else
    /// `document`.
    pub fn context(&self, help: bool) -> &'static str {
        self.above_document(help).unwrap_or(DOCUMENT)
    }

    fn open(&mut self, name: &str, focus: bool) {
        if !self.is_open(name) {
            self.opened.push(Pane {
                name: name.to_owned(),
                width: self.default_width,
            });
        }
        if focus {
            self.focus = Some(name.to_owned());
        }
    }

    fn close(&mut self, name: &str) {
        self.opened.retain(|p| p.name != name);
        if self.is_focused(name) {
            self.focus = None;
        }
    }

    /// Moves focus one step through the document view and the open
    /// panes, in that order; with no pane open it stays on the document.
    fn cycle(&mut self, forward: bool) {
        let order: Vec<Option<&str>> = std::iter::once(None)
            .chain(self.opened.iter().map(|p| Some(p.name.as_str())))
            .collect();
        let at = order
            .iter()
            .position(|n| *n == self.focus.as_deref())
            .unwrap_or(0);
        let next = if forward {
            (at + 1) % order.len()
        } else {
            (at + order.len() - 1) % order.len()
        };
        self.focus = order[next].map(str::to_owned);
    }
}

#[derive(Deserialize, JsonSchema)]
struct NameParams {
    /// The pane: `toc`, `dir`, `history` or `results`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct CloseParams {
    /// The pane; default the focused one.
    name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The pane: `toc`, `dir`, `history` or `results`.
    name: String,
    /// Whether the pane takes focus. Default true.
    #[serde(default = "yes")]
    focus: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Next,
    Prev,
}

#[derive(Deserialize, JsonSchema)]
struct FocusParams {
    /// An open pane, or `document` for the document view.
    name: Option<String>,
    /// `next` or `prev`: cycle through the document view and the open
    /// panes instead of naming one.
    direction: Option<Direction>,
}

#[derive(Deserialize, JsonSchema)]
struct ResizeParams {
    /// An open pane.
    name: String,
    /// Columns, at least 1; at most the share of the terminal a pane may
    /// take.
    width: u16,
}

#[derive(Deserialize, JsonSchema)]
struct MoveParams {
    /// The pane; default the focused one.
    name: Option<String>,
    /// `next` or `prev`: move `count` entries from the cursor.
    direction: Option<Direction>,
    /// How many entries `direction` moves; default 1.
    count: Option<usize>,
    /// Put the cursor on this entry instead, from 0; negative counts
    /// from the end, -1 the last. Stops at the first and the last.
    index: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
struct PickParams {
    /// The pane; default the focused one.
    name: Option<String>,
}

/// What `pane.move` returns.
#[derive(Serialize, JsonSchema)]
struct MoveResult {
    /// The entry the cursor is on, from 0.
    index: usize,
}

/// An open pane as `pane.list` and `view.info` report it.
#[derive(Serialize, JsonSchema)]
pub(crate) struct PaneInfo {
    /// The pane's name.
    name: String,
    /// Its width in columns, as drawn.
    width: u16,
    /// Whether it has focus.
    focused: bool,
}

/// What `pane.list` returns.
#[derive(Serialize, JsonSchema)]
struct ListResult {
    /// The open panes, left to right.
    panes: Vec<PaneInfo>,
    /// The name of the pane with focus, or `document`.
    focus: String,
    /// The key context the keys resolve in: that of the focused pane
    /// (`toc`, `dir`, `results`), or of the document view: `document`,
    /// `help` while it shows the help, or `link` while there is something
    /// to follow.
    context: String,
}

impl ViewState {
    /// The open panes as reported, on the attached client's width; none
    /// while no client is attached.
    pub(crate) fn pane_infos(&self) -> Vec<PaneInfo> {
        let Some(size) = self.size() else {
            return Vec::new();
        };
        self.panes
            .placed(size.width)
            .into_iter()
            .map(|(name, width, focused)| PaneInfo {
                name: name.to_owned(),
                width,
                focused,
            })
            .collect()
    }

    /// Sets how wide a pane opens and the most of the terminal's width
    /// it may take, in percent: the client options, defaulting to
    /// [`DEFAULT_WIDTH`] and [`DEFAULT_MAX_PERCENT`].
    pub fn set_pane_options(&mut self, default_width: u16, max_percent: u16) {
        self.panes.set_options(default_width, max_percent);
        self.panes_changed();
    }
}

fn known(name: &str) -> Result<(), Error> {
    if NAMES.contains(&name) {
        Ok(())
    } else {
        Err(Error::invalid_params(
            "pane.unknown",
            format!(
                "no pane called `{name}`: the panes are {}",
                NAMES.join(", ")
            ),
        )
        .with_data("name", name.into()))
    }
}

fn open_pane<'a>(view: &'a mut ViewState, name: &str) -> Result<&'a mut Pane, Error> {
    known(name)?;
    view.panes
        .opened
        .iter_mut()
        .find(|p| p.name == name)
        .ok_or_else(|| {
            Error::invalid_params("pane.not_open", format!("the pane `{name}` is not open"))
                .with_data("name", name.into())
        })
}

/// Changes the panes with `change`, and lays the documents out again
/// when a pane opened or closed; focus moving onto or off the directory
/// pane makes the directory current or the file again
/// ([`dir_pane::enter`], [`dir_pane::leave`]).
fn refocus(
    context: &mut Context<'_, ViewState>,
    change: impl FnOnce(&mut Panes),
) -> Result<Empty, Error> {
    let view = context.state_mut();
    let was = view.panes.is_focused(dir_pane::NAME);
    let opened = view.panes.opened.clone();
    let focus = view.panes.focus.clone();
    let had_history = view.panes.is_open(history::NAME);
    change(&mut view.panes);
    if view.panes.focus != focus || !view.panes.is_open(dir_pane::NAME) {
        view.search.focus_said();
    }
    let now = view.panes.is_focused(dir_pane::NAME);
    if view.panes.opened != opened {
        view.panes_changed();
    }
    if !had_history && context.state_mut().panes.is_open(history::NAME) {
        let list = context.dispatch("nav.history", json!({})).ok();
        context.state_mut().history.load(list.as_ref());
    }
    match (was, now) {
        (false, true) => dir_pane::enter(context),
        (true, false) => dir_pane::leave(context)?,
        _ => {}
    }
    Ok(Empty {})
}

/// Gives the document the focus, also after a search that is in progress.
fn focus_document(context: &mut Context<'_, ViewState>) -> Result<Empty, Error> {
    context.state_mut().search.focus_said();
    refocus(context, |panes| panes.set_focus(None))
}

/// The open pane `name`, or the focused one with no name.
pub(crate) fn target(view: &ViewState, name: Option<String>) -> Result<String, Error> {
    match name {
        Some(name) => {
            open_pane_check(view, &name)?;
            Ok(name)
        }
        None => view.panes.focus.clone().ok_or_else(|| {
            Error::nothing_to_do("pane.no_focus", "no pane has focus: name one with `name`")
        }),
    }
}

fn open_pane_check(view: &ViewState, name: &str) -> Result<(), Error> {
    known(name)?;
    if view.panes.is_open(name) {
        Ok(())
    } else {
        Err(
            Error::invalid_params("pane.not_open", format!("the pane `{name}` is not open"))
                .with_data("name", name.into()),
        )
    }
}

fn no_cursor(name: &str) -> Error {
    Error::nothing_to_do(
        "pane.no_cursor",
        format!("the pane `{name}` has no cursor of its own to move"),
    )
    .with_data("name", name.into())
}

fn pane_move(view: &mut ViewState, p: MoveParams) -> Result<MoveResult, Error> {
    let name = target(view, p.name)?;
    if name != history::NAME {
        return Err(no_cursor(&name));
    }
    let (visible, cursor) = (view.history.visible(), view.history.cursor());
    let Some(&last) = visible.last() else {
        return Ok(MoveResult { index: cursor });
    };
    let at = visible.iter().position(|&i| i == cursor).unwrap_or(0);
    let to = match (p.index, p.direction) {
        (Some(index), _) if index < 0 => {
            let from_end = usize::try_from(index.unsigned_abs()).unwrap_or(usize::MAX);
            visible.len().saturating_sub(from_end)
        }
        (Some(index), _) => usize::try_from(index).unwrap_or(usize::MAX),
        (None, Some(Direction::Next)) => at.saturating_add(p.count.unwrap_or(1)),
        (None, Some(Direction::Prev)) => at.saturating_sub(p.count.unwrap_or(1)),
        (None, None) => {
            return Err(Error::invalid_params(
                "pane.bad_move",
                "pane.move needs `direction` or `index`",
            ));
        }
    };
    let index = visible.get(to).copied().unwrap_or(last);
    Ok(MoveResult {
        index: view.history.set_cursor(index),
    })
}

fn pick(context: &mut Context<'_, ViewState>, name: Option<String>) -> Result<Value, Error> {
    let name = target(context.state_mut(), name)?;
    match name.as_str() {
        history::NAME => {
            let index = context.state_mut().history.cursor();
            let location = context.dispatch("nav.jump", json!({ "index": index }))?;
            focus_document(context)?;
            Ok(location)
        }
        dir_pane::NAME => context.dispatch("dir.enter", json!({})),
        "toc" => {
            focus_document(context)?;
            Ok(json!({}))
        }
        _ => Err(Error::nothing_to_do(
            "pane.no_pick",
            format!("there is nothing to pick in the pane `{name}`"),
        )
        .with_data("name", name.into())),
    }
}

fn list(view: &ViewState) -> ListResult {
    ListResult {
        panes: view.pane_infos(),
        focus: view.panes.focus.clone().unwrap_or_else(|| DOCUMENT.into()),
        context: crate::selection::key_context(view).into(),
    }
}

/// Registers the `pane.*` commands.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "pane.toggle",
            Layer::View,
            Stability::Unstable,
            "Opens the pane `name` and focuses it when it is closed, and \
             closes it when it is open, focused or not. Error -32602 \
             (pane.unknown) for a name that is no pane; error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: NameParams| {
            known(&p.name)?;
            context.state_mut().client_size()?;
            refocus(context, |panes| {
                if panes.is_open(&p.name) {
                    panes.close(&p.name);
                } else {
                    panes.open(&p.name, true);
                }
            })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "pane.open",
            Layer::View,
            Stability::Unstable,
            "Opens the pane `name`, taking columns from the document, and \
             focuses it unless `focus` is false; an open pane is only \
             focused, never closed. Error -32602 (pane.unknown) for a name \
             that is no pane; error 1006 (view.no_client) when no client is \
             attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: OpenParams| {
            known(&p.name)?;
            context.state_mut().client_size()?;
            refocus(context, |panes| panes.open(&p.name, p.focus))
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "pane.close",
            Layer::View,
            Stability::Unstable,
            "Closes the pane `name`, default the focused one; the document \
             gets its columns back, and focus returns to the document if the \
             pane had it. Closing a named pane that is not open does \
             nothing. Error -32602 (pane.unknown) for a name that is no pane; \
             error 1002 (pane.no_focus) with no `name` while the document \
             has focus.",
        ),
        |context: &mut Context<'_, ViewState>, p: CloseParams| {
            let name = match p.name {
                Some(name) => {
                    known(&name)?;
                    name
                }
                None => target(context.state_mut(), None)?,
            };
            refocus(context, |panes| panes.close(&name))
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "pane.focus",
            Layer::View,
            Stability::Unstable,
            "Moves focus to the open pane `name`, or to the document view \
             with `name=document`, or with `direction=next|prev` one step \
             through the document view and the open panes, in the order \
             they were opened. Nothing is opened or closed. Error -32602 \
             (pane.unknown, pane.not_open, pane.bad_focus) for a name that \
             is no pane, a pane that is not open, or neither `name` nor \
             `direction`. Focus moving onto the `dir` pane makes the \
             current file's directory current (`dir.up`); moving off it \
             goes back to the file the document shows (`nav.goto`). Error \
             1002 (pane.no_document) for `name=document` while the `dir` \
             pane shows the current directory and the document has no \
             file to go back to.",
        ),
        |context: &mut Context<'_, ViewState>, p: FocusParams| {
            let view = context.state_mut();
            match (p.name, p.direction) {
                (_, Some(direction)) => refocus(context, |panes| {
                    panes.cycle(matches!(direction, Direction::Next));
                }),
                (Some(name), None) if name == DOCUMENT => {
                    dir_pane::check_leave_to_document(view)?;
                    focus_document(context)
                }
                (Some(name), None) => {
                    open_pane(view, &name)?;
                    refocus(context, |panes| panes.set_focus(Some(&name)))
                }
                (None, None) => Err(Error::invalid_params(
                    "pane.bad_focus",
                    "pane.focus needs `name` or `direction`",
                )),
            }
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "pane.move",
            Layer::View,
            Stability::Unstable,
            "Moves the cursor of the pane `name`, default the focused one: \
             `count` entries (default 1) in `direction` `next` or `prev`, or \
             to the entry `index`, from 0, or from the end when negative \
             (-1 the last). The cursor stops at the first and the last \
             entry. \
             Returns the entry it is on, `index`. Only the `history` \
             pane has a cursor of its own: error 1002 \
             (pane.no_cursor) for the others, and (pane.no_focus) with no \
             `name` while the document has focus. Error -32602 (pane.unknown, pane.not_open, \
             pane.bad_move) for a name that is no pane, a pane that is not \
             open, or neither `direction` nor `index`.",
        ),
        pane_move,
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "pane.pick",
            Layer::View,
            Stability::Unstable,
            "Acts on the entry the pane `name` (default the focused one) is \
             on. `history`: `nav.jump` to its entry, returning the location; \
             the pane stays open and focus goes to the document. `dir`: \
             `dir.enter`, returning what it returns. `toc`: focus goes to \
             the document, returning an empty object. Any other pane: error \
             1002 (pane.no_pick); with no `name` while the document has \
             focus, error 1002 (pane.no_focus). Error -32602 (pane.unknown, \
             pane.not_open) for a name that is no pane or a pane that is \
             not open.",
        ),
        |context: &mut Context<'_, ViewState>, p: PickParams| pick(context, p.name),
    )?;
    crate::pane_filter::register(registry)?;
    registry.register_with_state(
        CommandSpec::new(
            "pane.list",
            Layer::View,
            Stability::Unstable,
            "Returns the open panes, left to right, each with its width and \
             whether it has focus, the name of the pane with focus (or \
             `document`) and the key context that implies.",
        ),
        |view: &mut ViewState, _: NoParams| Ok::<_, Error>(list(view)),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "pane.resize",
            Layer::View,
            Stability::Unstable,
            "Sets the width of the open pane `name` to `width` columns, at \
             most its share of the terminal; the document is laid out again \
             at the columns that remain. Error -32602 (pane.unknown, \
             pane.not_open, pane.bad_width) for a name that is no pane, a \
             pane that is not open, or a width of zero; error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: ResizeParams| {
            view.client_size()?;
            if p.width == 0 {
                return Err(Error::invalid_params(
                    "pane.bad_width",
                    "the width must be at least 1",
                ));
            }
            open_pane(view, &p.name)?.width = p.width;
            view.panes_changed();
            Ok::<_, Error>(Empty {})
        },
    )
}

/// Draws the open panes on the `rows` rows above the status line, left
/// to right: the title (the pane's name, in the `status` class while the
/// pane has focus) on the first row, and a divider on the pane's last
/// column. The body is the pane's own: the table of contents draws its
/// entries, the directory pane its listing, the others are blank until
/// their stories; the history pane its entries.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, rows: u16) {
    let divider = match view.glyphs {
        Glyphs::Unicode => "│",
        Glyphs::Basic | Glyphs::Ascii => "|",
    };
    let plain = cell_style(&view.theme.resolve("text"));
    let title = cell_style(&view.theme.resolve("status"));
    let mut x = 0;
    for (name, width, focused) in view.panes.placed(buffer.area.width) {
        if width == 0 {
            continue;
        }
        let room = usize::from(width - 1);
        if rows > 0 {
            let style = if focused { title } else { plain };
            buffer.set_string(x, 0, " ".repeat(room), style);
            buffer.set_stringn(x, 0, name, room, style);
        }
        match name {
            "toc" => crate::toc::draw(view, buffer, x, width, rows),
            dir_pane::NAME => dir_pane::draw(view, buffer, x, width, rows),
            history::NAME => history::draw(view, buffer, x, width, rows),
            _ => {}
        }
        for y in 0..rows {
            buffer.set_string(x + width - 1, y, divider, plain);
        }
        x += width;
    }
}
