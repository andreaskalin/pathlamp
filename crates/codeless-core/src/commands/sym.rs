//! `sym.*`: the symbols of source code (`docs/architecture.md`,
//! Symbols; P50). An open `source` document is answered from what its
//! highlighting job extracted, so no command parses it a second time
//! on the main thread; a file that is not open is extracted in the
//! calling thread, which is what `codeless run` wants.

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::{Document, DocumentKind};
use schemars::JsonSchema;
use serde::Deserialize;

use super::doc::{current, long_line_threshold, parse, resolve_lenient};
use super::open::Open;
use crate::highlight::{Highlights, symbol_source};
use crate::index::Indexing;
use crate::symbols::{Outline, Source};

#[derive(Deserialize, JsonSchema)]
struct OutlineParams {
    /// The file. Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
}

/// What an outline was asked of.
pub(super) enum Asked {
    /// A `source` document, open or not: its outline.
    Source(Outline),
    /// Anything else. The file `path` named, parsed by its kind; `None`
    /// when no path was given, for the current document.
    Other(Option<Box<Document>>),
}

/// Whose outline `path` asks for (`None`: the current document's), and
/// the outline itself when that is a `source` document: from the
/// session for an open one, also when `path` names it, and extracted
/// here for a file that is not open. The errors are those of `doc.parse`,
/// and `1001 doc.no_current` without a path and a current document.
pub(super) fn asked(context: &mut Context<'_, Open>, path: Option<&str>) -> Result<Asked, Error> {
    let threshold = long_line_threshold(context);
    let open = context.state_mut();
    let open_source = match path {
        None => Some(current(open)?),
        Some(path) => open.get(path).or_else(|| open.get(&resolve_lenient(path))),
    }
    .filter(|document| document.kind == DocumentKind::Source)
    .map(|document| {
        (
            document.path.clone(),
            document.revision,
            symbol_source(document),
        )
    });
    Ok(match (open_source, path) {
        (Some((path, revision, source)), _) => {
            Asked::Source(highlights(context).outline(&path, revision, source))
        }
        (None, None) => Asked::Other(None),
        (None, Some(path)) => {
            let document = parse(path, threshold)?;
            if document.kind == DocumentKind::Source {
                Asked::Source(highlights(context).extract(&document, threshold))
            } else {
                Asked::Other(Some(Box::new(document)))
            }
        }
    })
}

fn highlights<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Highlights {
    context
        .other_state::<Highlights>()
        .expect("the highlighting slot is inserted at registration")
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Indexing::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "sym.outline",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the definitions of a source file, or of the current \
             document when `path` is omitted, in source order: name, kind, \
             level and location. `source` says which symbol source found \
             them: `scopes`, or `none` for a language without symbol rules \
             and for a document that is no source code, which have no \
             symbols. An open document is answered from what its \
             highlighting job extracted: `complete` is false, with no \
             symbols, until that job has finished, and `sym.upgraded` then \
             carries the result. A file that is not open is extracted at \
             once.",
        ),
        |context: &mut Context<'_, Open>, p: OutlineParams| {
            Ok(match asked(context, p.path.as_deref())? {
                Asked::Source(outline) => outline,
                Asked::Other(_) => Outline::complete(&[], Source::None),
            })
        },
    )
}
