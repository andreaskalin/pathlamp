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
const ROWS: u16 = 40;
const TIMES: u16 = 8;
const WIDTH: u16 = 100;

/// The rows of a screen whose turns are quick: the pictures of all the text are
/// drawn while it is as small as this, which takes many turns.
const SMALL: u16 = 8;

/// The most that the larger may take of the smaller. In proportion it takes 8
/// to 10 times as long; with a search for each picture 20 to 60.
const BOUND: u32 = 14;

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
        viewer
    }

    /// Has the screen be `rows` high, and settles.
    fn resize(&mut self, rows: u16) {
        self.run("view.resize", json!({"width": WIDTH, "height": rows}));
        self.settle();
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

    /// How long the turn of a key takes.
    fn key(&mut self, key: &str) -> Duration {
        let key = Event::Key(pathlamp_keymap::parse(key).unwrap());
        self.view.sender().send(key).unwrap();
        thread_time(|| self.view.turn().unwrap()).1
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

    /// The first row of the text on the screen.
    fn top(&mut self) -> u64 {
        let still = json!({"unit": "line", "count": 0});
        self.run("view.scroll", still)["top"].as_u64().unwrap()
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

/// A larger screen and a smaller one.
struct Screens([Viewer; 2]);

impl Screens {
    /// Of `text`, which is told the rows of each.
    fn new(text: impl Fn(u16) -> String) -> Screens {
        Screens([ROWS * TIMES, ROWS].map(|rows| Viewer::new(&text(rows), rows)))
    }

    /// Checks that what `took` tells of the larger is no more than [`BOUND`]
    /// times that of the smaller.
    #[track_caller]
    fn compare(&mut self, what: &str, mut took: impl FnMut(&mut Viewer) -> Duration) {
        let [larger, smaller] = self.0.each_mut().map(|viewer| viewer.shown().len());
        let expected = smaller * usize::from(TIMES);
        assert!(smaller > 350, "{smaller} pictures");
        assert!(larger.abs_diff(expected) < expected / 10, "{larger}");
        let round = || self.0.each_mut().map(&mut took);
        let holds = |&[many, few]: &[Duration; 2]| many <= BOUND * few;
        let (holds, [many, few]) = match in_turns(3, round, holds) {
            Ok(times) => (true, times),
            Err(times) => (false, times),
        };
        let ratio = many.as_secs_f64() / few.as_secs_f64();
        let said = format!("{larger} pictures {many:?}, {smaller} {few:?}, {ratio:.1} times");
        println!("{what}: {said} as long");
        assert!(holds, "{what}: {said} as long");
    }
}

/// Rooms that a test gives, so nothing has to look for their pictures: what is
/// left is which of them each piece of the text has to leave free.
#[test]
fn rendering_a_screen_of_rooms_takes_as_long_as_it_has_rooms() {
    let text = |rows: u16| "a **b** ".repeat(usize::from(rows) * usize::from(WIDTH) / 3);
    let mut screens = Screens::new(text);
    let pixels = (u32::from(CELL.width) * 3, CELL.height.into());
    let picture = Picture::new(vec![7; 100], pixels.0, pixels.1);
    for viewer in &mut screens.0 {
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
/// first part that is too slow; the turns, which have all parts, come last.
#[test]
fn a_screen_of_formulas_takes_as_long_as_it_has_formulas() {
    let mut screens = Screens::new(|rows| formulas(rows + 20));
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
    // The cursor goes to and fro in the middle of the screen.
    screens.compare("a key with nothing new", |viewer| {
        let top = viewer.top();
        let took = [viewer.key("j"), viewer.key("k")];
        assert_eq!(viewer.top(), top);
        took.into_iter().min().unwrap()
    });
    screens.compare("a key that scrolls", |viewer| {
        // To the last row but some that a key moves the cursor to.
        let top = viewer.top();
        let low = top + u64::from(viewer.size.height) - 8;
        viewer.run("view.cursor", json!({"index": low}));
        assert_eq!(viewer.top(), top);
        for _ in 0..8 {
            let took = viewer.key("j");
            match viewer.top() - top {
                0 => {}
                1 => return took,
                rows => panic!("scrolled by {rows} rows"),
            }
        }
        panic!("no key scrolls, with row {top} at the top")
    });
}
