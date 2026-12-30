//! Whether a job parses the large file that the document area shows
//! (`docs/decisions.md`, P128): the status line says `reading…` meanwhile.
//! What is shown is the plain text of a file that was opened, or the document
//! that the file had before it changed. That one is whole: nothing but the
//! word tells of the job.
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

/// Notes whether the document of the area is still being parsed, or its file
/// read again.
pub(crate) fn refresh(session: &mut Session) {
    let area = view_state(session).area();
    let (shown, edition) = (area.document_shown(), area.edition());
    let known = area.reading.clone();
    let again = shown.as_ref().and_then(|shown| {
        let registry = session.registry();
        let stand_in = pathlamp_core::reading(registry, &shown.path).is_some();
        let job = pathlamp_core::reading_job(registry, &shown.path);
        job.filter(|_| !stand_in).map(str::to_owned)
    });
    let reading = shown.and_then(|shown| {
        let reading = pathlamp_core::reading(session.registry(), &shown.path);
        let now = session.edition_of(&shown.path);
        // Another took the place of the text, which is shown still.
        let waits = now.is_some() && now != edition;
        reading.cloned().or(known.filter(|_| waits))
    });
    let area = view_state(session).area_mut();
    let known = (area.reading.clone(), area.reading_again.clone());
    if known == (reading.clone(), again.clone()) {
        return;
    }
    area.reading.clone_from(&reading);
    area.reading_again.clone_from(&again);
    for job in reading.map(|reading| reading.job).into_iter().chain(again) {
        crate::failed_jobs::keep(session, job);
    }
}
