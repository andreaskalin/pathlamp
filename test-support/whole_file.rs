// Waiting until a large file is parsed, for the tests of the viewer that
// mean its parsed document (release 5, large-file-parsed-beside-the-loop).
// The viewer opens a file of more than 256 KiB as its text, and a job,
// `doc.read`, parses it. No crate has this file as part of it: a test takes
// it in with `#[path]`, into a module that has `EventLoop`, so that the
// tests of the crate and those beside it share it.

use pathlamp_core::jobs::State;

use super::EventLoop;

/// Turns the loop until no file is being parsed; the last turn has drawn the
/// document. Nothing when none is. Nothing waits on a clock: the end of a job
/// is an event, so a turn always comes to its end.
pub fn read_whole(view: &mut EventLoop) {
    let reads =
        |(_, command, state): (_, String, State)| command == "doc.read" && state == State::Running;
    while view.session_mut().jobs_as_known().into_iter().any(reads) {
        view.turn().unwrap();
    }
}
