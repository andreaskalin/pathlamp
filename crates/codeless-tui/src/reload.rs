//! What the viewer says of a reload (markdown 5): the status line tells
//! that the document shown was read again, and how the place was found
//! when that was not by its text.
//!
//! The client keeps this from the session's `doc.reloaded` events, as
//! [`crate::implicit`] keeps its links from `doc.finished`: the event is
//! published in the turn of the loop that runs `doc.reload`, and that
//! turn ends with a [`refresh`]. The view itself needs no event: the
//! reload moved the current location, which raised the generation, and
//! [`crate::view::follow`] shows the document at it.
//!
//! The session finds the place again in stages (`codeless_nav::Stage`)
//! and does not say which found it; the location it keeps carries the
//! anchor of the place in the old text, a snippet of its line and the
//! slug of its heading. The client reads the stage off the new text: the
//! place was found by its text when the snippet is on its line, by its
//! heading when it is on the heading's line, by its line number
//! otherwise.
//!
//! A reload of a file that is gone fails (`1001`) and publishes nothing:
//! the document stays and nothing is said, for it would flash on every
//! atomic save the watcher's debounce did not cover. A reload of a
//! document that is not the one shown says nothing either.

use std::sync::mpsc::Receiver;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use serde_json::json;

use crate::view::ViewState;

/// The session's `doc.reloaded` events, once subscribed.
#[derive(Default)]
pub(crate) struct Reload {
    events: Option<Receiver<Published>>,
}

/// Subscribes the client to the session's `doc.reloaded` events, once.
pub(crate) fn subscribe(session: &mut Session) {
    if view_of(session).reload.events.is_some() {
        return;
    }
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    view_of(session).reload.events = Some(events);
}

/// Sets the status line's message when the current document was
/// reloaded since the last dispatch.
pub(crate) fn refresh(session: &mut Session) {
    subscribe(session);
    let events: Vec<Published> = view_of(session)
        .reload
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    let Some(path) = session.current_document().map(|d| d.path.clone()) else {
        return;
    };
    if !events.iter().any(|event| event.data["path"] == path) {
        return;
    }
    crate::prompt::reanchor_origin(session);
    let message = match found_by(session) {
        Some(how) => format!("reloaded; place found by {how}"),
        None => "reloaded".to_owned(),
    };
    view_of(session).set_message(Some(message));
}

/// How the current location was found in the document just reloaded,
/// when it was not by its text: `heading` or `line`.
fn found_by(session: &mut Session) -> Option<&'static str> {
    let location = session.current_location()?.clone();
    let anchor = location.anchor?;
    let document = session.current_document()?;
    let markdown = serde_json::to_value(document.kind).is_ok_and(|kind| kind == "markdown");
    let text = document.text.text().to_owned();
    drop(document);
    let heading_line = || {
        let slug = anchor.heading_slug.as_deref()?;
        let outline = session.dispatch("doc.outline", json!({})).ok()?;
        outline["headings"]
            .as_array()?
            .iter()
            .find(|heading| heading["slug"] == slug)
            .and_then(|heading| heading["location"]["pos"]["line"].as_u64())
    };
    stage(
        &text,
        location.pos.line,
        &anchor.snippet,
        markdown.then(heading_line).flatten(),
    )
}

/// `heading` or `line` when the place at `line` (from 1) of `text` was
/// not found by the `snippet` of the line it had, which is the line's
/// trimmed text, or that of the nearest line above that has any when
/// the line is blank. `heading` when it is on `heading_line`, the line
/// of the heading the old place was under.
fn stage(
    text: &str,
    line: usize,
    snippet: &str,
    heading_line: Option<u64>,
) -> Option<&'static str> {
    if snippet.is_empty() {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    let upto = line.min(lines.len());
    let shown = lines[..upto].iter().rev().find(|l| !l.trim().is_empty());
    if shown.is_some_and(|l| l.contains(snippet)) {
        return None;
    }
    if heading_line == u64::try_from(line).ok() {
        Some("heading")
    } else {
        Some("line")
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snippet_on_the_line_is_a_place_found_by_its_text() {
        assert_eq!(stage("a\n  two words\nc\n", 2, "two words", None), None);
    }

    #[test]
    fn a_blank_line_takes_the_snippet_of_the_nearest_line_above() {
        assert_eq!(stage("a\ntwo words\n\nc\n", 3, "two words", None), None);
        assert_eq!(
            stage("a\ntwo words\n\nc\n", 4, "two words", None),
            Some("line")
        );
    }

    #[test]
    fn without_a_snippet_there_is_nothing_to_tell() {
        assert_eq!(stage("a\n\nb\n", 2, "", Some(2)), None);
    }

    #[test]
    fn a_place_off_its_snippet_is_by_heading_on_the_headings_line_else_by_line() {
        let text = "# t\nnew\nother\n";
        assert_eq!(stage(text, 1, "old", Some(1)), Some("heading"));
        assert_eq!(stage(text, 2, "old", Some(1)), Some("line"));
        assert_eq!(stage(text, 2, "old", None), Some("line"));
    }
}
