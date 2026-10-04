//! `nav.*`: moving the session's current location, and the history of
//! those moves. The history itself is `codeless_nav::HistoryStack`,
//! held in the session's [`Open`] state next to the location it records.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::Location;
use codeless_text::{Pos, PosSpec, TextStore};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::load;
use super::open::Open;

#[derive(Deserialize, JsonSchema)]
struct GotoParams {
    /// The file to go to; opened if it is not open.
    path: String,
    /// 1-based line. Omitted, with `offset` omitted too: the start.
    #[serde(default)]
    line: Option<usize>,
    /// 1-based column in Unicode scalar values; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
    /// Byte offset; must agree with `line` and `col` when both are given.
    #[serde(default)]
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many entries to move; a negative count goes the other way.
    /// Default 1.
    #[serde(default)]
    count: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
struct UpdateParams {
    /// The cursor's 1-based line.
    #[serde(default)]
    line: Option<usize>,
    /// The cursor's 1-based column; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
    /// The cursor's byte offset, exact on a wrapped row; must agree with
    /// `line` and `col` when both are given.
    #[serde(default)]
    offset: Option<usize>,
    /// The 1-based source line at the top of the view.
    #[serde(default)]
    top_line: Option<usize>,
    /// The view's horizontal scroll, in columns.
    #[serde(default)]
    hscroll: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct JumpParams {
    /// The history entry to move to, from `nav.history`.
    index: usize,
}

/// One history entry, as `nav.history` lists it.
#[derive(Serialize, JsonSchema)]
struct HistoryEntry {
    index: usize,
    location: Location,
}

/// `nav.history` returns the whole stack, oldest first.
#[derive(Serialize, JsonSchema)]
struct HistoryList {
    entries: Vec<HistoryEntry>,
    /// The entry the session is at; 0 when the history is empty.
    index: usize,
}

/// `nav.history` takes no parameters.
#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// `nav.update` returns an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "nav.goto",
            Layer::Session,
            Stability::Unstable,
            "Jumps to a position in a file: opens the file if it is not open, \
             makes it the current document at that position, and records the \
             jump in the history. The location left keeps the cursor and view \
             last reported with `nav.update`. A jump made after `nav.back` \
             discards the entries ahead; a jump to the place the history is \
             at (same path and line) adds no entry. Returns the location.",
        ),
        |open: &mut Open, p: GotoParams| {
            let document = load(open, &p.path)?;
            let pos = position(&document.text, p.offset, p.line, p.col)?.unwrap_or(START);
            Ok::<Location, Error>(open.jump(document, pos).clone())
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.back",
            Layer::Session,
            Stability::Unstable,
            "Goes back `count` entries in the history, restoring the cursor \
             and view recorded there; the location left is recorded first, \
             so `nav.forward` returns to it. Fewer than `count` entries back: \
             nothing moves, error 1002. Returns the location.",
        ),
        |open: &mut Open, p: StepParams| step(open, p.count.unwrap_or(1).saturating_neg()),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.forward",
            Layer::Session,
            Stability::Unstable,
            "Goes forward `count` entries in the history, undoing `nav.back`. \
             Fewer than `count` entries ahead: nothing moves, error 1002. \
             Returns the location.",
        ),
        |open: &mut Open, p: StepParams| step(open, p.count.unwrap_or(1)),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.history",
            Layer::Session,
            Stability::Unstable,
            "Lists the whole history, the oldest entry first, the current \
             entry included: `entries`, each with its `index` and \
             `location`, and `index`, the entry the session is at.",
        ),
        |open: &mut Open, _: NoParams| {
            let history = open.history();
            Ok::<HistoryList, Error>(HistoryList {
                entries: history
                    .entries()
                    .iter()
                    .enumerate()
                    .map(|(index, location)| HistoryEntry {
                        index,
                        location: location.clone(),
                    })
                    .collect(),
                index: history.index().unwrap_or(0),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.jump",
            Layer::Session,
            Stability::Unstable,
            "Moves to the history entry at `index` (see `nav.history`), \
             restoring the cursor and view recorded there. Adds and removes \
             no entry; the location left is recorded first. An `index` \
             outside the history: error 1001, nothing moves. Returns the \
             location.",
        ),
        |open: &mut Open, p: JumpParams| {
            let Some(entry) = open.history().entries().get(p.index) else {
                return Err(Error::not_found(
                    "nav.no_such_index",
                    format!("the history has no entry {}", p.index),
                ));
            };
            let document = load(open, &entry.path.clone())?;
            Ok(open
                .jump_to(p.index, document)
                .expect("the entry was there a moment ago")
                .clone())
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "nav.update",
            Layer::Session,
            Stability::Unstable,
            "The client reports where its cursor and view are in the current \
             document. Stores them in the current location, keeping what is \
             not given; adds no history entry and does not change the \
             generation. With no document open, error 1001.",
        ),
        |open: &mut Open, p: UpdateParams| {
            let document = open
                .current()
                .ok_or_else(|| Error::not_found("nav.no_document", "no document is open"))?;
            let pos = position(&document.text, p.offset, p.line, p.col)?;
            if p.top_line == Some(0) {
                return Err(Error::invalid_params(
                    "nav.invalid_view",
                    "top_line is 1-based",
                ));
            }
            open.update(pos, p.top_line, p.hscroll);
            Ok(Empty {})
        },
    )
}

/// `nav.back` and `nav.forward`: move `delta` entries (negative: back),
/// reading the document of the entry reached again if it was closed.
fn step(open: &mut Open, delta: i64) -> Result<Location, Error> {
    let Some(entry) = open.history_entry(delta) else {
        let count = delta.unsigned_abs();
        let direction = if delta < 0 { "back" } else { "forward" };
        let message = if count == 1 {
            format!("nothing to go {direction} to")
        } else {
            format!("the history has fewer than {count} entries {direction}")
        };
        return Err(Error::nothing_to_do("nav.no_history", message));
    };
    let document = load(open, &entry.path)?;
    Ok(open
        .step(delta, document)
        .expect("the entry was there a moment ago")
        .clone())
}

/// The start of a document.
pub(super) const START: Pos = Pos {
    offset: 0,
    line: 1,
    col: 1,
};

/// The position the parameters give in `text`, as `PosSpec` resolves
/// it; `None` when none is given. One that does not resolve (out of
/// range, or `offset` and `line` disagreeing) is `-32602`.
pub(super) fn position(
    text: &TextStore,
    offset: Option<usize>,
    line: Option<usize>,
    col: Option<usize>,
) -> Result<Option<Pos>, Error> {
    if offset.is_none() && line.is_none() && col.is_none() {
        return Ok(None);
    }
    text.resolve(&PosSpec { offset, line, col })
        .map(Some)
        .map_err(|e| {
            Error::invalid_params("nav.invalid_position", format!("invalid position: {e}"))
        })
}
