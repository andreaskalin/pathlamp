//! A screen eight times as high, of eight times as many formulas, takes some
//! eight times as long for a key, and not sixty (markdown 6,
//! screen-full-of-pictures): with nothing new and when it scrolls by a row. So
//! does each part of that by itself, which a whole turn would hide among what
//! is in proportion anyway: the pictures taken for the frame, the picture of
//! each formula, and the cells that the text leaves to them. What the terminal
//! is sent for them has a test of its own (`pictures_budget.rs` in
//! `pathlamp-term`).
//!
//! Each picture is another one, as in a table of symbols: a few that come
//! again and again are soon found however they are looked for. The bound is a
//! ratio of two times of the same thread on the CPU, measured in turns, so it
//! holds on a slow or a loaded machine. A timing test, so its file name ends
//! in `_budget` and it runs alone in `cargo xtask ci`.

#![cfg(feature = "pictures")]

mod no_watch;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use in_turns::in_turns;
use pathlamp_core::Session;
use pathlamp_core::jobs::State;
use pathlamp_core::runtime::{Again, FrontEnd};
use pathlamp_layout::{DrawnId, Glyphs};
use pathlamp_term::pictures::Picture;
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use pathlamp_text::WidthOptions;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Room, Size, Viewing, refresh_formulas};
use serde_json::{Value, json};
use tempfile::TempDir;
use thread_time::thread_time;

/// The rows of the smaller screen; the larger one has [`TIMES`] as many.
const ROWS: u16 = 30;
const TIMES: u16 = 8;
const WIDTH: u16 = 100;

/// The rows of a screen whose turns are quick: the pictures of all the text are
/// drawn while it is as small as this, which takes many turns.
const SMALL: u16 = 8;

/// The most that the larger may take, in hundredths of what the smaller takes
/// for [`TIMES`] times the same. In proportion that is some 100, and with one
/// search for each picture 220 to 800 in the part that has it.
const BOUND: u32 = 175;

/// Small, so that thousands of pictures are soon drawn.
const CELL: CellSize = CellSize {
    width: 5,
    height: 9,
};

struct Viewer {
    view: EventLoop,
    size: Size,
    _dir: TempDir,
}

impl Viewer {
    /// A viewer of `text` that has drawn all it draws.
    fn new(text: &str, rows: u16) -> Viewer {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session.set_cache_dir(None);
        no_watch::unwatched(&mut session);
        let caps = Caps {
            images: Images::Kitty,
            cell_size: Some(CELL),
            ..detect(&|_| None, &Overrides::default()).caps
        };
        let size = Size {
            width: WIDTH,
            height: rows,
        };
        let small = Size {
            height: SMALL,
            ..size
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps), small);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        let mut viewer = Viewer {
            view,
            size,
            _dir: dir,
        };
        viewer.settle();
        viewer.resize(rows);
        viewer.settle();
        viewer
    }

    /// Has the screen be `rows` high.
    fn resize(&mut self, rows: u16) {
        self.run("view.resize", json!({"width": WIDTH, "height": rows}));
    }

    /// Turns until no job runs and some turns bring no drawing: a job may
    /// begin and end between two looks.
    fn settle(&mut self) {
        let (mut quiet, mut made) = (0, None);
        while quiet < 3 {
            let session = self.view.session_mut();
            let is_running = |(.., state): &(_, _, State)| *state == State::Running;
            let is_busy = session.jobs_as_known().iter().any(is_running);
            let had = made.replace(session.drawings_made());
            if is_busy {
                self.view.turn().unwrap();
            } else {
                self.run("view.info", json!({}));
            }
            quiet = if is_busy || had != made { 0 } else { quiet + 1 };
        }
    }

    /// Sends all pictures that the terminal lacks, and lets the time pass to
    /// when that goes on: else each turn after a frame of new pictures sends
    /// some, for many turns where there are many.
    fn send_all(&mut self) {
        let client = self.view.front_end_mut();
        let clock = client.virtual_clock();
        loop {
            match client.between_frames().unwrap() {
                Again::Now => {}
                Again::At(at) => clock.advance(at.saturating_duration_since(clock.now())),
                Again::Idle => return,
            }
        }
    }

    fn run(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = std::sync::mpsc::channel();
        let command = Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        };
        self.view.sender().send(command).unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap();
            }
        }
    }

    /// The formulas of the document that have a picture.
    fn drawn(&mut self) -> Vec<DrawnId> {
        let session = self.view.session_mut();
        let document = session.current_plain().unwrap().clone();
        let (width, measured) = (WIDTH.into(), WidthOptions::default());
        let known = session.known_drawings(&document, width, measured, Glyphs::Unicode);
        known.into_iter().map(|(id, _)| id.clone()).collect()
    }

    /// How long it takes to take the pictures for a frame.
    fn refresh(&mut self) -> Duration {
        thread_time(|| refresh_formulas(self.view.session_mut())).1
    }

    /// The pictures on the screen, and how long it takes to render it.
    fn rendered(&mut self) -> (Vec<Picture>, Duration) {
        let (view, size) = (self.view.view_mut(), self.size);
        let (screen, took) = thread_time(|| render_screen(view, size));
        let shown = screen.pictures().iter();
        (shown.map(|one| one.picture.clone()).collect(), took)
    }

    fn shown(&mut self) -> Vec<Picture> {
        self.rendered().0
    }

    /// Does what the key `j` does, or `k` where `count` is negative: the first
    /// row of the text on the screen then, and how long the turn takes.
    fn step(&mut self, count: i64) -> (u64, Duration) {
        let step = json!({"unit": "line", "count": count});
        let (result, took) = thread_time(|| self.run("view.scroll", step));
        (result["top"].as_u64().unwrap(), took)
    }
}

/// Formulas for some more than so many rows, each another one.
fn formulas(rows: u16) -> String {
    // All numbers have four figures, so all pictures are as wide.
    let one = |n: usize| match n % 200 {
        199 => format!("$x_{{{n}}}$\n\n"),
        _ => format!("$x_{{{n}}}$ "),
    };
    (1000..1000 + usize::from(rows) * 20).map(one).collect()
}

/// A larger screen and a smaller one of the same text: what a longer text costs
/// is in the time of both.
struct Screens {
    larger: Viewer,
    smaller: Viewer,
}

impl Screens {
    fn new(text: &str) -> Screens {
        // Most of it is waiting for the pictures to be drawn.
        std::thread::scope(|scope| {
            let larger = scope.spawn(|| Viewer::new(text, ROWS * TIMES));
            let smaller = Viewer::new(text, ROWS);
            let larger = larger.join().unwrap();
            Screens { larger, smaller }
        })
    }

    /// Checks that what `took` tells of the larger is no more than [`BOUND`]
    /// allows.
    ///
    /// The smaller does it [`TIMES`] times, half of them before the larger and
    /// half after, so that both are at it as long: of a loaded machine a short
    /// piece of work soon has a quiet moment, in which it is twice as fast, and
    /// a long one has not.
    #[track_caller]
    fn compare(&mut self, what: &str, mut took: impl FnMut(&mut Viewer) -> Duration) {
        let Screens { larger, smaller } = self;
        let (many, few) = (larger.shown().len(), smaller.shown().len());
        let expected = few * usize::from(TIMES);
        assert!(few > 250, "{few} pictures");
        assert!(many.abs_diff(expected) < expected / 10, "{many}");
        let round = || {
            let [mut one, mut times] = [Duration::ZERO; 2];
            for n in 0..TIMES {
                if n == TIMES / 2 {
                    one = took(larger);
                }
                times += took(smaller);
            }
            [one, times]
        };
        let holds = |&[one, times]: &[Duration; 2]| one * 100 <= BOUND * times;
        let (holds, [one, times]) = match in_turns(3, round, holds) {
            Ok(times) => (true, times),
            Err(times) => (false, times),
        };
        let ratio = one.as_secs_f64() / times.as_secs_f64();
        let said = format!(
            "{many} pictures {one:?}, {TIMES} times {few} {times:?}, {ratio:.2} times as long"
        );
        println!("{what}: {said}");
        assert!(holds, "{what}: {said}");
    }
}

/// Rooms that a test gives, so nothing has to look for their pictures: what is
/// left is which of them each piece of the text has to leave free.
#[test]
fn rendering_a_screen_of_rooms_takes_as_long_as_it_has_rooms() {
    let text = "a **b** ".repeat(usize::from(ROWS * TIMES) * usize::from(WIDTH) / 3);
    let mut screens = Screens::new(&text);
    let pixels = (u32::from(CELL.width) * 3, CELL.height.into());
    let picture = Picture::new(vec![7; 100], pixels.0, pixels.1);
    for viewer in [&mut screens.larger, &mut screens.smaller] {
        let place = |n: i32| Room {
            picture: picture.clone(),
            x: n % 10 * 10,
            y: n / 10,
            cols: 3,
            rows: 1,
        };
        let rooms = (0..i32::from(viewer.size.height - 2) * 10).map(place);
        viewer.view.view_mut().set_rooms(rooms.collect());
    }
    screens.compare("rendered", |viewer| viewer.rendered().1);
}

/// One test, since the pictures of both screens are drawn for it. It ends at the
/// first part that is too slow. The turns, which have all parts, come last: they
/// are for what no part has, and one search more hardly shows in them. Each of
/// those there were has a part that catches it.
#[test]
fn a_screen_of_formulas_takes_as_long_as_it_has_formulas() {
    let mut screens = Screens::new(&formulas(ROWS * TIMES + 20));
    screens.compare("the same pictures taken", Viewer::refresh);
    // The session does not keep them all, and those shown before stay.
    screens.compare("the pictures before kept", |viewer| {
        viewer.refresh();
        viewer.view.session_mut().withhold_bitmaps(true);
        let took = viewer.refresh();
        viewer.view.session_mut().withhold_bitmaps(false);
        took
    });
    // Those that the small screen did not have near are others than before.
    screens.compare("other pictures taken", |viewer| {
        let had = viewer.shown();
        let rows = viewer.size.height;
        viewer.resize(SMALL);
        viewer.view.session_mut().withhold_bitmaps(true);
        viewer.resize(rows);
        viewer.view.session_mut().withhold_bitmaps(false);
        let took = viewer.refresh();
        let shown = viewer.shown();
        assert_eq!(shown.len(), had.len());
        assert_ne!(shown.last(), had.last(), "the premise");
        took
    });
    screens.compare("the picture of each formula", |viewer| {
        let mut formulas = viewer.drawn();
        let shown = viewer.shown().len();
        let view = viewer.view.view_mut();
        // The last may be too far below the screen to have theirs at hand.
        formulas.retain(|id| view.picture_of(id).is_some());
        assert!(formulas.len() >= shown, "{} are near", formulas.len());
        let find = || formulas.iter().filter_map(|id| view.picture_of(id)).count();
        let (found, took) = thread_time(find);
        assert_eq!(found, formulas.len());
        took
    });
    screens.compare("rendered", |viewer| viewer.rendered().1);
    // The terminal lacks the pictures that are others now.
    for viewer in [&mut screens.larger, &mut screens.smaller] {
        viewer.view.draw().unwrap();
        viewer.send_all();
    }
    // The cursor goes to and fro near the top of the screen.
    screens.compare("a key with nothing new", |viewer| {
        let (down, up) = (viewer.step(1), viewer.step(-1));
        assert_eq!((down.0, up.0), (0, 0));
        down.1 + up.1
    });
    // From the last row but some that a key only moves the cursor to.
    for viewer in [&mut screens.larger, &mut screens.smaller] {
        let low = viewer.size.height - 8;
        viewer.run("view.cursor", json!({"index": low}));
        while viewer.step(1).0 == 0 {}
    }
    screens.compare("a key that scrolls", |viewer| {
        let (mut top, _) = viewer.step(0);
        // At a blank line a key may only move the cursor, or scroll by two.
        for _ in 0..4 {
            let (now, took) = viewer.step(1);
            if now == top + 1 {
                return took;
            }
            top = now;
        }
        panic!("no key scrolls by a row, with row {top} at the top")
    });
}
