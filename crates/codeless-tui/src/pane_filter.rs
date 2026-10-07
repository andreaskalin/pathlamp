//! `pane.filter` and `pane.find`: the same two commands for every pane
//! that lists entries. The directory pane hands them to `dir.filter`
//! and `dir.find`; the table of contents and the history pane apply
//! the generic list functions of `codeless-nav` to their own lists, and
//! so does the help pane.
//!
//! A filter narrows what the pane shows and nothing else: `doc.outline`
//! and the directory listing are not touched. Find moves the cursor (the
//! document, for the table of contents, which has no cursor of its own)
//! and leaves the list whole.

use codeless_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::dir_pane;
use crate::help_pane;
use crate::history;
use crate::pane::target;
use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Substring,
    Fuzzy,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Way {
    Next,
    Prev,
}

#[derive(Deserialize, JsonSchema)]
struct FilterParams {
    /// Keep the entries containing this text, ignoring case; empty
    /// clears the filter.
    #[serde(default)]
    text: String,
    /// `substring` (default). `fuzzy` is not available yet: error 1004.
    mode: Option<Mode>,
    /// The pane; default the focused one.
    name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct FindParams {
    /// The text to find in an entry, ignoring case.
    text: String,
    /// `next` (default) or `prev`.
    direction: Option<Way>,
    /// The pane; default the focused one.
    name: Option<String>,
}

fn no_list(name: &str) -> Error {
    Error::nothing_to_do(
        "pane.no_list",
        format!("the pane `{name}` has no list to filter or search"),
    )
    .with_data("name", name.into())
}

fn not_current() -> Error {
    Error::nothing_to_do(
        "pane.not_current",
        "the directory is current only while the `dir` pane has focus: focus it first",
    )
}

fn filter(context: &mut Context<'_, ViewState>, p: FilterParams) -> Result<Value, Error> {
    let name = target(context.state_mut(), p.name)?;
    if matches!(p.mode, Some(Mode::Fuzzy)) {
        return Err(Error::unavailable(
            "pane.fuzzy_unavailable",
            "fuzzy filtering is not available yet",
        ));
    }
    let view = context.state_mut();
    match name.as_str() {
        dir_pane::NAME => {
            if !(view.panes.is_focused(dir_pane::NAME) && view.dir_current()) {
                return Err(not_current());
            }
            context.dispatch("dir.filter", json!({ "text": p.text }))
        }
        "toc" => {
            view.toc.set_filter(&p.text);
            Ok(json!({}))
        }
        history::NAME => {
            view.history.set_filter(&p.text);
            Ok(json!({}))
        }
        help_pane::NAME => {
            view.help.set_filter(&p.text);
            Ok(json!({}))
        }
        _ => Err(no_list(&name)),
    }
}

fn find(context: &mut Context<'_, ViewState>, p: FindParams) -> Result<Value, Error> {
    let name = target(context.state_mut(), p.name)?;
    let (way, direction) = match p.direction.unwrap_or(Way::Next) {
        Way::Next => ("next", codeless_nav::Direction::Next),
        Way::Prev => ("prev", codeless_nav::Direction::Prev),
    };
    let no_match = |text: &str| {
        Error::nothing_to_do("pane.no_match", "no listed entry matches")
            .with_data("text", text.into())
    };
    let view = context.state_mut();
    match name.as_str() {
        dir_pane::NAME => {
            if !(view.panes.is_focused(dir_pane::NAME) && view.dir_current()) {
                return Err(not_current());
            }
            context.dispatch("dir.find", json!({ "text": p.text, "direction": way }))
        }
        "toc" => {
            let line = view.area().cursor_source_line().unwrap_or(1);
            let to = view
                .toc
                .find(line, &p.text, direction)
                .ok_or_else(|| no_match(&p.text))?;
            context.dispatch("view.goto", json!({ "target": "line", "value": to }))
        }
        history::NAME => {
            let index = view
                .history
                .find(&p.text, direction)
                .ok_or_else(|| no_match(&p.text))?;
            Ok(json!({ "index": index }))
        }
        help_pane::NAME => {
            let index = view
                .help
                .find(&p.text, direction)
                .ok_or_else(|| no_match(&p.text))?;
            Ok(json!({ "index": index }))
        }
        _ => Err(no_list(&name)),
    }
}

/// Registers `pane.filter` and `pane.find`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "pane.filter",
            Layer::View,
            Stability::Unstable,
            "Narrows the list of the pane `name` (default the focused one) \
             to the entries containing `text`, ignoring case, until it is \
             cleared with an empty `text`. `dir`: `dir.filter`; the pane \
             must have focus, since the directory is current only then. \
             `toc`: the headings shown; the selection stays on the nearest \
             shown heading before the cursor. `history`: the rows shown; \
             the cursor moves to the nearest row left, and clearing puts \
             it back on the entry it was on before. `help`: the rows \
             whose text contains it, each context keeping its heading \
             while it has a row; the cursor moves like `history`'s. \
             `doc.outline` and \
             `fs.list` are not changed. `mode` `fuzzy` is not available \
             yet: error 1004 (pane.fuzzy_unavailable). Error 1002 \
             (pane.not_current) for the `dir` pane without focus, \
             (pane.no_list) for a pane with no list, (pane.no_focus) with \
             no `name` while the document has focus. Error -32602 \
             (pane.unknown, pane.not_open) for a name that is no pane or a \
             pane that is not open.",
        ),
        |context: &mut Context<'_, ViewState>, p: FilterParams| filter(context, p),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "pane.find",
            Layer::View,
            Stability::Unstable,
            "Moves to the next (default) or previous entry of the pane \
             `name` (default the focused one) containing `text`, ignoring \
             case, wrapping around, and leaves the list whole. `dir`: \
             `dir.find`, returning what it returns; the pane must have \
             focus. `toc`: the document moves to the heading (`view.goto \
             target=line`). `history`: the pane cursor moves, returning \
             its `index`. `help`: the same, over the text of the rows \
             and headings, and the document's search is not touched. Only \
             the entries a filter leaves are searched. \
             Error 1002 (pane.no_match) when no entry matches, and the \
             errors of `pane.filter`.",
        ),
        |context: &mut Context<'_, ViewState>, p: FindParams| find(context, p),
    )
}
