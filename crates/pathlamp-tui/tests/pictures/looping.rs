//! The viewer's own loop with a picture on the screen: it is sent without a
//! key, a key goes first, and then the loop sleeps. The time is the
//! client's, which moves only when the loop sleeps.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_core::runtime::Clock;
use pathlamp_keymap::parse;
use pathlamp_tui::{Client, Event, EventLoop, Room, Size, Viewing, VirtualClock};
use serde_json::json;

use crate::common::{Reader, picture};
use crate::terminal::Terminal;
use crate::viewer::{project, viewer};

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

/// Notes how long the loop would sleep each time, and closes the session
/// once it would for ever.
struct Sleeper {
    clock: VirtualClock,
    events: Sender<Event>,
    slept: Arc<Mutex<Vec<Option<Duration>>>>,
}

impl Clock for Sleeper {
    fn now(&self) -> Instant {
        self.clock.now()
    }

    fn sleep(&mut self, until: Option<Instant>) {
        let time = until.map(|until| until.saturating_duration_since(self.clock.now()));
        self.slept.lock().unwrap().push(time);
        match time {
            Some(time) => self.clock.advance(time),
            None => {
                let close = Event::Command {
                    method: "session.close".into(),
                    params: json!({}),
                    reply: None,
                };
                self.events.send(close).unwrap();
            }
        }
    }
}

/// Runs `view` until nothing would ever happen again; its client, and how
/// long it slept each time.
fn run(mut view: EventLoop) -> (Client, Vec<Option<Duration>>) {
    let slept = Arc::default();
    view.set_clock(Sleeper {
        clock: view.front_end().virtual_clock(),
        events: view.sender(),
        slept: Arc::clone(&slept),
    });
    let client = view.run().unwrap();
    let slept = slept.lock().unwrap().clone();
    (client, slept)
}

fn with_a_picture(length: usize) -> (EventLoop, tempfile::TempDir) {
    let dir = project();
    let mut view = viewer(dir.path(), SIZE);
    view.view_mut().set_rooms(vec![Room {
        picture: picture(10, 4, length),
        x: 3,
        y: 2,
        cols: 10,
        rows: 4,
    }]);
    (view, dir)
}

#[test]
fn a_picture_of_the_first_frame_is_sent_without_a_key_and_then_the_loop_sleeps() {
    let (view, _dir) = with_a_picture(300_000);
    let before = view.front_end().redraw_count();
    let (client, slept) = run(view);
    // The first frame, and nothing is drawn for the picture.
    assert_eq!(client.redraw_count(), before + 1);
    let mut reader = Reader::new();
    reader.read(&client);
    assert_eq!(reader.terminal.shown().len(), 1);
    // Once more for the cell that is written again after a picture.
    assert_eq!(slept, [Some(Duration::from_millis(100)), None]);
}

#[test]
fn a_viewer_without_pictures_sleeps_at_once() {
    let dir = project();
    let (client, slept) = run(viewer(dir.path(), SIZE));
    assert_eq!(slept, [None]);
    assert!(client.redraws().iter().all(|redraw| redraw.sent.is_empty()));
}

/// The key is there before the loop begins; the picture takes seven turns.
#[test]
fn a_key_typed_while_a_picture_is_sent_is_shown_before_it() {
    let (view, _dir) = with_a_picture(300_000);
    let before = view.front_end().redraw_count();
    let sender = view.sender();
    sender.send(Event::Key(parse("f1").unwrap())).unwrap();
    let (client, _) = run(view);
    let redraws = &client.redraws()[before..];
    assert!(redraws.len() >= 2, "{} redraws", redraws.len());
    let mut terminal = Terminal::new((10, 20));
    terminal.feed(&redraws[0].bytes);
    let text = terminal.cells().clone();
    terminal.feed(&redraws[0].sent);
    assert!(terminal.is_in_a_transfer(), "all of it was sent first");
    assert!(*terminal.cells() == text);
    terminal.feed(&redraws[1].bytes);
    assert!(*terminal.cells() != text, "the help is not shown");
    assert_eq!(terminal.faults(), [] as [&str; 0]);
}
