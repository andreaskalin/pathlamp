//! Link focus: `view.goto target=link` and `view.follow`.
//!
//! Which link has focus is state of the view ([`DocView::focus`]), the
//! id of a link as the layout's runs carry it (`Run.link`). Only links
//! with a run on a visible layout line are candidates, in the order
//! their first visible run appears; a link wrapped over several lines
//! is one link. Focus stops at the last (or first) visible link, it
//! does not wrap, and it is cleared when the document changes or is
//! laid out again. A link beside the screen, in a table or a line wider than
//! it, is a candidate too: when it gets the focus and no cell of it is drawn,
//! the view scrolls sideways to it, and that scroll keeps the focus.
//!
//! An entry of a list is its whole row, also when the line it shows is
//! empty, or of characters that take no column: the first text column of
//! such a row is the entry's link ([`DocView::empty_entry`]). The cell is
//! the view's alone: the laid-out text has none, so nothing copies,
//! searches or measures it.
//!
//! What `view.follow` acts on is [`to_follow`]'s answer, and so is whether
//! the keys resolve in the context `link` ([`follows_on_screen`]), which
//! asks also that a cell of a focused link is drawn: outside a list the
//! command follows it wherever it is, a key only what the reader sees.
//!
//! `view.follow` reports the cursor, the top line and the horizontal scroll to the
//! session with `nav.update`, so that going back restores them, and then calls
//! `nav.follow` with the focused link's id. The view shows what the
//! session then holds ([`crate::view::follow`]); an external URL is
//! handed to the external URL policy ([`crate::external`]). A match
//! followed from the results of a project search is kept for
//! `view.goto target=result` ([`crate::results`]).

use std::path::Path;

use pathlamp_core::command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use serde_json::{Value, json};

use crate::motion::Direction;
use crate::view::{DocView, ViewState, is_wider, run_width};

/// The link that the one cell of an empty entry's row is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EmptyEntry<'a> {
    /// The link's id, as `Run.link` carries it for other rows.
    pub(crate) link: &'a str,
    /// The class its text would have.
    pub(crate) class: &'a str,
}

impl DocView {
    /// The entry on layout line `index`, when the document is a list and
    /// the entry has a link but its row no text a column wide: the row's
    /// first text column is that link's. `None` for any other line. This
    /// is the one place that knows of such a cell.
    pub(crate) fn empty_entry(&self, index: usize) -> Option<EmptyEntry<'_>> {
        if !self.list {
            return None;
        }
        let line = self.layout.lines.get(index)?;
        if is_wider(line, 0) {
            return None;
        }
        // An entry of results is a source line, a top-level block of its own.
        // In a listing with a directory expanded the rows below it have
        // other numbers and get no cell: only a name of no width needs one.
        let entry = line.source.start.line.checked_sub(1)?;
        let block = self.shown.as_deref()?.blocks.get(entry)?;
        if block.id != line.block {
            return None;
        }
        block.spans.iter().find_map(|span| {
            Some(EmptyEntry {
                link: &span.link.as_ref()?.id,
                class: span.class.as_deref().unwrap_or("link"),
            })
        })
    }

    /// The ids of the links that have a cell on layout line `index`, from
    /// the left; a link of several runs is there for each.
    fn links_on(&self, index: usize) -> impl Iterator<Item = &str> {
        let runs = self.layout.lines.get(index).map(|line| &line.runs);
        runs.into_iter()
            .flatten()
            .filter_map(|run| run.link.as_deref())
            .chain(self.empty_entry(index).map(|entry| entry.link))
    }

    /// The id of the link that column `col` of layout line `index`
    /// belongs to.
    pub(crate) fn link_at(&self, index: usize, col: usize) -> Option<&str> {
        let mut end = 0usize;
        for run in &self.layout.lines.get(index)?.runs {
            end = end.saturating_add(run_width(run));
            if col < end {
                return run.link.as_deref();
            }
        }
        let entry = self.empty_entry(index).filter(|_| col == 0)?;
        Some(entry.link)
    }
}

/// The links with a cell on a visible layout line, each once, in the
/// order of their first visible one, with the layout line of it.
pub(crate) fn visible_links(view: &DocView, rows: usize) -> Vec<(&str, usize)> {
    let mut links: Vec<(&str, usize)> = Vec::new();
    let end = view.top.saturating_add(rows).min(view.layout.lines.len());
    for index in view.top..end {
        for id in view.links_on(index) {
            if !links.iter().any(|(seen, _)| *seen == id) {
                links.push((id, index));
            }
        }
    }
    links
}

/// Moves the focus one visible link on, or back. Without a focus on a
/// visible link, `next` takes the first and `prev` the last; at the
/// end the same link is taken again. Puts the cursor on the link's line, and
/// scrolls sideways to a link of which nothing is drawn.
pub(crate) fn move_focus(view: &mut ViewState, direction: Direction, rows: usize) {
    let shown = view.active_mut();
    let links = visible_links(shown, rows);
    let current = shown
        .focus
        .as_deref()
        .and_then(|focus| links.iter().position(|(id, _)| *id == focus));
    let target = match (direction, current) {
        (Direction::Next, None) => links.first(),
        (Direction::Next, Some(at)) => links.get(at + 1).or(links.get(at)),
        (Direction::Prev, None) => links.last(),
        (Direction::Prev, Some(at)) => links.get(at.saturating_sub(1)),
    };
    if let Some(&(id, line)) = target {
        let id = id.to_owned();
        shown.focus = Some(id.clone());
        shown.cursor = line;
        if !is_drawn(view, &id) {
            show_link(view, id, rows);
        }
    }
}

/// Scrolls the active view sideways to the focused link `id`, which has no
/// cell on its `rows` rows, as to a hit that is not seen ([`Columns`]), and
/// keeps it focused.
///
/// [`Columns`]: crate::far_hit::Columns
fn show_link(view: &mut ViewState, id: String, rows: usize) {
    let shown = view.active();
    let (scroll, chopped) = (shown.hscroll, shown.chops());
    let mut on_screen = shown.top..shown.top.saturating_add(rows);
    let Some(columns) = on_screen.find_map(|index| shown.columns_of_link(&id, index)) else {
        return;
    };
    view.scroll_sideways(columns.scroll_to(scroll));
    let shown = view.active_mut();
    if shown.chops() != chopped {
        // The lines wrap again at the left edge: the cursor may be on
        // another row of the entry than the one the link starts on.
        let mut held = 0..shown.layout.lines.len();
        if let Some(row) = held.find(|&index| shown.links_on(index).any(|on| on == id)) {
            shown.reveal_at(shown.global_top(), shown.base + row, rows, 0);
        }
    }
    // A new layout ended the focus.
    shown.focus = Some(id);
}

/// `view.follow` without a focused link in a directory document: reports
/// the cursor and top line, then `dir.enter` opens the entry under it.
fn enter_entry(context: &mut Context<'_, ViewState>) -> Result<Value, Error> {
    tell_place(context)?;
    context.dispatch("dir.enter", json!({}))
}

/// What `view.follow` acts on.
enum ToFollow<'a> {
    /// The link with this id: the focused one, or without one in a results
    /// document the first on the cursor's line.
    Link(&'a str),
    /// Without a focused link in a directory document, the entry under the
    /// cursor.
    Entry,
}

/// What `view.follow` acts on in `view`; `None` when there is nothing. A
/// focused link of which nothing is drawn counts as none: the reader does
/// not see what would be followed, and in a list the entry at the cursor is
/// there in its place. Asked in every turn.
fn to_follow(view: &ViewState) -> Option<ToFollow<'_>> {
    let shown = view.active();
    let counts = |focus: &&str| is_drawn(view, focus);
    if let Some(focus) = shown.focus.as_deref().filter(counts) {
        return Some(ToFollow::Link(focus));
    }
    if view.dir_current() {
        let line = shown.layout.lines.get(shown.cursor)?;
        return shown
            .entries
            .contains_key(&line.block)
            .then_some(ToFollow::Entry);
    }
    let on_line = || shown.links_on(shown.cursor).next();
    view.results_current()
        .then(on_line)
        .flatten()
        .map(ToFollow::Link)
}

/// Whether what `view.follow` acts on is the entry on the cursor's row of
/// a directory listing: the entry itself, or a focused link on that row.
pub(crate) fn follows_cursor_entry(view: &ViewState) -> bool {
    let shown = view.active();
    match to_follow(view) {
        Some(ToFollow::Entry) => true,
        Some(ToFollow::Link(focus)) => {
            view.dir_current() && shown.links_on(shown.cursor).any(|on| on == focus)
        }
        None => false,
    }
}

/// Whether the session's current document is a list: results or a
/// directory.
fn in_list(view: &ViewState) -> bool {
    view.dir_current() || view.results_current()
}

/// Whether a cell of the link `id` is drawn. Reads the rows of the screen
/// at most.
fn is_drawn(view: &ViewState, id: &str) -> bool {
    let Ok(rows) = view.active_rows() else {
        return false;
    };
    let shown = view.active();
    let mut on_screen = shown.top..shown.top.saturating_add(rows);
    if view.dir_shown() {
        // The pane fits each name in its row.
        return on_screen.any(|index| shown.links_on(index).any(|on| on == id));
    }
    let columns = view.text_columns();
    on_screen.any(|index| shown.draws_link(id, index, columns))
}

/// Whether `view.follow` has something to follow that the reader sees: a
/// focused link of which a cell is drawn, or the entry on the cursor's
/// line of a list. Asked in every turn.
pub(crate) fn follows_on_screen(view: &ViewState) -> bool {
    to_follow(view).is_some()
}

/// Reports where the view is (`nav.update`), for the way back.
pub(crate) fn tell_place(context: &mut Context<'_, ViewState>) -> Result<(), Error> {
    if let Some(position) = context.state_mut().active().position() {
        let here = context.dispatch("session.info", json!({}))?["location"].take();
        let params = context.state_mut().place_to_tell(position, &here);
        context.dispatch("nav.update", params)?;
        let here = context.dispatch("session.info", json!({}))?["location"].take();
        context.state_mut().away.agree(here);
    }
    Ok(())
}

fn no_link() -> Error {
    Error::nothing_to_do(
        "view.no_link",
        "no link is focused: move to one with `view.goto target=link`",
    )
}

/// Follows `link` as `view.follow` does the focused one, wherever it is:
/// reports the cursor and the top line first, for the way back.
pub(crate) fn follow_from_here(
    context: &mut Context<'_, ViewState>,
    link: &str,
) -> Result<Value, Error> {
    tell_place(context)?;
    crate::results::following(context, link, |context| follow_link(context, link))
}

/// Says in the message line what the image file is that `followed`, a result of
/// `nav.follow`, names: `green.png: image, 100 x 80`, without the size where
/// the header of the file gives none. The name is without its directories, so
/// that a long path does not push the size off the line.
fn tell_image(context: &mut Context<'_, ViewState>, followed: &Value) {
    let path = Path::new(followed["path"].as_str().unwrap_or_default());
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let size = followed["width"]
        .as_u64()
        .zip(followed["height"].as_u64())
        .map(|(width, height)| format!(", {width} x {height}"))
        .unwrap_or_default();
    let message = format!("{name}: image{size}");
    context.state_mut().set_message(Some(message));
}

/// Calls `nav.follow` with `link`; an external URL goes to the external
/// URL policy, and of an image the message line says what it is.
fn follow_link(context: &mut Context<'_, ViewState>, link: &str) -> Result<Value, Error> {
    let result = context.dispatch("nav.follow", json!({ "link": link }))?;
    if result["kind"] == "external" {
        let url = result["url"].as_str().unwrap_or_default().to_owned();
        crate::external::follow(context, &url);
    } else if result["kind"] == "image" {
        tell_image(context, &result);
    }
    Ok(result)
}

/// Registers `view.follow`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.clear_link",
            Layer::View,
            Stability::Unstable,
            "Ends the choice of a link made with `view.goto target=link`. \
             With none chosen it does nothing and is no error. A motion ends \
             the choice too, and so does `search.clear`.",
        ),
        |view: &mut ViewState, _: NoParams| {
            view.end_choice();
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "view.follow",
            Layer::View,
            Stability::Unstable,
            "Follows the link focused in the view (`view.goto target=link`): \
             reports the cursor and top line to the session (`nav.update`) \
             and calls `nav.follow` with the link's id. Returns the result \
             of `nav.follow`; an external URL is then copied, handed to \
             the reader's program or asked about, as the option \
             `nav.external_open` says, and the message line tells which. \
             An image file is not opened: the message line says its name \
             and its size in pixels. \
             A focused link of which nothing is on the screen counts as \
             none; the focus stays. With no link focused in a directory \
             document it calls `dir.enter` on the entry under the cursor \
             instead; in a results document it follows the first link on \
             the cursor line. Error 1002 (view.no_link) when no link is \
             focused in any other document or the cursor line of a \
             results document has none, error 1006 (view.no_client) when \
             no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, _: NoParams| {
            let view = context.state_mut();
            view.client_size()?;
            if in_list(view) {
                // The entry of the cursor may be what is followed.
                view.go_back_to_move();
            }
            let link = match to_follow(view) {
                Some(ToFollow::Link(link)) => link.to_owned(),
                // Without an entry `dir.enter` says so.
                _ if view.dir_current() => return enter_entry(context),
                _ => return Err(no_link()),
            };
            follow_from_here(context, &link)
        },
    )
}
