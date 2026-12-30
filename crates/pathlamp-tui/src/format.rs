//! `view.format`: show the JSON, JSON Lines or XML document as rows,
//! one value or element to a row, or as written; and a markdown document
//! rendered, or as it is written ([`crate::written`]).
//!
//! The rows come from a plan the core makes once for a document and
//! revision ([`pathlamp_core::Formats`]); the layout lays a `line` block
//! out with it (`LayoutOptions::format`), so every position stays a
//! position in the file. This command changes that option of the
//! document area's view, as `view.wrap` changes `wrap_lines`, and puts
//! the view back on the place it showed.
//!
//! What the reader chose for a document, of data or markdown, is
//! remembered by its path for as long as the viewer runs ([`Choices`],
//! P122): over a reload, whatever is shown in between, and when it was
//! closed ([`crate::view::follow`]). Without a choice markdown starts
//! rendered, and data as `format.auto` says.
//!
//! Only the document area is formatted; the directory pane never is.

use std::collections::HashMap;

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Format, Formats, Looked, OtherView, Reading, Session};
use pathlamp_data::Kind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::ViewState;

#[cfg(test)]
mod race;

#[derive(Deserialize, JsonSchema)]
struct FormatParams {
    /// Whether the document is shown formatted, or a markdown document
    /// rendered. Omitted: flips what it does now.
    enabled: Option<bool>,
}

/// What `view.format` returns, and `view.info` as `format`.
#[derive(Serialize, JsonSchema)]
pub(crate) struct FormatInfo {
    /// `json`, `jsonl`, `xml` or `markdown`.
    kind: &'static str,
    /// Whether formatting is asked for; for markdown, whether it is
    /// rendered.
    enabled: bool,
    /// Whether the view shows the rows now, or markdown rendered.
    formatted: bool,
    /// Why formatting was asked for and the view does not show it:
    /// `invalid`, the text is not valid; `pending`, the plan is being
    /// made by a job and the view switches when it is done; `too_long`,
    /// a line is longer than `format.max_line`. Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    /// The job making the plan while `reason` is `pending`; only
    /// `view.format` says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
}

/// How the reader chose to see each document (`enabled` of `view.format`),
/// by its path: kept while the viewer runs, also when the document is
/// closed. It is no part of the history, which has places.
#[derive(Default)]
pub(crate) struct Choices(HashMap<String, bool>);

impl Choices {
    /// What was chosen for the document at `path`; `None` when nothing was.
    pub(crate) fn of(&self, path: &str) -> Option<bool> {
        self.0.get(path).copied()
    }

    pub(crate) fn keep(&mut self, path: String, enabled: bool) {
        self.0.insert(path, enabled);
    }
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
        Format::TooLong { bytes } => {
            format!("not formatted: a line of {bytes} bytes is longer than format.max_line")
        }
        _ => "not formatted: not JSON or XML".to_owned(),
    }
}

/// What the document area says of formatting: `None` for a document
/// that has only one view.
pub(crate) fn info(view: &ViewState) -> Option<FormatInfo> {
    let area = view.area();
    if let Some(reading) = &area.reading {
        let chosen = view.choice().unwrap_or(false);
        return Some(info_unparsed(reading.other_view?, chosen));
    }
    if area.is_markdown() {
        return Some(markdown_info(!area.written));
    }
    let kind = area.data_kind()?;
    let formatted = area.options.format.is_some();
    Some(FormatInfo {
        kind: kind_name(kind),
        enabled: area.format_on(),
        formatted,
        reason: if area.format_asked && !formatted {
            area.format_reason
        } else {
            None
        },
        job: None,
    })
}

/// What is said of a document that a job still parses, shown as it is
/// written, whose other view was `chosen` or not.
fn info_unparsed(other: OtherView, chosen: bool) -> FormatInfo {
    FormatInfo {
        kind: match other {
            OtherView::Rendered => "markdown",
            OtherView::Rows(kind) => kind_name(kind),
        },
        enabled: chosen,
        formatted: false,
        reason: chosen.then_some("pending"),
        job: None,
    }
}

/// Remembers how the document that a job still parses is to be shown when it
/// is there: in its other view or not, the other way than chosen before when
/// `enabled` does not say. The text stays as it is.
fn choose_unparsed(
    view: &mut ViewState,
    reading: Reading,
    enabled: Option<bool>,
) -> Result<FormatInfo, Error> {
    let other = reading.other_view.ok_or_else(not_data)?;
    let chosen = enabled.unwrap_or(!view.choice().unwrap_or(false));
    view.keep_choice(chosen);
    view.set_message(None);
    Ok(FormatInfo {
        job: chosen.then_some(reading.job),
        ..info_unparsed(other, chosen)
    })
}

/// Whether the file says it is JSON or XML: by extension or by language,
/// not merely by its text starting with `{`, `[` or `<`. HTML never
/// claims.
fn claimed(path: &str, language: Option<&str>) -> bool {
    Kind::claimed(path, language).is_some()
}

/// The value of the option `name`.
fn option(session: &mut Session, name: &str) -> Option<serde_json::Value> {
    session
        .dispatch("config.get", serde_json::json!({ "name": name }))
        .ok()
}

/// What `format.auto` and `format.auto_min_line` say.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Auto {
    always: Option<bool>,
    min_line: usize,
}

/// `format.auto`: `None` for `never`, else whether it is `always`.
fn auto_mode(session: &mut Session) -> Option<bool> {
    let mode = option(session, "format.auto")?;
    match mode.as_str().unwrap_or("minified") {
        "never" => None,
        mode => Some(mode == "always"),
    }
}

/// `format.auto_min_line`, in bytes.
fn min_line(session: &mut Session) -> usize {
    option(session, "format.auto_min_line")
        .and_then(|v| v.as_u64())
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(200)
}

/// How the current document starts when another was shown: `Some` with
/// its plan, the job making it, or the text to say why it is not
/// formatted, when it is to be formatted; `None` when it is shown as
/// written. What the reader chose for it decides, else `format.auto`.
pub(crate) fn start(session: &mut Session) -> Option<Format> {
    start_with(session, Session::format)
}

/// [`start`], with what is made of the current document asked of `made`.
fn start_with(session: &mut Session, made: impl FnOnce(&mut Session) -> Format) -> Option<Format> {
    let path = session.current_plain()?.path.clone();
    match crate::view::view_state(session).choices.of(&path) {
        // Not asked for its plan, which could start a job.
        Some(false) => None,
        Some(true) => Some(made(session)),
        None => auto(session, made),
    }
}

/// What `format.auto` decides for the current document, as [`start`]
/// returns it. A minified file is one with a line longer than
/// `format.auto_min_line` that formatting splits into rows.
fn auto(session: &mut Session, made: impl FnOnce(&mut Session) -> Format) -> Option<Format> {
    let always = auto_mode(session)?;
    let made = made(session);
    decide(session, made, always)
}

/// [`auto`] for what the session made of the current document.
fn decide(session: &mut Session, made: Format, always: bool) -> Option<Format> {
    match &made {
        Format::NotData => None,
        // A line over the cap is said, as an invalid text is.
        Format::TooLong { .. } => Some(made),
        // The plan is not there to ask how the lines split: a long line
        // starts the job, and the plan decides when it is done
        // ([`refresh`]).
        Format::Pending { longest, .. } => (always || *longest > min_line(session)).then_some(made),
        Format::Ready(plan) => {
            let threshold = min_line(session);
            (always || plan.longest_split_line() > threshold).then_some(made)
        }
        Format::Invalid { .. } => {
            let document = session.current_plain()?;
            (always || claimed(&document.path, document.language.as_deref())).then_some(made)
        }
    }
}

/// After a job made the plan the view waits for: the view switches to
/// the rows, on the place it showed, or stays as written when the plan
/// says the file is not minified, or is not valid, as `format.auto`
/// decides for a file the reader has not chosen for. After a job that was
/// cancelled or failed it stays as written and waits no more: what fails
/// would fail each time.
pub(crate) fn refresh(session: &mut Session) {
    let current = session.current_plain().map(|d| d.id.clone());
    let area = crate::view::view_state(session).area();
    let Some(job) = area.format_pending.clone() else {
        return;
    };
    if area.document_shown().map(|d| d.id.clone()) != current {
        return;
    }
    // One look: a job that ends after it is seen in the next turn, and
    // none is started in its place.
    let looked = session.look_at_format();
    #[cfg(test)]
    race::between(session);
    if matches!(looked, Looked::Ended) {
        let view = crate::view::view_state(session);
        let (typed, moved) = (view.area().stands_typed(), view.area().typed_and_moved());
        view.area_mut().clear_format();
        if typed {
            type_again(session, moved);
        }
        return;
    }
    let made = match looked {
        Looked::Known(made) => made,
        // Another text or cap than the job's: asked for, a job may start.
        _ => session.format(),
    };
    if let Format::Pending { job: now, .. } = &made {
        if *now != job {
            crate::view::view_state(session).area_mut().format_pending = Some(now.clone());
        }
        return;
    }
    let (asked, made) = if crate::view::view_state(session).choice().is_some() {
        (true, made)
    } else {
        let decided = auto_mode(session).and_then(|always| decide(session, made, always));
        (decided.is_some(), decided.unwrap_or(Format::NotData))
    };
    let view = crate::view::view_state(session);
    let typed = view.area().stands_typed();
    let as_written = view.area().typed_as_written();
    let moved = view.area().typed_and_moved();
    if view.resume_document_format(asked, &made).is_ok() {
        let message = view.area().format_invalid.clone();
        view.set_message(message);
        // The line was typed in other rows than these.
        let other_rows = as_written || view.area().options.format.is_none();
        if typed && other_rows {
            type_again(session, moved);
        }
    }
}

/// Types the line of the search prompt again in the rows shown now, unless
/// the view has `moved` since and shows the match.
fn type_again(session: &mut Session, moved: bool) {
    let view = crate::view::view_state(session);
    let rows = view.doc_rows().unwrap_or(0);
    let stays = moved && view.area().shows_match(rows) != Some(false);
    if !stays {
        crate::search_mode::type_again(session);
    }
}

/// After an option changed: the document shown, if the reader has not
/// chosen for it, is formatted or not as `format.auto` now says. One whose
/// job was cancelled or failed is tried once more, chosen for or not; as
/// long as nothing changes it is not.
pub(crate) fn follow_auto(session: &mut Session) {
    let auto = Auto {
        always: auto_mode(session),
        min_line: min_line(session),
    };
    let current = session.current_plain().map(|d| d.id.clone());
    let view = crate::view::view_state(session);
    let changed = view.format_auto.replace(auto) != Some(auto);
    let area = view.area();
    let given_up = area.format_asked && !area.format_on();
    let follows = (view.choice().is_none() || given_up)
        && area.format_pending.is_none()
        && current.is_some()
        && area.document_shown().map(|d| d.id.clone()) == current;
    if !follows {
        return;
    }
    // A change asks anew, and so starts a job after one that ended.
    let looked = (!changed).then(|| session.look_at_format());
    #[cfg(test)]
    race::between(session);
    if matches!(looked, Some(Looked::Ended)) {
        return;
    }
    let decided = start_with(session, |session| match looked {
        Some(Looked::Known(made)) => made,
        _ => session.format(),
    });
    let asked = decided.is_some();
    let view = crate::view::view_state(session);
    if !given_up && asked == view.area().format_asked {
        return;
    }
    let made = decided.unwrap_or(Format::NotData);
    if view.set_document_format(asked, &made).is_ok() {
        let message = view.area().format_invalid.clone();
        view.set_message(message);
    }
}

fn not_data() -> Error {
    Error::nothing_to_do("view.not_data", "only one view: not markdown, JSON or XML")
}

fn markdown_info(rendered: bool) -> FormatInfo {
    FormatInfo {
        kind: "markdown",
        enabled: rendered,
        formatted: rendered,
        reason: None,
        job: None,
    }
}

/// Shows the markdown document of the area rendered or as it is written,
/// the other way than now when `enabled` does not say, and remembers it.
fn switch_markdown(view: &mut ViewState, enabled: Option<bool>) -> Result<FormatInfo, Error> {
    let rendered = enabled.unwrap_or(view.area().written);
    view.set_document_written(!rendered)?;
    view.keep_choice(rendered);
    view.set_message(None);
    Ok(markdown_info(rendered))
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
             it showed, exactly as it was when the rows do not change, and \
             every position stays a position in the file, \
             which is never changed. A document starts as the option \
             `format.auto` says; the choice made here is kept for it \
             while the viewer runs, over a reload, when others are shown \
             in between and when it was closed. Returns the `kind` (`json`, `jsonl` or `xml`), whether it \
             is `enabled` and whether the view shows the rows now \
             (`formatted`). A text that is not valid is shown as written: \
             `formatted` is false, `reason` is `invalid` and the message \
             line names the line and column where the check stopped. A \
             large document's plan is made by a job (`doc.format`): `reason` \
             is `pending`, `job` is its id, the view shows the file as \
             written, and switches on the place it showed when the job is \
             done; a job that is cancelled or fails leaves it as written, \
             with `enabled` false, and is not started again by itself. \
             A document with a line longer than `format.max_line` \
             has `reason` `too_long`. While a large file is still being \
             parsed (see `doc.open`) it is shown as written: the choice is \
             kept for the document that comes, and `reason` is `pending` with \
             the job that parses it. A markdown document (`kind` \
             `markdown`) is shown rendered with `enabled` true, as it \
             opens, or as it is written with false: one source line to a \
             line, with links that can be followed. It is the same \
             document, and the choice is kept for it in the same way. Error \
             1002 (view.not_data) for a document that has only one view, \
             which is any other; 1006 (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: FormatParams| {
            let view = context.state_mut();
            view.client_size()?;
            if let Some(reading) = view.area().reading.clone() {
                return choose_unparsed(view, reading, p.enabled);
            }
            if view.area().is_markdown() {
                return switch_markdown(view, p.enabled);
            }
            let kind = view.area().data_kind().ok_or_else(not_data)?;
            let document = view.area().document_shown().ok_or_else(not_data)?;
            let asked = p.enabled.unwrap_or(!view.area().format_on());
            let made = if asked {
                let made = Formats::make(context.registry_mut(), &document);
                if matches!(made, Format::NotData) {
                    return Err(not_data());
                }
                made
            } else {
                Format::NotData
            };
            let view = context.state_mut();
            view.set_document_format(asked, &made)?;
            view.keep_choice(asked);
            let message = view.area().format_invalid.clone();
            view.set_message(message);
            let mut info = info(view).unwrap_or(FormatInfo {
                kind: kind_name(kind),
                enabled: asked,
                formatted: false,
                reason: None,
                job: None,
            });
            info.job = view.area().format_pending.clone();
            Ok::<_, Error>(info)
        },
    )
}
