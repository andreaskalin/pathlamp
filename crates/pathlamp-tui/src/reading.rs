//! Whether the document area shows the text of a large file that a job
//! still parses (`docs/decisions.md`, P128): the status line says
//! `reading…` meanwhile.
//!
//! The session exchanges the document by itself when the job has ended, and
//! [`crate::view::follow`] shows it as it does any other revision. The word
//! goes with the job, whatever became of it: each [`refresh`] asks the
//! session. But while the directory pane has the focus nothing is followed,
//! and the area shows the text still when the parsed document is there: the
//! file is one being read until it is shown, for the word and for
//! `view.format` ([`crate::format`]). A job that fails is told as one that the reader started
//! ([`crate::failed_jobs`]); a cancelled one says nothing.

use pathlamp_core::Session;

use crate::view::view_state;

/// Notes whether the document of the area is still being parsed.
pub(crate) fn refresh(session: &mut Session) {
    let area = view_state(session).area();
    let (shown, edition) = (area.document_shown(), area.edition());
    let known = area.reading.clone();
    let reading = shown.and_then(|shown| {
        let reading = pathlamp_core::reading(session.registry(), &shown.path);
        let now = session.edition_of(&shown.path);
        // Another took the place of the text, which is shown still.
        let waits = now.is_some() && now != edition;
        reading.cloned().or(known.filter(|_| waits))
    });
    let area = view_state(session).area_mut();
    if area.reading == reading {
        return;
    }
    area.reading.clone_from(&reading);
    if let Some(reading) = reading {
        crate::failed_jobs::keep(session, reading.job);
    }
}
