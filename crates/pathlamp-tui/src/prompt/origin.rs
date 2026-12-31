//! What `prompt.abort` gives back in the command prompt, the `&` prompt
//! and the finders: the session's place, and the screen as it was.
//!
//! The place is taken as the prompt opens and shown again by what a search
//! does it with ([`crate::search_mode`]): kept over new layouts and reloads,
//! and shown once the view has followed the session. A prompt opened over a
//! search prompt has the place that search began at. The session's cursor
//! goes back where it was in its line, which the view does not know outside
//! the cursor mode; the mode, on or off, stays as it is.

use pathlamp_core::command::Context;
use pathlamp_core::{Edition, Session, hold_history_entry};
use pathlamp_nav::{ReAnchor, Stage};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

use super::PromptState;
use crate::record::RecordOn;
use crate::search_mode;
use crate::view::{ViewState, is_generated, view_state};

/// What `prompt.abort` puts back: the session's location and the view.
/// The core holds the history entry the session was at
/// ([`hold_history_entry`]).
pub(super) struct Origin {
    /// The session's location, as `session.info` gives it: after a
    /// `doc.close`, it can be in another file than the entry held.
    pub(super) location: Value,
    shown: Option<Shown>,
}

/// Where the view was, and the session in what it showed.
struct Shown {
    /// The document's path, and the text the place is counted in. The
    /// document itself is the view's alone, which puts found links on it.
    path: String,
    text: TextStore,
    edition: Option<Edition>,
    place: search_mode::Origin,
    /// The offset of the session's cursor.
    at: usize,
    /// The record view, when it was on.
    record: Option<RecordOn>,
}

impl Origin {
    /// Has the record view stay as it is: no jump has closed it, so if it is
    /// off, a command said so.
    pub(super) fn leave_record(&mut self) {
        if let Some(shown) = &mut self.shown {
            shown.record = None;
        }
    }

    /// Whether the document of the location is among those of
    /// `documents`, what `doc.list` returned.
    pub(super) fn is_open(&self, documents: &Value) -> bool {
        documents["documents"].as_array().is_some_and(|open| {
            open.iter()
                .any(|document| document["path"] == self.location["path"])
        })
    }

    /// The entry of `list`, what `nav.history` returned, that has the
    /// location: `held`, the one the session was at, or, when that is of
    /// another file (after a `doc.close`), the one a jump since recorded
    /// it as, right after it. `None` when neither is in its file.
    pub(super) fn entry(&self, held: usize, list: &Value) -> Option<usize> {
        let path = self.location["path"].as_str()?;
        [held, held + 1]
            .into_iter()
            .find(|&index| entry(list, index)["path"].as_str() == Some(path))
    }
}

/// The location of entry `index` of what `nav.history` returned; null
/// when there is none.
fn entry(list: &Value, index: usize) -> &Value {
    &list["entries"][index]["location"]
}

/// Records where the session and the view are, for `prompt.abort`, unless a
/// prompt that keeps an origin is open already. With `over_search` the
/// search of the search prompt was aborted just before: the view follows the
/// session on its next turn only, so it still shows the match, and the
/// origin is the place the search began, if that is in the document shown.
pub(super) fn record(ctx: &mut Context<'_, PromptState>, over_search: bool) {
    if ctx.state_mut().open {
        return;
    }
    let location = ctx
        .dispatch("session.info", json!({}))
        .map(|info| info["location"].clone())
        .unwrap_or_default();
    hold_history_entry(ctx.registry_mut());
    let view = ctx.other_state::<ViewState>();
    let shown = view.and_then(|view| Shown::of(view, &location, over_search));
    ctx.state_mut().origin = Some(Origin { location, shown });
}

impl Shown {
    fn of(view: &mut ViewState, location: &Value, over_search: bool) -> Option<Shown> {
        if view.active().path.as_deref() != location["path"].as_str() {
            return None;
        }
        let pos = serde_json::from_value(location["pos"].clone()).ok()?;
        let began = over_search.then(|| view.search_began(pos)).flatten();
        let (place, at, record) = match began {
            Some(began) => began,
            // Also when a script left the document searched.
            None => (
                view.place_shown(pos)?,
                pos.offset,
                view.active().record_on(),
            ),
        };
        let active = view.active();
        let document = active.shown.as_deref()?;
        Some(Shown {
            path: document.path.clone(),
            text: document.text.clone(),
            edition: active.edition(),
            place,
            at,
            record,
        })
    }
}

/// Gives back what `prompt.abort` left to be given back. Called when the
/// view has followed the session to the document, if that was left.
pub(crate) fn give_back(session: &mut Session) {
    let prompt = session.state_mut::<PromptState>();
    let Some(origin) = prompt.and_then(|prompt| prompt.given_up.take()) else {
        return;
    };
    let view = view_state(session);
    let active = view.active();
    if active.told().is_some() {
        // Nothing moved the cursor from the place since: the wheel's screen
        // stays.
        return;
    }
    let Some((shown, now)) = origin.shown.zip(active.shown.clone()) else {
        return;
    };
    let same = active.edition() == shown.edition;
    // A listing or a help made anew says itself what line is current.
    if now.path != shown.path || (!same && is_generated(&now)) {
        return;
    }
    let mut at = shown.at;
    let mut place = shown.place;
    if !same {
        // A reload: found again as the session finds its location. Where
        // the line is gone, that is where the session has it.
        let places = ReAnchor::new(&shown.text, &now.text, &[], &[]);
        let (found, stage) = places.place(shown.at);
        let known = session.current_location().map(|known| known.pos.offset);
        at = known.filter(|_| stage == Stage::Line).unwrap_or(found);
        place = place.in_another_text(&places);
    }
    let Ok(pos) = now.text.offset_to_pos(at) else {
        return;
    };
    let view = view_state(session);
    let Ok(rows) = view.active_rows() else {
        return;
    };
    view.show_place_of(place, pos, place.hscroll(), rows);
    let active = view.active_mut();
    if let Some(record) = shown.record.filter(|_| !active.record) {
        active.record_again(record);
    }
    let Some(position) = view.active().position() else {
        return;
    };
    view.reported = Some(position);
    view.session_line = pos.line;
    view.screens.place_told();
    let mut params = position.rows_params();
    params["offset"] = json!(at);
    let _ = session.dispatch("nav.update", params);
    crate::away::agree(session);
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::Origin;

    fn at(path: &str, line: u64) -> Value {
        json!({"path": path, "pos": {"line": line}})
    }

    fn list(entries: &[Value], index: usize) -> Value {
        let entries: Vec<Value> = entries.iter().map(|l| json!({"location": l})).collect();
        json!({"entries": entries, "index": index})
    }

    fn origin(location: Value) -> Origin {
        Origin {
            location,
            shown: None,
        }
    }

    #[test]
    fn the_entry_of_the_origin_is_the_one_it_was_at_or_the_one_a_jump_added_after_it() {
        let at_entry = origin(at("/b", 2));
        let entries = [at("/a", 1), at("/b", 2), at("/c", 1)];
        assert_eq!(at_entry.entry(1, &list(&entries, 2)), Some(1));
        let after_a_close = origin(at("/a", 5));
        assert_eq!(after_a_close.entry(1, &list(&entries, 2)), None);
        let entries = [at("/a", 1), at("/b", 2), at("/a", 5), at("/g", 3)];
        assert_eq!(after_a_close.entry(1, &list(&entries, 3)), Some(2));
    }

    #[test]
    fn the_document_of_the_origin_is_open_while_it_is_listed() {
        let listed = json!({"documents": [{"path": "/a"}, {"path": "/b"}]});
        assert!(origin(at("/b", 2)).is_open(&listed));
        assert!(!origin(at("/c", 2)).is_open(&listed));
        assert!(!origin(Value::Null).is_open(&listed));
    }
}
