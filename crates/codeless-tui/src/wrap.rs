//! `view.wrap`: wrap or scroll the table or code block under the cursor,
//! or, outside one, the lines of the whole document.
//!
//! The layout chooses on its own how a table or a code block is fitted
//! to the width: a table shrinks and wraps its cells, or scrolls when it
//! cannot; a code block wraps its long lines. This command overrides
//! that for one block (`codeless_layout::BlockMode`): the override is
//! kept per block id, for as long as the same revision of the document
//! is shown, and leaves every other block as the layout made it.
//!
//! With the cursor outside a table or a code block the command acts on
//! the document: the lines of a source or text document wrap at the
//! width or are chopped and scroll sideways. That choice starts as the
//! option `view.wrap` says and is kept, too, while the same revision is
//! shown.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_layout::BlockMode;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
}

/// Registers `view.wrap`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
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
             it starts as the option `view.wrap` says. The choice is \
             remembered for that block, or that document, only while the \
             same revision of the document is shown; other blocks keep the \
             layout's own choice. Scrolling resets the horizontal offset to \
             0. Returns the `block` id (not for the document), its `kind` \
             (table, code or document) and whether it wraps now as \
             `enabled`: a table whose columns cannot meet their minimum \
             widths scrolls even when asked to wrap. Error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: WrapParams| {
            view.client_size()?;
            let Some((block, table, wrapped)) = view.active().wrap_target() else {
                let enabled = p.enabled.unwrap_or(!view.active().wraps_lines());
                view.set_document_wrap(enabled)?;
                return Ok(WrapResult {
                    block: None,
                    kind: "document",
                    enabled,
                });
            };
            let enabled = p.enabled.unwrap_or(!wrapped);
            let mode = if enabled {
                BlockMode::Wrap
            } else {
                BlockMode::Scroll
            };
            view.set_block_mode(block.clone(), mode)?;
            let enabled = view
                .active()
                .wrap_target()
                .is_none_or(|(_, _, wrapped)| wrapped);
            Ok::<_, Error>(WrapResult {
                block: Some(block),
                kind: if table { "table" } else { "code" },
                enabled,
            })
        },
    )
}
