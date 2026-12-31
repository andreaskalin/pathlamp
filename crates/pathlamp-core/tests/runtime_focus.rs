//! The main loop and the focus of the terminal: the front end hears of
//! every report, and of a press whether it came within 100 ms after the
//! focus did: by when the terminal sent them, and by the loop's clock where
//! nobody noted that.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::runtime::{Clock, Event, FrontEnd, Mouse, Runtime};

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

/// A report, or a press, handled `after` ms of the loop's clock and sent
/// `at` ms, where that was noted.
#[derive(Clone, Copy)]
enum Sent {
    Focus(bool),
    Press,
}

/// What the front end hears of what is `sent`: `Some` is a press, with
/// whether it brought the focus back.
fn heard(sent: &[(Sent, u64, Option<u64>)]) -> Vec<Option<bool>> {
    let start = Instant::now();
    let time = Time(Arc::new(Mutex::new(start)));
    let mut runtime = Runtime::new(Session::new(), Fake::default(), ());
    runtime.set_clock(time.clone());
    for &(what, after, at) in sent {
        *time.0.lock().unwrap() = start + Duration::from_millis(after);
        let at = at.map(|at| start + Duration::from_millis(at));
        let event = match what {
            Sent::Focus(gained) => Event::Focus { gained, at },
            Sent::Press => Event::Mouse(Mouse::Press {
                at,
                brings_focus: false,
            }),
        };
        runtime.sender().send(event).unwrap();
        runtime.turn().unwrap();
    }
    assert_eq!(runtime.front_end().frames, 0, "nothing is shown for it");
    let heard = runtime.front_end().heard.iter();
    heard
        .map(|heard| {
            heard.map(|mouse| match mouse {
                Mouse::Press { brings_focus, .. } => brings_focus,
                other => panic!("{other:?}"),
            })
        })
        .collect()
}

use Sent::{Focus, Press};

#[test]
fn a_press_within_100_ms_after_the_focus_came_brought_it() {
    assert_eq!(
        heard(&[(Focus(true), 0, None), (Press, 0, None)]),
        [None, Some(true)]
    );
    assert_eq!(
        heard(&[
            (Focus(false), 0, None),
            (Focus(true), 0, None),
            (Press, 100, None)
        ]),
        [None, None, Some(true)]
    );
}

#[test]
fn any_other_press_did_not_and_is_told_so() {
    assert_eq!(
        heard(&[(Focus(true), 0, None), (Press, 101, None)]),
        [None, Some(false)]
    );
    assert_eq!(
        heard(&[
            (Focus(true), 0, None),
            (Focus(false), 0, None),
            (Press, 0, None)
        ]),
        [None, None, Some(false)]
    );
    assert_eq!(heard(&[(Press, 0, None)]), [Some(false)]);
}

#[test]
fn the_second_press_after_the_focus_came_did_not_bring_it() {
    assert_eq!(
        heard(&[(Focus(true), 0, None), (Press, 5, None), (Press, 10, None)]),
        [None, Some(true), Some(false)]
    );
}

#[test]
fn a_loop_that_was_busy_goes_by_when_they_were_sent() {
    // Handled together, sent far apart.
    assert_eq!(
        heard(&[(Focus(true), 500, Some(0)), (Press, 500, Some(300))]),
        [None, Some(false)]
    );
    // And the other way round.
    assert_eq!(
        heard(&[(Focus(true), 0, Some(0)), (Press, 500, Some(2))]),
        [None, Some(true)]
    );
}
