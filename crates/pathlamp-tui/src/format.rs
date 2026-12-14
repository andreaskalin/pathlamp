//! `view.format`: show the JSON, JSON Lines or XML document as rows,
//! one value or element to a row, or as written.
//!
//! The rows come from a plan the core makes once for a document and
//! revision ([`pathlamp_core::Formats`]); the layout lays a `line` block
//! out with it (`LayoutOptions::format`), so every position stays a
//! position in the file. This command changes that option of the
//! document area's view, as `view.wrap` changes `wrap_lines`, and puts
//! the view back on the place it showed. The reader's choice is kept
//! while the same document is shown, a reload included
//! ([`crate::view::follow`]), and ends when another is shown.
//!
//! Only the document area is formatted; the directory pane never is.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Format, Formats, Session};
use pathlamp_data::Kind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::{DocView, ViewState};

#[derive(Deserialize, JsonSchema)]
struct FormatParams {
    /// Whether the document is shown formatted. Omitted: flips what it
    /// does now.
    enabled: Option<bool>,
}

/// What `view.format` returns, and `view.info` as `format`.
#[derive(Serialize, JsonSchema)]
pub(crate) struct FormatInfo {
    /// `json`, `jsonl` or `xml`.
    kind: &'static str,
    /// Whether formatting is asked for.
    enabled: bool,
    /// Whether the view shows the rows now.
    formatted: bool,
    /// Why formatting was asked for and the view does not show it:
    /// `invalid`, the text is not valid. Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Json => "json",
        Kind::JsonLines => "jsonl",
        Kind::Xml => "xml",
    }
}

/// The message line's words for a text that is not valid.
pub(crate) fn invalid_message(made: &Format) -> String {
    match made {
        Format::Invalid {
            kind,
            line,
            col,
            message,
            ..
        } => {
            let name = match kind {
                Kind::Json | Kind::JsonLines => "JSON",
                Kind::Xml => "XML",
            };
            format!("not formatted: invalid {name} at {line}:{col}: {message}")
        }
        _ => "not formatted: not JSON or XML".to_owned(),
    }
}

/// What the document area says of formatting: `None` for a document
/// that is not data.
pub(crate) fn info(area: &DocView) -> Option<FormatInfo> {
    let kind = area.data_kind()?;
    let formatted = area.options.format.is_some();
    Some(FormatInfo {
        kind: kind_name(kind),
        enabled: area.format_asked,
        formatted,
        reason: (area.format_asked && !formatted && area.format_invalid.is_some())
            .then_some("invalid"),
    })
}

/// Whether the file says it is JSON: by extension or by language, not
/// merely by starting with `{` or `[`.
fn claimed(path: &str, language: Option<&str>) -> bool {
    let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    matches!(extension.as_deref(), Some("json" | "jsonl" | "ndjson"))
        || language.is_some_and(|l| l.eq_ignore_ascii_case("json"))
}

/// What `format.auto` decides for the current document: `Some` with its
/// plan, or the invalid text to say so about, when it opens formatted;
/// `None` when it opens as written. A minified file is one with a line
/// longer than `format.auto_min_line` that formatting splits into rows.
pub(crate) fn auto(session: &mut Session) -> Option<Format> {
    let option = |session: &mut Session, name: &str| {
        session
            .dispatch("config.get", serde_json::json!({ "name": name }))
            .ok()
    };
    let mode = option(session, "format.auto")?;
    let mode = mode.as_str().unwrap_or("minified").to_owned();
    if mode == "never" {
        return None;
    }
    let always = mode == "always";
    let made = session.format();
    match &made {
        Format::NotData | Format::TooLong { .. } | Format::Pending { .. } => None,
        Format::Ready(plan) => {
            let threshold = option(session, "format.auto_min_line")
                .and_then(|v| v.as_u64())
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(200);
            (always || plan.longest_split_line() > threshold).then_some(made)
        }
        Format::Invalid { .. } => {
            let document = session.current_plain()?;
            (always || claimed(&document.path, document.language.as_deref())).then_some(made)
        }
    }
}

/// After an option changed: the document shown, if the reader has not
/// chosen for it, is formatted or not as `format.auto` now says.
pub(crate) fn follow_auto(session: &mut Session) {
    let current = session.current_plain().map(|d| d.id.clone());
    let area = crate::view::view_state(session).area();
    let unchosen = !area.format_chosen
        && current.is_some()
        && area.document_shown().map(|d| d.id.clone()) == current;
    if !unchosen {
        return;
    }
    let decided = auto(session);
    let view = crate::view::view_state(session);
    if decided.is_some() == view.area().format_asked {
        return;
    }
    let asked = decided.is_some();
    let made = decided.unwrap_or(Format::NotData);
    if view.set_document_format(asked, &made).is_ok() {
        view.area_mut().format_chosen = false;
        let message = view.area().format_invalid.clone();
        view.set_message(message);
    }
}

fn not_data() -> Error {
    Error::nothing_to_do("view.not_data", "not JSON or XML")
}

/// Registers `view.format`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "view.format",
            Layer::View,
            Stability::Unstable,
            "Shows the JSON, JSON Lines or XML document as rows, one value \
             or element to a row and indented by depth, with `enabled` \
             true, or as written with false, or flips it without. The view stays on the place \
             it showed, and every position stays a position in the file, \
             which is never changed. The choice is kept while the same \
             document is shown, a reload included, and ends when another \
             is shown. Returns the `kind` (`json`, `jsonl` or `xml`), whether it \
             is `enabled` and whether the view shows the rows now \
             (`formatted`). A text that is not valid is shown as written: \
             `formatted` is false, `reason` is `invalid` and the message \
             line names the line and column where the check stopped. Error \
             1002 (view.not_data) for a document that is not JSON, JSON \
             Lines or XML; 1006 (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: FormatParams| {
            let view = context.state_mut();
            view.client_size()?;
            let kind = view.area().data_kind().ok_or_else(not_data)?;
            let document = view.area().document_shown().ok_or_else(not_data)?;
            let asked = p.enabled.unwrap_or(!view.area().format_asked);
            let made = if asked {
                let made = context
                    .other_state::<Formats>()
                    .map_or(Format::NotData, |formats| formats.of(&document));
                if matches!(made, Format::NotData) {
                    return Err(not_data());
                }
                made
            } else {
                Format::NotData
            };
            let view = context.state_mut();
            view.set_document_format(asked, &made)?;
            let message = view.area().format_invalid.clone();
            view.set_message(message);
            Ok::<_, Error>(info(view.area()).unwrap_or(FormatInfo {
                kind: kind_name(kind),
                enabled: asked,
                formatted: false,
                reason: None,
            }))
        },
    )
}
