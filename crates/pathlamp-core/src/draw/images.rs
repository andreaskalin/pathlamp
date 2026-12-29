//! The image files of a document, for a client that shows images: which there
//! are, the sizes of their rooms, and their bitmaps.
//!
//! **Which.** Those that the layout may give a room ([`images_in`]
//! (layout::images_in)), the first [`MOST_IMAGES`] of the document. All others
//! are text, and so is one whose file cannot be shown, about which nothing is
//! said but that.
//!
//! **First the size.** A worker looks at the files ([`Batch`]), those nearest
//! to the screen first, and reads no more of each than what tells its size. From
//! then on it has its room, which follows from the size, the width of the text,
//! the height of the area and the cell. Many files are one job, since each time
//! that sizes come the document is laid out.
//!
//! **Then the picture.** An image is decoded for its room, one to a job, those
//! on the screen first and then the nearest to it. The room is there already, so
//! nothing moves when the picture comes. One that the decoder refuses goes back
//! to its text and has no room again while its file is the same.
//!
//! **A read that hangs.** An image whose file does not answer is text until it
//! does, and the others go on ([`super::image_reader`]). When too many hang, all
//! that has no picture is text until one of them answers.
//!
//! **A limit in bytes.** Beside those on the screen the bitmaps of a document
//! have a limit; over it, those go first that nothing shows now, then those
//! farthest from the screen. Once one that is shown somewhere has gone, none is
//! decoded beforehand any more. The sizes stay.
//!
//! **By file.** What is known is known of a file with its stamp ([`Key`]), under
//! whatever names the document has it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use pathlamp_draw::{Bitmap, CellPixels, MAX_BITMAP_SIDE, fitted};
use pathlamp_fs::ImageShape;
use pathlamp_layout::{self as layout, BlockId, DrawnId, PictureSize};
use serde_json::Value;

use super::COMMAND;
use super::formulas::{Screen, order};
use super::image_reader::{Batch, Claim, Key, Means, Readers, Root, Seen, Wanted};
use crate::jobs::{Jobs, State, Work, number};

/// The most images of a document that are looked for.
pub(super) const MOST_IMAGES: usize = 1_000;

/// What the rooms of images are for, beside the width of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Frame {
    pub(super) cell: CellPixels,
    /// The height of the area that shows the document.
    pub(super) rows: u16,
}

/// The room of an image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Room {
    pub(super) cells: PictureSize,
    /// The size of its picture in pixels.
    pixels: (u32, u32),
    /// What that is made to fit.
    pub(super) within: (u32, u32),
}

impl Room {
    /// Whether an image has the same picture in `other`.
    fn is_as(&self, other: &Room) -> bool {
        (self.cells, self.pixels) == (other.cells, other.pixels)
    }
}

impl Frame {
    /// The room of an image of `size` pixels where a picture has `cols`
    /// columns.
    fn room(self, size: (u32, u32), cols: usize) -> Room {
        let cell = [self.cell.width, self.cell.height].map(|side| u32::from(side).max(1));
        let most = |cells: usize, cell: u32| {
            let cells = cells.clamp(1, usize::from(PictureSize::MOST));
            (cells as u32 * cell).min(MAX_BITMAP_SIDE)
        };
        let rows = usize::from(self.rows) * 3 / 4;
        let within = (most(cols, cell[0]), most(rows, cell[1]));
        let pixels = fitted(size, within);
        Room {
            // No more than the most there are, which is a `u16`.
            cells: PictureSize {
                cols: pixels.0.div_ceil(cell[0]) as u16,
                rows: pixels.1.div_ceil(cell[1]) as u16,
            },
            pixels,
            within,
        }
    }
}

/// What is known of a file as the document names it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Known {
    /// Nothing yet.
    Nothing,
    /// That it cannot be shown.
    Text,
    /// That it does not answer: it is in [`Images::late`].
    Hangs,
    /// Which it is.
    File(Key),
}

/// An image file.
struct Image {
    shape: ImageShape,
    /// Its pictures, each for a room.
    pictures: Vec<(Room, Arc<Bitmap>)>,
    /// Whether the decoder refuses it.
    is_refused: bool,
}

impl Image {
    /// Its picture for `room`, if it is there.
    fn picture(&self, room: &Room) -> Option<&Arc<Bitmap>> {
        let mut pictures = self.pictures.iter();
        let found = pictures.find(|(of, _)| of.is_as(room));
        found.map(|(_, bitmap)| bitmap)
    }
}

/// A job that reads a [`Batch`].
struct Running {
    number: u64,
    batch: Claim,
}

/// An image that is to be read: its place among the images, its file, and what
/// is wanted of that.
pub(super) struct Missing {
    nth: usize,
    file: Arc<str>,
    wanted: Wanted,
}

/// What is `missing` that is read next: the sizes on the `screen`, with all
/// other sizes behind them, then the pictures there, the other sizes, and the
/// other pictures unless there `is_full`, which are one at a time. The nearest
/// are first. With them how many are on the screen.
fn next<'a>(missing: &'a [Missing], screen: &Screen, is_full: bool) -> (Vec<&'a Missing>, usize) {
    let far = |missing: &Missing| (screen.distance(missing.nth), missing.nth);
    let (mut sizes, pictures): (Vec<&Missing>, Vec<&Missing>) =
        missing.iter().partition(|m| m.wanted == Wanted::Size);
    sizes.sort_by_cached_key(|missing| far(missing));
    let mut taken = HashSet::new();
    sizes.retain(|missing| taken.insert(&missing.file));
    let on_screen = sizes.partition_point(|missing| far(missing).0 == 0);
    let picture = pictures.into_iter().min_by_key(|missing| far(missing));
    let picture = picture.filter(|picture| !is_full || far(picture).0 == 0);
    match picture {
        Some(picture) if on_screen == 0 && (sizes.is_empty() || far(picture).0 == 0) => {
            (vec![picture], 1)
        }
        _ => (sizes, on_screen),
    }
}

/// The images of one revision of a document.
pub(super) struct Images {
    /// Each in document order, with the file it names.
    places: Vec<(DrawnId, Arc<str>)>,
    names: HashMap<Arc<str>, Known>,
    files: HashMap<Key, Image>,
    root: Arc<Root>,
    /// `None` while no image is shown.
    frame: Option<Frame>,
    /// Whether so many reads hang that no more are begun.
    are_hung: bool,
    running: Option<Running>,
    /// The batches whose reader was left behind with a file.
    late: Vec<Claim>,
    /// Whether a bitmap that is shown somewhere was dropped for the limit.
    is_full: bool,
    /// Whether a job was not started, for the reader of another document.
    is_put_off: bool,
}

/// A bitmap that is over the limit.
pub(super) struct Over {
    of: Key,
    bitmap: Arc<Bitmap>,
    /// Whether an image shows it now.
    is_shown: bool,
}

impl Images {
    /// Those of `found`, with their files, in document order, of the document
    /// at `path`.
    pub(super) fn of(path: &str, found: Vec<(DrawnId, &str)>) -> Images {
        let mut names: HashMap<Arc<str>, Known> = HashMap::new();
        let places = found.into_iter().map(|(id, file)| {
            let name = names.get_key_value(file).map(|(name, _)| Arc::clone(name));
            let name = name.unwrap_or_else(|| {
                let name: Arc<str> = file.into();
                names.insert(Arc::clone(&name), Known::Nothing);
                name
            });
            (id, name)
        });
        Images {
            places: places.collect(),
            names,
            files: HashMap::new(),
            root: Arc::new(Root::new(path)),
            frame: None,
            are_hung: false,
            running: None,
            late: Vec::new(),
            is_full: false,
            is_put_off: false,
        }
    }

    /// The blocks they are in, in document order.
    pub(super) fn blocks(&self) -> impl Iterator<Item = &BlockId> {
        self.places.iter().map(|(id, _)| &id.block)
    }

    /// Whether the rooms are for `frame`, and it is known whether the reads
    /// `are_hung`.
    pub(super) fn are_for(&self, frame: Option<Frame>, are_hung: bool) -> bool {
        (self.frame, self.are_hung) == (frame, are_hung)
    }

    /// Has the rooms be for `frame`, or no image be shown, and none without a
    /// picture while the reads `are_hung`. What is not shown keeps its size alone.
    /// Returns the number of the job that is not wanted any more.
    pub(super) fn set(&mut self, frame: Option<Frame>, are_hung: bool) -> Option<u64> {
        self.is_full &= self.frame == frame;
        (self.frame, self.are_hung) = (frame, are_hung);
        if frame.is_none() {
            let images = self.files.values_mut();
            images.for_each(|image| image.pictures.clear());
        }
        let stopped = self.running.take_if(|_| frame.is_none());
        stopped.map(|running| running.number)
    }

    /// Takes over what `before` knows of each file that is named here too, with
    /// the job that reads one. What could not be shown is looked at again, and
    /// stays text while it is. `limit` is that of [`Images::over`]. Returns the
    /// number of the job if it reads none.
    pub(super) fn take_over(&mut self, mut before: Images, limit: usize) -> Option<u64> {
        let is_here = |file: &Arc<str>| self.names.contains_key(file);
        let reads_one = |running: &mut Running| running.batch.answers().any(|(f, ..)| is_here(f));
        self.running = before.running.take_if(reads_one);
        let late = before.late.into_iter();
        let is_late = |batch: &Claim| batch.hung().is_none_or(|n| is_here(batch.file(n)));
        self.late = late.filter(is_late).collect();
        for (name, known) in &mut self.names {
            *known = match before.names.remove(name) {
                Some(Known::File(key)) if !before.files[&key].is_refused => Known::File(key),
                Some(Known::Hangs) => Known::Hangs,
                _ => Known::Nothing,
            };
        }
        self.files = before.files;
        self.root = before.root;
        (self.frame, self.are_hung) = (before.frame, before.are_hung);
        self.forget_files();
        // With much of it gone there is room again.
        self.is_full = before.is_full && self.bytes() > limit / 2;
        before.running.map(|running| running.number)
    }

    /// The numbers of the jobs under way.
    pub(super) fn jobs(&self) -> impl Iterator<Item = u64> {
        self.running.iter().map(|running| running.number)
    }

    /// Whether a job reads one, or is to be started for one of those `missing`.
    pub(super) fn is_under_way(&self, missing: Option<&[Missing]>) -> bool {
        let is_to_be_read = |missing: &Missing| !self.is_full || missing.wanted == Wanted::Size;
        self.running.is_some()
            || self.is_put_off
            || missing.is_some_and(|missing| missing.iter().any(is_to_be_read))
    }

    fn bytes(&self) -> usize {
        let pictures = self.files.values().flat_map(|image| &image.pictures);
        pictures.map(|(_, bitmap)| bitmap.png.len()).sum()
    }

    /// The bitmaps over `limit`, in bytes, which those do not count for that are
    /// shown `on_screen` in their rooms among `rooms`.
    pub(super) fn over(
        &self,
        limit: usize,
        rooms: &BTreeMap<BlockId, usize>,
        on_screen: &[DrawnId],
    ) -> Vec<Over> {
        if self.bytes() <= limit {
            return Vec::new();
        }
        let screen = self.screen(on_screen);
        // Of each bitmap that is shown, by where it is kept.
        let mut distances: HashMap<*const Bitmap, usize> = HashMap::new();
        for (nth, (id, file)) in self.places.iter().enumerate() {
            let shown = self.shown(id, file, rooms);
            if let Some(bitmap) = shown.and_then(|(image, room)| image.picture(&room)) {
                let distance = distances.entry(Arc::as_ptr(bitmap)).or_insert(usize::MAX);
                *distance = screen.distance(nth).min(*distance);
            }
        }
        let bitmaps = self.files.iter().flat_map(|(key, image)| {
            let pictures = image.pictures.iter();
            pictures.map(move |(_, bitmap)| (key, bitmap))
        });
        let beside = bitmaps.map(|(key, bitmap)| {
            let distance = distances.get(&Arc::as_ptr(bitmap)).copied();
            (distance, key, bitmap)
        });
        let mut beside: Vec<_> = beside
            .filter(|(distance, ..)| *distance != Some(0))
            .collect();
        // Those that nothing shows are at the end, as the first to go.
        beside.sort_by_key(|(distance, ..)| distance.unwrap_or(usize::MAX));
        let mut kept = 0;
        let stays = beside.iter().take_while(|(.., bitmap)| {
            kept += bitmap.png.len();
            kept <= limit
        });
        let stays = stays.count();
        let over = beside[stays..].iter();
        over.map(|(distance, key, bitmap)| Over {
            of: (*key).clone(),
            bitmap: Arc::clone(bitmap),
            is_shown: distance.is_some(),
        })
        .collect()
    }

    /// Drops those bitmaps.
    pub(super) fn drop_those(&mut self, over: &[Over]) {
        for Over {
            of,
            bitmap,
            is_shown,
        } in over
        {
            if let Some(image) = self.files.get_mut(of) {
                image
                    .pictures
                    .retain(|(_, kept)| !Arc::ptr_eq(kept, bitmap));
            }
            self.is_full |= is_shown;
        }
    }

    /// Whether a read that hung has ended.
    pub(super) fn has_late(&self) -> bool {
        self.late.iter().any(|batch| batch.has_ended())
    }

    /// Takes what a job that has ended found, and what reads that hung did;
    /// `state` is that of a job.
    pub(super) fn settle(&mut self, state: impl Fn(u64) -> Option<State>) {
        let ended: Vec<Claim> = self.late.extract_if(.., |b| b.has_ended()).collect();
        for batch in &ended {
            // The rest of its files was left to another.
            let nth = batch.left_behind_at();
            match nth.and_then(|nth| batch.answers().nth(nth)) {
                Some((file, wanted, Some(found))) => self.keep(file, wanted, found.as_ref()),
                // It had not come to that one when it was left behind.
                Some((file, _, None)) => {
                    if let Some(known) = self.names.get_mut(file) {
                        *known = Known::Nothing;
                    }
                }
                None => {}
            }
        }
        let ended = |r: &mut Running| state(r.number) != Some(State::Running);
        if let Some(Running { number, batch }) = self.running.take_if(ended) {
            // What such a job did not come to is not started again and again.
            let given_up = matches!(state(number), Some(State::Cancelled | State::Error));
            for (file, wanted, found) in batch.answers() {
                match found {
                    Some(found) => self.keep(file, wanted, found.as_ref()),
                    None if given_up => self.keep(file, wanted, None),
                    None => {}
                }
            }
            if let Some(nth) = batch.hung()
                && let Some(known) = self.names.get_mut(batch.file(nth))
            {
                *known = Known::Hangs;
                self.late.push(batch);
            }
        }
        self.forget_files();
    }

    /// Keeps what was `found` of `file`, of which that was `wanted`.
    fn keep(&mut self, file: &str, wanted: &Wanted, found: Option<&Seen>) {
        let Some(known) = self.names.get_mut(file) else {
            return;
        };
        let Some(seen) = found else {
            *known = Known::Text;
            return;
        };
        *known = Known::File(seen.key.clone());
        let image = self.files.entry(seen.key.clone()).or_insert(Image {
            shape: seen.shape,
            pictures: Vec::new(),
            is_refused: false,
        });
        match (wanted, &seen.picture) {
            (Wanted::Picture { room, .. }, Some(Ok(bitmap))) => {
                image.pictures.retain(|(of, _)| !of.is_as(room));
                image.pictures.push((*room, Arc::clone(bitmap)));
            }
            (_, Some(Err(_))) => {
                image.pictures.clear();
                image.is_refused = true;
            }
            _ => {}
        }
    }

    /// Forgets the files that no name leads to, but for those that the decoder
    /// refuses: one that is looked at again is to have no room before it is
    /// refused again.
    fn forget_files(&mut self) {
        let named = self.names.values().filter_map(|known| match known {
            Known::File(key) => Some(key),
            _ => None,
        });
        let named: HashSet<&Key> = named.collect();
        let files = &mut self.files;
        files.retain(|key, image| image.is_refused || named.contains(key));
    }

    /// Adds to `drawn` the size of each image whose size is known, for its room
    /// among `rooms`. Returns those that are to be read, in document order.
    pub(super) fn look(
        &self,
        rooms: &BTreeMap<BlockId, usize>,
        drawn: &mut Vec<(DrawnId, layout::Drawing)>,
    ) -> Vec<Missing> {
        let mut missing = Vec::new();
        for (nth, (id, file)) in self.places.iter().enumerate() {
            let wanted = if let Some((image, room)) = self.shown(id, file, rooms) {
                drawn.push((id.clone(), layout::Drawing::Picture(room.cells)));
                if image.picture(&room).is_some() {
                    continue;
                }
                let shape = image.shape;
                Wanted::Picture { shape, room }
            } else if self.is_read() && self.names[file] == Known::Nothing {
                Wanted::Size
            } else {
                continue;
            };
            let file = Arc::clone(file);
            missing.push(Missing { nth, file, wanted });
        }
        missing
    }

    /// Whether files are read at all.
    fn is_read(&self) -> bool {
        self.frame.is_some() && !self.are_hung
    }

    /// Adds to `drawn` the size of each image of `now` whose size is known here,
    /// as [`look`](Images::look) finds it.
    pub(super) fn add_known(
        &self,
        now: &Images,
        rooms: &BTreeMap<BlockId, usize>,
        drawn: &mut layout::Drawings,
    ) {
        for (id, file) in &now.places {
            if let Some((_, room)) = self.shown(id, file, rooms) {
                drawn.insert(id.clone(), layout::Drawing::Picture(room.cells));
            }
        }
    }

    /// The bitmap of `id`, for its room among `rooms`, if it is there.
    pub(super) fn bitmap(
        &self,
        rooms: &BTreeMap<BlockId, usize>,
        id: &DrawnId,
    ) -> Option<Arc<Bitmap>> {
        let (image, room) = self.shown(id, self.file(id)?, rooms)?;
        image.picture(&room).cloned()
    }

    /// The file of the image `id`, if it is among them.
    fn file(&self, id: &DrawnId) -> Option<&Arc<str>> {
        let found = self.places.binary_search_by(|(of, _)| order(of, id));
        found.ok().map(|nth| &self.places[nth].1)
    }

    /// The image that `file` is and its room as `id`, in the block of that among
    /// `rooms`, if it has one.
    fn shown(
        &self,
        id: &DrawnId,
        file: &str,
        rooms: &BTreeMap<BlockId, usize>,
    ) -> Option<(&Image, Room)> {
        let Known::File(key) = self.names.get(file)? else {
            return None;
        };
        let cols = *rooms.get(&id.block)?;
        let image = self.files.get(key).filter(|image| !image.is_refused)?;
        let room = self.frame?.room(image.shape.size, cols);
        // Its room would be empty for as long as they hang.
        let has_room = !self.are_hung || image.picture(&room).is_some();
        has_room.then_some((image, room))
    }

    /// Whether it is known that the image `id` cannot be shown.
    pub(super) fn cannot_be_drawn(&self, id: &DrawnId) -> bool {
        // One that is not among them is one too many.
        let Some(file) = self.file(id).filter(|_| self.frame.is_some()) else {
            return true;
        };
        match &self.names[file] {
            Known::Nothing => self.are_hung,
            Known::Text | Known::Hangs => true,
            Known::File(key) => self.files[key].is_refused,
        }
    }

    /// Where `on_screen` is among them.
    pub(super) fn screen(&self, on_screen: &[DrawnId]) -> Screen {
        Screen::of(&self.places, on_screen)
    }

    /// Starts the job of what is wanted [`next`] of those `missing`, unless there
    /// is one, of this document or another. Whether it did.
    pub(super) fn begin(
        &mut self,
        missing: &[Missing],
        screen: &Screen,
        means: Means,
        readers: &mut Readers,
        jobs: &mut Jobs,
    ) -> bool {
        self.is_put_off = false;
        if self.running.is_some() {
            return false;
        }
        let (files, on_screen) = next(missing, screen, self.is_full);
        if files.is_empty() || !readers.has_room() {
            self.is_put_off = !files.is_empty();
            return false;
        }
        let wanted = files.iter().map(|m| (Arc::clone(&m.file), m.wanted));
        let wanted = wanted.collect();
        let batch = Arc::new(Batch::new(&self.root, wanted, on_screen, means, readers));
        let claim = batch.claim();
        let work: Work = Box::new(move |_| {
            batch.attend();
            Ok(Value::Null)
        });
        let job = jobs.spawn_own(COMMAND, work);
        self.running = Some(Running {
            number: number(&job.job).expect("a job's id has a number"),
            batch: claim,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FILE: &str = "a.png";

    /// The images of a document with one, and the job that is to read its size,
    /// of which nobody has started the thread.
    fn read_by_none() -> (Images, Arc<Batch>) {
        let mut images = Images::of("/nowhere/a.md", vec![("b1".into(), FILE)]);
        let means = Means {
            hold: None,
            patience: Duration::ZERO,
            wake: Arc::new(|| {}),
        };
        let files = vec![(FILE.into(), Wanted::Size)];
        let batch = Batch::new(&images.root, files, 1, means, &mut Readers::default());
        let batch = Arc::new(batch);
        images.running = Some(Running {
            number: 1,
            batch: batch.claim(),
        });
        (images, batch)
    }

    /// After Ctrl-Z the time is over at once, whatever the reader was about.
    #[test]
    fn a_reader_left_behind_after_its_last_file_hangs_at_none() {
        let (mut images, batch) = read_by_none();
        batch.leave_behind(1);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE], Known::Nothing);
        assert!(images.late.is_empty());
    }

    /// It ended when it was given up on, before the loop has turned.
    #[test]
    fn a_reader_that_has_ended_leaves_no_file_that_hangs() {
        let (mut images, batch) = read_by_none();
        batch.end();
        batch.leave_behind(0);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE], Known::Nothing);
        assert!(images.late.is_empty());
    }

    #[test]
    fn a_file_that_the_reader_left_behind_did_not_come_to_is_read_again() {
        let (mut images, batch) = read_by_none();
        batch.leave_behind(0);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE], Known::Hangs);
        batch.end();
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE], Known::Nothing);
    }
}
