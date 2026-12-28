//! What is written for pictures, as plainly as it can be told: an engine that
//! has lists and looks through them, however often. It is the engine as it was
//! before anything in it was looked up (markdown 6, screen-full-of-pictures),
//! kept to say which bytes belong on the terminal, in which order and under
//! which numbers.
//!
//! Only the bytes are the measure. How the engine finds what it needs is its
//! own, and nothing here is to be made quick.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use pathlamp_term::pictures::{Engine, Next, Picture, Placement};
use pathlamp_term::{CellSize, Images, clipboard, frame};

use crate::bench::caps;

const TURN_BYTES: usize = 64 * 1024;
const TURN_TIME: Duration = Duration::from_millis(8);
const CHUNK: usize = 3072;
const REPAINT: Duration = Duration::from_millis(100);
const PAUSE: Duration = Duration::from_millis(100);
/// The most the terminal is to keep: of PNGs, and of pixels at four bytes.
const STORE: (u64, u64) = (64 << 20, 160 << 20);

const END_TRANSFER: &str = "\x1b_Gq=2,m=0\x1b\\";

/// A picture and the id it has in the terminal, which it tells nobody.
#[derive(Clone)]
pub struct Known {
    pub picture: Picture,
    id: u32,
}

impl Known {
    /// The id is read from what an engine of its own writes for `picture`,
    /// which is whole cells of `cell`.
    pub fn new(picture: Picture, cell: CellSize) -> Known {
        let part = pathlamp_term::pictures::Part {
            x: 0,
            y: 0,
            cols: 1,
            rows: 1,
        };
        let shown = Placement {
            picture: picture.clone(),
            x: 0,
            y: 0,
            part,
        };
        let (mut engine, mut out) = (Engine::new(), Vec::new());
        let (caps, now) = (caps(Images::Kitty, Some(cell)), Instant::now());
        frame::draw_with_pictures(&mut out, &caps, &mut engine, now, |frame| {
            frame.pictures(&[shown])
        })
        .unwrap();
        engine.send(&mut out, &|| now).unwrap();
        let out = String::from_utf8(out).unwrap();
        let (_, id) = out.split_once(",i=").expect("sent");
        let id = id.split(',').next().unwrap().parse().unwrap();
        Known { picture, id }
    }
}

struct Held {
    id: u32,
    size: (u64, u64),
    whole: bool,
    cell: CellSize,
    frame: u64,
}

type Numbered = (u32, Placement);

enum Act {
    Repaint,
    Chunk(Picture, usize, Vec<Numbered>),
    Forget(u32),
}

/// What a frame has painted.
pub struct Painted {
    pub shown: Vec<Placement>,
    pub cleared: bool,
    /// The bytes of its last run of text.
    pub run: String,
}

#[derive(Default)]
struct State {
    wanted: Vec<Placement>,
    cell: Option<CellSize>,
    frames: u64,
    held: Vec<Held>,
    leaving: Vec<u32>,
    placed: Vec<Numbered>,
    placements: u32,
    transfer: Option<(Picture, usize)>,
    pause: Option<Instant>,
    run: String,
    repaint: Option<Instant>,
    used: bool,
    cut: bool,
}

pub struct Plain {
    known: Vec<Known>,
    state: State,
}

impl Plain {
    /// For a terminal without pictures, that will be sent some of `known`.
    pub fn new(known: &[Known]) -> Plain {
        Plain {
            known: known.to_vec(),
            state: State::default(),
        }
    }

    /// How many pictures the terminal may have.
    pub fn held(&self) -> usize {
        self.state.held.len()
    }

    pub fn is_in_a_transfer(&self) -> bool {
        self.state.transfer.is_some()
    }

    fn id(&self, picture: &Picture) -> u32 {
        let known = self.known.iter().find(|known| known.picture == *picture);
        known.expect("one of the known").id
    }

    fn size(picture: &Picture) -> (u64, u64) {
        let pixels = u64::from(picture.width()) * u64::from(picture.height()) * 4;
        (picture.png().len() as u64, pixels)
    }

    /// A frame of a terminal whose cells are `cell`, which writes `text` and
    /// then has `painted`, and ends with `end`.
    pub fn draw(
        &mut self,
        out: &mut dyn Write,
        (text, end): (&str, &str),
        painted: Painted,
        cell: Option<CellSize>,
        now: Instant,
    ) -> io::Result<()> {
        let drawn = self
            .recover(out)
            .and_then(|()| out.write_all(text.as_bytes()))
            .and_then(|()| {
                let commands = self.frame(painted, cell, now);
                out.write_all(commands.as_bytes())
            })
            .and_then(|()| out.write_all(end.as_bytes()));
        self.wrote(drawn.is_ok());
        drawn
    }

    pub fn send(&mut self, out: &mut dyn Write, clock: &dyn Fn() -> Instant) -> io::Result<Next> {
        let sent = self.recover(out).and_then(|()| self.turn(out, clock));
        self.wrote(sent.is_ok());
        sent
    }

    pub fn give_back(&mut self, out: &mut dyn Write) -> io::Result<()> {
        let written = out.write_all(self.delete_all().as_bytes());
        match written {
            Ok(()) => self.state = State::default(),
            Err(_) => self.wrote(false),
        }
        written
    }

    fn wrote(&mut self, all: bool) {
        if all {
            self.state.leaving.clear();
        } else {
            self.state.cut |= self.state.used;
        }
    }

    fn recover(&mut self, out: &mut dyn Write) -> io::Result<()> {
        if self.state.cut {
            out.write_all(self.delete_all().as_bytes())?;
            let had = std::mem::take(&mut self.state);
            self.state = State {
                wanted: had.wanted,
                cell: had.cell,
                frames: had.frames,
                placements: had.placements,
                ..State::default()
            };
        }
        Ok(())
    }

    fn delete_all(&self) -> String {
        let mut bytes = String::new();
        if self.state.cut {
            bytes += "\x1b\\";
        }
        if self.state.cut || self.state.transfer.is_some() {
            bytes += END_TRANSFER;
        }
        let held = self.state.held.iter().map(|held| held.id);
        let there = held.chain(self.state.leaving.iter().copied());
        bytes.extend(there.map(forget));
        bytes
    }

    fn turn(&mut self, out: &mut dyn Write, clock: &dyn Fn() -> Instant) -> io::Result<Next> {
        let start = clock();
        let (mut now, mut written) = (start, 0);
        loop {
            let Some(act) = self.next_act(now) else {
                let run = self.state.repaint.filter(|_| !self.state.run.is_empty());
                let transfer = self.state.pause.filter(|_| self.next_picture().is_some());
                let due = run.into_iter().chain(transfer).min();
                return Ok(due.map_or(Next::Idle, Next::At));
            };
            let bytes = self.bytes(&act);
            let is_over = written + bytes.len() > TURN_BYTES || now - start >= TURN_TIME;
            if written > 0 && is_over {
                return Ok(Next::Now);
            }
            let shows = matches!(&act, Act::Chunk(_, _, placements) if !placements.is_empty());
            self.apply(act);
            out.write_all(bytes.as_bytes())?;
            written += bytes.len();
            now = clock();
            if shows {
                self.state.repaint = Some(now + REPAINT);
            }
        }
    }

    fn next_act(&self, now: Instant) -> Option<Act> {
        let state = &self.state;
        if state.repaint.is_some_and(|due| due <= now) && !state.run.is_empty() {
            return Some(Act::Repaint);
        }
        if let Some((picture, sent)) = &state.transfer {
            return Some(self.chunk_from(picture, *sent));
        }
        let is_paused = state.pause.is_some_and(|until| now < until);
        let next = self.next_picture().filter(|_| !is_paused);
        let (mut png, mut pixels) = next.map_or((0, 0), Plain::size);
        for held in &state.held {
            if next.is_none_or(|next| self.id(next) != held.id) {
                png += held.size.0;
                pixels += held.size.1;
            }
        }
        if png > STORE.0 || pixels > STORE.1 {
            let hidden = state.held.iter().filter(|held| !self.is_wanted(held.id));
            // The first of those that were shown last in the same frame.
            if let Some(oldest) = hidden.min_by_key(|held| held.frame) {
                return Some(Act::Forget(oldest.id));
            }
        }
        next.map(|picture| self.chunk_from(picture, 0))
    }

    /// The first that is wanted and is not there.
    fn next_picture(&self) -> Option<&Picture> {
        let mut wanted = self.state.wanted.iter().map(|wanted| &wanted.picture);
        wanted.find(|picture| !self.has(picture))
    }

    fn has(&self, picture: &Picture) -> bool {
        let id = self.id(picture);
        let mut held = self.state.held.iter();
        held.any(|held| held.id == id && held.whole)
    }

    fn is_wanted(&self, id: u32) -> bool {
        let mut wanted = self.state.wanted.iter();
        wanted.any(|wanted| self.id(&wanted.picture) == id)
    }

    fn chunk_from(&self, picture: &Picture, from: usize) -> Act {
        let is_last = from + CHUNK >= picture.png().len();
        let placements = if is_last {
            self.numbered(|placement| placement.picture == *picture)
        } else {
            Vec::new()
        };
        Act::Chunk(picture.clone(), from, placements)
    }

    /// The wanted that are not on the screen and are `possible`, numbered.
    fn numbered(&self, possible: impl Fn(&Placement) -> bool) -> Vec<Numbered> {
        let mut new = Vec::new();
        for wanted in &self.state.wanted {
            let is_placed = self.state.placed.iter().any(|(_, placed)| placed == wanted);
            if possible(wanted) && !is_placed {
                new.push((self.state.placements + 1 + new.len() as u32, wanted.clone()));
            }
        }
        new
    }

    fn bytes(&self, act: &Act) -> String {
        match act {
            Act::Repaint => format!("{}\x1b[0m", self.state.run),
            Act::Chunk(picture, from, placements) => {
                self.chunk(picture, *from) + &self.place(placements)
            }
            Act::Forget(id) => forget(*id),
        }
    }

    fn chunk(&self, picture: &Picture, from: usize) -> String {
        let rest = &picture.png()[from..];
        let data = &rest[..rest.len().min(CHUNK)];
        let begin = match from {
            0 => format!(",a=t,f=100,i={}", self.id(picture)),
            _ => String::new(),
        };
        let more = u8::from(data.len() < rest.len());
        let data = clipboard::encode(data);
        format!("\x1b_Gq=2{begin},m={more};{data}\x1b\\")
    }

    fn place(&self, placements: &[Numbered]) -> String {
        let Some(CellSize { width, height }) = self.state.cell else {
            return String::new();
        };
        let mut bytes = String::new();
        for (
            number,
            Placement {
                picture,
                x,
                y,
                part,
            },
        ) in placements
        {
            let pixels = |cells: u16, cell: u16| u32::from(cells) * u32::from(cell);
            bytes += &format!(
                "\x1b[{};{}H\x1b_Gq=2,a=p,i={},p={number},x={},y={},w={},h={},c={},r={},C=1\x1b\\",
                y + 1,
                x + 1,
                self.id(picture),
                pixels(part.x, width),
                pixels(part.y, height),
                pixels(part.cols, width),
                pixels(part.rows, height),
                part.cols,
                part.rows,
            );
        }
        bytes
    }

    fn apply(&mut self, act: Act) {
        match act {
            Act::Repaint => self.state.repaint = None,
            Act::Chunk(picture, from, placements) => {
                self.sent_chunk(picture, from);
                self.placed(placements);
            }
            Act::Forget(id) => {
                self.state.held.retain(|held| held.id != id);
                self.state.leaving.push(id);
            }
        }
    }

    fn placed(&mut self, placements: Vec<Numbered>) {
        if let Some((last, _)) = placements.last() {
            self.state.placements = *last;
        }
        self.state.placed.extend(placements);
    }

    fn sent_chunk(&mut self, picture: Picture, from: usize) {
        let id = self.id(&picture);
        let state = &mut self.state;
        let whole = from + CHUNK >= picture.png().len();
        state.used = true;
        if from == 0 {
            state.held.retain(|held| held.id != id);
            state.held.extend(state.cell.map(|cell| Held {
                id,
                size: Plain::size(&picture),
                whole: false,
                cell,
                frame: state.frames,
            }));
        }
        for held in state.held.iter_mut().filter(|held| held.id == id) {
            held.whole |= whole;
        }
        state.transfer = (!whole).then_some((picture, from + CHUNK));
    }

    /// The commands of a frame.
    fn frame(&mut self, painted: Painted, cell: Option<CellSize>, now: Instant) -> String {
        self.state.wanted.clear();
        for placement in painted.shown {
            let is_seen = cell.is_some_and(|cell| can_be_shown(&placement, cell));
            if is_seen && !self.state.wanted.contains(&placement) {
                self.state.wanted.push(placement);
            }
        }
        let is_same_cell = std::mem::replace(&mut self.state.cell, cell) == cell;
        self.state.frames += 1;
        if painted.cleared || !painted.run.is_empty() {
            self.state.run = painted.run;
        }
        if painted.cleared {
            for held in &mut self.state.held {
                held.whole = false;
            }
            self.state.placed.clear();
            self.state.repaint = None;
        }

        let mut commands = String::new();
        for (number, placement) in std::mem::take(&mut self.state.placed) {
            if is_same_cell && self.state.wanted.contains(&placement) {
                self.state.placed.push((number, placement));
            } else {
                let id = self.id(&placement.picture);
                commands += &format!("\x1b_Gq=2,a=d,d=i,i={id},p={number}\x1b\\");
            }
        }
        if let Some(cell) = cell {
            commands += &self.forget_other_cells(cell);
        }
        let new = self.numbered(|placement| self.has(&placement.picture));
        if !new.is_empty() {
            self.state.repaint = Some(now + REPAINT);
        }
        commands += &self.place(&new);
        self.placed(new);

        let cuts = painted.cleared || !commands.is_empty();
        let sending = self.state.transfer.as_ref().map(|(p, _)| self.id(p));
        if sending.is_some_and(|id| cuts || !self.is_wanted(id)) {
            commands.insert_str(0, END_TRANSFER);
            self.state.transfer = None;
            self.state.pause = Some(now + PAUSE);
        } else if cuts && self.state.pause.is_some_and(|until| now < until) {
            self.state.pause = Some(now + PAUSE);
        }
        commands
    }

    fn forget_other_cells(&mut self, cell: CellSize) -> String {
        let mut commands = String::new();
        for mut held in std::mem::take(&mut self.state.held) {
            if self.is_wanted(held.id) {
                held.cell = cell;
                held.frame = self.state.frames;
            }
            if held.cell == cell {
                self.state.held.push(held);
            } else {
                self.state.leaving.push(held.id);
                commands += &forget(held.id);
            }
        }
        commands
    }
}

fn forget(id: u32) -> String {
    format!("\x1b_Gq=2,a=d,d=I,i={id}\x1b\\")
}

fn can_be_shown(placement: &Placement, cell: CellSize) -> bool {
    let (picture, part) = (&placement.picture, placement.part);
    let fits = |pixels: u32, cell: u16, from: u16, length: u16| {
        let cell = u32::from(cell);
        let end = u32::from(from) + u32::from(length);
        pixels.is_multiple_of(cell) && length > 0 && end * cell <= pixels
    };
    fits(picture.width(), cell.width, part.x, part.cols)
        && fits(picture.height(), cell.height, part.y, part.rows)
}
