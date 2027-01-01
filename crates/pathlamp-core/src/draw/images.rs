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
//! does, unless its picture is there already, and the others go on
//! ([`super::image_reader`]). When too many hang, all that has no picture is
//! text until one of them answers.
//!
//! **A reload looks again.** Each file that is known is looked at once more, when
//! all others are known, and what a job saw before the reload does not count as
//! that look. One that is the same stays as it is. One that has changed and is on
//! the screen is shown as it was until the new picture is there, with its new
//! size; those beside the screen take their new sizes together, since each time
//! is a layout. A file that is another at each look is text after
//! [`MOST_CHANGES`].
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
use super::image_reader::{Batch, Blocked, Claim, Key, Means, Readers, Root, Seen, Wanted};
use crate::jobs::{Jobs, State, Work, number};

/// The most images of a document that are looked for.
pub(super) const MOST_IMAGES: usize = 1_000;

/// How often in a row a file may be another than it was when it was looked at
/// last.
const MOST_CHANGES: u8 = 3;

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
    /// The size of a cell in pixels.
    pub(super) cell: (u32, u32),
}

impl Room {
    /// Whether an image has the same bitmap in `other`: what is clear of it
    /// depends on the cell.
    fn is_as(&self, other: &Room) -> bool {
        let of = |room: &Room| (room.cells, room.pixels, room.cell);
        of(self) == of(other)
    }
}

impl Frame {
    /// The room of an image of `size` pixels where a picture has `cols`
    /// columns.
    pub(super) fn room(self, size: (u32, u32), cols: usize) -> Room {
        let cell = [self.cell.width, self.cell.height].map(|side| u32::from(side).max(1));
        let most = |cells: usize, cell: u32| {
            let cells = cells.clamp(1, usize::from(PictureSize::MOST));
            (cells as u32 * cell).min(MAX_BITMAP_SIDE)
        };
        let rows = usize::from(self.rows) * 3 / 4;
        let within = (most(cols, cell[0]), most(rows, cell[1]));
        let pixels = fitted(size, within, cell.into());
        Room {
            // No more than the most there are, which is a `u16`.
            cells: PictureSize {
                cols: pixels.0.div_ceil(cell[0]) as u16,
                rows: pixels.1.div_ceil(cell[1]) as u16,
            },
            pixels,
            within,
            cell: cell.into(),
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
    /// Which it is.
    File(Key),
}

/// A file as the document names it.
#[derive(Debug)]
struct Name {
    known: Known,
    /// The one that has taken its place, until there is a picture of that or
    /// this is not on the screen.
    next: Option<Key>,
    /// Whether it was known before a reload and is to be looked at again.
    is_old: bool,
    /// How often in a row it was another when it was to be decoded.
    changes: u8,
}

impl Name {
    fn of(known: Known) -> Name {
        Name {
            known,
            next: None,
            is_old: false,
            changes: 0,
        }
    }

    /// Has it lead to the file that has taken the place of its own.
    fn renew(&mut self) {
        if let Some(next) = self.next.take() {
            self.known = Known::File(next);
        }
    }

    /// The files it leads to.
    fn keys(&self) -> impl Iterator<Item = &Key> {
        let known = match &self.known {
            Known::File(key) => Some(key),
            _ => None,
        };
        known.into_iter().chain(&self.next)
    }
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
    /// Whether the decoder has said what it is.
    fn is_decoded(&self) -> bool {
        self.is_refused || !self.pictures.is_empty()
    }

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
    read: Read,
}

/// What is read by a thread, and maybe was before the document was reloaded.
struct Read {
    batch: Claim,
    is_stale: bool,
}

impl Read {
    fn of(batch: &Arc<Batch>) -> Read {
        Read {
            batch: batch.claim(),
            is_stale: false,
        }
    }
}

/// An image that is to be read: its place among the images, its file, and what
/// is wanted of that.
pub(super) struct Missing {
    nth: usize,
    file: Arc<str>,
    wanted: Wanted,
    /// Whether it is known, and only looked at again.
    is_known: bool,
}

/// What is `missing` that is read next: the sizes on the `screen`, with all
/// other sizes behind them and then those of files that are known, then the
/// pictures there, the other sizes, and the other pictures unless there
/// `is_full`, which are one at a time. The nearest are first. With them how many
/// are on the screen and not known.
fn next<'a>(missing: &'a [Missing], screen: &Screen, is_full: bool) -> (Vec<&'a Missing>, usize) {
    let far = |missing: &Missing| (screen.distance(missing.nth), missing.nth);
    let (mut sizes, pictures): (Vec<&Missing>, Vec<&Missing>) =
        missing.iter().partition(|m| m.wanted == Wanted::Size);
    sizes.sort_by_cached_key(|missing| (missing.is_known, far(missing)));
    let mut taken = HashSet::new();
    sizes.retain(|missing| taken.insert(&missing.file));
    let on_screen = sizes.partition_point(|m| !m.is_known && far(m).0 == 0);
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
    names: HashMap<Arc<str>, Name>,
    files: HashMap<Key, Image>,
    root: Arc<Root>,
    /// `None` while no image is shown.
    frame: Option<Frame>,
    /// The files that hang, or all while too many do.
    blocked: Blocked,
    running: Option<Running>,
    /// The batches whose reader was left behind with a file.
    late: Vec<Read>,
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
        let mut names: HashMap<Arc<str>, Name> = HashMap::new();
        let places = found.into_iter().map(|(id, file)| {
            let name = names.get_key_value(file).map(|(name, _)| Arc::clone(name));
            let name = name.unwrap_or_else(|| {
                let name: Arc<str> = file.into();
                names.insert(Arc::clone(&name), Name::of(Known::Nothing));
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
            blocked: Blocked::default(),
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

    /// Whether the rooms are for `frame`, and these files `blocked`.
    pub(super) fn are_for(&self, frame: Option<Frame>, blocked: &Blocked) -> bool {
        self.frame == frame && self.blocked == *blocked
    }

    /// Has the rooms be for `frame`, or no image be shown, and none without a
    /// picture whose file is `blocked`. What is not shown keeps its size alone.
    /// Returns the number of the job that is not wanted any more.
    pub(super) fn set(&mut self, frame: Option<Frame>, blocked: Blocked) -> Option<u64> {
        self.is_full &= self.frame == frame;
        (self.frame, self.blocked) = (frame, blocked);
        if frame.is_none() {
            let images = self.files.values_mut();
            images.for_each(|image| image.pictures.clear());
        }
        let stopped = self.running.take_if(|_| frame.is_none());
        stopped.map(|running| running.number)
    }

    /// Takes over what `before` knows of each file that is named here too, with
    /// the job that reads one. What could not be shown is looked at again, and
    /// stays text while it is; and so is all else, and stays what it is. `limit`
    /// is that of [`Images::over`]. Returns the number of the job if it reads
    /// none.
    pub(super) fn take_over(&mut self, mut before: Images, limit: usize) -> Option<u64> {
        let is_here = |file: &Arc<str>| self.names.contains_key(file);
        let reads_one = |r: &mut Running| r.read.batch.answers().any(|(f, ..)| is_here(f));
        self.running = before.running.take_if(reads_one);
        let late = before.late.into_iter();
        let is_late = |read: &Read| (read.batch.hung()).is_none_or(|n| is_here(read.batch.file(n)));
        self.late = late.filter(is_late).collect();
        let running = self.running.iter_mut().map(|running| &mut running.read);
        for read in running.chain(&mut self.late) {
            read.is_stale = true;
        }
        for (name, now) in &mut self.names {
            let Some(old) = before.names.remove(name) else {
                continue;
            };
            if matches!(&old.known, Known::File(key) if !before.files[key].is_refused) {
                *now = Name {
                    is_old: true,
                    changes: 0,
                    ..old
                };
            }
        }
        self.files = before.files;
        // The document may have been away when it was found out.
        if !before.root.is_nowhere() {
            self.root = before.root;
        }
        (self.frame, self.blocked) = (before.frame, before.blocked);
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
        self.late.iter().any(|read| read.batch.has_ended())
    }

    /// Takes what a job that has ended found, and what reads that hung did;
    /// `state` is that of a job.
    pub(super) fn settle(&mut self, state: impl Fn(u64) -> Option<State>) {
        let ended = |r: &mut Running| state(r.number) != Some(State::Running);
        if let Some(Running { number, read }) = self.running.take_if(ended) {
            // What such a job did not come to is not started again and again.
            let given_up = matches!(state(number), Some(State::Cancelled | State::Error));
            for (file, wanted, found) in read.batch.answers() {
                match found {
                    Some(found) => self.take(file, wanted, found.as_ref(), read.is_stale),
                    None if given_up => self.give_up(file, wanted),
                    None => {}
                }
            }
            if read.batch.hung().is_some() {
                self.late.push(read);
            }
        }
        // Also of the one that has just come here: nobody would tell of it.
        let has_ended = |read: &mut Read| read.batch.has_ended();
        let ended: Vec<Read> = self.late.extract_if(.., has_ended).collect();
        for Read { batch, is_stale } in &ended {
            // The rest of its files was left to another.
            let nth = batch.left_behind_at();
            let answer = nth.and_then(|nth| batch.answers().nth(nth));
            if let Some((file, wanted, Some(found))) = answer {
                self.take(file, wanted, found.as_ref(), *is_stale);
            }
        }
        self.renew();
        self.forget_files();
    }

    /// That was `wanted` of `file`, and is not read again.
    fn give_up(&mut self, file: &str, wanted: &Wanted) {
        let Some(name) = self.names.get_mut(file) else {
            return;
        };
        if name.is_old && *wanted == Wanted::Size {
            name.is_old = false;
        } else {
            *name = Name::of(Known::Text);
        }
    }

    /// Takes what was `found` of `file`, of which that was `wanted`. If it
    /// `is_stale`, it was before a reload, and the file is still to be looked at
    /// for that: whether it is there is not known from this.
    fn take(&mut self, file: &str, wanted: &Wanted, found: Option<&Seen>, is_stale: bool) {
        if found.is_some() || !is_stale {
            self.keep(file, wanted, found);
        }
        let name = self.names.get_mut(file).filter(|_| is_stale);
        if let Some(name) = name {
            match name.known {
                Known::File(_) => name.is_old = true,
                _ => *name = Name::of(Known::Nothing),
            }
        }
    }

    /// Has every name lead to the file that has taken the place of its own, if
    /// there is something to show of that: it may have come by another name.
    fn renew(&mut self) {
        for name in self.names.values_mut() {
            let next = name.next.as_ref().map(|key| &self.files[key]);
            if next.is_some_and(Image::is_decoded) {
                name.renew();
            }
        }
    }

    /// The names whose file another has taken the place of, and that are nowhere
    /// `on_screen`.
    pub(super) fn new_beside(&self, on_screen: &[DrawnId]) -> HashSet<Arc<str>> {
        let is_new = |name: &Name| name.next.is_some();
        if !self.names.values().any(is_new) {
            return HashSet::new();
        }
        let screen = self.screen(on_screen);
        let (mut new, mut seen) = (HashSet::new(), HashSet::new());
        for (nth, (_, file)) in self.places.iter().enumerate() {
            if screen.distance(nth) == 0 {
                seen.insert(file);
            } else if is_new(&self.names[file]) {
                new.insert(file);
            }
        }
        new.difference(&seen).map(|file| Arc::clone(file)).collect()
    }

    /// Has the names among `files` show the new ones, with an empty room until
    /// there is a picture.
    pub(super) fn renew_those(&mut self, files: &HashSet<Arc<str>>) {
        let names = self.names.iter_mut();
        let those = names.filter(|(file, _)| files.contains(*file));
        those.for_each(|(_, name)| name.renew());
    }

    /// Keeps what was `found` of `file`, of which that was `wanted`.
    fn keep(&mut self, file: &str, wanted: &Wanted, found: Option<&Seen>) {
        let Some(name) = self.names.get_mut(file) else {
            return;
        };
        let Some(seen) = found else {
            *name = Name::of(Known::Text);
            return;
        };
        let is_another = !name.keys().any(|key| *key == seen.key);
        // Written twice within the time that a stamp can tell, it has two shapes.
        if (self.files.get(&seen.key)).is_some_and(|image| image.shape != seen.shape) {
            self.files.remove(&seen.key);
        }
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
        match (wanted, &seen.picture) {
            (Wanted::Size, _) => name.is_old = false,
            (_, Some(_)) if !is_another => name.changes = 0,
            _ => name.changes += 1,
        }
        if name.changes >= MOST_CHANGES {
            *name = Name::of(Known::Text);
            return;
        }
        let is_shown = image.is_decoded();
        let has_picture = |key: &Key| {
            let old = self.files.get(key);
            *key != seen.key && old.is_some_and(|old| !old.pictures.is_empty())
        };
        // The old one is shown until there is something to show of the new one.
        if !is_shown && matches!(&name.known, Known::File(old) if has_picture(old)) {
            name.next = Some(seen.key.clone());
        } else {
            name.known = Known::File(seen.key.clone());
            name.next = None;
        }
    }

    /// Forgets the files that no name leads to, but for those that the decoder
    /// refuses: one that is looked at again is to have no room before it is
    /// refused again.
    fn forget_files(&mut self) {
        let named: HashSet<&Key> = self.names.values().flat_map(Name::keys).collect();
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
            let shown = self.shown(id, file, rooms);
            if let Some((_, room)) = shown {
                drawn.push((id.clone(), layout::Drawing::Picture(room.cells)));
            }
            if self.frame.is_none() || self.blocked.has(file) {
                continue;
            }
            let name = &self.names[file];
            let mut read = |wanted, is_known| {
                missing.push(Missing {
                    nth,
                    file: Arc::clone(file),
                    wanted,
                    is_known,
                });
            };
            if name.is_old || name.known == Known::Nothing {
                read(Wanted::Size, name.is_old);
            }
            let next = name.next.as_ref().and_then(|key| self.room(id, key, rooms));
            if let Some((image, room)) = next.or(shown)
                && image.picture(&room).is_none()
            {
                let shape = image.shape;
                read(Wanted::Picture { shape, room }, false);
            }
        }
        missing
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
        let name = self.names.get(file)?;
        let known = match &name.known {
            Known::File(key) => self.room(id, key, rooms),
            _ => return None,
        };
        let has_picture = |(image, room): &(&Image, Room)| image.picture(room).is_some();
        let next = || name.next.as_ref().and_then(|key| self.room(id, key, rooms));
        // The old one has nothing more to show here.
        let shown = known.filter(has_picture).or_else(next).or(known)?;
        // Its room would be empty for as long as its file hangs.
        (has_picture(&shown) || !self.blocked.has(file)).then_some(shown)
    }

    /// The image that `key` is, and its room as `id`, unless it is refused.
    fn room(
        &self,
        id: &DrawnId,
        key: &Key,
        rooms: &BTreeMap<BlockId, usize>,
    ) -> Option<(&Image, Room)> {
        let cols = *rooms.get(&id.block)?;
        let image = self.files.get(key).filter(|image| !image.is_refused)?;
        Some((image, self.frame?.room(image.shape.size, cols)))
    }

    /// Whether it is known that the image `id` cannot be shown, as long as its
    /// file hangs or for ever; its room is among `rooms`.
    pub(super) fn cannot_be_drawn(
        &self,
        id: &DrawnId,
        rooms: Option<&BTreeMap<BlockId, usize>>,
    ) -> bool {
        // One that is not among them is one too many.
        let Some(file) = self.file(id).filter(|_| self.frame.is_some()) else {
            return true;
        };
        let is_shown = || rooms.is_some_and(|rooms| self.shown(id, file, rooms).is_some());
        match &self.names[file].known {
            Known::Text => true,
            Known::File(key) if self.files[key].is_refused => true,
            _ => self.blocked.has(file) && !is_shown(),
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
        if files.is_empty() {
            // It has come to rest: what changes from now on is counted anew.
            self.names.values_mut().for_each(|name| name.changes = 0);
        }
        if files.is_empty() || !readers.has_room() {
            self.is_put_off = !files.is_empty();
            return false;
        }
        let wanted = files.iter().map(|m| (Arc::clone(&m.file), m.wanted));
        let wanted = wanted.collect();
        let batch = Arc::new(Batch::new(&self.root, wanted, on_screen, means, readers));
        let read = Read::of(&batch);
        let work: Work = Box::new(move |_| {
            batch.attend();
            Ok(Value::Null)
        });
        let job = jobs.spawn_own(COMMAND, work);
        self.running = Some(Running {
            number: number(&job.job).expect("a job's id has a number"),
            read,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pathlamp_platform::sight::Sight;

    use super::*;

    const FILE: &str = "a.png";

    fn batch(images: &Images, readers: &mut Readers) -> Arc<Batch> {
        let means = Means {
            sight: Sight::default(),
            hold: None,
            patience: Duration::from_secs(60),
            wake: Arc::new(|| {}),
        };
        let files = vec![(FILE.into(), Wanted::Size)];
        Arc::new(Batch::new(&images.root, files, 1, means, readers))
    }

    /// The images of a document with one, and the job that is to read its size,
    /// of which nobody has started the thread.
    fn read_by_none() -> (Images, Arc<Batch>) {
        let mut images = Images::of("/nowhere/a.md", vec![("b1".into(), FILE)]);
        let batch = batch(&images, &mut Readers::default());
        images.running = Some(Running {
            number: 1,
            read: Read::of(&batch),
        });
        (images, batch)
    }

    /// After Ctrl-Z the time is over at once, whatever the reader was about.
    #[test]
    fn a_reader_left_behind_after_its_last_file_hangs_at_none() {
        let (mut images, batch) = read_by_none();
        batch.leave_behind(1);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE].known, Known::Nothing);
        assert!(images.late.is_empty());
    }

    /// The bitmaps of a long session would come to be many.
    #[test]
    fn a_file_that_no_name_leads_to_is_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let png = include_bytes!("../../../pathlamp-draw/tests/images/colour.jpg");
        std::fs::write(dir.path().join(FILE), png).unwrap();
        std::fs::write(dir.path().join("a.md"), "").unwrap();
        let path = dir.path().join("a.md");
        let path = path.to_str().unwrap();
        let mut images = Images::of(path, vec![("b1".into(), FILE)]);
        let batch = batch(&images, &mut Readers::default());
        images.running = Some(Running {
            number: 1,
            read: Read::of(&batch),
        });
        batch.attend();
        images.settle(|_| Some(State::Done));
        assert_eq!(images.files.len(), 1);
        let mut now = Images::of(path, vec![("b1".into(), "other.png")]);
        now.take_over(images, 0);
        assert!(now.files.is_empty());
    }

    /// Where the files of a document may be is found out on its own disk, and
    /// that may hang: then none of its files can be read, and those of others.
    #[test]
    fn a_document_whose_root_hangs_has_all_its_files_blocked() {
        let images = Images::of("/nowhere/a.md", vec![("b1".into(), FILE)]);
        let mut readers = Readers::default();
        let batch = batch(&images, &mut readers);
        assert!(!readers.hanging().of("/nowhere/a.md").has("b.png"));
        batch.leave_behind(0);
        assert!(readers.hanging().of("/nowhere/a.md").has("b.png"));
        assert!(!readers.hanging().of("/nowhere/b.md").has(FILE));
        assert!(readers.has_room());
        batch.end();
        assert!(!readers.hanging().of("/nowhere/a.md").has(FILE));
    }

    /// It ended when it was given up on, before the loop has turned.
    #[test]
    fn a_reader_that_has_ended_leaves_no_file_that_hangs() {
        let (mut images, batch) = read_by_none();
        batch.end();
        batch.leave_behind(0);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE].known, Known::Nothing);
        assert!(images.late.is_empty());
    }

    #[test]
    fn a_file_that_the_reader_left_behind_did_not_come_to_is_read_again() {
        let (mut images, batch) = read_by_none();
        batch.leave_behind(0);
        images.settle(|_| Some(State::Done));
        assert_eq!(images.late.len(), 1);
        batch.end();
        images.settle(|_| Some(State::Done));
        assert_eq!(images.names[FILE].known, Known::Nothing);
    }
}
