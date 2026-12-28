//! Whatever frames come and however the writing goes, the bytes for the
//! pictures are those of the plain engine ([`crate::plain`]), which looks
//! through its lists for all it needs.
//!
//! The lists are short and long, for an engine may look for a few in another
//! way than for a screenful. The pictures say they are large and have few
//! bytes, so that the limit on what the terminal keeps is reached.

use std::cell::Cell;
use std::io::{self, Write};
use std::time::{Duration, Instant};

use pathlamp_term::frame::{self, Frame};
use pathlamp_term::pictures::{Engine, Picture, Placement};
use pathlamp_term::{CellSize, Images};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::bench::{CELL, caps, part, text};
use crate::plain::{Known, Painted, Plain};

const WIDE: CellSize = CellSize {
    width: 20,
    height: 20,
};

/// The first is most often that of a frame.
const CELLS: [CellSize; 2] = [CELL, WIDE];

/// How many pictures there are.
const PICTURES: usize = 40;

/// The parts of pictures are within so many cells of either size.
const COLS: u16 = 6;
const ROWS: u16 = 4;

/// Small ones, some of several chunks and one of two turns; and every fifth
/// has 40 MB of pixels, of which the terminal is to keep four.
fn pictures() -> Vec<Known> {
    let of = |n: usize| {
        let length = match n % 8 {
            7 => 3072 * (n / 8) + n % 3,
            4 if n == 4 => 70_000,
            _ => 20 + n,
        };
        let (width, height) = if n.is_multiple_of(5) {
            (5000, 2000)
        } else {
            (120, 80)
        };
        let png = (0..length).map(|at| (at * 7 + n) as u8).collect();
        Known::new(Picture::new(png, width, height), CELL)
    };
    (0..PICTURES).map(of).collect()
}

/// One placement: a picture, its cell, the part's first cell and its size.
type Part = (usize, (u16, u16), (u16, u16), (u16, u16));

/// What a frame changes in the list of the one before.
#[derive(Debug, Clone)]
enum Change {
    Add(Vec<Part>),
    /// So many from one place on.
    Remove(Index, usize),
    Scroll(u16),
    Move(Index, (u16, u16)),
    Cut(Index, (u16, u16), (u16, u16)),
    /// Another picture in the same place.
    Swap(Index, usize),
    /// Every picture is another one.
    SwapAll(usize),
    /// The same picture, or the very same placement, once more.
    Again(Index, Option<(u16, u16)>),
    /// They come in another order.
    Turn(Index),
    None,
}

#[derive(Debug, Clone)]
struct Drawn {
    changes: Vec<Change>,
    clear: bool,
    text: Option<String>,
    cell: usize,
    images: bool,
    /// Whether the frame gives its list.
    gives: bool,
}

/// How many bytes the terminal takes, where not all.
type Room = Option<usize>;

#[derive(Debug, Clone)]
enum Step {
    Frame(Drawn, Room),
    /// A turn, on a line that takes so many nanoseconds for a byte.
    Send(u64, Room),
    /// So many turns, all written.
    SendOn(usize),
    Pass(u64),
    /// The terminal is given back, as for Ctrl-Z, and taken again.
    GiveBack(Room),
}

fn a_part() -> impl Strategy<Value = Part> {
    (0..PICTURES, (0..12u16, 0..12u16), 0..COLS, 0..ROWS).prop_flat_map(|(picture, at, x, y)| {
        let size = (1..=COLS - x, 1..=ROWS - y);
        size.prop_map(move |size| (picture, at, (x, y), size))
    })
}

fn a_change() -> impl Strategy<Value = Change> {
    let any = any::<Index>;
    let at = || (0..12u16, 0..12u16);
    prop_oneof![
        3 => prop::collection::vec(a_part(), 1..6).prop_map(Change::Add),
        2 => prop::collection::vec(a_part(), 10..40).prop_map(Change::Add),
        2 => (any(), 1..12usize).prop_map(|(from, count)| Change::Remove(from, count)),
        3 => (0..12u16).prop_map(Change::Scroll),
        2 => (any(), at()).prop_map(|(which, to)| Change::Move(which, to)),
        2 => (any(), (0..3u16, 0..2u16), (1..=3u16, 1..=2u16))
            .prop_map(|(which, from, size)| Change::Cut(which, from, size)),
        2 => (any(), 0..PICTURES).prop_map(|(which, picture)| Change::Swap(which, picture)),
        1 => (1..PICTURES).prop_map(Change::SwapAll),
        2 => (any(), prop::option::of(at())).prop_map(|(which, to)| Change::Again(which, to)),
        1 => any().prop_map(Change::Turn),
        1 => Just(Change::None),
    ]
}

fn a_room() -> impl Strategy<Value = Room> {
    let some = prop_oneof![2 => 0..60usize, 3 => 0..1500usize, 1 => 0..70_000usize];
    prop::option::weighted(0.12, some)
}

fn a_step() -> impl Strategy<Value = Step> {
    let drawn = (
        prop::collection::vec(a_change(), 0..4),
        prop::bool::weighted(0.05),
        prop::option::of("[a-z]{0,5}"),
        prop::sample::select(vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
        prop::bool::weighted(0.97),
        prop::bool::weighted(0.97),
    )
        .prop_map(|(changes, clear, text, cell, images, gives)| Drawn {
            changes,
            clear,
            text,
            cell,
            images,
            gives,
        });
    prop_oneof![
        12 => (drawn, a_room()).prop_map(|(drawn, room)| Step::Frame(drawn, room)),
        6 => (prop::sample::select(vec![0, 500, 5000]), a_room())
            .prop_map(|(nanos, room)| Step::Send(nanos, room)),
        6 => (1..8usize).prop_map(Step::SendOn),
        3 => (0..150u64).prop_map(Step::Pass),
        1 => a_room().prop_map(Step::GiveBack),
    ]
}

fn change(shown: &mut Vec<Placement>, change: &Change, pictures: &[Known]) {
    let there = shown.len();
    match change {
        Change::Add(parts) => {
            let new = parts
                .iter()
                .map(|(of, at, from, size)| part(&pictures[*of].picture, *at, *from, *size));
            shown.extend(new);
            shown.truncate(80);
        }
        Change::Scroll(by) => {
            for one in shown {
                one.y = (one.y + by) % 12;
            }
        }
        Change::SwapAll(by) => {
            for one in shown {
                let is = |known: &Known| known.picture == one.picture;
                let at = pictures.iter().position(is).unwrap();
                one.picture = pictures[(at + by) % PICTURES].picture.clone();
            }
        }
        // The others need one that is there.
        _ if there == 0 => {}
        Change::Remove(from, count) => {
            let from = from.index(there);
            shown.drain(from..there.min(from + count));
        }
        Change::Move(which, (x, y)) => {
            let one = &mut shown[which.index(there)];
            (one.x, one.y) = (*x, *y);
        }
        Change::Cut(which, (x, y), (cols, rows)) => {
            let part = &mut shown[which.index(there)].part;
            (part.x, part.y, part.cols, part.rows) = (*x, *y, *cols, *rows);
        }
        Change::Swap(which, picture) => {
            shown[which.index(there)].picture = pictures[*picture].picture.clone();
        }
        Change::Again(which, to) => {
            let mut again = shown[which.index(there)].clone();
            if let Some(to) = to {
                (again.x, again.y) = *to;
            }
            shown.push(again);
        }
        Change::Turn(by) => shown.rotate_left(by.index(there)),
        Change::None => {}
    }
}

/// Takes bytes at a speed, a few at a time, and perhaps only so many.
struct Line {
    now: Cell<Instant>,
    per_byte: Duration,
    room: Room,
    /// The most it takes in one write.
    at_once: usize,
    bytes: Vec<u8>,
}

impl Line {
    fn new(now: Instant, at_once: usize) -> Line {
        Line {
            now: Cell::new(now),
            per_byte: Duration::ZERO,
            room: None,
            at_once,
            bytes: Vec::new(),
        }
    }
}

/// [`Line`] as it is written to, while its time is read.
struct Writer<'a> {
    now: &'a Cell<Instant>,
    per_byte: Duration,
    at_once: usize,
    room: &'a mut Room,
    bytes: &'a mut Vec<u8>,
}

impl Write for Writer<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let taken = bytes
            .len()
            .min(self.at_once)
            .min(self.room.unwrap_or(usize::MAX));
        if taken == 0 && !bytes.is_empty() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if let Some(room) = self.room {
            *room -= taken;
        }
        self.bytes.extend(&bytes[..taken]);
        self.now.set(self.now.get() + self.per_byte * taken as u32);
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Line {
    fn write<T>(&mut self, write: impl FnOnce(&mut Writer<'_>, &Cell<Instant>) -> T) -> T {
        let now = &self.now;
        let mut writer = Writer {
            now,
            per_byte: self.per_byte,
            at_once: self.at_once,
            room: &mut self.room,
            bytes: &mut self.bytes,
        };
        write(&mut writer, now)
    }
}

/// The engine and the plain one, side by side.
struct Pair {
    pictures: Vec<Known>,
    shown: Vec<Placement>,
    engine: Engine,
    line: Line,
    plain: Plain,
    plain_line: Line,
}

impl Pair {
    fn new() -> Pair {
        let pictures = pictures();
        let now = Instant::now();
        Pair {
            shown: Vec::new(),
            engine: Engine::new(),
            line: Line::new(now, 700),
            plain: Plain::new(&pictures),
            plain_line: Line::new(now, usize::MAX),
            pictures,
        }
    }

    /// Both lines are as slow and have as much room.
    fn set(&mut self, nanos: u64, room: Room) {
        for line in [&mut self.line, &mut self.plain_line] {
            line.per_byte = Duration::from_nanos(nanos);
            line.room = room;
        }
    }

    /// Both have written the same, and it took them as long.
    fn is_same(&mut self, what: &str) -> Result<(), TestCaseError> {
        let (is, should) = (&self.line.bytes, &self.plain_line.bytes);
        if is != should {
            let same = is.iter().zip(should).take_while(|(a, b)| a == b).count();
            let from = same.saturating_sub(40);
            let near = |bytes: &[u8]| {
                let end = bytes.len().min(same + 200);
                String::from_utf8_lossy(&bytes[from..end]).into_owned()
            };
            let (is, should) = (near(is), near(should));
            return Err(TestCaseError::fail(format!(
                "{what}: from byte {from} on\n   is {is:?}\nshould {should:?}"
            )));
        }
        prop_assert_eq!(self.line.now.get(), self.plain_line.now.get(), "{}", what);
        self.line.bytes.clear();
        self.plain_line.bytes.clear();
        Ok(())
    }

    fn frame(&mut self, drawn: &Drawn, room: Room) -> Result<(), TestCaseError> {
        for one in &drawn.changes {
            change(&mut self.shown, one, &self.pictures);
        }
        self.set(0, room);
        let images = if drawn.images {
            Images::Kitty
        } else {
            Images::None
        };
        let caps = caps(images, Some(CELLS[drawn.cell]));
        let given = drawn.gives.then_some(&self.shown);
        let paint = |frame: &mut Frame<'_>| {
            if drawn.clear {
                frame.clear()?;
            }
            if let Some(line) = &drawn.text {
                text(frame, line)?;
            }
            given.map_or(Ok(()), |shown| frame.pictures(shown))
        };
        let engine = &mut self.engine;
        let is = self
            .line
            .write(|out, now| frame::draw_with_pictures(out, &caps, engine, now.get(), paint));

        // The text is what the same frame writes with no picture anywhere.
        let written = |paint: &dyn Fn(&mut Frame<'_>) -> io::Result<()>| {
            let mut bytes = Vec::new();
            frame::draw(&mut bytes, &caps, paint).unwrap();
            String::from_utf8(bytes).unwrap()
        };
        let end = written(&|_| Ok(()));
        let line = drawn.text.as_deref().unwrap_or_default();
        let all = written(&|frame| {
            if drawn.clear {
                frame.clear()?;
            }
            drawn.text.iter().try_for_each(|line| text(frame, line))
        });
        let run = match line {
            "" => String::new(),
            _ => written(&|frame| text(frame, line))
                .strip_suffix(&end)
                .unwrap()
                .to_owned(),
        };
        let painted = Painted {
            shown: given.cloned().unwrap_or_default(),
            cleared: drawn.clear,
            run,
        };
        let plain = &mut self.plain;
        let cell = drawn.images.then_some(CELLS[drawn.cell]);
        let texts = (all.strip_suffix(&end).unwrap(), &*end);
        let should = self
            .plain_line
            .write(|out, now| plain.draw(out, texts, painted, cell, now.get()));
        prop_assert_eq!(is.is_ok(), should.is_ok());
        self.is_same("a frame")
    }

    fn send(&mut self, nanos: u64, room: Room) -> Result<(), TestCaseError> {
        self.set(nanos, room);
        let (engine, plain) = (&mut self.engine, &mut self.plain);
        let is = self.line.write(|out, now| engine.send(out, &|| now.get()));
        let should = self
            .plain_line
            .write(|out, now| plain.send(out, &|| now.get()));
        prop_assert_eq!(is.ok(), should.ok());
        self.is_same("a turn")
    }

    fn give_back(&mut self, room: Room) -> Result<(), TestCaseError> {
        self.set(0, room);
        let (engine, plain) = (&mut self.engine, &mut self.plain);
        let is = self.line.write(|out, _| engine.give_back(out));
        let should = self.plain_line.write(|out, _| plain.give_back(out));
        prop_assert_eq!(is.is_ok(), should.is_ok());
        self.is_same("giving back")
    }

    fn step(&mut self, step: &Step) -> Result<(), TestCaseError> {
        match step {
            Step::Frame(drawn, room) => self.frame(drawn, *room),
            Step::Send(nanos, room) => self.send(*nanos, *room),
            Step::SendOn(turns) => (0..*turns).try_for_each(|_| self.send(0, None)),
            Step::Pass(millis) => {
                for line in [&self.line, &self.plain_line] {
                    line.now
                        .set(line.now.get() + Duration::from_millis(*millis));
                }
                Ok(())
            }
            Step::GiveBack(room) => self.give_back(*room),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn the_bytes_are_those_of_the_plain_engine(
        steps in prop::collection::vec(a_step(), 1..50),
    ) {
        let mut pair = Pair::new();
        for step in &steps {
            pair.step(step)?;
        }
        pair.give_back(None)?;
    }
}

/// Every `n`th picture, each in a row of its own.
fn column(pictures: &[Known], n: usize) -> Vec<Placement> {
    let some = pictures.iter().step_by(n).enumerate();
    some.map(|(y, known)| part(&known.picture, (0, y as u16), (0, 0), (2, 1)))
        .collect()
}

/// The property is worth something only if its steps come where the engine has
/// a choice, so this one goes there: the same picture is sent whole, dropped
/// by the limit, half sent and cut off, and sent again.
#[test]
fn what_the_terminal_has_whole_follows_what_is_held() {
    let mut pair = Pair::new();
    let show = |pair: &mut Pair, shown: Vec<Placement>, clear| {
        pair.shown = shown;
        let drawn = Drawn {
            changes: Vec::new(),
            clear,
            text: None,
            cell: 0,
            images: true,
            gives: true,
        };
        pair.frame(&drawn, None).unwrap();
    };
    let send_all = |pair: &mut Pair| {
        for _ in 0..12 {
            pair.step(&Step::Pass(100)).unwrap();
            pair.send(0, None).unwrap();
        }
    };
    let all = column(&pair.pictures, 1);
    show(&mut pair, all.clone(), false);
    send_all(&mut pair);
    assert_eq!(pair.plain.held(), PICTURES, "what is shown stays");
    // The large ones are too much together, so the first go until it fits.
    show(&mut pair, all[1..2].to_vec(), false);
    send_all(&mut pair);
    assert!(pair.plain.held() < PICTURES, "the limit");
    show(&mut pair, all.clone(), false);
    send_all(&mut pair);
    assert_eq!(pair.plain.held(), PICTURES, "sent again");
    // The one of two turns is cut off in the middle, twice.
    show(&mut pair, all.clone(), true);
    for _ in 0..2 {
        while !pair.plain.is_in_a_transfer() {
            pair.step(&Step::Pass(100)).unwrap();
            pair.send(5000, None).unwrap();
        }
        let mut moved = all.clone();
        moved[0].x = 9;
        show(&mut pair, moved, false);
        assert!(!pair.plain.is_in_a_transfer(), "cut off");
        show(&mut pair, all.clone(), false);
    }
    send_all(&mut pair);
    let moved = column(&pair.pictures, 3);
    show(&mut pair, moved, false);
    show(&mut pair, all, false);
    send_all(&mut pair);
}
