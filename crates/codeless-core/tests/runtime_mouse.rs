//! The main loop and the mouse: a gesture is handed to the front end,
//! which alone knows what its cells show. The loop presents when the
//! front end ran something for it, in full when it asks, and not at
//! all when it ran nothing.

use std::io;

use codeless_core::Session;
use codeless_core::runtime::{Event, FrontEnd, Mouse, MouseButton, Runtime, Turn};
use serde_json::json;

/// A front end that answers every gesture with `answer`, and runs
/// `session.close` for a right click.
#[derive(Default)]
struct Fake {
    answer: Option<bool>,
    gestures: Vec<Mouse>,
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

    fn gesture(&mut self, session: &mut Session, mouse: Mouse) -> Option<bool> {
        self.gestures.push(mouse);
        if let Mouse::Click {
            button: MouseButton::Right,
            ..
        } = mouse
        {
            session.dispatch("session.close", json!({})).unwrap();
        }
        self.answer
    }

    fn present(&mut self, _: &mut Session, full: bool) -> io::Result<()> {
        self.frames.push(full);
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

const CLICK: Mouse = Mouse::Click {
    button: MouseButton::Left,
    col: 3,
    row: 4,
};
const WHEEL: Mouse = Mouse::Wheel {
    down: true,
    col: u16::MAX,
    row: 0,
};
const DRAG: Mouse = Mouse::Drag {
    button: MouseButton::Middle,
    from: (1, 2),
    to: (3, 4),
};

fn turn(runtime: &mut Runtime<Fake>, gestures: &[Mouse]) -> Turn {
    for gesture in gestures {
        runtime.sender().send(Event::Mouse(*gesture)).unwrap();
    }
    runtime.turn().unwrap()
}

#[test]
fn every_gesture_is_handed_to_the_front_end_as_it_came_and_in_order() {
    let mut runtime = started(None);
    assert_eq!(turn(&mut runtime, &[CLICK, WHEEL, DRAG]), Turn::Continue);
    assert_eq!(runtime.front_end().gestures, [CLICK, WHEEL, DRAG]);
}

#[test]
fn a_gesture_the_front_end_ran_nothing_for_presents_nothing() {
    let mut runtime = started(None);
    turn(&mut runtime, &[CLICK, WHEEL]);
    assert_eq!(runtime.front_end().gestures.len(), 2);
    assert_eq!(runtime.front_end().frames, Vec::<bool>::new());
    assert_eq!(runtime.front_end().dispatches, 0);
}

#[test]
fn gestures_the_front_end_ran_something_for_present_once_per_batch() {
    let mut runtime = started(Some(false));
    turn(&mut runtime, &[CLICK, WHEEL, CLICK]);
    assert_eq!(runtime.front_end().frames, [false]);
    assert_eq!(
        runtime.front_end().dispatches,
        0,
        "the front end caught up by itself"
    );
}

#[test]
fn a_gesture_whose_front_end_asks_for_it_presents_in_full() {
    let mut runtime = started(Some(true));
    turn(&mut runtime, &[WHEEL]);
    assert_eq!(runtime.front_end().frames, [true]);
}

#[test]
fn a_gesture_that_closed_the_session_ends_the_loop() {
    let mut runtime = started(Some(false));
    let right = Mouse::Click {
        button: MouseButton::Right,
        col: 1,
        row: 1,
    };
    assert_eq!(turn(&mut runtime, &[right]), Turn::Closed);
    assert_eq!(runtime.front_end().frames, Vec::<bool>::new());
}
