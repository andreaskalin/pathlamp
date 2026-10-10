//! `help.*`: the generated help document (`docs/decisions.md`, P43).

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::{DocumentKind, INITIAL_REVISION};
use codeless_text::TextStore;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::doc::DocInfo;
use super::open::Open;
use crate::help::{Binding, reference, sections};

/// The id and the path of the help document.
const HELP: &str = "help:keys";

/// The most groups `columns` may ask for side by side.
const MAX_COLUMNS: u8 = 4;

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The key context whose keys come first: `document`, `toc`, `dir`,
    /// `results`, `prompt`, `hints`, `select` or `help`. Omitted:
    /// `document`.
    #[serde(default)]
    context: Option<String>,
    /// How many groups of the key sheet stand side by side, 1 to 4;
    /// the client chooses it from its width. Omitted: 1.
    #[serde(default)]
    #[schemars(range(min = 1, max = 4))]
    columns: Option<u8>,
}

/// The bindings `context` holds itself, as `keys.effective` lists them.
fn own_bindings(context: &mut Context<'_, Open>, name: &str) -> Result<Vec<Binding>, Error> {
    let listed = context.dispatch("keys.effective", json!({ "context": name }))?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Ok(listed["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["context"] == name)
        .map(|b| Binding {
            keys: text(&b["keys"]),
            command: text(&b["command"]),
            origin: text(&b["origin"]),
        })
        .collect())
}

/// The help as markdown: the reference, the section of `first` in front.
fn markdown(context: &mut Context<'_, Open>, first: &str) -> Result<String, Error> {
    let others = codeless_keymap::Context::ALL
        .into_iter()
        .map(|other| other.name().to_owned())
        .filter(|name| name != first);
    let mut contexts = Vec::new();
    for name in std::iter::once(first.to_owned()).chain(others) {
        let bindings = own_bindings(context, &name)?;
        contexts.push((name, bindings));
    }
    let mut descriptions: Vec<(String, String)> = Vec::new();
    for binding in contexts.iter().flat_map(|(_, bindings)| bindings) {
        let name = binding
            .command
            .split_whitespace()
            .next()
            .unwrap_or_default();
        if descriptions.iter().any(|(known, _)| known == name) {
            continue;
        }
        if let Some(info) = context.command(name) {
            descriptions.push((name.to_owned(), info.description().to_owned()));
        }
    }
    Ok(format!(
        "# Keys\n\n{}",
        reference(&sections(&contexts, &descriptions))
    ))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "help.open",
            Layer::Session,
            Stability::Unstable,
            "Generates the help and makes it the current document: a jump, \
             so `nav.back` returns to the place left. The document has kind \
             `help`, the id and path `help:keys`, and ordinary markdown \
             blocks: a section per key context, the one named by `context` \
             first, with an entry per bound command string: its keys, the \
             command string, the first sentence of the command's \
             description as `rpc.discover` gives it, and the layers the \
             binding comes from, as `keys.effective` lists them. It is \
             built afresh each time, with a new revision. `columns` is \
             checked and has no effect yet. Error -32602 for a `context` \
             that is no key context (keys.unknown_context) or `columns` \
             outside 1 to 4 (help.bad_columns). Returns the document's \
             info, as `doc.info` does.",
        ),
        |context: &mut Context<'_, Open>, p: OpenParams| {
            if p.columns.is_some_and(|n| !(1..=MAX_COLUMNS).contains(&n)) {
                return Err(Error::invalid_params(
                    "help.bad_columns",
                    format!("`columns` is from 1 to {MAX_COLUMNS}"),
                ));
            }
            let markdown = markdown(context, p.context.as_deref().unwrap_or("document"))?;
            let open = context.state_mut();
            let mut document =
                codeless_markdown::parse(HELP, TextStore::from_bytes(markdown.as_bytes()));
            document.kind = DocumentKind::Help;
            document.revision = open
                .get(HELP)
                .map_or(INITIAL_REVISION, |shown| shown.revision + 1);
            open.jump_derived(document);
            let document = open.current().expect("a jump makes the document current");
            Ok(DocInfo::of(document))
        },
    )
}
