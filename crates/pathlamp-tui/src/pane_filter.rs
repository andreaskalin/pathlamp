//! `pane.filter` and `pane.find`: the same two commands for every pane
//! that lists entries. The directory pane hands them to `dir.filter`
//! and `dir.find`; the table of contents and the history pane apply
//! the generic list functions of `pathlamp-nav` to their own lists, or
//! for `mode=fuzzy` keep what `text.fuzzy` accepts.
//!
//! A filter narrows what the pane shows and nothing else: `doc.outline`
//! and the directory listing are not touched. Find moves the cursor (the
//! document, for the table of contents, which has no cursor of its own)
//! and leaves the list whole.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::dir_pane;
use crate::history;
use crate::pane::target;
use crate::view::ViewState;

#[derive(Deserialize, JsonSchema, Clone, Copy)]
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
    /// `substring` (default), or `fuzzy`: the characters of `text` in
    /// order, smart case.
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

/// For a fuzzy filter, the indices of the `candidates` that `text.fuzzy`
/// keeps for `text`, in list order (not by score); `None` for a
/// substring filter or an empty `text`.
fn kept_by_fuzzy(
    context: &mut Context<'_, ViewState>,
    fuzzy: bool,
    text: &str,
    candidates: &[String],
) -> Result<Option<Vec<usize>>, Error> {
    if !fuzzy || text.is_empty() {
        return Ok(None);
    }
    let found = context.dispatch(
        "text.fuzzy",
        json!({ "pattern": text, "candidates": candidates }),
    )?;
    let mut kept: Vec<usize> = found["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["index"].as_u64().and_then(|i| usize::try_from(i).ok()))
        .collect();
    kept.sort_unstable();
    Ok(Some(kept))
}

fn filter(context: &mut Context<'_, ViewState>, p: FilterParams) -> Result<Value, Error> {
    let name = target(context.state_mut(), p.name)?;
    let fuzzy = matches!(p.mode, Some(Mode::Fuzzy));
    let view = context.state_mut();
    match name.as_str() {
        dir_pane::NAME => {
            if !(view.panes.is_focused(dir_pane::NAME) && view.dir_current()) {
                return Err(not_current());
            }
            let mode = if fuzzy { "fuzzy" } else { "substring" };
            context.dispatch("dir.filter", json!({ "text": p.text, "mode": mode }))
        }
        "toc" => {
            let candidates = view.toc.texts();
            let kept = kept_by_fuzzy(context, fuzzy, &p.text, &candidates)?;
            context.state_mut().toc.set_filter(&p.text, kept);
            Ok(json!({}))
        }
        history::NAME => {
            let candidates = view.history.names();
            let kept = kept_by_fuzzy(context, fuzzy, &p.text, &candidates)?;
            context.state_mut().history.set_filter(&p.text, kept);
            Ok(json!({}))
        }
        _ => Err(no_list(&name)),
    }
}

fn find(context: &mut Context<'_, ViewState>, p: FindParams) -> Result<Value, Error> {
    let name = target(context.state_mut(), p.name)?;
    let (way, direction) = match p.direction.unwrap_or(Way::Next) {
        Way::Next => ("next", pathlamp_nav::Direction::Next),
        Way::Prev => ("prev", pathlamp_nav::Direction::Prev),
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
            let place = view.area().outline_place().unwrap_or((1, 0));
            let to = view
                .toc
                .find(place, &p.text, direction)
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
             it back on the entry it was on before. `doc.outline` and \
             `fs.list` are not changed. `mode` `fuzzy` keeps the entries \
             that hold the characters of `text` in order (smart case), in \
             list order and not by score: `dir` through `dir.filter \
             mode=fuzzy`, `toc` and `history` through `text.fuzzy`. Error 1002 \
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
             its `index`. Only the entries a filter leaves are searched. \
             Error 1002 (pane.no_match) when no entry matches, and the \
             errors of `pane.filter`.",
        ),
        |context: &mut Context<'_, ViewState>, p: FindParams| find(context, p),
    )
}
