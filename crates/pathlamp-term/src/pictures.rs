//! Pictures on the screen, with the kitty graphics protocol: the one
//! place that sends, places and deletes them.
//!
//! A client makes a [`Picture`], and gives every frame the whole list of
//! [`Placement`]s it shows ([`crate::frame::Frame::pictures`]). What
//! differs from the frame before is written with the frame; the pictures
//! themselves are sent between the frames, a piece at a time, by
//! [`send`], which the client's loop calls every turn.
//!
//! [`Engine`] is pure: it knows what the terminal has, and time and bytes
//! go in and out. The process has one, behind the terminal lock of
//! [`crate::lifecycle`].

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::frame::UntilTheEnd;
use crate::output::Patient;
use crate::{CellSize, clipboard, lifecycle};

/// The most bytes a turn of [`Engine::send`] writes, and the time after
/// which it begins nothing more.
const TURN_BYTES: usize = 64 * 1024;
const TURN_TIME: Duration = Duration::from_millis(8);

/// The bytes of a PNG in one chunk: 4096 of base64, the most the
/// protocol allows.
const CHUNK: usize = 4096 / 4 * 3;

/// How long after a picture is placed a cell is written again: kitty may
/// not show the picture before a later cell is written.
const REPAINT: Duration = Duration::from_millis(100);

/// How long no frame may have cut off a picture half sent, or have had
/// to, before the next one is begun: while something moves in every frame
/// it would be begun and thrown away again and again.
const PAUSE: Duration = Duration::from_millis(100);

/// The most the terminal is to keep of pictures, unless more is shown at
/// once. kitty drops pictures by itself above some 320 MB of pixels, and
/// does not say so.
const STORE: Size = Size {
    png: 64 * 1024 * 1024,
    pixels: 160 * 1024 * 1024,
};

/// The id of the first picture. All ids have ten digits: one cut off is
/// not another's, and a program before this one that numbers its
/// pictures from 1 keeps them.
const FIRST_ID: u32 = 1_886_000_000;

static NEXT_ID: AtomicU32 = AtomicU32::new(FIRST_ID);

/// A PNG and its size in pixels, padded to whole cells by who made it.
/// Each one made has an id of its own in the terminal; a clone is the
/// same picture.
#[derive(Clone)]
pub struct Picture(Arc<Bitmap>);

struct Bitmap {
    id: u32,
    png: Vec<u8>,
    width: u32,
    height: u32,
}

impl Picture {
    /// The picture `png` is, `width` by `height` pixels.
    pub fn new(png: Vec<u8>, width: u32, height: u32) -> Picture {
        Picture(Arc::new(Bitmap {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            png,
            width,
            height,
        }))
    }

    fn id(&self) -> u32 {
        self.0.id
    }

    fn size(&self) -> Size {
        Size {
            png: self.png().len() as u64,
            pixels: (u64::from(self.width()) * u64::from(self.height())).saturating_mul(4),
        }
    }

    /// The PNG, as it was given.
    pub fn png(&self) -> &[u8] {
        &self.0.png
    }

    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.0.width
    }

    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.0.height
    }
}

/// The same picture, not one that looks the same.
impl PartialEq for Picture {
    fn eq(&self, other: &Picture) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Picture {}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Picture({}x{}, {} bytes)",
            self.width(),
            self.height(),
            self.png().len()
        )
    }
}

/// A part of a picture, in cells from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
}

/// A part of a picture at a place on the screen. A picture may have
/// several: a popup is cut out of it by placing the parts round it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub picture: Picture,
    /// The column and row, both zero-based, of the part's top left cell.
    pub x: u16,
    pub y: u16,
    pub part: Part,
}

/// When [`send`] wants to be called next. A loop must not sleep past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// More waits to be sent.
    Now,
    /// Nothing waits to be sent, but there is something to write then.
    At(Instant),
    /// Nothing, until another frame is drawn.
    Idle,
}

/// What a frame has put on the screen, as far as the pictures go.
#[derive(Debug, Default)]
pub(crate) struct Painted {
    /// The list of the frame.
    pub(crate) shown: Vec<Placement>,
    /// Whether the screen was erased, and the pictures with it.
    pub(crate) cleared: bool,
    /// The bytes of the last run of text, from the move of the cursor;
    /// empty when there was none.
    pub(crate) run: Vec<u8>,
}

/// The bytes of pictures, as they are sent and as the terminal keeps
/// them: four for a pixel.
#[derive(Debug, Clone, Copy, Default)]
struct Size {
    png: u64,
    pixels: u64,
}

impl Size {
    fn plus(self, other: Size) -> Size {
        Size {
            png: self.png.saturating_add(other.png),
            pixels: self.pixels.saturating_add(other.pixels),
        }
    }

    /// Whether either is more than in `limit`.
    fn exceeds(self, limit: Size) -> bool {
        self.png > limit.png || self.pixels > limit.pixels
    }
}

/// A picture the terminal has, or may have some or all of.
#[derive(Debug)]
struct Held {
    id: u32,
    size: Size,
    /// All of it is there, for certain: it can be placed.
    whole: bool,
    /// The size of a cell when it was last shown.
    cell: CellSize,
    /// The number of the last frame that showed it.
    frame: u64,
}

/// A picture of which more chunks are to be sent.
#[derive(Debug)]
struct Transfer {
    picture: Picture,
    sent: usize,
}

/// A placement and its number in the terminal.
type Numbered = (u32, Placement);

/// One thing [`Engine::send`] writes.
enum Act {
    /// The last run of text once more.
    Repaint,
    /// The chunk of a picture from this byte on, and with the last one its
    /// placements: a picture is shown as soon as it is there.
    Chunk(Picture, usize, Vec<Numbered>),
    /// A picture with its data is deleted.
    Forget(u32),
}

/// What the terminal has of the pictures, and what it is still to get.
#[derive(Debug, Default)]
pub struct Engine {
    /// The placements of the last frame that can be shown.
    wanted: Vec<Placement>,
    /// The size of a cell in that frame.
    cell: Option<CellSize>,
    /// How many frames there were.
    frames: u64,
    held: Vec<Held>,
    /// The pictures whose deletion is not known to be written.
    leaving: Vec<u32>,
    /// What is on the screen, each with its number.
    placed: Vec<Numbered>,
    /// The last number given to a placement.
    placements: u32,
    transfer: Option<Transfer>,
    /// No transfer begins before this, after one was cut off.
    pause: Option<Instant>,
    /// The last run of text on the screen, and when it is to be written
    /// again.
    run: Vec<u8>,
    repaint: Option<Instant>,
    /// Whether anything of a picture was written since the terminal had
    /// none.
    used: bool,
    /// Writing failed: the last sequence may have been cut off anywhere,
    /// perhaps in a command.
    cut: bool,
}

impl Engine {
    /// An engine for a terminal that has no pictures.
    pub const fn new() -> Engine {
        Engine {
            wanted: Vec::new(),
            cell: None,
            frames: 0,
            held: Vec::new(),
            leaving: Vec::new(),
            placed: Vec::new(),
            placements: 0,
            transfer: None,
            pause: None,
            run: Vec::new(),
            repaint: None,
            used: false,
            cut: false,
        }
    }

    /// One turn: writes on `out` what waits, until 64 kB are written or
    /// 8 ms have passed by `clock`, which is read after every chunk, and
    /// flushes it.
    pub fn send(&mut self, out: &mut dyn Write, clock: &dyn Fn() -> Instant) -> io::Result<Next> {
        self.send_until(out, clock, &|| false)
    }

    /// [`Engine::send`], and no more once `is_enough` after a chunk.
    fn send_until(
        &mut self,
        out: &mut dyn Write,
        clock: &dyn Fn() -> Instant,
        is_enough: &dyn Fn() -> bool,
    ) -> io::Result<Next> {
        let sent = self
            .recover(out)
            .and_then(|()| self.send_a_turn(out, clock, is_enough));
        self.wrote(sent.is_ok());
        sent
    }

    /// Whether what the engine gave last was written, to the end. If not,
    /// it may have been cut off in the middle of a sequence.
    pub(crate) fn wrote(&mut self, all: bool) {
        if all {
            self.leaving.clear();
        } else {
            // In a terminal that never got a command there is none to end.
            self.cut |= self.used;
        }
    }

    /// After a write that failed: ends what was cut off, which would
    /// swallow what is written next, and begins anew with no picture in
    /// the terminal.
    pub(crate) fn recover(&mut self, out: &mut dyn Write) -> io::Result<()> {
        if self.cut {
            out.write_all(&self.delete_all())?;
            out.flush()?;
            // The run may have been written over by a frame that failed.
            *self = Engine {
                wanted: std::mem::take(&mut self.wanted),
                cell: self.cell,
                frames: self.frames,
                placements: self.placements,
                ..Engine::new()
            };
        }
        Ok(())
    }

    fn send_a_turn(
        &mut self,
        out: &mut dyn Write,
        clock: &dyn Fn() -> Instant,
        is_enough: &dyn Fn() -> bool,
    ) -> io::Result<Next> {
        let start = clock();
        let (mut now, mut written) = (start, 0);
        let next = loop {
            let Some(act) = self.next_act(now) else {
                let repaint = self.repaint.filter(|_| !self.run.is_empty());
                let transfer = self.pause.filter(|_| self.next_picture().is_some());
                let due = repaint.into_iter().chain(transfer).min();
                break due.map_or(Next::Idle, Next::At);
            };
            let bytes = self.bytes(&act);
            // The first is written however long it is, or it never would be.
            let is_over =
                || written + bytes.len() > TURN_BYTES || now - start >= TURN_TIME || is_enough();
            if written > 0 && is_over() {
                break Next::Now;
            }
            let shows_a_picture =
                matches!(&act, Act::Chunk(_, _, placements) if !placements.is_empty());
            // Before it is written: if that fails, some of it may be there.
            self.apply(act);
            out.write_all(&bytes)?;
            written += bytes.len();
            now = clock();
            if shows_a_picture {
                self.repaint = Some(now + REPAINT);
            }
        };
        out.flush()?;
        Ok(next)
    }

    fn next_act(&self, now: Instant) -> Option<Act> {
        if self.repaint.is_some_and(|due| due <= now) && !self.run.is_empty() {
            return Some(Act::Repaint);
        }
        // No other command may come before the end of a transfer.
        if let Some(Transfer { picture, sent }) = &self.transfer {
            return Some(self.chunk_from(picture, *sent));
        }
        let is_paused = self.pause.is_some_and(|until| now < until);
        let next = self.next_picture().filter(|_| !is_paused);
        if self.stored_with(next).exceeds(STORE)
            && let Some(oldest) = self.longest_not_shown()
        {
            return Some(Act::Forget(oldest));
        }
        next.map(|picture| self.chunk_from(picture, 0))
    }

    /// The first picture that is wanted and that the terminal does not have.
    fn next_picture(&self) -> Option<&Picture> {
        let mut wanted = self.wanted.iter().map(|placement| &placement.picture);
        wanted.find(|picture| !self.has(picture))
    }

    fn chunk_from(&self, picture: &Picture, from: usize) -> Act {
        let placements = if from + CHUNK >= picture.png().len() {
            self.numbered(|placement| placement.picture == *picture)
        } else {
            Vec::new()
        };
        Act::Chunk(picture.clone(), from, placements)
    }

    /// The wanted placements that are not on the screen and are
    /// `possible` now, numbered.
    fn numbered(&self, possible: impl Fn(&Placement) -> bool) -> Vec<Numbered> {
        let is_placed = |wanted: &Placement| self.placed.iter().any(|(_, placed)| placed == wanted);
        let new = self
            .wanted
            .iter()
            .filter(|wanted| possible(wanted) && !is_placed(wanted));
        (self.placements + 1..).zip(new.cloned()).collect()
    }

    fn bytes(&self, act: &Act) -> Vec<u8> {
        match act {
            Act::Repaint => [&self.run, &b"\x1b[0m"[..]].concat(),
            Act::Chunk(picture, from, placements) => {
                [chunk(picture, *from), self.place(placements)].concat()
            }
            Act::Forget(id) => forget(*id),
        }
    }

    fn apply(&mut self, act: Act) {
        match act {
            Act::Repaint => self.repaint = None,
            Act::Chunk(picture, from, placements) => {
                self.sent_chunk(picture, from);
                self.placed(placements);
            }
            Act::Forget(id) => {
                self.held.retain(|held| held.id != id);
                self.leaving.push(id);
            }
        }
    }

    /// The commands that show `placements`.
    fn place(&self, placements: &[Numbered]) -> Vec<u8> {
        let Some(cell) = self.cell else {
            // Then nothing is wanted either.
            return Vec::new();
        };
        placements
            .iter()
            .flat_map(|(number, placement)| place(placement, *number, cell))
            .collect()
    }

    fn placed(&mut self, placements: Vec<Numbered>) {
        if let Some((last, _)) = placements.last() {
            self.placements = *last;
        }
        self.placed.extend(placements);
    }

    fn sent_chunk(&mut self, picture: Picture, from: usize) {
        let sent = from + CHUNK;
        let whole = sent >= picture.png().len();
        self.used = true;
        if from == 0 {
            self.held.retain(|held| held.id != picture.id());
            self.held.extend(self.cell.map(|cell| Held {
                id: picture.id(),
                size: picture.size(),
                whole: false,
                cell,
                frame: self.frames,
            }));
        }
        if whole {
            let mut held = self.held.iter_mut();
            if let Some(held) = held.find(|held| held.id == picture.id()) {
                held.whole = true;
            }
        }
        self.transfer = (!whole).then_some(Transfer { picture, sent });
    }

    /// Whether the terminal has all of `picture`.
    fn has(&self, picture: &Picture) -> bool {
        self.held
            .iter()
            .any(|held| held.id == picture.id() && held.whole)
    }

    fn is_wanted(&self, id: u32) -> bool {
        self.wanted
            .iter()
            .any(|placement| placement.picture.id() == id)
    }

    /// What the terminal keeps, or may keep, once it has `next` too.
    fn stored_with(&self, next: Option<&Picture>) -> Size {
        let others = self
            .held
            .iter()
            .filter(|held| next.is_none_or(|next| next.id() != held.id));
        let next = next.map_or(Size::default(), Picture::size);
        others.map(|held| held.size).fold(next, Size::plus)
    }

    fn longest_not_shown(&self) -> Option<u32> {
        let hidden = self.held.iter().filter(|held| !self.is_wanted(held.id));
        hidden.min_by_key(|held| held.frame).map(|held| held.id)
    }

    /// What a frame that has `painted` still has to write at its end, in
    /// a terminal whose cells are `cell`; `None` for one that shows no
    /// pictures.
    pub(crate) fn frame(
        &mut self,
        painted: Painted,
        cell: Option<CellSize>,
        now: Instant,
    ) -> Vec<u8> {
        let Painted {
            mut shown,
            cleared,
            run,
        } = painted;
        shown.retain(|placement| cell.is_some_and(|cell| can_be_shown(placement, cell)));
        self.wanted.clear();
        for placement in shown {
            if !self.wanted.contains(&placement) {
                self.wanted.push(placement);
            }
        }
        let is_same_cell = std::mem::replace(&mut self.cell, cell) == cell;
        self.frames += 1;
        if cleared || !run.is_empty() {
            self.run = run;
        }
        if cleared {
            // Perhaps their data is still there, but that is not certain.
            self.held.iter_mut().for_each(|held| held.whole = false);
            self.placed.clear();
            self.repaint = None;
        }

        let mut commands = Vec::new();
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.placed)
            .into_iter()
            .partition(|(_, placed)| is_same_cell && self.wanted.contains(placed));
        self.placed = kept;
        for (number, placement) in gone {
            commands.extend(take_away(placement.picture.id(), number));
        }
        if let Some(cell) = cell {
            commands.extend(self.forget_other_cells(cell));
        }
        let new = self.numbered(|placement| self.has(&placement.picture));
        if !new.is_empty() {
            self.repaint = Some(now + REPAINT);
        }
        commands.extend(self.place(&new));
        self.placed(new);

        let cuts = cleared || !commands.is_empty();
        if let Some(Transfer { picture, .. }) = &self.transfer
            && (cuts || !self.is_wanted(picture.id()))
        {
            commands.splice(..0, END_TRANSFER.iter().copied());
            self.transfer = None;
            self.pause = Some(now + PAUSE);
        } else if cuts && self.pause.is_some_and(|until| now < until) {
            self.pause = Some(now + PAUSE);
        }
        commands
    }

    /// Deletes the pictures that were made for cells of another size and
    /// are not shown any more: nobody will show them again.
    fn forget_other_cells(&mut self, cell: CellSize) -> Vec<u8> {
        let mut commands = Vec::new();
        let (frame, wanted) = (self.frames, &self.wanted);
        self.held.retain_mut(|held| {
            if wanted.iter().any(|w| w.picture.id() == held.id) {
                held.cell = cell;
                held.frame = frame;
            }
            let stays = held.cell == cell;
            if !stays {
                self.leaving.push(held.id);
                commands.extend(forget(held.id));
            }
            stays
        });
        commands
    }

    /// The bytes that take every picture away, whatever was cut off
    /// before them; none when no picture was sent. The engine is then as
    /// a new one.
    pub fn restore(&mut self) -> Vec<u8> {
        let bytes = self.delete_all();
        *self = Engine::new();
        bytes
    }

    /// [`Engine::restore`], written on `out`: what could not be written is
    /// not forgotten, and is there for the next time.
    pub fn give_back(&mut self, out: &mut dyn Write) -> io::Result<()> {
        let written = out.write_all(&self.delete_all()).and_then(|()| out.flush());
        match written {
            Ok(()) => *self = Engine::new(),
            Err(_) => self.wrote(false),
        }
        written
    }

    fn delete_all(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        if self.cut {
            bytes.extend(b"\x1b\\");
        }
        if self.cut || self.transfer.is_some() {
            bytes.extend(END_TRANSFER);
        }
        bytes.extend(self.there().flat_map(forget));
        bytes
    }

    /// The pictures the terminal has, or may have.
    fn there(&self) -> impl Iterator<Item = u32> {
        let held = self.held.iter().map(|held| held.id);
        held.chain(self.leaving.iter().copied())
    }

    /// The pictures the terminal has, or may have after the next turn of
    /// sending.
    pub(crate) fn ids(&self) -> Vec<u32> {
        let wanted = self.wanted.iter().map(|wanted| wanted.picture.id());
        self.there().chain(wanted).collect()
    }
}

/// Whether `placement` is a part, and within a picture of whole cells of
/// this size.
fn can_be_shown(placement: &Placement, cell: CellSize) -> bool {
    let (picture, part) = (&placement.picture, placement.part);
    let fits = |pixels: u32, cell: u16, from: u16, length: u16| {
        let cells = pixels / u32::from(cell);
        pixels.is_multiple_of(cell.into())
            && length > 0
            && u32::from(from) + u32::from(length) <= cells
    };
    fits(picture.width(), cell.width, part.x, part.cols)
        && fits(picture.height(), cell.height, part.y, part.rows)
}

// The commands. `q=2` asks for no answer, and comes first: a command that
// is cut off is an error, which is answered unless that was read.

/// Ends a picture half sent, which the terminal then does not have.
const END_TRANSFER: &[u8] = b"\x1b_Gq=2,m=0\x1b\\";

/// Takes the pictures `ids` away for one who does not know whether one of
/// them is half sent, nor which are there.
pub(crate) fn delete_unseen(ids: &[u32]) -> Vec<u8> {
    if ids.is_empty() {
        return Vec::new();
    }
    let deletions = ids.iter().flat_map(|id| forget(*id));
    END_TRANSFER.iter().copied().chain(deletions).collect()
}

/// The chunk of `picture` from the byte `from` on.
fn chunk(picture: &Picture, from: usize) -> Vec<u8> {
    let rest = &picture.png()[from..];
    let data = &rest[..rest.len().min(CHUNK)];
    let more = u8::from(data.len() < rest.len());
    let begin = match from {
        0 => format!(",a=t,f=100,i={}", picture.id()),
        _ => String::new(),
    };
    format!(
        "\x1b_Gq=2{begin},m={more};{}\x1b\\",
        clipboard::encode(data)
    )
    .into_bytes()
}

/// Shows `placement` under `number`. The part in pixels and its size in
/// cells always go together: zellij ignores the one without the other.
/// `C=1`: the cursor stays, and nothing scrolls.
fn place(placement: &Placement, number: u32, cell: CellSize) -> Vec<u8> {
    let Placement {
        picture,
        x: column,
        y: row,
        part,
    } = placement;
    let pixels = |cells: u16, cell: u16| u32::from(cells) * u32::from(cell);
    format!(
        "\x1b[{};{}H\x1b_Gq=2,a=p,i={},p={number},x={},y={},w={},h={},c={},r={},C=1\x1b\\",
        u32::from(*row) + 1,
        u32::from(*column) + 1,
        picture.id(),
        pixels(part.x, cell.width),
        pixels(part.y, cell.height),
        pixels(part.cols, cell.width),
        pixels(part.rows, cell.height),
        part.cols,
        part.rows,
    )
    .into_bytes()
}

/// Takes the placement `number` of the picture `id` off the screen.
fn take_away(id: u32, number: u32) -> Vec<u8> {
    format!("\x1b_Gq=2,a=d,d=i,i={id},p={number}\x1b\\").into_bytes()
}

/// Deletes the picture `id`, wherever it is placed, and its data.
fn forget(id: u32) -> Vec<u8> {
    format!("\x1b_Gq=2,a=d,d=I,i={id}\x1b\\").into_bytes()
}

/// One turn of [`Engine::send`] on standard output, holding the terminal
/// lock. Another thread that wants the lock gets it first, or after the
/// chunk that is being written. Writes nothing while the terminal is not
/// entered.
pub fn send() -> io::Result<Next> {
    send_through(|out| out)
}

/// [`send`], with what `through` makes of standard output written to in
/// its place: for the tests of what happens in the middle of a turn.
#[doc(hidden)]
pub fn send_through<W: Write>(
    through: impl FnOnce(io::StdoutLock<'static>) -> W,
) -> io::Result<Next> {
    let mut state = lifecycle::lock_to_send();
    if !state.entered {
        return Ok(Next::Idle);
    }
    lifecycle::may_have_pictures(state.pictures.ids());
    let mut out = UntilTheEnd(Patient::new(through(io::stdout().lock())));
    let is_wished_for = &lifecycle::is_wished_for;
    state
        .pictures
        .send_until(&mut out, &Instant::now, is_wished_for)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, draw_asking, draw_with_pictures};
    use crate::{Caps, Images, Overrides, detect};
    use pathlamp_theme::Style;

    /// An engine and what it has written, for cells of 10 by 20 pixels.
    struct Session {
        engine: Engine,
        caps: Caps,
        now: Instant,
    }

    impl Session {
        fn new() -> Session {
            let mut caps = detect(&|_| None, &Overrides::default()).caps;
            caps.images = Images::Kitty;
            let mut session = Session {
                engine: Engine::new(),
                caps,
                now: Instant::now(),
            };
            session.set_cell(10, 20);
            session
        }

        fn set_cell(&mut self, width: u16, height: u16) {
            self.caps.cell_size = Some(CellSize { width, height });
        }

        fn frame(&mut self, paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>) -> String {
            let mut out = Vec::new();
            let (caps, engine) = (&self.caps, &mut self.engine);
            draw_with_pictures(&mut out, caps, engine, self.now, paint).unwrap();
            String::from_utf8(out).unwrap()
        }

        fn show(&mut self, shown: &[Placement]) -> String {
            self.frame(|frame| frame.pictures(shown))
        }

        /// Turns until nothing waits.
        fn send(&mut self) -> String {
            let mut out = Vec::new();
            while self.engine.send(&mut out, &|| self.now).unwrap() == Next::Now {}
            String::from_utf8(out).unwrap()
        }
    }

    /// `cols` by `rows` cells of 10 by 20 pixels, of `length` bytes.
    fn picture(cols: u16, rows: u16, length: usize) -> Picture {
        Picture::new(vec![7; length], u32::from(cols) * 10, u32::from(rows) * 20)
    }

    /// The first `cols` by `rows` cells of `picture`, at the top left.
    fn placed(picture: &Picture, cols: u16, rows: u16) -> Placement {
        Placement {
            picture: picture.clone(),
            x: 0,
            y: 0,
            part: Part {
                x: 0,
                y: 0,
                cols,
                rows,
            },
        }
    }

    fn count(bytes: &str, action: &str) -> usize {
        bytes.matches(&format!("q=2,a={action},")).count()
    }

    /// The font has changed, and the client has not made it anew yet.
    #[test]
    fn a_picture_made_for_another_cell_size_is_not_shown() {
        let mut session = Session::new();
        let shown = [placed(&picture(4, 2, 100), 4, 2)];
        session.show(&shown);
        assert_eq!(count(&session.send(), "p"), 1);
        session.set_cell(14, 28);
        let frame = session.show(&shown);
        assert!(count(&frame, "d") > 0, "{frame:?}");
        assert_eq!(count(&frame, "p"), 0, "{frame:?}");
        assert_eq!(count(&session.send(), "t"), 0);
    }

    #[test]
    fn a_placement_given_twice_is_placed_once() {
        let mut session = Session::new();
        let once = placed(&picture(4, 2, 100), 4, 2);
        session.show(&[once.clone(), once.clone()]);
        assert_eq!(count(&session.send(), "p"), 1);
    }

    /// Four cells by two are two by two when a cell is twice as wide, and
    /// a part of them is another part.
    #[test]
    fn a_picture_that_is_whole_cells_of_a_new_size_too_is_placed_anew() {
        let mut session = Session::new();
        let shown = [placed(&picture(4, 2, 100), 2, 2)];
        session.show(&shown);
        session.send();
        session.set_cell(20, 20);
        let frame = session.show(&shown);
        assert_eq!(count(&frame, "d"), 1, "{frame:?}");
        assert!(frame.contains("w=40,h=40,c=2,r=2"), "{frame:?}");
        assert_eq!(count(&session.send(), "t"), 0, "sent again");
    }

    #[test]
    fn what_is_too_much_goes_once_it_is_not_shown_any_more() {
        let mut session = Session::new();
        let photos = [0, 1].map(|n| picture(4, 2, STORE.png as usize / 2 + 1 + n));
        let shown = photos.each_ref().map(|photo| placed(photo, 4, 2));
        session.show(&shown);
        assert_eq!(count(&session.send(), "d"), 0);
        session.show(&shown[1..]);
        let turn = session.send();
        let deleted = format!("a=d,d=I,i={}\x1b", photos[0].id());
        assert_eq!((count(&turn, "d"), count(&turn, "t")), (1, 0));
        assert!(turn.contains(&deleted), "{turn:?}");
    }

    #[test]
    fn a_run_without_text_is_not_the_one_written_again() {
        let mut session = Session::new();
        let shown = [placed(&picture(4, 2, 100), 4, 2)];
        session.frame(|frame| {
            frame.put(0, 3, "a title", &Style::default())?;
            frame.put(0, 4, "", &Style::default())?;
            frame.pictures(&shown)
        });
        session.send();
        session.now += REPAINT;
        let turn = session.send();
        assert!(turn.contains("a title"), "{turn:?}");
    }

    /// Takes so many bytes and no more.
    struct Broken(usize);

    impl Write for Broken {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let taken = self.0.min(bytes.len());
            self.0 -= taken;
            match taken {
                0 => Err(io::ErrorKind::WouldBlock.into()),
                _ => Ok(taken),
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The text would belong to the chunk that was cut off.
    #[test]
    fn after_a_write_that_failed_the_next_frame_ends_what_was_cut_off_first() {
        let mut session = Session::new();
        let photo = picture(4, 2, 100_000);
        let shown = [placed(&photo, 4, 2)];
        session.show(&shown);
        let now = session.now;
        let failed = session.engine.send(&mut Broken(5000), &|| now);
        assert!(failed.is_err());
        let frame = session.frame(|frame| {
            frame.put(0, 3, "a title", &Style::default())?;
            frame.pictures(&shown)
        });
        let ended = format!(
            "\x1b\\\x1b_Gq=2,m=0\x1b\\\x1b_Gq=2,a=d,d=I,i={}\x1b\\",
            photo.id()
        );
        assert!(frame.starts_with(&ended), "{frame:?}");
        assert!(frame.contains("a title"), "{frame:?}");
        let turns = session.send();
        assert_eq!((count(&turns, "t"), count(&turns, "p")), (1, 1));
        assert!(!session.show(&shown).contains("\x1b_G"), "once is enough");
    }

    #[test]
    fn after_a_write_that_failed_the_next_turn_sends_the_picture_anew() {
        let mut session = Session::new();
        let photo = picture(4, 2, 100_000);
        session.show(&[placed(&photo, 4, 2)]);
        let now = session.now;
        let failed = session.engine.send(&mut Broken(5000), &|| now);
        assert!(failed.is_err());
        let turns = session.send();
        assert!(turns.starts_with("\x1b\\\x1b_Gq=2,m=0\x1b\\"), "{turns:?}");
        assert_eq!((count(&turns, "t"), count(&turns, "p")), (1, 1));
    }

    /// The terminal takes the question for a part of what was cut off, and
    /// never answers.
    #[test]
    fn after_a_write_that_failed_a_question_comes_after_what_ends_it() {
        let mut session = Session::new();
        session.show(&[placed(&picture(4, 2, 100_000), 4, 2)]);
        let now = session.now;
        let failed = session.engine.send(&mut Broken(5000), &|| now);
        assert!(failed.is_err());
        let mut out = Vec::new();
        let ask = |out: &mut Vec<u8>| out.write_all(b"a question");
        draw_asking(
            &mut out,
            &session.caps,
            &mut session.engine,
            ask,
            |_| Ok(()),
        )
        .unwrap();
        let out = String::from_utf8(out).unwrap();
        let ended = out.find("\x1b\\\x1b_Gq=2,m=0").unwrap();
        assert!(ended < out.find("a question").unwrap(), "{out:?}");
    }

    /// The question itself may be cut off, and would take the next text.
    #[test]
    fn a_question_that_could_not_be_written_is_ended_by_the_next_frame() {
        let mut session = Session::new();
        session.show(&[placed(&picture(4, 2, 100), 4, 2)]);
        session.send();
        let mut out = Vec::new();
        let ask = |_: &mut Vec<u8>| Err(io::ErrorKind::WouldBlock.into());
        let (caps, engine) = (&session.caps, &mut session.engine);
        assert!(draw_asking(&mut out, caps, engine, ask, |_| Ok(())).is_err());
        assert!(session.show(&[]).starts_with("\x1b\\"));
    }
}
