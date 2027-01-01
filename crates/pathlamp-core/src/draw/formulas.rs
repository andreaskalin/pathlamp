//! The bitmaps of a document's formulas, for a client that shows pictures.
//!
//! **Of a TeX, not of a width.** A formula that fits its room is the same in
//! every room it fits, and is made once. One that is wider is made smaller
//! for its room, and only then does a bitmap belong to a number of columns.
//! All of them are for one [`PictureLook`]; for another, all is made anew.
//!
//! **In a line or in a room.** One within a line of text is set in another way
//! than the same TeX in a room of its own, so they are two pictures ([`What`]).
//! That in a line is one row high however wide the client is: it is kept as one
//! that is whole in a room with [`NO_END`], and the layout says whether it has
//! a place.
//!
//! **Many to a job.** A formula takes about a millisecond, and each job that
//! ends is a layout of the document. Those on the screen are one job, with
//! nothing else in it. The others come after them, in one job at a time that
//! ends when it has taken [`LONGEST`] and has drawn [`LEAST`], or, however few
//! it has drawn, when they are [`MOST_MADE`] bytes or it has taken
//! [`LONGEST_OF_FEW`]; what it did not come to is missing still, and is in the
//! next.
//!
//! **A limit in bytes.** A short formula can be a large picture. Beside those
//! on the screen the pictures of a document have a limit; over it, those go
//! first that nothing shows now, then those farthest from the screen. Once
//! one that is shown somewhere has gone, nothing is drawn beforehand any more. Only
//! the bitmap goes: the size stays known, so that nothing in the text moves,
//! and it is made again on the screen. Another ink drops all bitmaps so.
//!
//! The jobs are the client's own and tell nothing: nobody waits for one.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use pathlamp_draw::{
    Bitmap, NotDrawn, PictureLook, formula_bitmap, formula_line_bitmap, formula_svg,
};
use pathlamp_layout::{self as layout, BlockId, DrawnId, PictureSize};
use serde_json::Value;

use super::{Begin, COMMAND, Place};
use crate::jobs::{Jobs, State, Work, number};

/// How long a job goes on to begin formulas that are not on the screen.
const LONGEST: Duration = Duration::from_millis(50);

/// How many it draws however long they take: on a slow machine too a long
/// document is not laid out for every few of them.
const LEAST: usize = 25;

/// How many bytes of pictures it makes however few they are: large ones, about
/// half a second of them. It is not a time, which would be over sooner on a
/// machine under load.
const MOST_MADE: usize = 2_000_000;

/// How long it goes on at the most, for those that take long and give nothing.
const LONGEST_OF_FEW: Duration = Duration::from_secs(2);

/// How many it is given at the most. The others can be on the screen before
/// it ends, and then they do not wait for it.
const MOST: usize = 100;

/// The columns of a formula within a line: its picture is made for none.
const NO_END: usize = usize::MAX;

/// What a picture is of, and where it is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct What {
    tex: Arc<str>,
    place: Place,
}

/// A formula as a picture in a room or a line.
#[derive(Debug, Clone, PartialEq)]
enum Made {
    /// As large as it gets: it is the same in every room that holds it.
    Whole(Arc<Bitmap>),
    /// Made smaller, for that room.
    Smaller(Arc<Bitmap>),
}

type Answer = Result<Made, NotDrawn>;

/// The rooms that a picture is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rooms {
    /// Every one that holds it.
    All,
    /// Those of so many columns.
    Of(usize),
}

/// A picture that was made.
struct Picture {
    rooms: Rooms,
    size: PictureSize,
    /// `None` when it was dropped.
    bitmap: Option<Arc<Bitmap>>,
}

impl Picture {
    fn is_for(&self, cols: usize) -> bool {
        match self.rooms {
            Rooms::All => usize::from(self.size.cols) <= cols,
            Rooms::Of(room) => room == cols,
        }
    }

    fn bytes(&self) -> usize {
        self.bitmap.as_ref().map_or(0, |bitmap| bitmap.png.len())
    }
}

/// What is known of a formula in a room.
enum Known<'a> {
    Picture(&'a Picture),
    /// It has no picture there, and stays its source.
    Source,
    Nothing,
}

/// The TeX of one or more formulas of a document that have the same place, and
/// what is known of it.
struct Text {
    what: What,
    /// How many formulas of the document have it.
    count: usize,
    /// The last made at the end.
    pictures: Vec<Picture>,
    /// The columns of the rooms the client looked at last: the pictures for
    /// them are not pushed out by those for others.
    looked_for: Vec<usize>,
    /// The least columns it fits, once it was too wide for its room.
    needs: usize,
    /// Whether it cannot be drawn, however many columns there are.
    never: bool,
    /// Whether the job that had it failed or was cancelled: it is not started
    /// again before a reload, and without a bitmap it is its source.
    given_up: bool,
    /// Whether a job has it.
    under_way: bool,
}

impl Text {
    fn new(what: What) -> Text {
        Text {
            what,
            count: 0,
            pictures: Vec::new(),
            looked_for: Vec::new(),
            needs: 0,
            never: false,
            given_up: false,
            under_way: false,
        }
    }

    /// The columns a formula with this TeX in the block `id` has, if that is
    /// known: those of its block among `rooms`.
    fn cols(&self, rooms: &BTreeMap<BlockId, usize>, id: &DrawnId) -> Option<usize> {
        match self.what.place {
            Place::Room => rooms.get(&id.block).copied(),
            Place::InLine => Some(NO_END),
        }
    }

    /// The place in `pictures` of the one for a room of `cols` columns.
    fn place(&self, cols: usize) -> Option<usize> {
        self.pictures.iter().position(|p| p.is_for(cols))
    }

    fn has_bitmap(&self, at: usize) -> bool {
        self.pictures[at].bitmap.is_some()
    }

    fn known(&self, cols: usize) -> Known<'_> {
        if self.never {
            return Known::Source;
        }
        match self.place(cols) {
            // One that was dropped is not made again: its room would be empty.
            Some(at) if self.has_bitmap(at) || !self.given_up => Known::Picture(&self.pictures[at]),
            None if !self.given_up && cols >= self.needs => Known::Nothing,
            _ => Known::Source,
        }
    }

    /// Keeps the answer for a room of `cols` columns. Of those made smaller
    /// two are kept for each formula, for two widths of the client.
    fn keep(&mut self, cols: usize, answer: &Answer) {
        let (rooms, bitmap) = match answer {
            Ok(Made::Whole(bitmap)) => (Rooms::All, bitmap),
            Ok(Made::Smaller(bitmap)) => (Rooms::Of(cols), bitmap),
            Err(NotDrawn::TooNarrow { needs }) => {
                self.needs = *needs;
                return;
            }
            Err(_) => {
                self.never = true;
                return;
            }
        };
        self.pictures.retain(|p| p.rooms != rooms);
        self.pictures.push(Picture {
            rooms,
            size: PictureSize {
                cols: bitmap.cols,
                rows: bitmap.rows,
            },
            bitmap: Some(Arc::clone(bitmap)),
        });
        while self.smaller().count() > 2 * self.count {
            let unseen = |(_, cols): &(usize, usize)| !self.looked_for.contains(cols);
            let oldest = self.smaller().find(unseen).or(self.smaller().next());
            let Some((at, _)) = oldest else { return };
            self.pictures.remove(at);
        }
    }

    /// The pictures made smaller: the place of each and the columns of its
    /// room.
    fn smaller(&self) -> impl Iterator<Item = (usize, usize)> {
        let pictures = self.pictures.iter().enumerate();
        pictures.filter_map(|(at, picture)| match picture.rooms {
            Rooms::Of(cols) => Some((at, cols)),
            Rooms::All => None,
        })
    }
}

/// What a job is to draw, and what it has.
struct Batch {
    look: PictureLook,
    /// Whether they are those on the screen: it draws them all.
    on_screen: bool,
    /// Each formula with the columns of its room.
    wanted: Vec<(What, usize)>,
    /// The answers there are, in the same order.
    made: Vec<OnceLock<Answer>>,
}

impl Batch {
    /// Draws one after another, until it `is_cancelled` or has taken as long
    /// as it may.
    fn draw(&self, is_cancelled: impl Fn() -> bool) {
        let (begun, mut bytes) = (Instant::now(), 0);
        for (n, ((what, cols), made)) in self.wanted.iter().zip(&self.made).enumerate() {
            let ends = !self.on_screen && is_enough(n, bytes, begun.elapsed());
            if ends || is_cancelled() {
                return;
            }
            let answer = made.get_or_init(|| drawn(what, self.look, *cols));
            if let Ok(Made::Whole(bitmap) | Made::Smaller(bitmap)) = answer {
                bytes += bitmap.png.len();
            }
        }
    }
}

/// Whether a job of formulas that are not on the screen ends, when it has made
/// so many, of so many `bytes` together, and has `taken` so long.
fn is_enough(made: usize, bytes: usize, taken: Duration) -> bool {
    let longest = if made < LEAST {
        LONGEST_OF_FEW
    } else {
        LONGEST
    };
    bytes >= MOST_MADE || taken >= longest
}

/// The formula `what`, in a room of `cols` columns if it has one.
fn drawn(what: &What, look: PictureLook, cols: usize) -> Answer {
    let set = formula_svg(&what.tex, what.place == Place::Room)?;
    if what.place == Place::InLine {
        let bitmap = formula_line_bitmap(&set, look)?;
        return Ok(Made::Whole(Arc::new(bitmap)));
    }
    // Given a column more, one that leaves it empty is as large as it gets.
    let bitmap = formula_bitmap(&set, look, cols.saturating_add(1))?;
    if usize::from(bitmap.cols) <= cols {
        return Ok(Made::Whole(Arc::new(bitmap)));
    }
    let bitmap = formula_bitmap(&set, look, cols)?;
    Ok(Made::Smaller(Arc::new(bitmap)))
}

/// A job that draws a [`Batch`].
struct Running {
    number: u64,
    batch: Arc<Batch>,
    /// The place of each TeX of the batch in the document as it is now.
    places: Vec<Option<usize>>,
}

/// A formula that is to be drawn: its place among the formulas, that of its
/// TeX, and the columns of its room.
pub(super) struct Missing {
    nth: usize,
    at: usize,
    cols: usize,
}

/// The formulas of one revision of a document: those with a room, which are
/// blocks or on lines of their own in a paragraph, and those within a line.
#[derive(Default)]
pub(super) struct Formulas {
    /// Each in document order, and the place in `texts` of its TeX.
    places: Vec<(DrawnId, usize)>,
    texts: Vec<Text>,
    running: Vec<Running>,
    /// Whether a picture that was shown somewhere was dropped for the limit.
    is_full: bool,
}

/// The formulas, or the images, that are on the screen, by their place in the
/// document.
pub(super) struct Screen {
    on: HashSet<usize>,
    /// From the first of them to the last, or where they would be.
    range: Range<usize>,
}

impl Screen {
    /// Where `on_screen` is among `places`, each beside what is there: a block,
    /// with all that is in its text, and a place in that text, with what begins
    /// there, if anything does.
    pub(super) fn of<T>(places: &[(DrawnId, T)], on_screen: &[DrawnId]) -> Screen {
        let ranges = on_screen.iter().map(|id| {
            let last = DrawnId {
                block: id.block.clone(),
                span: id.span.or(Some(usize::MAX)),
            };
            let start = places.partition_point(|(of, _)| order(of, id).is_lt());
            let there = |(of, _): &(DrawnId, T)| order(of, &last).is_le();
            start..start + places[start..].partition_point(there)
        });
        let ranges: Vec<Range<usize>> = ranges.collect();
        Screen {
            on: ranges.iter().cloned().flatten().collect(),
            range: Range {
                start: ranges.iter().map(|range| range.start).min().unwrap_or(0),
                end: ranges.iter().map(|range| range.end).max().unwrap_or(0),
            },
        }
    }

    /// How far the one `nth` is from the screen; 0 when it is on it.
    pub(super) fn distance(&self, nth: usize) -> usize {
        if self.on.contains(&nth) {
            return 0;
        }
        let before = self.range.start.saturating_sub(nth);
        let after = (nth + 1).saturating_sub(self.range.end);
        before.max(after).max(1)
    }

    /// The places of a document that has `count`: those on the screen, then the
    /// others from there outwards.
    pub(super) fn outwards(&self, count: usize) -> impl Iterator<Item = usize> {
        let mut on: Vec<usize> = self.on.iter().copied().collect();
        on.sort_unstable();
        let between = self.range.clone().filter(|nth| !self.on.contains(nth));
        let mut above = (0..self.range.start).rev();
        let mut below = self.range.end..count;
        let mut is_below = false;
        let beside = std::iter::from_fn(move || {
            is_below = !is_below;
            if is_below {
                below.next().or_else(|| above.next())
            } else {
                above.next().or_else(|| below.next())
            }
        });
        on.into_iter().chain(between).chain(beside)
    }
}

/// Those `missing`, which are in document order, that are above the `screen`,
/// from the first on it to the last, and below it.
fn around<'a>(missing: &'a [Missing], screen: &Screen) -> [&'a [Missing]; 3] {
    let before = |end: usize| missing.partition_point(|m| m.nth < end);
    let (from, to) = (before(screen.range.start), before(screen.range.end));
    [&missing[..from], &missing[from..to], &missing[to..]]
}

/// Those `missing`, which are in document order, from the `screen` outwards. No
/// more of them are gone through than are taken.
fn nearest<'a>(missing: &'a [Missing], screen: &Screen) -> impl Iterator<Item = &'a Missing> {
    let [above, there, below] = around(missing, screen);
    let mut above = above.iter().rev().peekable();
    let mut below = below.iter().peekable();
    let beside = std::iter::from_fn(move || {
        let far = |m: Option<&&Missing>| m.map_or(usize::MAX, |m| screen.distance(m.nth));
        if far(below.peek()) < far(above.peek()) {
            return below.next();
        }
        above.next().or_else(|| below.next())
    });
    there.iter().chain(beside)
}

/// How `a` and `b` follow each other in the document.
pub(super) fn order(a: &DrawnId, b: &DrawnId) -> Ordering {
    fn path(id: &DrawnId) -> impl Iterator<Item = usize> {
        let steps = id.block.trim_start_matches('b').split('.');
        steps.map(|step| step.parse().unwrap_or(0))
    }
    path(a).cmp(path(b)).then(a.span.cmp(&b.span))
}

impl Formulas {
    /// Those of `found`, each with where its picture is and its TeX, in document
    /// order, of which nothing is known.
    pub(super) fn of(found: Vec<(DrawnId, Place, &str)>) -> Formulas {
        let mut known: HashMap<(Place, &str), usize> = HashMap::new();
        let mut formulas = Formulas::default();
        for (id, place, tex) in found {
            let texts = &mut formulas.texts;
            let at = *known.entry((place, tex)).or_insert_with(|| {
                let tex = tex.into();
                texts.push(Text::new(What { tex, place }));
                texts.len() - 1
            });
            texts[at].count += 1;
            formulas.places.push((id, at));
        }
        formulas
    }

    /// Each formula whose picture is in such a `place`, with its TeX, in document
    /// order.
    pub(super) fn those(&self, place: Place) -> impl Iterator<Item = (&DrawnId, &str)> {
        let all = self.places.iter();
        let all = all.map(|(id, at)| (id, &self.texts[*at].what));
        all.filter(move |(_, what)| what.place == place)
            .map(|(id, what)| (id, &*what.tex))
    }

    /// What is known of the TeX of `id`, if it is one of the formulas.
    fn text(&self, id: &DrawnId) -> Option<&Text> {
        let found = self.places.binary_search_by(|(of, _)| order(of, id));
        found.ok().map(|nth| &self.texts[self.places[nth].1])
    }

    /// Takes over what `before` knows of each TeX that is here too, with the
    /// jobs that draw one; `limit` is that of [`Formulas::drop_over`]. Returns
    /// the numbers of the other jobs.
    pub(super) fn take_over(&mut self, before: Formulas, limit: usize) -> Vec<u64> {
        let texts = self.texts.iter().enumerate();
        let places: HashMap<What, usize> =
            texts.map(|(at, text)| (text.what.clone(), at)).collect();
        let moved = before.texts.into_iter().map(|known| {
            let at = *places.get(&known.what)?;
            let count = self.texts[at].count;
            self.texts[at] = Text {
                count,
                given_up: false,
                ..known
            };
            Some(at)
        });
        let moved: Vec<Option<usize>> = moved.collect();
        // With much of it gone there is room again.
        self.is_full = before.is_full && self.bytes() > limit / 2;
        let mut gone = Vec::new();
        for mut running in before.running {
            for place in &mut running.places {
                *place = place.and_then(|at| moved[at]);
            }
            if running.places.iter().any(Option::is_some) {
                self.running.push(running);
            } else {
                gone.push(running.number);
            }
        }
        gone
    }

    /// Drops every bitmap, for another ink; the sizes stay. Returns the numbers
    /// of the jobs that were making more.
    pub(super) fn drop_bitmaps(&mut self) -> Vec<u64> {
        for text in &mut self.texts {
            text.under_way = false;
            text.given_up = false;
            for picture in &mut text.pictures {
                picture.bitmap = None;
            }
        }
        self.is_full = false;
        self.running.drain(..).map(|r| r.number).collect()
    }

    /// Forgets every picture, for another cell or none. Returns the numbers of
    /// the jobs that were making more.
    pub(super) fn forget(&mut self) -> Vec<u64> {
        for text in &mut self.texts {
            *text = Text {
                count: text.count,
                ..Text::new(text.what.clone())
            };
        }
        self.drop_bitmaps()
    }

    /// The bytes of all pictures.
    pub(super) fn bytes(&self) -> usize {
        let pictures = self.texts.iter().flat_map(|text| &text.pictures);
        pictures.map(Picture::bytes).sum()
    }

    /// Where `on_screen` is among the formulas.
    pub(super) fn screen(&self, on_screen: &[DrawnId]) -> Screen {
        Screen::of(&self.places, on_screen)
    }

    /// Whether the pictures, which are so many `bytes`, are over `limit`
    /// without those shown on the `screen`. It costs what is on the screen.
    pub(super) fn is_over(
        &self,
        limit: usize,
        bytes: usize,
        rooms: &BTreeMap<BlockId, usize>,
        screen: &Screen,
    ) -> bool {
        if bytes <= limit {
            return false;
        }
        let shown = screen.on.iter().filter_map(|nth| {
            let (id, text) = &self.places[*nth];
            let of = &self.texts[*text];
            Some((*text, of.place(of.cols(rooms, id)?)?))
        });
        // The same formula twice is one picture.
        let shown: HashSet<(usize, usize)> = shown.collect();
        let shown = shown.iter();
        let shown = shown.map(|(text, at)| self.texts[*text].pictures[*at].bytes());
        bytes - shown.sum::<usize>() > limit
    }

    /// Drops the bitmaps over `limit`, in bytes, which those shown on the
    /// `screen` do not count for. It goes through all formulas.
    pub(super) fn drop_over(
        &mut self,
        limit: usize,
        rooms: &BTreeMap<BlockId, usize>,
        screen: &Screen,
    ) {
        // Of each picture that is shown, by its text and its place there.
        let mut distances: HashMap<(usize, usize), usize> = HashMap::new();
        for (nth, (id, text)) in self.places.iter().enumerate() {
            let of = &self.texts[*text];
            if let Some(at) = of.cols(rooms, id).and_then(|cols| of.place(cols)) {
                let distance = distances.entry((*text, at)).or_insert(usize::MAX);
                *distance = screen.distance(nth).min(*distance);
            }
        }
        let texts = self.texts.iter().enumerate();
        let pictures = texts.flat_map(|(text, of)| {
            let pictures = of.pictures.iter().enumerate();
            pictures.map(move |(at, picture)| ((text, at), picture.bytes()))
        });
        let beside = pictures.map(|(place, bytes)| (distances.get(&place), place, bytes));
        let mut beside: Vec<_> = beside
            .filter(|(distance, _, bytes)| *distance != Some(&0) && *bytes > 0)
            .collect();
        let mut kept: usize = beside.iter().map(|(.., bytes)| bytes).sum();
        // Those that nothing shows are at the end, as the first to go.
        beside.sort_by_key(|(distance, ..)| distance.map_or(usize::MAX, |d| *d));
        while kept > limit
            && let Some((distance, (text, at), bytes)) = beside.pop()
        {
            let text = &mut self.texts[text];
            text.pictures[at].bitmap = None;
            // This one was made: it can be made again.
            text.given_up = false;
            self.is_full |= distance.is_some();
            kept -= bytes;
        }
    }

    /// The numbers of the jobs under way.
    pub(super) fn jobs(&self) -> impl Iterator<Item = u64> {
        self.running.iter().map(|running| running.number)
    }

    /// Takes what the jobs that have ended made; `state` is that of a job.
    /// Whether one had.
    pub(super) fn settle(&mut self, state: impl Fn(u64) -> Option<State>) -> bool {
        let ended = |r: &mut Running| state(r.number) != Some(State::Running);
        let ended: Vec<Running> = self.running.extract_if(.., ended).collect();
        for Running {
            number,
            batch,
            places,
        } in &ended
        {
            // What such a job did not come to is not started again and again.
            let given_up = matches!(state(*number), Some(State::Cancelled | State::Error));
            for ((place, (_, cols)), made) in places.iter().zip(&batch.wanted).zip(&batch.made) {
                let Some(text) = place.map(|at| &mut self.texts[at]) else {
                    continue;
                };
                text.under_way = false;
                match made.get() {
                    Some(answer) => text.keep(*cols, answer),
                    None => text.given_up |= given_up,
                }
            }
        }
        !ended.is_empty()
    }

    /// Adds to `drawn` the size of each formula that has a picture, for its room
    /// among `rooms`, which are those of [`cols`](Formulas::cols), if it has one.
    /// Returns those that are to be drawn, in document order.
    pub(super) fn look(
        &mut self,
        rooms: &[Option<usize>],
        drawn: &mut Vec<(DrawnId, layout::Drawing)>,
    ) -> Vec<Missing> {
        debug_assert_eq!(rooms.len(), self.places.len(), "of other places");
        for text in &mut self.texts {
            text.looked_for.clear();
        }
        let mut missing = Vec::new();
        for ((nth, (id, at)), cols) in self.places.iter().enumerate().zip(rooms) {
            let text = &mut self.texts[*at];
            let Some(cols) = *cols else {
                continue;
            };
            text.looked_for.push(cols);
            let is_there = match text.known(cols) {
                Known::Picture(picture) => {
                    let size = layout::Drawing::Picture(picture.size);
                    drawn.push((id.clone(), size));
                    picture.bitmap.is_some()
                }
                Known::Source => true,
                Known::Nothing => false,
            };
            if !is_there {
                missing.push(Missing { nth, at: *at, cols });
            }
        }
        missing
    }

    /// The columns of the room of each among `rooms`, in document order.
    pub(super) fn cols(&self, rooms: &BTreeMap<BlockId, usize>) -> Vec<Option<usize>> {
        let all = self.places.iter();
        all.map(|(id, at)| self.texts[*at].cols(rooms, id))
            .collect()
    }

    /// Adds to `drawn` the size of each formula of `now` that has a picture here,
    /// for its room among `rooms` if it has one, as [`look`](Formulas::look)
    /// finds it. Nothing is noted of that it was asked.
    pub(super) fn add_known(
        &self,
        now: &Formulas,
        rooms: &BTreeMap<BlockId, usize>,
        drawn: &mut layout::Drawings,
    ) {
        let texts: HashMap<&What, &Text> = self.texts.iter().map(|t| (&t.what, t)).collect();
        for (id, at) in &now.places {
            let Some(text) = texts.get(&now.texts[*at].what) else {
                continue;
            };
            if let Some(Known::Picture(picture)) = text.cols(rooms, id).map(|c| text.known(c)) {
                drawn.insert(id.clone(), layout::Drawing::Picture(picture.size));
            }
        }
    }

    /// The bitmap of `id`, for its room among `rooms` if it has one, if it is
    /// there.
    pub(super) fn bitmap(
        &self,
        rooms: &BTreeMap<BlockId, usize>,
        id: &DrawnId,
    ) -> Option<Arc<Bitmap>> {
        let text = self.text(id)?;
        match text.known(text.cols(rooms, id)?) {
            Known::Picture(picture) => picture.bitmap.clone(),
            Known::Source | Known::Nothing => None,
        }
    }

    /// Whether it is known that `id` cannot be drawn where it is, or is not
    /// drawn before a reload.
    pub(super) fn cannot_be_drawn(&self, id: &DrawnId) -> bool {
        self.text(id).is_some_and(|text| {
            let has_none = || text.pictures.iter().all(|p| p.bitmap.is_none());
            text.never || (text.given_up && has_none())
        })
    }

    /// Starts the job of those `missing`, which are in document order, that are
    /// on the `screen`. Whether there are any.
    pub(super) fn begin_on_screen(
        &mut self,
        missing: &[Missing],
        screen: &Screen,
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        let [_, there, _] = around(missing, screen);
        let first = there.iter().filter(|m| screen.on.contains(&m.nth));
        let taken = self.take(first, usize::MAX);
        self.begin(taken, true, look, begin, jobs)
    }

    /// Whether one of those `missing`, which are in document order, is on the
    /// `screen`.
    pub(super) fn is_one_on_screen(missing: &[Missing], screen: &Screen) -> bool {
        let [_, there, _] = around(missing, screen);
        there.iter().any(|m| screen.on.contains(&m.nth))
    }

    /// Whether those `missing` are to be drawn wherever the screen is: none is
    /// once the pictures are at their limit.
    pub(super) fn are_to_be_drawn(&self, missing: &[Missing]) -> bool {
        !self.is_full && !missing.is_empty()
    }

    /// Starts a job of those `missing` that are nearest to the `screen`, unless
    /// there is one of that kind or the pictures are at their limit. Whether it
    /// did.
    pub(super) fn begin_others(
        &mut self,
        missing: &[Missing],
        screen: &Screen,
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        if self.is_full || self.running.iter().any(|r| !r.batch.on_screen) {
            return false;
        }
        let taken = self.take(nearest(missing, screen), MOST);
        self.begin(taken, false, look, begin, jobs)
    }

    /// The first `most` of `missing` whose TeX no job has, each TeX once, with
    /// the columns of the first room: they are under way now.
    fn take<'a>(
        &mut self,
        missing: impl Iterator<Item = &'a Missing>,
        most: usize,
    ) -> Vec<(usize, usize)> {
        let mut taken = Vec::new();
        for Missing { at, cols, .. } in missing {
            let under_way = &mut self.texts[*at].under_way;
            if !*under_way {
                *under_way = true;
                taken.push((*at, *cols));
                if taken.len() == most {
                    break;
                }
            }
        }
        taken
    }

    /// Starts the job of those `taken`, if there are any.
    fn begin(
        &mut self,
        taken: Vec<(usize, usize)>,
        on_screen: bool,
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        if taken.is_empty() {
            return false;
        }
        let wanted = taken.iter();
        let wanted = wanted.map(|(at, cols)| (self.texts[*at].what.clone(), *cols));
        let batch = Arc::new(Batch {
            look,
            on_screen,
            wanted: wanted.collect(),
            made: taken.iter().map(|_| OnceLock::new()).collect(),
        });
        let work: Work = {
            let (begin, batch) = (begin.clone(), Arc::clone(&batch));
            Box::new(move |worker| {
                // Dropped before the end of the job is told, also by a panic.
                let _thread = begin.thread;
                if let Some(hold) = begin.hold {
                    hold();
                }
                batch.draw(|| worker.is_cancelled());
                Ok(Value::Null)
            })
        };
        let job = jobs.spawn_own(COMMAND, work);
        self.running.push(Running {
            number: number(&job.job).expect("a job's id has a number"),
            batch,
            places: taken.into_iter().map(|(at, _)| Some(at)).collect(),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use pathlamp_draw::{CellPixels, Ink};

    use super::*;

    const LOOK: PictureLook = PictureLook {
        cell: CellPixels {
            width: 9,
            height: 17,
        },
        ink: Ink {
            red: 200,
            green: 200,
            blue: 200,
        },
    };

    fn bitmap(cols: u16) -> Arc<Bitmap> {
        Arc::new(Bitmap {
            png: Arc::default(),
            cols,
            rows: 1,
        })
    }

    /// `tex` in a room.
    fn room(tex: &str) -> What {
        What {
            tex: tex.into(),
            place: Place::Room,
        }
    }

    fn text(count: usize) -> Text {
        Text {
            count,
            ..Text::new(room("x"))
        }
    }

    /// The bitmap that is known for a room, if one is.
    fn picture(text: &Text, cols: usize) -> Option<Arc<Bitmap>> {
        match text.known(cols) {
            Known::Picture(picture) => picture.bitmap.clone(),
            Known::Source | Known::Nothing => None,
        }
    }

    #[test]
    fn a_whole_formula_is_known_in_every_room_that_holds_it() {
        let (mut text, whole) = (text(1), bitmap(20));
        assert!(matches!(text.known(20), Known::Nothing));
        text.keep(30, &Ok(Made::Whole(Arc::clone(&whole))));
        for cols in [20, 30, usize::MAX] {
            assert_eq!(picture(&text, cols), Some(Arc::clone(&whole)), "{cols}");
        }
        assert!(matches!(text.known(19), Known::Nothing));
    }

    #[test]
    fn a_smaller_one_is_known_in_its_own_room_and_none_below_what_it_needs() {
        let (mut text, smaller) = (text(1), bitmap(15));
        text.keep(15, &Ok(Made::Smaller(Arc::clone(&smaller))));
        text.keep(3, &Err(NotDrawn::TooNarrow { needs: 10 }));
        assert_eq!(picture(&text, 15), Some(smaller));
        for cols in [10, 14, 16] {
            assert!(matches!(text.known(cols), Known::Nothing), "{cols}");
        }
        assert!(matches!(text.known(9), Known::Source));
    }

    /// Those looked for last are not among the ones that go.
    #[test]
    fn of_the_smaller_ones_two_are_kept_for_each_formula() {
        let mut text = text(2);
        text.looked_for = vec![10, 12];
        text.keep(50, &Ok(Made::Whole(bitmap(50))));
        for cols in 10..=15 {
            text.keep(usize::from(cols), &Ok(Made::Smaller(bitmap(cols))));
        }
        let kept: Vec<_> = text.smaller().map(|(_, cols)| cols).collect();
        assert_eq!(kept, [10, 12, 14, 15]);
        assert!(picture(&text, 50).is_some(), "the whole one is not counted");
        // A reload has left it one.
        text.count = 1;
        text.looked_for = vec![12];
        text.keep(16, &Ok(Made::Smaller(bitmap(16))));
        let kept: Vec<_> = text.smaller().map(|(_, cols)| cols).collect();
        assert_eq!(kept, [12, 16]);
    }

    #[test]
    fn the_distance_from_the_screen_is_counted_in_formulas() {
        let formulas = Formulas::of(
            ["b2", "b3.1", "b3.10", "b9", "b10", "b12"]
                .map(|id| (id.into(), Place::Room, "x"))
                .to_vec(),
        );
        for (on_screen, right) in [
            (vec![], [1, 2, 3, 4, 5, 6]),
            (vec!["b1"], [1, 2, 3, 4, 5, 6]),
            (vec!["b3.2"], [2, 1, 1, 2, 3, 4]),
            (vec!["b4", "b9", "b10", "b11"], [3, 2, 1, 0, 0, 1]),
            (vec!["b13"], [6, 5, 4, 3, 2, 1]),
        ] {
            let ids: Vec<DrawnId> = on_screen.iter().map(|id| (*id).into()).collect();
            let screen = formulas.screen(&ids);
            let found: Vec<_> = (0..6).map(|nth| screen.distance(nth)).collect();
            assert_eq!(found, right, "{on_screen:?}");
        }
    }

    /// The formulas not on the screen are begun in this order.
    #[test]
    fn what_is_missing_is_taken_from_the_screen_outwards() {
        let formulas = formulas(&["x"; 9]);
        let missing = |those: &[usize]| -> Vec<Missing> {
            let those = those.iter();
            those
                .map(|&nth| Missing {
                    nth,
                    at: 0,
                    cols: 9,
                })
                .collect()
        };
        for (on_screen, all, right) in [
            (vec!["b3", "b4"], vec![], vec![]),
            (
                vec!["b3", "b4"],
                (0..9).collect(),
                vec![3, 4, 2, 5, 1, 6, 0, 7, 8],
            ),
            (vec!["b3", "b5"], vec![0, 1, 4, 8], vec![4, 1, 0, 8]),
            (vec!["b8"], vec![0, 1, 7], vec![7, 1, 0]),
            (vec!["b0"], vec![1, 7, 8], vec![1, 7, 8]),
            (vec![], vec![0, 5], vec![0, 5]),
        ] {
            let ids: Vec<DrawnId> = on_screen.iter().map(|id| (*id).into()).collect();
            let (screen, missing) = (formulas.screen(&ids), missing(&all));
            let found: Vec<usize> = nearest(&missing, &screen).map(|m| m.nth).collect();
            assert_eq!(found, right, "{on_screen:?} of {all:?}");
        }
    }

    /// What is on the screen does not count, and the same formula twice is one
    /// picture.
    #[test]
    fn the_pictures_are_over_their_limit_without_those_on_the_screen() {
        let mut formulas = formulas(&["a", "b", "a", "c"]);
        for (text, bytes) in formulas.texts.iter_mut().zip([100, 10, 1]) {
            let bitmap = Bitmap {
                png: vec![0; bytes].into(),
                cols: 3,
                rows: 1,
            };
            text.keep(9, &Ok(Made::Whole(Arc::new(bitmap))));
        }
        assert_eq!(formulas.bytes(), 111, "the premise");
        let rooms = (0..4).map(|n| (format!("b{n}"), 9)).collect();
        for (on_screen, beside) in [
            (vec![], 111),
            (vec!["b0"], 11),
            (vec!["b0", "b1", "b2"], 1),
            (vec!["b0", "b1", "b2", "b3"], 0),
            (vec!["b3"], 110),
        ] {
            let ids: Vec<DrawnId> = on_screen.iter().map(|id| (*id).into()).collect();
            let screen = formulas.screen(&ids);
            let is_over = |limit| formulas.is_over(limit, 111, &rooms, &screen);
            assert!(!is_over(beside), "{on_screen:?}");
            assert!(beside == 0 || is_over(beside - 1), "{on_screen:?}");
        }
    }

    /// By the order of the document, in which `b10` is after `b2`.
    #[test]
    fn each_formula_is_found_by_its_id_and_nothing_else_is() {
        let at = |block: &str, span| DrawnId {
            block: block.to_owned(),
            span,
        };
        let ids = [
            at("b1", Some(4)),
            at("b2", None),
            at("b3", Some(5)),
            at("b3", Some(40)),
            at("b3.2.1", Some(0)),
            at("b10", None),
            at("b11", Some(4)),
        ];
        let tex: Vec<String> = (0..ids.len()).map(|n| format!("x_{n}")).collect();
        let found = ids.iter().zip(&tex);
        let found = found.map(|(id, tex)| (id.clone(), Place::InLine, tex.as_str()));
        let formulas = Formulas::of(found.collect());
        for (id, tex) in ids.iter().zip(&tex) {
            let known = formulas.text(id).map(|text| &*text.what.tex);
            assert_eq!(known, Some(tex.as_str()), "{id:?}");
        }
        for id in [
            at("b1", None),
            at("b2", Some(0)),
            at("b3", Some(6)),
            at("b4", None),
        ] {
            assert!(formulas.text(&id).is_none(), "{id:?}");
        }
    }

    /// Nor does one of them that cannot be drawn say so of the other.
    #[test]
    fn the_same_tex_in_a_room_and_in_a_line_are_known_by_themselves() {
        let ids = ["b1", "b2", "b3", "b4"].map(DrawnId::from);
        let places = [Place::Room, Place::InLine, Place::Room, Place::InLine];
        let found = ids.iter().cloned().zip(places);
        let mut formulas = Formulas::of(found.map(|(id, place)| (id, place, "x")).collect());
        let counts: Vec<_> = formulas.texts.iter().map(|text| text.count).collect();
        assert_eq!(counts, [2, 2]);
        formulas.texts[1].keep(NO_END, &Err(NotDrawn::TooTall));
        let cannot = ids.each_ref().map(|id| formulas.cannot_be_drawn(id));
        assert_eq!(cannot, [false, true, false, true]);
        let in_lines: Vec<_> = formulas.those(Place::InLine).collect();
        assert_eq!(in_lines, [(&ids[1], "x"), (&ids[3], "x")]);
    }

    /// A screen shows a part of a long paragraph: what is on it is told by
    /// places there. The block alone is all of them.
    #[test]
    fn of_a_paragraph_the_formulas_at_the_places_on_the_screen_are_on_it() {
        let at = |block: &str, span| DrawnId {
            block: block.to_owned(),
            span,
        };
        let places = [
            ("b1", None),
            ("b2", Some(10)),
            ("b2", Some(20)),
            ("b2", Some(30)),
            ("b2.1", Some(0)),
            ("b10", None),
        ];
        let found = places.map(|(block, span)| (at(block, span), Place::Room, "x"));
        let formulas = Formulas::of(found.to_vec());
        for (on_screen, right) in [
            (vec![("b2", None)], [1, 0, 0, 0, 1, 2]),
            (vec![("b2", Some(20))], [2, 1, 0, 1, 2, 3]),
            (vec![("b2", Some(15)), ("b2", Some(20))], [2, 1, 0, 1, 2, 3]),
            (vec![("b2", Some(25))], [3, 2, 1, 1, 2, 3]),
            (vec![("b1", Some(0))], [1, 1, 2, 3, 4, 5]),
            (vec![("b1", None), ("b2", Some(0))], [0, 1, 2, 3, 4, 5]),
        ] {
            let ids = on_screen.iter().map(|(block, span)| at(block, *span));
            let screen = formulas.screen(&ids.collect::<Vec<_>>());
            let distances: Vec<_> = (0..6).map(|nth| screen.distance(nth)).collect();
            assert_eq!(distances, right, "{on_screen:?}");
        }
    }

    fn batch(count: usize, on_screen: bool) -> Batch {
        Batch {
            look: LOOK,
            on_screen,
            // Refused at once: no time goes to drawing.
            wanted: vec![(room(r"\nosuch"), 80); count],
            made: (0..count).map(|_| OnceLock::new()).collect(),
        }
    }

    fn count(batch: &Batch) -> usize {
        batch
            .made
            .iter()
            .filter(|made| made.get().is_some())
            .count()
    }

    #[test]
    fn a_job_that_is_cancelled_stops_between_two_formulas() {
        for on_screen in [false, true] {
            let (batch, asked) = (batch(5, on_screen), Cell::new(0));
            batch.draw(|| asked.replace(asked.get() + 1) == 2);
            assert_eq!(count(&batch), 2, "{on_screen}");
        }
    }

    /// Each question is long: a machine that is slow.
    #[test]
    fn a_job_ends_after_its_time_but_not_before_the_least_or_what_is_on_the_screen() {
        for (on_screen, drawn) in [(false, LEAST), (true, LEAST + 5)] {
            let batch = batch(LEAST + 5, on_screen);
            batch.draw(|| {
                std::thread::sleep(LONGEST / 20);
                false
            });
            assert_eq!(count(&batch), drawn, "{on_screen}");
        }
    }

    /// Large ones, of a megabyte each: no clock ends it, so that a machine
    /// under load has as many to a job as another.
    #[test]
    fn a_job_ends_when_it_has_made_two_megabytes_however_few_they_are() {
        for (on_screen, drawn) in [(false, 2), (true, 5)] {
            let batch = batch(5, on_screen);
            for made in &batch.made[..2] {
                let bitmap = Bitmap {
                    png: vec![0; 1_000_000].into(),
                    cols: 9,
                    rows: 1,
                };
                made.set(Ok(Made::Whole(Arc::new(bitmap)))).unwrap();
            }
            batch.draw(|| false);
            assert_eq!(count(&batch), drawn, "{on_screen}");
        }
        assert!(!is_enough(1, 1_999_999, Duration::ZERO));
        assert!(is_enough(1, 2_000_000, Duration::ZERO));
    }

    /// Those that take long and give nothing.
    #[test]
    fn a_job_ends_after_its_longest_however_few_it_has_drawn() {
        let longest = Duration::from_secs(2);
        for made in [1, LEAST - 1] {
            assert!(!is_enough(made, 0, longest - Duration::from_millis(1)));
            assert!(is_enough(made, 0, longest));
        }
    }

    /// That fills its room to the last column, and so is no smaller one.
    #[cfg(feature = "pictures")]
    #[test]
    fn a_formula_that_just_fits_is_whole() {
        let cols = |cols| match drawn(&room(r"\rule{20em}{1em}"), LOOK, cols).unwrap() {
            Made::Whole(bitmap) => (true, bitmap.cols),
            Made::Smaller(bitmap) => (false, bitmap.cols),
        };
        assert_eq!(
            [35, 36, 37].map(cols),
            [(false, 35), (true, 36), (true, 36)]
        );
        assert_eq!(cols(usize::MAX), (true, 36));
    }

    fn formulas(of: &[&str]) -> Formulas {
        let blocks = of.iter().enumerate();
        Formulas::of(
            blocks
                .map(|(n, tex)| (format!("b{n}").into(), Place::Room, *tex))
                .collect(),
        )
    }

    #[test]
    fn a_reload_gives_a_job_the_new_places_of_what_it_draws() {
        let mut before = formulas(&["a", "b", "c"]);
        for (number, places) in [(1, [0, 1]), (2, [1, 1])] {
            before.running.push(Running {
                number,
                batch: Arc::new(batch(2, false)),
                places: places.map(Some).to_vec(),
            });
        }
        before.texts[0].under_way = true;
        let mut now = formulas(&["c", "a", "a"]);
        assert_eq!(now.take_over(before, 0), [2], "nothing of it is there");
        assert_eq!(now.jobs().collect::<Vec<_>>(), [1]);
        assert_eq!(now.running[0].places, [Some(1), None]);
        assert!(now.texts[1].under_way && !now.texts[0].under_way);
        assert_eq!(now.texts[1].count, 2);
    }

    /// What it did not come to is missing still, or given up when it failed or
    /// was cancelled.
    #[test]
    fn what_a_job_has_drawn_is_kept_however_it_ends() {
        for (state, given_up) in [
            (State::Done, false),
            (State::Cancelled, true),
            (State::Error, true),
        ] {
            let mut formulas = formulas(&["a", "b"]);
            let batch = Arc::new(batch(2, false));
            let whole = bitmap(3);
            batch.made[0]
                .set(Ok(Made::Whole(Arc::clone(&whole))))
                .unwrap();
            formulas.running.push(Running {
                number: 1,
                batch,
                places: vec![Some(0), Some(1)],
            });
            formulas.texts.iter_mut().for_each(|t| t.under_way = true);
            assert!(!formulas.settle(|_| Some(State::Running)));
            assert!(formulas.settle(|_| Some(state)));
            assert_eq!(picture(&formulas.texts[0], 80), Some(whole));
            assert_eq!(
                formulas.cannot_be_drawn(&"b1".into()),
                given_up,
                "{state:?}"
            );
            assert!(formulas.texts.iter().all(|t| !t.under_way));
            assert!(!formulas.settle(|_| Some(state)), "told once");
        }
    }
}
