//! The main loop and a paste the terminal decoder cut (release 2,
//! paste-too-long-said): it is handed to the front end as cut, so that
//! the front end can say so; a front end that does not tell the two
//! apart takes it as a paste.

use std::io;

use pathlamp_core::Session;
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};

/// A front end that tells a cut paste from a whole one.
#[derive(Default)]
struct Telling {
    pastes: Vec<String>,
    cut: Vec<String>,
    frames: Vec<bool>,
}

impl FrontEnd for Telling {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn paste(&mut self, _: &mut Session, text: String) -> Option<bool> {
        self.pastes.push(text);
        Some(false)
    }

    fn paste_cut(&mut self, _: &mut Session, text: String) -> Option<bool> {
        self.cut.push(text);
        Some(true)
    }

    fn present(&mut self, _: &mut Session, full: bool) -> io::Result<()> {
        self.frames.push(full);
        Ok(())
    }
}

/// A front end that has only `paste`.
#[derive(Default)]
struct Pasting {
    pastes: Vec<String>,
    frames: usize,
}

impl FrontEnd for Pasting {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn paste(&mut self, _: &mut Session, text: String) -> Option<bool> {
        self.pastes.push(text);
        Some(false)
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        self.frames += 1;
        Ok(())
    }
}

#[test]
fn a_cut_paste_is_handed_to_the_front_end_as_cut() {
    let mut runtime = Runtime::new(Session::new(), Telling::default(), ());
    let sender = runtime.sender();
    sender.send(Event::PasteCut("kept".into())).unwrap();
    sender.send(Event::Paste("whole".into())).unwrap();
    runtime.turn().unwrap();
    assert_eq!(runtime.front_end().cut, ["kept"]);
    assert_eq!(runtime.front_end().pastes, ["whole"]);
    assert_eq!(runtime.front_end().frames, [true]);
}

#[test]
fn a_front_end_that_does_not_tell_them_apart_takes_a_cut_paste_as_a_paste() {
    let mut runtime = Runtime::new(Session::new(), Pasting::default(), ());
    runtime
        .sender()
        .send(Event::PasteCut("kept".into()))
        .unwrap();
    runtime.turn().unwrap();
    assert_eq!(runtime.front_end().pastes, ["kept"]);
    assert_eq!(runtime.front_end().frames, 1);
}
