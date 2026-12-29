//! Whether the document area shows the text of a large file that a job
//! still parses (`docs/decisions.md`, P128): the status line says
//! `reading…` meanwhile.
//!
//! The session exchanges the document by itself when the job has ended, and
//! [`crate::view::follow`] shows it as it does any other revision. The word
//! goes with the job, whatever became of it: each [`refresh`] asks the
//! session. A job that fails is told as one that the reader started
//! ([`crate::failed_jobs`]); a cancelled one says nothing.

use pathlamp_core::Session;

use crate::view::view_state;

/// Notes whether the document of the area is still being parsed.
pub(crate) fn refresh(session: &mut Session) {
    let shown = view_state(session).area().document_shown();
    let reading = shown.and_then(|shown| {
        let reading = pathlamp_core::reading(session.registry(), &shown.path);
        reading.cloned()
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
