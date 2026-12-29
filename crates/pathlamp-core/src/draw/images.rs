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
//! **By file.** What is known is known of a file with its stamp ([`Key`]), under
//! whatever names the document has it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use pathlamp_draw::{CellPixels, MAX_BITMAP_SIDE, fitted};
use pathlamp_fs::ImageShape;
use pathlamp_layout::{self as layout, BlockId, DrawnId, PictureSize};
use serde_json::Value;

use super::COMMAND;
use super::formulas::{Screen, order};
use super::image_reader::{Batch, Hold, Key, Root};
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

impl Frame {
    /// The room of an image of `size` pixels where a picture has `cols`
    /// columns.
    fn room(self, size: (u32, u32), cols: usize) -> PictureSize {
        let cell = [self.cell.width, self.cell.height].map(|side| u32::from(side).max(1));
        let most = |cells: usize, cell: u32| {
            let cells = cells.clamp(1, usize::from(PictureSize::MOST));
            (cells as u32 * cell).min(MAX_BITMAP_SIDE)
        };
        let rows = usize::from(self.rows) * 3 / 4;
        let (width, height) = fitted(size, (most(cols, cell[0]), most(rows, cell[1])));
        // No more than the most there are, which is a `u16`.
        PictureSize {
            cols: width.div_ceil(cell[0]) as u16,
            rows: height.div_ceil(cell[1]) as u16,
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

/// An image file.
struct Image {
    shape: ImageShape,
}

/// A job that reads a [`Batch`].
struct Running {
    number: u64,
    batch: Arc<Batch>,
}

/// An image that is to be read: its place among the images, and its file.
pub(super) struct Missing {
    nth: usize,
    file: Arc<str>,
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
    running: Option<Running>,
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
            running: None,
        }
    }

    /// The blocks they are in, in document order.
    pub(super) fn blocks(&self) -> impl Iterator<Item = &BlockId> {
        self.places.iter().map(|(id, _)| &id.block)
    }

    pub(super) fn frame(&self) -> Option<Frame> {
        self.frame
    }

    /// Has the rooms be for `frame`, or no image be shown. Returns the number of
    /// the job that is not wanted any more.
    pub(super) fn set_frame(&mut self, frame: Option<Frame>) -> Option<u64> {
        self.frame = frame;
        let stopped = self.running.take_if(|_| frame.is_none());
        stopped.map(|running| running.number)
    }

    /// Takes over what `before` knows of each file that is named here too, with
    /// the job that reads one. What could not be shown is looked at again.
    /// Returns the number of the job if it reads none.
    pub(super) fn take_over(&mut self, mut before: Images) -> Option<u64> {
        for (name, known) in &mut self.names {
            if let Some(Known::File(key)) = before.names.remove(name) {
                *known = Known::File(key);
            }
        }
        self.files = before.files;
        self.root = before.root;
        self.frame = before.frame;
        let is_here = |running: &mut Running| {
            let mut files = running.batch.files.iter();
            files.any(|file| self.names.contains_key(file))
        };
        self.running = before.running.take_if(is_here);
        self.forget_files();
        before.running.map(|running| running.number)
    }

    /// The numbers of the jobs under way.
    pub(super) fn jobs(&self) -> impl Iterator<Item = u64> {
        self.running.iter().map(|running| running.number)
    }

    /// Whether a job reads one, or is to be started for one of those `missing`.
    pub(super) fn is_under_way(&self, missing: Option<&[Missing]>) -> bool {
        self.running.is_some() || missing.is_some_and(|missing| !missing.is_empty())
    }

    /// Takes what a job that has ended found; `state` is that of a job.
    pub(super) fn settle(&mut self, state: impl Fn(u64) -> Option<State>) {
        let ended = |r: &mut Running| state(r.number) != Some(State::Running);
        let Some(Running { number, batch }) = self.running.take_if(ended) else {
            return;
        };
        // What such a job did not come to is not started again and again.
        let given_up = matches!(state(number), Some(State::Cancelled | State::Error));
        for (file, found) in batch.files.iter().zip(&batch.found) {
            let Some(known) = self.names.get_mut(file) else {
                continue;
            };
            match found.get() {
                Some(Some(seen)) => {
                    *known = Known::File(seen.key.clone());
                    let image = Image { shape: seen.shape };
                    self.files.entry(seen.key.clone()).or_insert(image);
                }
                Some(None) => *known = Known::Text,
                None if given_up => *known = Known::Text,
                None => {}
            }
        }
        self.forget_files();
    }

    /// Forgets the files that no name leads to.
    fn forget_files(&mut self) {
        let named = self.names.values().filter_map(|known| match known {
            Known::File(key) => Some(key),
            _ => None,
        });
        let named: HashSet<&Key> = named.collect();
        self.files.retain(|key, _| named.contains(key));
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
            if let Some(room) = self.room(id, file, rooms) {
                drawn.push((id.clone(), layout::Drawing::Picture(room)));
            } else if self.frame.is_some() && self.names[file] == Known::Nothing {
                let file = Arc::clone(file);
                missing.push(Missing { nth, file });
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
            if let Some(room) = self.room(id, file, rooms) {
                drawn.insert(id.clone(), layout::Drawing::Picture(room));
            }
        }
    }

    /// The room of `id`, an image of `file`, in its block among `rooms`, if it
    /// has one.
    fn room(
        &self,
        id: &DrawnId,
        file: &str,
        rooms: &BTreeMap<BlockId, usize>,
    ) -> Option<PictureSize> {
        let Known::File(key) = self.names.get(file)? else {
            return None;
        };
        let cols = *rooms.get(&id.block)?;
        Some(self.frame?.room(self.files[key].shape.size, cols))
    }

    /// Whether it is known that the image `id` cannot be shown.
    pub(super) fn cannot_be_drawn(&self, id: &DrawnId) -> bool {
        let found = self.places.binary_search_by(|(of, _)| order(of, id));
        // One that is not among them is one too many.
        let Ok(nth) = found else { return true };
        self.frame.is_none() || self.names[&self.places[nth].1] == Known::Text
    }

    /// Where `on_screen` is among them.
    pub(super) fn screen(&self, on_screen: &[DrawnId]) -> Screen {
        Screen::of(&self.places, on_screen)
    }

    /// Starts the job of those `missing`, those nearest to the `screen` first,
    /// unless there is one. Whether it did.
    pub(super) fn begin(
        &mut self,
        missing: &[Missing],
        screen: &Screen,
        hold: Option<Hold>,
        jobs: &mut Jobs,
    ) -> bool {
        if self.running.is_some() || missing.is_empty() {
            return false;
        }
        let mut nearest: Vec<_> = missing
            .iter()
            .map(|m| (screen.distance(m.nth), m))
            .collect();
        nearest.sort_by_key(|(distance, missing)| (*distance, missing.nth));
        let mut taken = HashSet::new();
        nearest.retain(|(_, missing)| taken.insert(&missing.file));
        let batch = Arc::new(Batch {
            root: Arc::clone(&self.root),
            hold,
            on_screen: nearest.partition_point(|(distance, _)| *distance == 0),
            found: nearest.iter().map(|_| OnceLock::new()).collect(),
            files: nearest.iter().map(|(_, m)| Arc::clone(&m.file)).collect(),
        });
        let reads = Arc::clone(&batch);
        let work: Work = Box::new(move |worker| {
            reads.read(&worker.cancelled());
            Ok(Value::Null)
        });
        let job = jobs.spawn_own(COMMAND, work);
        self.running = Some(Running {
            number: number(&job.job).expect("a job's id has a number"),
            batch,
        });
        true
    }
}
