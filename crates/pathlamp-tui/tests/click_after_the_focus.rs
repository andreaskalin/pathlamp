//! A click that waits behind a key brought the focus back, or did not, by
//! when it came and not by when the key lets it go.

mod search_held_common;

use std::time::{Duration, Instant};

use pathlamp_core::runtime::{Clock, Mouse, MouseButton};
use pathlamp_term::Caps;
use pathlamp_tui::{Client, Event, VirtualClock};
use search_held_common::{Viewer, caps};
use serde_json::json;

struct SetClock(VirtualClock);

impl Clock for SetClock {
    fn now(&self) -> Instant {
        self.0.now()
    }

    /// The answer of the search worker is on its way.
    fn sleep(&mut self, _: Option<Instant>) {
        std::thread::yield_now();
    }
}

/// `n` waits for the search worker; then the focus comes, a press after
/// `wait` ms, and its release. Returns the line when the worker answered.
fn clicked_behind_a_key(wait: u64) -> u64 {
    let text: String = (1..=60)
        .map(|n| if n % 5 == 0 { "beta\n" } else { "row\n" })
        .collect();
    let mut view = Viewer::held(&text);
    let caps = Caps {
        mouse: true,
        ..caps()
    };
    *view.view.front_end_mut() = Client::new_virtual(caps);
    view.run("view.redraw", json!({}));
    let clock = view.view.front_end().virtual_clock();
    view.view.set_clock(SetClock(clock));
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 5, "the premise");

    view.close();
    view.key("n");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    let (button, col, row) = (MouseButton::Left, 2, 3);
    view.send(Event::Focus {
        gained: true,
        at: None,
    });
    view.view
        .front_end_mut()
        .advance_clock(Duration::from_millis(wait));
    view.send(Event::Mouse(Mouse::Press {
        at: None,
        brings_focus: false,
    }));
    view.view
        .front_end_mut()
        .advance_clock(Duration::from_millis(500));
    view.send(Event::Mouse(Mouse::Click { button, col, row }));
    view.release();
    view.line()
}

#[test]
fn a_click_behind_a_key_that_waits_is_judged_by_when_it_came() {
    assert_eq!(clicked_behind_a_key(100), 10, "it brought the focus back");
    assert_eq!(clicked_behind_a_key(101), 2, "it is a click on line 2");
}
