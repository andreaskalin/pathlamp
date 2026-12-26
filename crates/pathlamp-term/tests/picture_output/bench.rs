//! An [`Engine`], the terminal it writes to and the line between them, at
//! a time that moves only as bytes are written, or when told to.

use std::cell::Cell;
use std::io::{self, Write};
use std::time::{Duration, Instant};

use pathlamp_term::frame::{self, Frame};
use pathlamp_term::pictures::{Engine, Next, Part, Picture, Placement};
use pathlamp_term::{Caps, CellSize, Images, Overrides, detect};
use pathlamp_theme::Style;

use crate::png;
use crate::terminal::{Shown, Terminal, fingerprint};

pub const CELL: CellSize = CellSize {
    width: 10,
    height: 20,
};

pub fn caps(images: Images, cell_size: Option<CellSize>) -> Caps {
    let mut caps = detect(&|_| None, &Overrides::default()).caps;
    caps.images = images;
    caps.cell_size = cell_size;
    caps
}

/// A picture of `cols` by `rows` cells of [`CELL`], whose PNG has
/// `length` bytes of noise.
pub fn picture(cols: u16, rows: u16, length: usize) -> Picture {
    picture_for(CELL, cols, rows, length)
}

pub fn picture_for(cell: CellSize, cols: u16, rows: u16, length: usize) -> Picture {
    let width = u32::from(cols) * u32::from(cell.width);
    let height = u32::from(rows) * u32::from(cell.height);
    // The length is in the seed: pictures of one size differ by it.
    let png = png::noise(width, height, length, length as u64);
    Picture::new(png, width, height)
}

/// `cols` by `rows` cells of `picture` from (`left`, `top`) of it, at
/// column `x` and row `y`.
pub fn part(
    picture: &Picture,
    (x, y): (u16, u16),
    (left, top): (u16, u16),
    (cols, rows): (u16, u16),
) -> Placement {
    Placement {
        picture: picture.clone(),
        x,
        y,
        part: Part {
            x: left,
            y: top,
            cols,
            rows,
        },
    }
}

/// All of `picture`, made for [`CELL`].
pub fn whole(picture: &Picture, x: u16, y: u16) -> Placement {
    let cols = picture.width() / u32::from(CELL.width);
    let rows = picture.height() / u32::from(CELL.height);
    part(picture, (x, y), (0, 0), (cols as u16, rows as u16))
}

/// What the terminal shows for `placements`, sorted.
pub fn expected(placements: &[Placement]) -> Vec<Shown> {
    let mut shown: Vec<Shown> = placements
        .iter()
        .map(|placement| Shown {
            picture: fingerprint(placement.picture.png()),
            x: placement.x.into(),
            y: placement.y.into(),
            part: [
                placement.part.x.into(),
                placement.part.y.into(),
                placement.part.cols.into(),
                placement.part.rows.into(),
            ],
        })
        .collect();
    shown.sort();
    shown
}

/// Takes bytes at a speed, and perhaps only so many.
struct Line<'a> {
    now: &'a Cell<Instant>,
    per_byte: Duration,
    room: Option<usize>,
    bytes: Vec<u8>,
    flushed: usize,
}

impl Write for Line<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let taken = match self.room {
            Some(0) if !bytes.is_empty() => return Err(io::ErrorKind::BrokenPipe.into()),
            Some(room) => room.min(bytes.len()),
            None => bytes.len(),
        };
        if let Some(room) = &mut self.room {
            *room -= taken;
        }
        self.bytes.extend_from_slice(&bytes[..taken]);
        let time = self.per_byte * u32::try_from(taken).unwrap();
        self.now.set(self.now.get() + time);
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed = self.bytes.len();
        Ok(())
    }
}

pub struct Bench {
    pub engine: Engine,
    pub terminal: Terminal,
    pub caps: Caps,
    pub now: Cell<Instant>,
    /// How long the terminal takes for a byte.
    pub per_byte: Duration,
    /// How many bytes it still takes, if not all.
    pub room: Option<usize>,
    /// A frame has cut off a picture half sent, and none was begun since:
    /// the engine may wait before it begins one.
    cut: bool,
}

impl Bench {
    /// A terminal with pictures, that takes everything at once.
    pub fn new() -> Bench {
        Bench {
            engine: Engine::new(),
            terminal: Terminal::new((CELL.width.into(), CELL.height.into())),
            caps: caps(Images::Kitty, Some(CELL)),
            now: Cell::new(Instant::now()),
            per_byte: Duration::ZERO,
            room: None,
            cut: false,
        }
    }

    /// Lets `write` write to the terminal; what it wrote, and whether it
    /// could.
    fn write<T>(
        &mut self,
        write: impl FnOnce(&mut Engine, &Caps, &mut Line<'_>, &Cell<Instant>) -> io::Result<T>,
    ) -> (Vec<u8>, io::Result<T>) {
        let mut line = Line {
            now: &self.now,
            per_byte: self.per_byte,
            room: self.room,
            bytes: Vec::new(),
            flushed: 0,
        };
        let result = write(&mut self.engine, &self.caps, &mut line, &self.now);
        if result.is_ok() {
            assert_eq!(line.flushed, line.bytes.len(), "not flushed");
        }
        self.room = line.room;
        self.terminal.feed(&line.bytes);
        (line.bytes, result)
    }

    #[track_caller]
    fn follows_the_rules(&self) {
        assert_eq!(self.terminal.faults(), [] as [&str; 0]);
    }

    /// Draws a frame, which may fail when the terminal takes no more.
    pub fn try_frame(
        &mut self,
        paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
    ) -> (Vec<u8>, io::Result<()>) {
        let was_sending = self.terminal.is_in_a_transfer();
        let drawn = self.write(|engine, caps, line, now| {
            frame::draw_with_pictures(line, caps, engine, now.get(), paint)
        });
        self.cut |= was_sending && !self.terminal.is_in_a_transfer();
        drawn
    }

    /// Draws a frame, and gives its bytes.
    #[track_caller]
    pub fn frame(&mut self, paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>) -> String {
        let (bytes, result) = self.try_frame(paint);
        result.unwrap();
        self.follows_the_rules();
        String::from_utf8(bytes).unwrap()
    }

    /// A frame that shows `placements` and changes no text.
    #[track_caller]
    pub fn show(&mut self, placements: &[Placement]) -> String {
        self.frame(|frame| frame.pictures(placements))
    }

    /// As [`Bench::show`], on a cleared screen.
    #[track_caller]
    pub fn show_anew(&mut self, placements: &[Placement]) -> String {
        self.frame(|frame| {
            frame.clear()?;
            frame.pictures(placements)
        })
    }

    pub fn try_send(&mut self) -> (Vec<u8>, io::Result<Next>) {
        self.write(|engine, _, line, now| engine.send(line, &|| now.get()))
    }

    /// One turn of sending: its bytes, and when the next is wanted. It
    /// never changes the text on the screen.
    #[track_caller]
    pub fn send(&mut self) -> (String, Next) {
        let before = self.terminal.cells().clone();
        let (bytes, next) = self.try_send();
        self.follows_the_rules();
        assert!(*self.terminal.cells() == before, "the text has changed");
        (String::from_utf8(bytes).unwrap(), next.unwrap())
    }

    /// Turns until nothing waits to be sent; what the last one said. Only
    /// after a frame that cut off a picture does it let the time pass to
    /// when the engine wants to go on.
    #[track_caller]
    pub fn send_all(&mut self) -> Next {
        for _ in 0..10_000 {
            let begun = self.terminal.transfers();
            let (_, next) = self.send();
            self.cut &= self.terminal.transfers() == begun;
            match next {
                Next::Now => {}
                Next::At(due) if self.cut => self.now.set(due),
                _ => return next,
            }
        }
        panic!("sending never ends");
    }

    /// Shows `placements` and sends what they need.
    #[track_caller]
    pub fn show_and_send(&mut self, placements: &[Placement]) {
        self.show(placements);
        self.send_all();
        self.shows(placements);
    }

    #[track_caller]
    pub fn shows(&self, placements: &[Placement]) {
        assert_eq!(self.terminal.shown(), expected(placements));
    }

    /// Gives the terminal back.
    #[track_caller]
    pub fn restore(&mut self) -> String {
        let bytes = self.engine.restore();
        self.terminal.feed(&bytes);
        self.follows_the_rules();
        String::from_utf8(bytes).unwrap()
    }

    pub fn pass(&self, time: Duration) {
        self.now.set(self.now.get() + time);
    }
}

/// Text at the top left corner.
pub fn text(frame: &mut Frame<'_>, text: &str) -> io::Result<()> {
    frame.put(0, 0, text, &Style::default())
}

/// The graphics commands in `bytes`, each as its keys.
pub fn graphics(bytes: &str) -> Vec<&str> {
    bytes
        .split("\x1b_G")
        .skip(1)
        .map(|rest| rest.split([';', '\x1b']).next().unwrap())
        .collect()
}

/// What the commands in `bytes` do, a letter each (`t`, `p`, `d`), with
/// nothing for a chunk that goes on.
pub fn actions(bytes: &str) -> String {
    graphics(bytes)
        .iter()
        .filter_map(|keys| keys.split(',').find_map(|pair| pair.strip_prefix("a=")))
        .collect()
}
