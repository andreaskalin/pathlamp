//! `doc.*`: queries on one file, given by `path`.

use std::io;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::Document;
use codeless_text::{RangeSpec, TextStore, sanitise};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, JsonSchema)]
struct ParseParams {
    /// The file to parse.
    path: String,
}

#[derive(Serialize, JsonSchema)]
struct ParseResult {
    document: Document,
}

#[derive(Deserialize, JsonSchema)]
struct TextParams {
    /// The file to read.
    path: String,
    /// The range to return, by `offset` or `line`/`col` bounds; `end` is
    /// exclusive. Omitted: the whole file.
    #[serde(default)]
    range: Option<RangeSpec>,
}

#[derive(Serialize, JsonSchema)]
struct TextResult {
    /// The text in the range, sanitised: control and bidi characters are
    /// replaced by visible stand-ins.
    text: String,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "doc.parse",
            Layer::Primitive,
            Stability::Unstable,
            "Parses a file into a document: its text and a tree of blocks. \
             Kind `text` gives one `line` block per line.",
        ),
        |p: ParseParams| {
            let text = read(&p.path)?;
            Ok(ParseResult {
                document: Document::from_text(p.path, text),
            })
        },
    )?;
    registry.register(
        CommandSpec::new(
            "doc.text",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the sanitised text of a file in a range, or all of it.",
        ),
        |p: TextParams| {
            let store = read(&p.path)?;
            let text = match p.range {
                None => store.text(),
                Some(spec) => {
                    let range = store.resolve_range(&spec).map_err(|e| {
                        Error::invalid_params("doc.invalid_range", format!("invalid range: {e}"))
                    })?;
                    &store.text()[range.start.offset..range.end.offset]
                }
            };
            Ok(TextResult {
                text: sanitise(text).into_owned(),
            })
        },
    )
}

/// Reads and decodes a file. Missing is `1001 doc.not_found`; present
/// but unreadable (a directory, no permission) is `1003 doc.unreadable`.
fn read(path: &str) -> Result<TextStore, Error> {
    let bytes = std::fs::read(path).map_err(|e| {
        let message = format!("cannot read `{path}`: {e}");
        let error = if e.kind() == io::ErrorKind::NotFound {
            Error::not_found("doc.not_found", message)
        } else {
            Error::not_permitted("doc.unreadable", message)
        };
        error.with_data("path", path.into())
    })?;
    Ok(TextStore::from_bytes(&bytes))
}
