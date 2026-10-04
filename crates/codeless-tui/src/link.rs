//! Link focus: `view.goto target=link` and `view.follow`.
//!
//! Which link has focus is state of the view ([`ViewState::focus`]), the
//! id of a link as the layout's runs carry it (`Run.link`). Only links
//! with a run on a visible layout line are candidates, in the order
//! their first visible run appears; a link wrapped over several lines
//! is one link. Focus stops at the last (or first) visible link, it
//! does not wrap, and it is cleared when the document changes or is
//! laid out again.
//!
//! `view.follow` reports the cursor and the top line to the session
//! with `nav.update`, so that going back restores them, and then calls
//! `nav.follow` with the focused link's id. The view shows what the
//! session then holds ([`crate::view::follow`]); an external URL is
//! shown in the status line's message and nothing is opened.

use codeless_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use serde_json::{Value, json};

use crate::motion::Direction;
use crate::view::{NoParams, ViewState};

/// The links with a run on a visible layout line, each once, in the
/// order of their first visible run, with the layout line of it.
pub(crate) fn visible_links(view: &ViewState, rows: usize) -> Vec<(&str, usize)> {
    let mut links: Vec<(&str, usize)> = Vec::new();
    for (index, line) in view
        .layout
        .lines
        .iter()
        .enumerate()
        .skip(view.top)
        .take(rows)
    {
        for id in line.runs.iter().filter_map(|run| run.link.as_deref()) {
            if !links.iter().any(|(seen, _)| *seen == id) {
                links.push((id, index));
            }
        }
    }
    links
}

/// Moves the focus one visible link on, or back. Without a focus on a
/// visible link, `next` takes the first and `prev` the last; at the
/// end nothing moves. Puts the cursor on the link's line.
pub(crate) fn move_focus(view: &mut ViewState, direction: Direction, rows: usize) {
    let links = visible_links(view, rows);
    let current = view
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
        view.focus = Some(id);
        view.cursor = line;
    }
}

/// The source line the layout line `index` starts on, 1 without one.
fn source_line(view: &ViewState, index: usize) -> usize {
    view.layout
        .lines
        .get(index)
        .map_or(1, |line| line.source.start.line)
}

/// Registers `view.follow`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "view.follow",
            Layer::View,
            Stability::Unstable,
            "Follows the link focused in the view (`view.goto target=link`): \
             reports the cursor and top line to the session (`nav.update`) \
             and calls `nav.follow` with the link's id. Returns the result \
             of `nav.follow`; an external URL is shown in the message line \
             and nothing is opened. Error 1002 (view.no_link) when no link \
             is focused, error 1006 (view.no_client) when no client is \
             attached.",
        ),
        |context: &mut Context<'_, ViewState>, _: NoParams| {
            let view = context.state_mut();
            view.client_size()?;
            let Some(link) = view.focus.clone() else {
                return Err(Error::nothing_to_do(
                    "view.no_link",
                    "no link is focused: move to one with `view.goto target=link`",
                ));
            };
            let line = view.cursor_source_line().unwrap_or(1);
            let top_line = source_line(view, view.top);
            context.dispatch("nav.update", json!({ "line": line, "top_line": top_line }))?;
            let result = context.dispatch("nav.follow", json!({ "link": link }))?;
            if result["kind"] == "external" {
                let url = result["url"].as_str().unwrap_or_default().to_owned();
                context.state_mut().set_message(Some(url));
            }
            Ok::<Value, Error>(result)
        },
    )
}
