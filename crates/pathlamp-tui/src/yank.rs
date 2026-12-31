//! `sel.yank`: the text of a target, handed to `clip.copy`.
//!
//! A target becomes text in one function, [`resolve`], and text reaches
//! `clip.copy` in one function, [`hand_over`], which takes only what
//! [`checked`] passed: there is no other call of `clip.copy` here.
//!
//! * **`selection`** is what is taken of the selection
//!   ([`crate::selection::taken_text`]): of one made by lines, the whole
//!   source lines, in the record view the whole values.
//! * **`selection`** and **`line`** are source ranges, and their text is
//!   what `doc.text` returns for the range
//!   ([`crate::selection::range_text`]): sanitised, with its tabs and
//!   line ends. The line is the source line the cursor is on, without
//!   its terminator, so it has no gutter, line number or frame; on a
//!   drawing it is the lines its block is on. In the record view the
//!   selection's text is the selected part of each value, one per line
//!   ([`crate::selection::selection_text`]).
//!   In a formatted view (`view.format`) with `format.copy = shown`
//!   the text of both is the rows as the view shows them
//!   ([`DocView::formatted_text`]), sanitised the same way; `line` is
//!   then the cursor's row, with `source` the row's source range.
//! * **`link`** is the focused link's target, not followed: an external
//!   URL as it is written, else the path `nav.follow` would open, with
//!   `:LINE` when the link names a line. A target that does not exist
//!   is error 1001, as following it is.
//! * **`location`** is `<path>:<line>` of the session's current
//!   document and the cursor.
//!
//! `doc.text` does not apply to a path or a URL, and replacing a
//! character in one would name another file or address, so those two
//! are refused instead (1003 `sel.unsafe_text`) when they hold what
//! `doc.text` would replace, or a line end: they are one line. The same
//! check runs on every target's text, so a range whose text somehow
//! held such a character would be refused too.
//!
//! Only a yank of the selection that `clip.copy` accepted ends the
//! selection, and with it the cursor mode: the column cursor goes off, at
//! the start of the selection ([`ViewState::go_to_selection_start`]). The size cap and the clipboard policy are `clip.copy`'s:
//! its result and its refusals are returned as they are. The message
//! line says how much was copied, or why nothing was; the command sets
//! it itself, since `keys.feed` and `pathlamp ctl` run it with no key,
//! and the front end sets it again after a key ([`message`]).

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_platform::paths;
use pathlamp_text::is_unsafe;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::path::Path;

use crate::selection::{Shown, no_document, none, range_text, shown, taken_text};
use crate::view::{DocView, ViewState};

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Target {
    /// The selected text.
    Selection,
    /// The cursor's source line, without its line end.
    Line,
    /// The focused link's target: a URL, or a path and its line.
    Link,
    /// `<path>:<line>` of the current document and the cursor.
    Location,
}

#[derive(Deserialize, JsonSchema)]
struct YankParams {
    target: Target,
}

/// The text of a target before the check, and whether it may span lines.
struct Resolved {
    text: String,
    lines: bool,
}

/// Text that [`checked`] passed: the only thing [`hand_over`] takes.
struct Checked(String);

/// The view with the cursor, for a command that needs a client and a
/// document.
fn active(view: &mut ViewState) -> Result<&DocView, Error> {
    view.client_size()?;
    let active = view.active();
    if active.text.is_none() {
        return Err(no_document());
    }
    Ok(active)
}

/// The text `target` names now.
fn resolve(context: &mut Context<'_, ViewState>, target: Target) -> Result<Resolved, Error> {
    match target {
        Target::Selection => {
            let area = shown(context.state_mut())?;
            let range = area.selected().ok_or_else(none)?;
            let as_shown = area.formatted_text(&range);
            let text = match as_shown {
                Some(rows) if copies_shown(context) => rows,
                _ => taken_text(context, &range)?,
            };
            Ok(Resolved { text, lines: true })
        }
        Target::Line => {
            let view = active(context.state_mut())?;
            let source = view.text.as_ref().expect("active checked");
            if let Some(row) = view.cursor_row_source() {
                let as_shown = view.formatted_text(&row);
                let text = match as_shown {
                    Some(rows) if copies_shown(context) => rows,
                    _ => range_text(context, Shown::Active, &row)?,
                };
                return Ok(Resolved { text, lines: true });
            }
            // The first row of a drawing may begin on a line before its own.
            let range = view.drawn_source(view.cursor).or_else(|| {
                let line = view.cursor_source_line()?;
                source.line_text(line)
            });
            let range = range.ok_or_else(no_document)?;
            // A formula that goes on in another line is no reason to copy that.
            let line = range.clone();
            let range = view.with_drawings(range, |drawing, in_line| {
                if in_line {
                    line.clone()
                } else {
                    source.lines_around(&drawing)
                }
            });
            let text = range_text(context, Shown::Active, &range)?;
            Ok(Resolved { text, lines: true })
        }
        Target::Link => Ok(Resolved {
            text: link_target(context)?,
            lines: false,
        }),
        Target::Location => {
            let view = active(context.state_mut())?;
            let path = view.path.as_deref().ok_or_else(no_document)?;
            let line = view.cursor_source_line().ok_or_else(no_document)?;
            Ok(Resolved {
                text: format!("{path}:{line}"),
                lines: false,
            })
        }
    }
}

/// Whether `format.copy` is `shown`: a selection or a line of a
/// formatted view is copied as the rows are shown, not as the file
/// holds it.
fn copies_shown(context: &mut Context<'_, ViewState>) -> bool {
    context
        .dispatch("config.get", json!({ "name": "format.copy" }))
        .is_ok_and(|value| value == "shown")
}

/// The focused link's target as text: the URL of an external link, else
/// the path `nav.follow` would open (`fs.resolve`, then the file's real
/// path, which is what names an open document), with `:LINE` when the
/// link names one. Nothing is followed and the focus stays.
fn link_target(context: &mut Context<'_, ViewState>) -> Result<String, Error> {
    let view = active(context.state_mut())?;
    let id = view.focus.clone().ok_or_else(|| {
        Error::nothing_to_do(
            "view.no_link",
            "no link is focused: move to one with `view.goto target=link`",
        )
    })?;
    let from = view.path.clone().ok_or_else(no_document)?;
    // A directory listing links to its entries' paths as they are.
    let listing = context.state_mut().dir_current();
    let listed = context.dispatch("doc.links", json!({}))?;
    let target = listed["links"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|link| link["id"] == id.as_str())
        .and_then(|link| link["target"].as_str())
        .ok_or_else(|| {
            Error::not_found(
                "nav.no_link",
                format!("the current document has no link `{id}`"),
            )
        })?;
    if pathlamp_nav::is_external_url(target) {
        return Ok(target.to_owned());
    }
    let target = match listing && Path::new(target).is_absolute() {
        true => Cow::Owned(pathlamp_nav::encode_path(target)),
        false => Cow::Borrowed(target),
    };
    let resolved = context.dispatch("fs.resolve", json!({ "target": target, "from": from }))?;
    let no_target = || Error::not_found("nav.no_target", "the link's target does not exist");
    if resolved["exists"] != true {
        return Err(no_target());
    }
    let path = resolved["path"].as_str().ok_or_else(no_target)?;
    let real = paths::canonicalize(path).map_err(|_| no_target())?;
    let path = real.to_str().ok_or_else(|| {
        unsafe_text("the link's target is a path that is not text, so it cannot be copied as it is")
    })?;
    Ok(match resolved["pos"]["line"].as_u64() {
        Some(line) => format!("{path}:{line}"),
        None => path.to_owned(),
    })
}

fn unsafe_text(message: impl Into<String>) -> Error {
    Error::not_permitted("sel.unsafe_text", message)
}

/// The first character of `text` that may not reach a clipboard: any
/// that `is_unsafe` names, which is the rule `doc.text` replaces by (a
/// control character, DEL, a C1 control, a bidi embedding, override or
/// isolate, a tag character), except that a tab is allowed, a line end
/// is allowed where `lines` is true, and a carriage return is allowed
/// there only when a line feed follows it. In text that is one line, a
/// line end is forbidden.
fn forbidden(text: &str, lines: bool) -> Option<char> {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let bad = match c {
            '\t' => false,
            '\n' => !lines,
            '\r' => !lines || chars.peek() != Some(&'\n'),
            _ => is_unsafe(c),
        };
        if bad {
            return Some(c);
        }
    }
    None
}

/// The final check every target's text goes through. The refusal names
/// the character by its code point, never by itself.
fn checked(resolved: Resolved) -> Result<Checked, Error> {
    match forbidden(&resolved.text, resolved.lines) {
        None => Ok(Checked(resolved.text)),
        Some(c) => Err(unsafe_text(format!(
            "not copied: the text holds the control character U+{:04X}, \
             which cannot be copied as it is",
            u32::from(c)
        ))),
    }
}

/// Hands checked text to `clip.copy` and returns what it returns.
fn hand_over(context: &mut Context<'_, ViewState>, text: Checked) -> Result<Value, Error> {
    context.dispatch("clip.copy", json!({ "text": text.0 }))
}

/// Resolves, checks and hands over; the selection ends once `clip.copy`
/// took it, and the column cursor goes off.
fn yank(context: &mut Context<'_, ViewState>, target: Target) -> Result<Value, Error> {
    let text = checked(resolve(context, target)?)?;
    let sent = hand_over(context, text)?;
    if target == Target::Selection {
        if context.state_mut().go_to_selection_start() {
            // Before the mode ends: that is no motion, and tells no place.
            let _ = crate::link::tell_place(context);
        }
        // A selection outside the mode, or one that ends where it starts,
        // may have been left by the wheel.
        context.state_mut().return_to_cursor();
        context.state_mut().area_mut().leave_cursor_mode();
    }
    Ok(sent)
}

/// What the message line says after a yank that returned `sent`.
pub(crate) fn message(sent: &Value) -> Option<String> {
    let bytes = sent["bytes"].as_u64()?;
    let unit = if bytes == 1 { "byte" } else { "bytes" };
    Some(format!("copied {bytes} {unit}"))
}

/// Registers `sel.yank`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "sel.yank",
            Layer::View,
            Stability::Unstable,
            "Copies the text of `target` with `clip.copy` and returns its \
             result (`bytes`, `truncated`); the message line says how much \
             was copied. `selection`: the text `sel.get` returns, or its \
             `taken.text` where it has one (of a selection by lines, the \
             whole source lines, in the record view the whole values), after which the selection ends and the column cursor goes off \
             (`view.column`): it leaves the session's cursor and the view at \
             the start of the selection, or where they are when that is the \
             end it was extended to; error 1002 (sel.none) without one. \
             `line`: the cursor's source line without its line end (in a formatted \
             view the row the cursor is on, on a drawing the lines its \
             block is on, fences included), \
             sanitised as `doc.text` returns it, with no gutter, line \
             number or frame, and without the byte order mark a file starts \
             with. `link`: the focused link's target, not \
             followed: an external URL as written, else the path \
             `nav.follow` would open, with `:LINE` when the link names a \
             line; error 1002 (view.no_link) with no link focused, 1001 \
             (nav.no_target) when the target does not exist. `location`: \
             `<path>:<line>` of the current document and the cursor. A \
             link target or a path that holds a control or bidi character \
             or a line end is not copied: error 1003 (sel.unsafe_text). \
             `clip.copy`'s errors are returned as they are, and then \
             nothing changed.",
        ),
        |context: &mut Context<'_, ViewState>, p: YankParams| {
            let sent = yank(context, p.target);
            let told = match &sent {
                Ok(sent) => message(sent),
                Err(error) => Some(error.message().to_owned()),
            };
            context.state_mut().set_message(told);
            sent
        },
    )
}

#[cfg(test)]
mod tests {
    use super::forbidden;

    #[test]
    fn text_of_several_lines_keeps_tabs_line_feeds_and_crlf() {
        assert_eq!(forbidden("a\tb\nc\r\nd é日", true), None);
    }

    #[test]
    fn a_carriage_return_with_no_line_feed_after_it_is_forbidden() {
        assert_eq!(forbidden("a\rb", true), Some('\r'));
        assert_eq!(forbidden("a\r", true), Some('\r'));
    }

    #[test]
    fn one_line_text_keeps_a_tab_and_forbids_every_line_end() {
        assert_eq!(forbidden("/srv/a\tb.md:3", false), None);
        assert_eq!(forbidden("a\nb", false), Some('\n'));
        assert_eq!(forbidden("a\r\nb", false), Some('\r'));
    }

    #[test]
    fn controls_del_c1_and_bidi_controls_are_forbidden_at_each_end_of_their_ranges() {
        for c in [
            '\u{0}', '\u{8}', '\u{b}', '\u{1b}', '\u{1f}', '\u{7f}', '\u{80}', '\u{9f}',
            '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
        ] {
            assert_eq!(forbidden(&format!("a{c}b"), true), Some(c), "{c:?}");
            assert_eq!(forbidden(&format!("a{c}b"), false), Some(c), "{c:?}");
        }
        for c in [
            ' ', '~', '\u{a0}', '\u{2029}', '\u{202f}', '\u{2065}', '\u{206a}',
        ] {
            assert_eq!(forbidden(&format!("a{c}b"), true), None, "{c:?}");
        }
    }

    #[test]
    fn tag_characters_are_forbidden_at_each_end_of_their_range() {
        for c in ['\u{e0000}', '\u{e0041}', '\u{e007f}'] {
            assert_eq!(forbidden(&format!("a{c}b"), true), Some(c), "{c:?}");
            assert_eq!(forbidden(&format!("a{c}b"), false), Some(c), "{c:?}");
        }
        for c in ['\u{dffff}', '\u{e0080}'] {
            assert_eq!(forbidden(&format!("a{c}b"), true), None, "{c:?}");
        }
    }

    #[test]
    fn a_bidi_mark_and_zero_width_characters_are_not_forbidden() {
        for c in ['\u{200e}', '\u{200f}', '\u{61c}', '\u{200b}', '\u{200d}'] {
            assert_eq!(forbidden(&format!("a{c}b"), true), None, "{c:?}");
        }
    }
}
