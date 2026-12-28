//! A screen with four times as many pictures takes some four times as long,
//! and not sixteen (markdown 6, screen-full-of-pictures): in the frame and in
//! the turn that sends, when nothing is new, when all have moved, when all are
//! others, and while they are sent.
//!
//! What an engine does for a picture is its own affair, so the time is
//! measured and not what is looked at. The bound is a ratio of two times of
//! the same thread on the CPU, measured in turns, so it holds on a slow or a
//! loaded machine. A timing test, so its file name ends in `_budget` and it
//! runs alone in `cargo xtask ci`.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::{Duration, Instant};

use in_turns::in_turns;
use pathlamp_term::frame;
use pathlamp_term::pictures::{Engine, Next, Part, Picture, Placement};
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use thread_time::thread_time;

/// The pictures of the smaller screen; the larger one has [`TIMES`] as many.
const FEW: usize = 1_500;
const TIMES: usize = 4;

/// The most that the larger may take of the smaller: twice what is in
/// proportion, and half of what a search for each picture takes.
const BOUND: u32 = 8;

/// The columns of the screen that have a picture.
const COLUMNS: usize = 20;

const CELL: CellSize = CellSize {
    width: 9,
    height: 17,
};

/// Any number of bytes, in one chunk.
const LENGTH: usize = 400;

fn new_pictures(count: usize) -> Vec<Picture> {
    let size = (u32::from(CELL.width) * 3, CELL.height.into());
    let one = |n| Picture::new(vec![n as u8; LENGTH], size.0, size.1);
    (0..count).map(one).collect()
}

/// The pictures in rows of [`COLUMNS`], the first of them in row `top`.
fn screen(pictures: &[Picture], top: usize) -> Vec<Placement> {
    let place = |(n, picture): (usize, &Picture)| Placement {
        picture: picture.clone(),
        x: (n % COLUMNS * 4) as u16,
        y: (top + n / COLUMNS) as u16,
        part: Part {
            x: 0,
            y: 0,
            cols: 3,
            rows: 1,
        },
    };
    pictures.iter().enumerate().map(place).collect()
}

struct Terminal {
    engine: Engine,
    caps: Caps,
    now: Instant,
    /// The bytes of the last frame or turn.
    out: Vec<u8>,
}

impl Terminal {
    fn new() -> Terminal {
        let caps = Caps {
            images: Images::Kitty,
            cell_size: Some(CELL),
            ..detect(&|_| None, &Overrides::default()).caps
        };
        Terminal {
            engine: Engine::new(),
            caps,
            now: Instant::now(),
            out: Vec::new(),
        }
    }

    /// One that has all of `shown` on its screen.
    fn showing(shown: &[Placement]) -> Terminal {
        let mut terminal = Terminal::new();
        // A few at a time, which is quick however the engine looks for them.
        for some in shown.chunks(100) {
            terminal.frame(some);
            while terminal.send().0 == Next::Now {}
        }
        terminal.frame(shown);
        assert_eq!(terminal.count("a=t"), 0, "all are there");
        terminal.now += Duration::from_secs(1);
        terminal.send();
        terminal
    }

    /// How long a frame takes that shows `shown`.
    fn frame(&mut self, shown: &[Placement]) -> Duration {
        self.out.clear();
        let (out, caps, engine) = (&mut self.out, &self.caps, &mut self.engine);
        let now = self.now;
        thread_time(|| {
            frame::draw_with_pictures(out, caps, engine, now, |frame| frame.pictures(shown))
                .unwrap()
        })
        .1
    }

    /// A turn of sending, and how long it takes.
    fn send(&mut self) -> (Next, Duration) {
        self.out.clear();
        let (out, engine, now) = (&mut self.out, &mut self.engine, self.now);
        thread_time(|| engine.send(out, &|| now).unwrap())
    }

    /// How many commands of the last frame or turn have `key`.
    fn count(&self, key: &str) -> usize {
        String::from_utf8_lossy(&self.out).matches(key).count()
    }
}

/// Checks that what `took` tells of [`TIMES`] as many pictures is no more than
/// [`BOUND`] times that of [`FEW`].
#[track_caller]
fn assert_in_proportion(took: impl Fn(usize) -> Duration) {
    let round = || [FEW * TIMES, FEW].map(&took);
    let holds = |&[many, few]: &[Duration; 2]| many <= BOUND * few;
    let (holds, [many, few]) = match in_turns(5, round, holds) {
        Ok(times) => (true, times),
        Err(times) => (false, times),
    };
    let ratio = many.as_secs_f64() / few.as_secs_f64();
    println!("{TIMES} times as many: {many:?}, {few:?}, {ratio:.1} times as long");
    assert!(holds, "{many:?} is {ratio:.1} times {few:?}");
}

/// The least of some goes: one frame of few pictures is soon over.
fn least(mut run: impl FnMut() -> Duration) -> Duration {
    (0..5).map(|_| run()).min().unwrap()
}

#[test]
fn a_frame_with_nothing_new_takes_as_long_as_it_has_pictures() {
    assert_in_proportion(|count| {
        let shown = screen(&new_pictures(count), 0);
        let mut terminal = Terminal::showing(&shown);
        let took = least(|| terminal.frame(&shown));
        assert_eq!(terminal.count("\x1b_G"), 0);
        took
    });
}

#[test]
fn a_turn_with_nothing_to_send_takes_as_long_as_there_are_pictures() {
    assert_in_proportion(|count| {
        let shown = screen(&new_pictures(count), 0);
        let mut terminal = Terminal::showing(&shown);
        terminal.frame(&shown);
        least(|| {
            let (next, took) = terminal.send();
            assert_eq!((next, terminal.out.len()), (Next::Idle, 0));
            took
        })
    });
}

#[test]
fn a_frame_in_which_all_have_moved_takes_as_long_as_it_has_pictures() {
    assert_in_proportion(|count| {
        let pictures = new_pictures(count);
        let mut terminal = Terminal::showing(&screen(&pictures, 0));
        let mut top = 0;
        least(|| {
            top += 1;
            let took = terminal.frame(&screen(&pictures, top));
            assert_eq!(terminal.count("a=d"), count);
            assert_eq!(terminal.count("a=p"), count);
            took
        })
    });
}

/// As after a new ink: the terminal still has the old ones.
#[test]
fn a_frame_in_which_all_are_others_takes_as_long_as_it_has_pictures() {
    assert_in_proportion(|count| {
        let shown = screen(&new_pictures(count), 0);
        let mut terminal = Terminal::showing(&shown);
        let took = terminal.frame(&screen(&new_pictures(count), 0));
        assert_eq!(terminal.count("a=d"), count);
        assert_eq!(terminal.count("a=p"), 0);
        took
    });
}

/// Half of them are there. A turn sends as many bytes on either screen.
#[test]
fn a_turn_that_sends_takes_as_long_as_there_are_pictures() {
    assert_in_proportion(|count| {
        let shown = screen(&new_pictures(count), 0);
        let mut terminal = Terminal::showing(&shown[..count / 2]);
        terminal.frame(&shown);
        let (next, took) = terminal.send();
        assert_eq!(next, Next::Now);
        assert!(terminal.count("a=t") > 50, "a turn is full");
        took
    });
}

/// One picture has as many places on the screen as there are pictures.
#[test]
fn a_frame_of_one_picture_at_many_places_takes_as_long_as_it_has_places() {
    assert_in_proportion(|count| {
        let picture = &new_pictures(1)[0];
        let same = vec![picture.clone(); count];
        let mut terminal = Terminal::new();
        terminal.frame(&screen(&same[..1], 0));
        terminal.send();
        let mut top = 0;
        least(|| {
            // Past all the rows it was in.
            top += count / COLUMNS;
            let took = terminal.frame(&screen(&same, top));
            assert_eq!(terminal.count("a=p"), count);
            took
        })
    });
}
