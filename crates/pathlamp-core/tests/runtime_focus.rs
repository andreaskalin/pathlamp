//! The main loop and the focus of the terminal: the front end hears of
//! every report, and of a press only when it came within 100 ms after the
//! focus did, by the loop's clock.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::runtime::{Clock, Event, FrontEnd, Mouse, MouseButton, Runtime};

#[derive(Default)]
struct Fake {
    /// The gestures, and `None` for a focus report.
    heard: Vec<Option<Mouse>>,
    frames: usize,
}

impl FrontEnd for Fake {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn gesture(&mut self, _: &mut Session, mouse: Mouse) -> Option<bool> {
        self.heard.push(Some(mouse));
        None
    }

    fn focus(&mut self, _: &mut Session) {
        self.heard.push(None);
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        self.frames += 1;
        Ok(())
    }
}

/// A time that the test sets.
#[derive(Clone)]
struct Time(Arc<Mutex<Instant>>);

impl Clock for Time {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    fn sleep(&mut self, _: Option<Instant>) {
        panic!("the loop waits for an event that no test sends");
    }
}

const PRESS: Mouse = Mouse::Press {
    button: MouseButton::Left,
    col: 3,
    row: 4,
};

/// What the front end hears of `reports`, `wait` and a press.
fn heard(reports: &[bool], wait: u64) -> Vec<Option<Mouse>> {
    let time = Time(Arc::new(Mutex::new(Instant::now())));
    let mut runtime = Runtime::new(Session::new(), Fake::default(), ());
    runtime.set_clock(time.clone());
    let mut send = |event| {
        runtime.sender().send(event).unwrap();
        runtime.turn().unwrap();
    };
    for &gained in reports {
        send(Event::Focus { gained });
    }
    *time.0.lock().unwrap() += Duration::from_millis(wait);
    send(Event::Mouse(PRESS));
    assert_eq!(runtime.front_end().frames, 0, "nothing is shown for it");
    runtime.front_end().heard.clone()
}

#[test]
fn a_press_within_100_ms_after_the_focus_came_is_told() {
    assert_eq!(heard(&[true], 0), [None, Some(PRESS)]);
    assert_eq!(heard(&[false, true], 100), [None, None, Some(PRESS)]);
}

#[test]
fn any_other_press_is_not() {
    assert_eq!(heard(&[true], 101), [None]);
    assert_eq!(heard(&[true, false], 0), [None, None]);
    assert_eq!(heard(&[], 0), []);
}
