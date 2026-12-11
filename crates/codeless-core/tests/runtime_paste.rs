//! The main loop and a terminal paste (release 2, paste-into-prompt): a
//! paste is handed to the front end, which alone knows whether it has
//! somewhere to put it (an open prompt). The loop presents when the
//! front end ran something for it, in full when it asks, and not at
//! all when it ran nothing.

use std::io;

use codeless_core::Session;
use codeless_core::runtime::{Event, FrontEnd, Runtime, Turn};

/// A front end that answers every paste with `answer`.
#[derive(Default)]
struct Fake {
    answer: Option<bool>,
    pastes: Vec<String>,
    dispatches: usize,
    /// Whether each present was a full one.
    frames: Vec<bool>,
}

impl FrontEnd for Fake {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        self.dispatches += 1;
        false
    }

    fn paste(&mut self, _: &mut Session, text: String) -> Option<bool> {
        self.pastes.push(text);
        self.answer
    }

    fn present(&mut self, _: &mut Session, full: bool) -> io::Result<()> {
        self.frames.push(full);
        Ok(())
    }
}

/// A front end that keeps the default: it has no use for a paste.
struct Plain {
    frames: usize,
}

impl FrontEnd for Plain {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        self.frames += 1;
        Ok(())
    }
}

fn started(answer: Option<bool>) -> Runtime<Fake> {
    let fake = Fake {
        answer,
        ..Fake::default()
    };
    Runtime::new(Session::new(), fake, ())
}

fn turn(runtime: &mut Runtime<Fake>, pastes: &[&str]) -> Turn {
    for paste in pastes {
        runtime
            .sender()
            .send(Event::Paste((*paste).into()))
            .unwrap();
    }
    runtime.turn().unwrap()
}

#[test]
fn every_paste_is_handed_to_the_front_end_as_it_came_and_in_order() {
    let mut runtime = started(None);
    assert_eq!(turn(&mut runtime, &["one\ntwo", "\x1b[2J"]), Turn::Continue);
    assert_eq!(runtime.front_end().pastes, ["one\ntwo", "\x1b[2J"]);
}

#[test]
fn a_paste_the_front_end_ran_nothing_for_presents_nothing() {
    let mut runtime = started(None);
    turn(&mut runtime, &["text"]);
    assert_eq!(runtime.front_end().frames, Vec::<bool>::new());
    assert_eq!(runtime.front_end().dispatches, 0);
}

#[test]
fn pastes_the_front_end_ran_something_for_present_once_per_batch() {
    let mut runtime = started(Some(false));
    turn(&mut runtime, &["a", "b"]);
    assert_eq!(runtime.front_end().frames, [false]);
    assert_eq!(
        runtime.front_end().dispatches,
        0,
        "the front end caught up by itself"
    );
}

#[test]
fn a_paste_whose_front_end_asks_for_it_presents_in_full() {
    let mut runtime = started(Some(true));
    turn(&mut runtime, &["a"]);
    assert_eq!(runtime.front_end().frames, [true]);
}

#[test]
fn a_front_end_with_no_use_for_a_paste_drops_it() {
    let mut runtime = Runtime::new(Session::new(), Plain { frames: 0 }, ());
    runtime.sender().send(Event::Paste("text".into())).unwrap();
    assert_eq!(runtime.turn().unwrap(), Turn::Continue);
    assert_eq!(runtime.front_end().frames, 0);
}
