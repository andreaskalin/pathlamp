//! `view.record`: one table row as field and value lines.
//!
//! Like `psql`'s `\x`: while the record view is on and the cursor is
//! in a table, the document area shows the row under the cursor, one
//! field per line with its column's header as the label
//! (`codeless_layout::layout_record`), in place of the document. The
//! cursor keeps moving in the table's own layout, so moving it to
//! another row shows that row's record; out of the table the document
//! shows again, and the record view with it on the next table. Turning
//! it off returns to the table as it was, whichever stage it was laid
//! out in.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::window_tests::oracle::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct RecordParams {
    /// Whether the record view is on. Omitted: flips it.
    enabled: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct RecordResult {
    /// Whether the record view is on.
    enabled: bool,
    /// The table row the cursor is in, the header row being 0; null when
    /// the cursor is not in a table.
    row: Option<usize>,
}

/// Registers `view.record`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.record",
            Layer::View,
            Stability::Unstable,
            "Turns the record view on or off with `enabled`, or flips it \
             without: the table row under the cursor is shown as one field \
             per line, the column header as its label, instead of the \
             document. Moving the cursor to another row shows that row. \
             Off returns to the table as it was. Returns `enabled` and the \
             table `row` (the header is 0). Error 1002 (view.no_table) when \
             turned on with the cursor outside a table, error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: RecordParams| {
            view.client_size()?;
            let shown = view.active_mut();
            let row = shown.set_record(p.enabled)?;
            Ok::<_, Error>(RecordResult {
                enabled: shown.record,
                row,
            })
        },
    )
}
