//! `view.wrap`: wrap or scroll the table or code block under the cursor,
//! or, outside one, the lines of the whole document.
//!
//! The layout chooses on its own how a table or a code block is fitted
//! to the width: a table shrinks and wraps its cells, or scrolls when it
//! cannot; a code block wraps its long lines. This command overrides
//! that for one block (`pathlamp_layout::BlockMode`): the override is
//! kept per block id, for as long as the same revision of the document
//! is shown, and leaves every other block as the layout made it.
//!
//! With the cursor outside a table or a code block the command acts on
//! the document: the lines of a source or text document wrap at the
//! width or are chopped and scroll sideways. That choice starts as the
//! option `view.wrap` says and is kept, too, while the same revision is
//! shown. The entries of a list of results do the same, but start
//! wrapped whatever the option says.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::help::sheet::{Bound, keys_of};
use pathlamp_layout::BlockMode;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct WrapParams {
    /// Whether the block wraps; false scrolls it sideways. Omitted:
    /// flips what it does now.
    enabled: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct WrapResult {
    /// The id of the table or code block; absent for the document.
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<String>,
    /// `table`, `code` or `document`.
    kind: &'static str,
    /// Whether the block, or the document, wraps now. A table whose columns cannot meet
    /// their floors scrolls even when asked to wrap.
    enabled: bool,
    /// Why wrapping was asked for and did not happen: `too_wide`, a table
    /// whose columns' minimum widths do not fit the width. Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

/// The keys the active keymap binds in the key context `of`, as the key
/// sheet finds them.
pub(crate) fn bound(context: &mut Context<'_, ViewState>, of: &str) -> Vec<Bound> {
    let Ok(listed) = context.dispatch("keys.effective", json!({ "context": of })) else {
        return Vec::new();
    };
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    listed["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| Bound {
            keys: text(&b["keys"]),
            command: text(&b["command"]),
            origin: text(&b["origin"]),
            context: text(&b["context"]),
            labelled: None,
            summary: None,
        })
        .collect()
}

/// The first key bound to a `view.hscroll` command whose `count` has the
/// sign of `direction`.
fn scroll_key(bound: &[Bound], direction: i64) -> Option<String> {
    let command = bound.iter().map(|b| b.command.as_str()).find(|command| {
        let mut words = command.split_whitespace();
        words.next() == Some("view.hscroll")
            && words
                .filter_map(|word| word.strip_prefix("count="))
                .any(|count| count.parse::<i64>().is_ok_and(|n| n.signum() == direction))
    })?;
    keys_of("document", bound, command).into_iter().next()
}

/// What the message line says of a table that does not wrap at `width`:
/// the keys come from the keymap, and a command with no key is left out.
fn too_wide_message(width: u16, bound: &[Bound]) -> String {
    let mut message = format!("table too wide to wrap at {width} columns");
    let record = keys_of("document", bound, "view.record").into_iter().next();
    let scroll = match (scroll_key(bound, -1), scroll_key(bound, 1)) {
        (Some(left), Some(right)) => Some(format!("{left} and {right} scroll")),
        (Some(left), None) => Some(format!("{left} scrolls left")),
        (None, Some(right)) => Some(format!("{right} scrolls right")),
        (None, None) => None,
    };
    let hints: Vec<String> = record
        .map(|key| format!("{key} shows a row as a record"))
        .into_iter()
        .chain(scroll)
        .collect();
    if !hints.is_empty() {
        message.push_str(" \u{2014} ");
        message.push_str(&hints.join("; "));
    }
    message
}

/// Registers `view.wrap`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "view.wrap",
            Layer::View,
            Stability::Unstable,
            "Makes the table or code block under the cursor wrap its \
             contents with `enabled` true, or scroll sideways with false \
             (see `view.hscroll`), or flips it without. With the cursor \
             outside a table or code block it does the same for the lines \
             of the whole document: a source or text document wraps its \
             long lines at the width, or chops them and scrolls sideways; \
             it starts as the option `view.wrap` says. A results document \
             does so with its entries, one row for each when they are \
             chopped; it starts wrapped, whatever the option says. The choice is \
             remembered for that block, or that document, only while the \
             same revision of the document is shown; other blocks keep the \
             layout's own choice. Scrolling resets the horizontal offset to \
             0. Returns the `block` id (not for the document), its `kind` \
             (table, code or document) and whether it wraps now as \
             `enabled`: a table whose columns cannot meet their minimum \
             widths scrolls even when asked to wrap, and then `reason` is \
             `too_wide` and the message line names the width and the keys \
             of `view.record` and sideways scrolling. Error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: WrapParams| {
            let view = context.state_mut();
            view.client_size()?;
            let target = |view: &mut ViewState| view.active().wrap_target();
            let Some((block, table, wrapped)) = view.at_place(target) else {
                let enabled = p.enabled.unwrap_or(!view.active().wraps_lines());
                view.set_document_wrap(enabled)?;
                return Ok(WrapResult {
                    block: None,
                    kind: "document",
                    enabled,
                    reason: None,
                });
            };
            let asked = p.enabled.unwrap_or(!wrapped);
            let mode = if asked {
                BlockMode::Wrap
            } else {
                BlockMode::Scroll
            };
            view.set_block_mode(block.clone(), mode)?;
            let enabled = view.at_place(target).is_none_or(|(_, _, wrapped)| wrapped);
            let too_wide = table && asked && !enabled;
            if too_wide {
                let width = view.document_width();
                let bound = bound(context, "document");
                context
                    .state_mut()
                    .set_message(Some(too_wide_message(width, &bound)));
            }
            Ok::<_, Error>(WrapResult {
                block: Some(block),
                kind: if table { "table" } else { "code" },
                enabled,
                reason: too_wide.then_some("too_wide"),
            })
        },
    )
}
