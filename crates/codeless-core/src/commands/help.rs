//! `help.*`: the generated help document (`docs/decisions.md`, P43).

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::{DocumentKind, INITIAL_REVISION};
use codeless_text::TextStore;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::doc::DocInfo;
use super::open::Open;
use crate::help::sheet::{Bound, Labelled};
use crate::help::{document, summary};

/// The id and the path of the help document.
const HELP: &str = "help:keys";

/// The most groups `columns` may ask for side by side.
const MAX_COLUMNS: u8 = 4;

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// The key context whose keys come first: `document`, `toc`, `dir`,
    /// `results`, `prompt`, `hints`, `select`, `help` or `cursor`.
    /// Omitted: `document`.
    #[serde(default)]
    context: Option<String>,
    /// How many groups of the key sheet stand side by side, 1 to 4;
    /// the client chooses it from its width. Omitted: 1.
    #[serde(default)]
    #[schemars(range(min = 1, max = 4))]
    columns: Option<u8>,
}

/// The bindings in effect in the context `name`, as `keys.effective`
/// lists them, each with what the label table and `rpc.discover` say of
/// its command.
fn effective(context: &mut Context<'_, Open>, name: &str) -> Result<Vec<Bound>, Error> {
    let listed = context.dispatch("keys.effective", json!({ "context": name }))?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let labels = codeless_keymap::labels();
    Ok(listed["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| {
            let command = text(&b["command"]);
            let method = command.split_whitespace().next().unwrap_or_default();
            let labelled = b["label"]
                .as_str()
                .zip(b["group"].as_str())
                .map(|(label, group)| {
                    let rank = labels.entries().iter().position(|(c, _)| *c == command);
                    Labelled {
                        group: group.to_owned(),
                        label: label.to_owned(),
                        rank: rank.unwrap_or(usize::MAX),
                    }
                });
            Bound {
                keys: text(&b["keys"]),
                origin: text(&b["origin"]),
                context: text(&b["context"]),
                labelled,
                summary: context
                    .command(method)
                    .map(|info| summary(info.description())),
                command,
            }
        })
        .collect())
}

/// The help as markdown: the title line, the key sheet of `first` in
/// `columns` pairs of columns, and the reference, the section of
/// `first` in front.
fn markdown(context: &mut Context<'_, Open>, first: &str, columns: u8) -> Result<String, Error> {
    let others = codeless_keymap::Context::ALL
        .into_iter()
        .map(|other| other.name().to_owned())
        .filter(|name| name != first);
    let mut contexts = Vec::new();
    for name in std::iter::once(first.to_owned()).chain(others) {
        let bound = effective(context, &name)?;
        contexts.push((name, bound));
    }
    let labels = codeless_keymap::labels();
    let groups: Vec<(String, String)> = labels
        .groups()
        .iter()
        .map(|group| (group.clone(), labels.title(group)))
        .collect();
    let mut descriptions: Vec<(String, String)> = Vec::new();
    for bound in contexts.iter().flat_map(|(_, bound)| bound) {
        let name = bound.command.split_whitespace().next().unwrap_or_default();
        if descriptions.iter().any(|(known, _)| known == name) {
            continue;
        }
        if let Some(info) = context.command(name) {
            descriptions.push((name.to_owned(), info.description().to_owned()));
        }
    }
    Ok(document(
        first,
        columns.into(),
        &contexts,
        &groups,
        &descriptions,
    ))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "help.open",
            Layer::Session,
            Stability::Unstable,
            "Generates the help and makes it the current document: a jump, \
             so `nav.back` returns to the place left; run while the help \
             is current it replaces it in place instead, with no history \
             entry, keeping the line the reader is on. The document has \
             kind `help`, the id and path `help:keys`, and ordinary \
             markdown blocks. It starts with a line naming `context`, \
             the profile, the keys that leave the help and the key that \
             pages on. Then the key sheet, one table: a row per command \
             string in effect in `context`, with the first of its keys \
             (the user's, else the one of fewest keys, without a \
             modifier, of the profile rather than the base layer) and \
             its label, under its group; the keys `context` holds itself \
             come first unless it is `document`, and a command string \
             without a label is under `Other` with the command's \
             summary. `columns` lays the groups that many side by side, \
             as pairs of table columns. A sheet of more than 53 entries \
             shows whole groups up to that and says the rest is below; \
             rows of user bindings are never left out. The key of a row is \
             a link to the line of its entry in the reference (`#L<n>`), \
             its text still the key. Then the reference under `All keys`: \
             a section per key context, the one named by `context` first, \
             with an entry per bound command string, in the order of its \
             first key without regard to case: its keys, its label when \
             the command string has one, the command string, the first \
             sentence of the command's description as `rpc.discover` \
             gives it, and the layers the binding comes from, as \
             `keys.effective` lists them. A section whose context falls \
             through to another ends with a line that links to that \
             section. It is built afresh each time, \
             with a new revision. Error -32602 for a `context` that is \
             no key context (keys.unknown_context) or `columns` outside \
             1 to 4 (help.bad_columns). Returns the document's info, as \
             `doc.info` does.",
        ),
        |context: &mut Context<'_, Open>, p: OpenParams| {
            if p.columns.is_some_and(|n| !(1..=MAX_COLUMNS).contains(&n)) {
                return Err(Error::invalid_params(
                    "help.bad_columns",
                    format!("`columns` is from 1 to {MAX_COLUMNS}"),
                ));
            }
            let markdown = markdown(
                context,
                p.context.as_deref().unwrap_or("document"),
                p.columns.unwrap_or(1),
            )?;
            let open = context.state_mut();
            let mut document =
                codeless_markdown::parse(HELP, TextStore::from_bytes(markdown.as_bytes()));
            document.kind = DocumentKind::Help;
            document.revision = open
                .get(HELP)
                .map_or(INITIAL_REVISION, |shown| shown.revision + 1);
            if open.current().is_some_and(|shown| shown.path == HELP) {
                open.replace_derived(document);
            } else {
                open.jump_derived(document);
            }
            let document = open.current().expect("the help was made current");
            Ok(DocInfo::of(document))
        },
    )
}
