//! `search.headings`: the current document's outline, fuzzy-matched by
//! heading text. The outline is what `doc.outline` gives (a markdown
//! document's headings, a source document's definitions), so nothing of
//! the document is touched here.

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::open::Open;

#[derive(Deserialize, JsonSchema)]
struct HeadingsParams {
    /// What to look for: every character must occur in the heading's
    /// text, in order.
    pattern: String,
}

#[derive(Serialize, JsonSchema)]
struct HeadingsResult {
    /// The matching headings as `doc.outline` gives them, each with
    /// `score` and `positions`, best first.
    headings: Vec<Value>,
    /// As in `doc.outline`.
    complete: bool,
}

fn headings(context: &mut Context<'_, Open>, p: HeadingsParams) -> Result<HeadingsResult, Error> {
    let outline = match context.dispatch("doc.outline", json!({})) {
        Ok(outline) => outline,
        Err(e) if e.kind() == "doc.no_current" => {
            return Ok(HeadingsResult {
                headings: Vec::new(),
                complete: true,
            });
        }
        Err(e) => return Err(e),
    };
    let complete = outline["complete"].as_bool().unwrap_or(true);
    let all = outline["headings"].as_array().cloned().unwrap_or_default();
    let found = codeless_search::fuzzy::fuzzy_match(
        &p.pattern,
        all.iter().map(|h| h["text"].as_str().unwrap_or_default()),
    );
    let headings = found
        .into_iter()
        .map(|m| {
            let mut heading = all[m.index].clone();
            heading["score"] = m.score.into();
            heading["positions"] = m.positions.into();
            heading
        })
        .collect();
    Ok(HeadingsResult { headings, complete })
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "search.headings",
            Layer::Session,
            Stability::Unstable,
            "Fuzzy-matches the headings of the current document by their \
             text. `headings` are those of `doc.outline` (of a source \
             document, its definitions), each with `score` and the \
             matched character `positions` of its `text`, best first, \
             ties in document order; `complete` is as `doc.outline` gives \
             it. Smart case: insensitive unless the pattern has an \
             upper-case letter. An empty pattern lists every heading in \
             document order. A document with no outline, or no document \
             open, gives no headings, complete. Starts no job.",
        ),
        headings,
    )
}
