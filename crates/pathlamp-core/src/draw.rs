//! The drawings of a document (`doc.draw`, `view.draw`): its diagrams, the
//! code blocks in the language [`LANGUAGE`], as rows of text
//! ([`pathlamp_draw::mermaid_text`]), and for a client that shows pictures
//! its formulas, blocks and those in a text, as bitmaps ([`formulas`]), and its
//! images, if that client says how high the area is that it shows them in
//! ([`images`]). What follows is of the diagrams.
//!
//! **Always a job.** A hard diagram takes many frames, and nothing says
//! beforehand which is one. A command and a client get their drawings
//! from the same worker and the same store, [`Drawings`]: one answer (a
//! drawing, or why there is none) for a source text in a document at a
//! width and with a glyph set. A command always starts a job, one that has
//! nothing to draw when the answer is known. A client asks for what there
//! is ([`Drawings::of_view`]), which starts the jobs that are missing, and
//! asks again when a job has ended.
//!
//! **Of a text, not of a block.** The blocks of a document with the same
//! source share its answers, and a reload keeps those of the texts that
//! are still there, wherever they have moved, with the jobs making them:
//! a file that is saved again and again does not flicker. Which block has
//! which text is found out once for a revision. A job names the block it
//! was started for, so two blocks have two jobs; they share the
//! [`OnceLock`] of the answer, and the drawing is made once.
//!
//! **What a job tells.** That of a command tells the rows as JSON, which take
//! many times the memory of the drawing. A client's own names its block and no
//! more: the client takes its drawing from the answer. So no command is given such a job: while one is
//! under way, a command has a job of its own, which waits for the same answer
//! and tells it. Which of the two a job is, is settled when it is started.
//!
//! **What a client starts.** At most one drawing of a text is under way,
//! whoever started it, and [`MAX_RUNNING`] of all: a drawing cannot be
//! stopped halfway, so of the widths a window is dragged over only the
//! first and the last are drawn. A block that does not fit its frame
//! ([`NotDrawn::TooNarrow`]) is drawn at the width it needs.
//!
//! **What ends an answer.** Closing the document drops all of its answers
//! and cancels its jobs; a reload does so to the texts that are gone. A
//! text keeps the answers of the last [`KEPT`] sizes it was asked for at,
//! as many for each of its blocks.
//!
//! **A limit in bytes.** The drawings that are kept of a document have one, and
//! each of them has one ([`limit`]). A block whose drawing is dropped for it is
//! its source, for the client; a command has it drawn again.
//!
//! **Made once for all who ask.** The drawings that a client is given are the
//! same ones until something in them changes ([`kept`]).
//!
//! **Formulas are kept by themselves.** So one is never taken for a diagram
//! with the same text. `doc.draw` of a `math` block gives its SVG, which no
//! client asks for: it has a job of its own ([`start_formula`]) and its answer
//! is not kept.
//!
//! **Images are files.** They are read by one thread of their own, which is none
//! of the [`MAX_RUNNING`], and a read that hangs holds up nothing here
//! ([`image_reader`]). With `view.images` or `view.draw` off none is looked at.

mod formulas;
mod image_reader;
mod images;
mod kept;
mod limit;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use pathlamp_command::Registry;
use pathlamp_draw::{
    Bitmap, Glyphs, NotDrawn, PictureLook, Role, TextDrawing, formula_svg, mermaid_text,
};
use pathlamp_layout::{
    self as layout, BlockId, DrawnId, Formula, Image, LayoutOptions, PictureSize, code_lines,
    code_rooms, formulas_in, images_in, images_within,
};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind};
use pathlamp_platform::sight::Sight;
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use serde_json::{Value, json};

use self::formulas::{Formulas, Screen};
use self::image_reader::{Hanging, Means, Readers};
use self::images::{Frame, Images, MOST_IMAGES};
use self::kept::Kept;
use self::limit::{Limits, bytes};
use crate::commands::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs, State, Work, number};

/// The command of the jobs, also of those a client starts.
const COMMAND: &str = "doc.draw";

/// The language of the code blocks that are diagrams.
const LANGUAGE: &str = "mermaid";

/// How many threads of all documents draw before a client starts no more,
/// those of cancelled jobs included: they run to the end of their drawing.
const MAX_RUNNING: usize = 4;

/// The most bytes of pictures that are kept for a document beside those on the
/// screen.
const MOST_PICTURES: usize = 32_000_000;

/// The same for the bitmaps of its images.
const MOST_IMAGE_BYTES: usize = 32_000_000;

/// How many answers are kept of a text for each block that has it.
const KEPT: usize = 8;

/// What a worker calls before it draws; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The size of the picture of the formula in TeX, if there is one: what a
/// test gives in the place of whoever draws formulas.
type Pictures = Arc<dyn Fn(&str) -> Option<PictureSize> + Send + Sync>;

/// The pictures that a test gives. With any the core draws no formula itself.
#[derive(Default)]
struct Given {
    in_rooms: Option<Pictures>,
    /// Those of the formulas within a line of text.
    in_lines: Option<Pictures>,
}

impl Given {
    fn is_none(&self) -> bool {
        self.in_rooms.is_none() && self.in_lines.is_none()
    }

    /// Those of the formulas in such a `place`.
    fn of(&self, place: Place) -> Option<&Pictures> {
        match place {
            Place::Room => self.in_rooms.as_ref(),
            Place::InLine => self.in_lines.as_ref(),
        }
    }

    /// Has `drawn` those of the `formulas` of a document.
    fn add(&self, formulas: &Formulas, drawn: &mut layout::Drawings) {
        for place in [Place::Room, Place::InLine] {
            let Some(given) = self.of(place) else {
                continue;
            };
            for (id, tex) in formulas.those(place) {
                if let Some(size) = given(tex) {
                    drawn.insert(id.clone(), layout::Drawing::Picture(size));
                }
            }
        }
    }
}

/// What the reader of a document's images begins to do with a file. Not part of
/// the command API.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageStep {
    /// To find out its size.
    Size,
    /// To decode it.
    Picture,
}

/// What a worker has while it draws: the hook to call first, and what its
/// thread is counted by.
#[derive(Clone)]
struct Begin {
    hold: Option<Hold>,
    thread: Arc<()>,
}

/// A drawing, or why there is none.
type Answer = Result<Arc<TextDrawing>, NotDrawn>;

/// What is kept of an answer.
enum Known {
    Drawn {
        drawing: Arc<TextDrawing>,
        /// What it takes ([`bytes`]).
        bytes: usize,
    },
    /// A drawing of so many bytes that was dropped for the [`Limits`].
    Dropped {
        bytes: usize,
        /// Whether it is left so until the reader moves.
        rests: bool,
    },
    Not(NotDrawn),
}

impl From<Answer> for Known {
    fn from(answer: Answer) -> Known {
        match answer {
            Ok(drawing) => Known::Drawn {
                bytes: bytes(&drawing),
                drawing,
            },
            Err(why) => Known::Not(why),
        }
    }
}

/// What a block is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    /// The most cells a row may take.
    pub(crate) width: usize,
    pub(crate) glyphs: Glyphs,
}

/// A job that draws a text.
struct Running {
    /// The block its result names.
    block: BlockId,
    size: Size,
    job: Handle,
    number: u64,
    /// Where the worker leaves its answer.
    answer: Arc<OnceLock<Answer>>,
    /// Whether a client's need started it, not a command.
    for_view: bool,
}

/// The source of one or more diagrams of a document, and what is known of
/// it.
struct Text {
    source: Arc<str>,
    /// How many blocks have it.
    blocks: usize,
    /// The answer asked for last at the end.
    answers: Vec<(Size, Known)>,
    /// The sizes the client looked for last: those answers are not pushed
    /// out by what commands ask for.
    looked_for: Vec<Size>,
    running: Vec<Running>,
}

/// What a client wants of the drawings of a document.
#[derive(Clone, Copy)]
pub(crate) enum Wanted<'a> {
    /// What is known already.
    Known,
    /// Also what has come since, with what is missing started: that of these,
    /// which are on the screen, first ([`Formulas::screen`]).
    Started {
        on_screen: &'a [DrawnId],
        /// Whether the reader has moved since the client asked last.
        has_moved: bool,
    },
    /// The same, but no pictures: for a caller that shows text.
    StartedText,
}

/// Which pictures a client is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shows {
    formulas: bool,
    images: bool,
}

/// The cells each drawing of a document has in its frame, and what the
/// layout was that they were measured in.
struct Rooms {
    /// Whose are among them, beside the diagrams'.
    shows: Shows,
    width: usize,
    glyphs: layout::Glyphs,
    measured: WidthOptions,
    cells: BTreeMap<BlockId, usize>,
    /// Those of each formula, in document order: made with the places it
    /// belongs to, [`Formulas::places`], which stay as long as this does. A
    /// reload and a document opened again have new places, and no rooms yet.
    of_formulas: Vec<Option<usize>>,
}

/// The diagrams and formulas of one revision of a document.
pub(crate) struct Diagrams {
    revision: u64,
    /// Each block in document order, and the place in `texts` of its
    /// source.
    blocks: Vec<(DrawnId, usize)>,
    texts: Vec<Text>,
    formulas: Formulas,
    images: Images,
    rooms: Option<Rooms>,
    /// What was on the screen when the client asked last.
    on_screen: Vec<DrawnId>,
    /// Whether a drawing was not started, for [`MAX_RUNNING`]: a diagram, or a
    /// formula on the screen.
    put_off: bool,
}

/// The slot of the drawings, by document path, and of the jobs making
/// them.
#[derive(Default)]
pub(crate) struct Drawings {
    of: HashMap<String, Kept>,
    hold: Option<Hold>,
    given: Given,
    /// What the client's pictures are for; `None` when it shows none.
    look: Option<PictureLook>,
    /// The height of the area that the client shows a document in; `None` when
    /// it shows no images.
    area: Option<u16>,
    /// Whether the options let images be shown, when they were asked last.
    has_images: bool,
    /// How the session sees the disk, when it was asked last.
    sight: Sight,
    hold_images: Option<image_reader::Hold>,
    /// A test's in the place of [`image_reader::PATIENCE`].
    image_patience: Option<Duration>,
    readers: Readers,
    /// The reads of images that hung when the jobs were settled last.
    hanging: Hanging,
    /// A test's in the place of [`MOST_PICTURES`].
    most_pictures: Option<usize>,
    /// The same of [`MOST_IMAGE_BYTES`].
    most_images: Option<usize>,
    /// Those of the drawings of diagrams.
    limits: Limits,
    /// Held by every worker for as long as its thread draws.
    threads: Arc<()>,
    /// How often a bitmap was asked for.
    bitmaps_asked: Cell<usize>,
    /// Whether none is given ([`Drawings::withhold_bitmaps`]).
    bitmaps_withheld: bool,
    /// How often the drawings of a document were made.
    made: usize,
    /// How the client asked last.
    asked: Option<Asked>,
}

/// How a client lays a document out that it asks the drawings of.
#[derive(Debug, Clone, Copy)]
struct Asked {
    width: usize,
    measured: WidthOptions,
    glyphs: layout::Glyphs,
    /// Whether it wants no pictures.
    text_only: bool,
}

impl Drawings {
    /// The drawings there are for a client that lays `document` out at
    /// `width` columns with `glyphs`, its text `measured` so
    /// ([`LayoutOptions::drawings`]), each at the width its block has
    /// there or the more it needs, as far as they are `wanted`. And whether one
    /// has come since or was started. None, and nothing started, while
    /// `view.draw` is false and for a document that is not markdown.
    /// `document` must not be one the registry holds borrowed.
    pub(crate) fn of_view(
        registry: &mut Registry,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: layout::Glyphs,
        wanted: Wanted,
    ) -> (layout::Drawings, bool) {
        if !Self::are_wanted(registry) || document.kind != DocumentKind::Markdown {
            // The client says it once, so it is noted though nothing is drawn.
            if let Wanted::Started {
                has_moved: true, ..
            } = wanted
                && let Some(drawings) = registry.state_mut::<Drawings>()
                && let Some(known) = drawings.of.get_mut(&document.path)
            {
                known.let_dropped_return();
            }
            return Default::default();
        }
        let has_images = Self::images_are_wanted(registry);
        let sight = registry.state::<Open>().map(|open| open.sight().clone());
        Self::with(registry, |drawings, jobs| {
            drawings.has_images = has_images;
            drawings.sight = sight.unwrap_or_default();
            let (on_screen, has_moved) = match wanted {
                Wanted::Known => (None, false),
                Wanted::Started {
                    on_screen,
                    has_moved,
                } => (Some(on_screen), has_moved),
                // With no screen nothing shifts.
                Wanted::StartedText => (Some(&[][..]), true),
            };
            // Not collected here: whoever turns the session has done it.
            let came = on_screen.is_some() && drawings.settle(jobs, Some(&document.path));
            let text_only = matches!(wanted, Wanted::StartedText);
            let look = drawings.formulas_look().filter(|_| !text_only);
            let asked = Asked {
                width,
                measured,
                glyphs,
                text_only,
            };
            drawings.asked = Some(asked);
            let frame = drawings.frame();
            let shows = Shows {
                formulas: look.is_some(),
                images: frame.is_some() && !text_only,
            };
            let blocked = drawings.hanging.of(&document.path);
            let limits = drawings.limits;
            let known = drawings.diagrams(document, jobs);
            if !known.images.are_for(frame, &blocked)
                && let Some(stopped) = known.change().images.set(frame, blocked)
            {
                jobs.cancel(stopped);
            }
            if !known.is_measured(asked, shows) {
                known.change().measure(document, asked, shows);
            }
            let Some(on_screen) = on_screen else {
                return (drawings.make(document, text_only), false);
            };
            known.is_seen_at(on_screen);
            known.keep_within(limits);
            // After that: what is dropped for the move itself may come back.
            if has_moved {
                known.let_dropped_return();
            }
            let screen = known.formulas.screen(on_screen);
            if look.is_some() {
                drawings.drop_over(document, &screen);
            }
            let mut are_new = false;
            if shows.images {
                are_new = drawings.renew_images_beside(document, on_screen);
                drawings.drop_images_over(document, on_screen);
            }
            let drawn = drawings.make(document, text_only);
            let begun = drawings.begin_missing(document, on_screen, &screen, look, jobs);
            (drawn, came || begun || are_new)
        })
        .unwrap_or_default()
    }

    /// The drawings of `document` for the rooms measured, made if they are not
    /// yet.
    fn make(&mut self, document: &Document, text_only: bool) -> layout::Drawings {
        let known = self.of.get_mut(&document.path);
        let known = known.expect("the diagrams were found out before");
        known.drawings(text_only, &self.given, &mut self.made)
    }

    /// Drops the pictures of `document` over their limit, which those on the
    /// `screen` do not count for.
    fn drop_over(&mut self, document: &Document, screen: &Screen) {
        let limit = self.most_pictures();
        let known = self.of.get_mut(&document.path);
        let known = known.expect("the diagrams were found out before");
        let bytes = known.bytes();
        let over = known
            .rooms
            .as_ref()
            .is_some_and(|rooms| (known.formulas).is_over(limit, bytes, &rooms.cells, screen));
        if over {
            known.change().drop_over(limit, screen);
        }
    }

    /// Has the images of `document` that have changed and are not `on_screen` take
    /// their new sizes, all at once. Whether there were any.
    fn renew_images_beside(&mut self, document: &Document, on_screen: &[DrawnId]) -> bool {
        let known = self.of.get_mut(&document.path);
        let known = known.expect("the diagrams were found out before");
        let new = known.images.new_beside(on_screen);
        if !new.is_empty() {
            known.change().images.renew_those(&new);
        }
        !new.is_empty()
    }

    /// Drops the bitmaps of the images of `document` over their limit.
    fn drop_images_over(&mut self, document: &Document, on_screen: &[DrawnId]) {
        let limit = self.most_images();
        let known = self.of.get_mut(&document.path);
        let known = known.expect("the diagrams were found out before");
        let rooms = known.rooms.as_ref();
        let over = rooms.map(|rooms| known.images.over(limit, &rooms.cells, on_screen));
        if let Some(over) = over.filter(|over| !over.is_empty()) {
            known.change().images.drop_those(&over);
        }
    }

    /// How often the drawings of a document were made, by going through its
    /// diagrams and formulas.
    pub(crate) fn made(&self) -> usize {
        self.made
    }

    /// The drawings known of `document` for a client that asks as the last one
    /// did, found in the document as it is now and in the answers there are,
    /// and in nothing else that is kept.
    pub(crate) fn anew(&self, document: &Document) -> layout::Drawings {
        let mut drawn = layout::Drawings::new();
        let known = self.of.get(&document.path);
        let (Some(asked), Some(known)) = (self.asked, known) else {
            return drawn;
        };
        if document.kind != DocumentKind::Markdown {
            return drawn;
        }
        let now = Diagrams::of(document);
        let formulas = self.formulas_look().is_some() && !asked.text_only;
        let images = self.frame().is_some() && !asked.text_only;
        let rooms = now.rooms(document, asked, Shows { formulas, images });
        let glyphs = drawn_with(asked.glyphs, asked.measured);
        let texts: HashMap<&str, &Text> = known.texts.iter().map(|t| (&*t.source, t)).collect();
        for (id, at) in &now.blocks {
            let text = texts.get(&*now.texts[*at].source);
            let size = rooms.get(&id.block).map(|&width| Size { width, glyphs });
            let drawing = text.zip(size).and_then(|(text, size)| text.known(size));
            if let Some(drawing) = drawing {
                drawn.insert(id.clone(), drawing.into());
            }
        }
        if formulas {
            known.formulas.add_known(&now.formulas, &rooms, &mut drawn);
        }
        if images {
            known.images.add_known(&now.images, &rooms, &mut drawn);
        }
        if !asked.text_only {
            self.given.add(&now.formulas, &mut drawn);
        }
        drawn
    }

    /// Whether a client shows drawings: `view.draw`.
    pub(crate) fn are_wanted(registry: &Registry) -> bool {
        let config = registry.state::<ConfigLoad>();
        config.is_none_or(ConfigLoad::draws_diagrams)
    }

    /// Whether the options let a client show images: `view.images`.
    fn images_are_wanted(registry: &Registry) -> bool {
        let config = registry.state::<ConfigLoad>();
        config.is_none_or(ConfigLoad::shows_images)
    }

    /// What the rooms of images are for, if any are shown.
    fn frame(&self) -> Option<Frame> {
        let (look, rows) = (self.look?, self.area?);
        let cell = look.cell;
        self.has_images.then_some(Frame { cell, rows })
    }

    /// Starts the job of the command `doc.draw` for `block`, a diagram
    /// ([`is_diagram`]) of `document`. Its answer is kept for a document
    /// that is `open`.
    pub(crate) fn start(
        registry: &mut Registry,
        document: &Document,
        open: bool,
        block: &Block,
        size: Size,
    ) -> Option<Handle> {
        Self::with(registry, |drawings, jobs| {
            jobs.collect();
            drawings.settle(jobs, None);
            let begin = drawings.begin();
            if !open {
                let source = source_of(document, block).into();
                let answer = Arc::default();
                let running = spawn(jobs, begin, &block.id, &source, size, answer, false);
                return Some(running.job);
            }
            let (diagrams, _) = drawings.diagrams(document, jobs).beside();
            let mut blocks = diagrams.blocks.iter();
            let (_, at) = blocks.find(|(id, _)| id.block == block.id)?;
            let text = &mut diagrams.texts[*at];
            let same = || text.running.iter().filter(|r| r.size == size);
            if let Some(running) = same().find(|r| r.block == block.id && !r.for_view) {
                return Some(running.job.clone());
            }
            // The job of the client, or of another block with this text, draws
            // it for both.
            let shared = same().next().map(|r| Arc::clone(&r.answer));
            let answer = shared.unwrap_or_else(|| {
                let known = text.answer(size).map(OnceLock::from);
                Arc::new(known.unwrap_or_default())
            });
            let running = spawn(jobs, begin, &block.id, &text.source, size, answer, false);
            let job = running.job.clone();
            text.running.push(running);
            Some(job)
        })
        .flatten()
    }

    /// The id of a job under way for the client of `document`, if any.
    pub(crate) fn awaited(&self, document: &Document) -> Option<&str> {
        let diagrams = self.of.get(&document.path)?;
        let mut running = diagrams.texts.iter().flat_map(|text| &text.running);
        running.next().map(|r| r.job.job.as_str())
    }

    /// What the bitmaps of formulas are made for, if any are.
    fn formulas_look(&self) -> Option<PictureLook> {
        self.look.filter(|_| self.given.is_none())
    }

    /// The most bytes of pictures beside those on the screen.
    fn most_pictures(&self) -> usize {
        self.most_pictures.unwrap_or(MOST_PICTURES)
    }

    /// The most bytes of the bitmaps of images beside those on the screen.
    fn most_images(&self) -> usize {
        self.most_images.unwrap_or(MOST_IMAGE_BYTES)
    }

    /// Sets the most bytes of the drawings of diagrams, of `one` and of `all` of
    /// a document.
    pub(crate) fn limit_diagrams(&mut self, one: usize, all: usize) {
        self.limits = Limits { one, all };
        for known in self.of.values_mut() {
            known.change().drop_larger_than(one);
        }
    }

    /// Sets the most bytes of pictures beside those on the screen.
    pub(crate) fn limit_pictures(&mut self, bytes: usize) {
        self.most_pictures = Some(bytes);
    }

    /// The client's pictures are for `look` from now on. The bitmaps for
    /// another are dropped, and the jobs making them cancelled. Their sizes
    /// are the same for another ink, and stay known.
    pub(crate) fn show_pictures(registry: &mut Registry, look: Option<PictureLook>) {
        // A build that draws none has none to wait for.
        let look = look.filter(|_| cfg!(feature = "pictures"));
        Self::with(registry, |drawings, jobs| {
            if drawings.look == look {
                return;
            }
            let cell = |look: Option<PictureLook>| look.map(|look| look.cell);
            let same_cell = cell(drawings.look) == cell(look);
            drawings.look = look;
            for known in drawings.of.values_mut() {
                let formulas = &mut known.change().formulas;
                let stopped = if same_cell {
                    formulas.drop_bitmaps()
                } else {
                    formulas.forget()
                };
                for number in stopped {
                    jobs.cancel(number);
                }
            }
            for number in drawings.stop_images() {
                jobs.cancel(number);
            }
        });
    }

    /// The client shows images in an area of so many `rows`, or none.
    pub(crate) fn show_images(registry: &mut Registry, rows: Option<u16>) {
        Self::with(registry, |drawings, jobs| {
            drawings.area = rows;
            for number in drawings.stop_images() {
                jobs.cancel(number);
            }
        });
    }

    /// The options let no image be shown any more: no other file is looked at.
    /// Returns the numbers of the jobs that read some, for the caller to cancel
    /// them in [`Jobs`].
    pub(crate) fn turn_images_off(&mut self) -> Vec<u64> {
        self.has_images = false;
        self.stop_images()
    }

    /// Has no image shown of any document, if the client shows none now. The
    /// same as [`turn_images_off`](Drawings::turn_images_off) otherwise.
    fn stop_images(&mut self) -> Vec<u64> {
        if self.frame().is_some() {
            return Vec::new();
        }
        let hanging = &self.hanging;
        let all = self.of.iter_mut();
        all.filter_map(|(path, known)| known.change().images.set(None, hanging.of(path)))
            .collect()
    }

    /// Sets the most bytes of the bitmaps of images beside those on the screen.
    pub(crate) fn limit_images(&mut self, bytes: usize) {
        self.most_images = Some(bytes);
    }

    /// Sets how long the read of an image file may take.
    pub(crate) fn image_patience(&mut self, patience: Duration) {
        self.image_patience = Some(patience);
    }

    /// Sets what the reader of images calls before it looks at a file.
    pub(crate) fn hold_images(&mut self, hook: impl Fn(&str, ImageStep) + Send + Sync + 'static) {
        self.hold_images = Some(Arc::new(hook));
    }

    /// The bitmap of `id` in `document`, in the room it had when its drawings
    /// were asked for last.
    pub(crate) fn bitmap(&self, document: &Document, id: &DrawnId) -> Option<Arc<Bitmap>> {
        self.bitmaps_asked.set(self.bitmaps_asked.get() + 1);
        if self.bitmaps_withheld {
            return None;
        }
        let known = self.of.get(&document.path)?;
        let rooms = known.rooms.as_ref()?;
        if known.revision != document.revision {
            return None;
        }
        let look = self.formulas_look();
        let formula = look.and_then(|_| known.formulas.bitmap(&rooms.cells, id));
        formula.or_else(|| known.images.bitmap(&rooms.cells, id))
    }

    /// Gives no bitmap from now on, or again, for the tests: the sizes stay
    /// known.
    pub(crate) fn withhold_bitmaps(&mut self, on: bool) {
        self.bitmaps_withheld = on;
    }

    /// How often a bitmap was asked for.
    pub(crate) fn bitmaps_asked(&self) -> usize {
        self.bitmaps_asked.get()
    }

    /// Whether it is known that `id` of `document` cannot be drawn, however
    /// wide: so it is with every formula while there are no pictures.
    pub(crate) fn cannot_be_drawn(&self, document: &Document, id: &DrawnId) -> bool {
        let known = self.of.get(&document.path);
        let known = known.filter(|known| known.revision == document.revision);
        if let Some((tex, place)) = tex_of(document, id) {
            return match self.given.of(place) {
                // One that is not one row high has no place in a line, but may
                // have one with cells of another size.
                Some(given) => given(tex).is_none(),
                None => {
                    self.formulas_look().is_none()
                        || known.is_some_and(|known| known.formulas.cannot_be_drawn(id))
                }
            };
        }
        if find(&document.blocks, &id.block).is_some_and(|block| image_at(block, id)) {
            let cannot = |known: &Kept| {
                let rooms = known.rooms.as_ref().map(|rooms| &rooms.cells);
                known.images.cannot_be_drawn(id, rooms)
            };
            return self.frame().is_none() || known.is_some_and(cannot);
        }
        known.is_some_and(|known| {
            let block = known.blocks.iter().find(|(of, _)| of.block == id.block);
            let mut answers = block
                .into_iter()
                .flat_map(|(_, at)| &known.texts[*at].answers);
            answers.any(|(_, answer)| {
                matches!(
                    answer,
                    Known::Not(NotDrawn::Invalid | NotDrawn::Unsupported)
                )
            }) || known.is_too_large(id, self.limits.one)
        })
    }

    /// Whether a drawing for the client of `document` waits for a thread to
    /// end, maybe of a job that is cancelled and so can not be waited for.
    pub(crate) fn puts_off(&self, document: &Document) -> bool {
        self.of.get(&document.path).is_some_and(|of| of.put_off)
    }

    /// Whether a job draws for `document`, or is to be started for it when the
    /// client asks next: more may come than it was given last.
    pub(crate) fn is_under_way(&self, document: &Document) -> bool {
        let known = self.of.get(&document.path);
        let known = known.filter(|known| known.revision == document.revision);
        known.is_some_and(Kept::is_under_way)
    }

    /// What a worker is given.
    fn begin(&self) -> Begin {
        Begin {
            hold: self.hold.clone(),
            thread: Arc::clone(&self.threads),
        }
    }

    /// Runs `f` with the slot and the jobs, the slot taken out while it
    /// runs: both are slots of the same registry.
    fn with<T>(
        registry: &mut Registry,
        f: impl FnOnce(&mut Drawings, &mut Jobs) -> T,
    ) -> Option<T> {
        let mut drawings = std::mem::take(registry.state_mut::<Drawings>()?);
        let made = registry
            .state_mut::<Jobs>()
            .map(|jobs| f(&mut drawings, jobs));
        *registry
            .state_mut::<Drawings>()
            .expect("the drawing slot was taken out above") = drawings;
        made
    }

    /// Takes the answers of the jobs that have ended, and drops the drawings
    /// there is no room for, but of the document `asking`: its client says what
    /// is on the screen now. Whether a job had ended.
    fn settle(&mut self, jobs: &Jobs, asking: Option<&str>) -> bool {
        let state = |job| jobs.table().state(job);
        let hanging = self.readers.hanging();
        let mut came = hanging != self.hanging;
        self.hanging = hanging;
        for (path, known) in &mut self.of {
            if known.has_ended(state) {
                known.change().settle(state, self.limits.one);
                came = true;
                if asking != Some(path) {
                    known.keep_within(self.limits);
                }
            }
        }
        came
    }

    /// The diagrams of `document` as it is now; what was known of its
    /// texts in another revision is kept.
    fn diagrams(&mut self, document: &Document, jobs: &mut Jobs) -> &mut Kept {
        let known = self.of.get(&document.path);
        if known.is_none_or(|known| known.revision != document.revision) {
            self.revise(&document.path, Diagrams::of(document), jobs);
        }
        self.of
            .get_mut(&document.path)
            .expect("the diagrams were found out above")
    }

    /// The open document at `path` was reloaded: what is known of the
    /// texts that are gone is dropped, and the jobs drawing them are
    /// cancelled. What there is to draw in it was `listed` before, if so.
    pub(crate) fn reloaded(registry: &mut Registry, path: &str, listed: Option<Diagrams>) {
        let known = |slot: &Drawings| slot.of.contains_key(path);
        if !registry.state::<Drawings>().is_some_and(known) {
            return;
        }
        let Some(document) = registry.state::<Open>().and_then(|open| open.get(path)) else {
            return;
        };
        let now = match listed {
            Some(listed) => Diagrams {
                revision: document.revision,
                ..listed
            },
            None => Diagrams::of(document),
        };
        Self::with(registry, |drawings, jobs| drawings.revise(path, now, jobs));
    }

    /// Has the document at `path` the diagrams `now`, with what is known
    /// of their texts, and cancels the jobs that draw others.
    fn revise(&mut self, path: &str, mut now: Diagrams, jobs: &mut Jobs) {
        let before = self.of.remove(path);
        let limits = (self.most_pictures(), self.most_images());
        let stopped = before.map(|before| now.take_over(before.into_diagrams(), limits));
        for number in stopped.into_iter().flatten() {
            jobs.cancel(number);
        }
        self.of.insert(path.to_owned(), Kept::new(now));
    }

    /// Starts the jobs of what is missing of the drawings made of `document`,
    /// as far as there are threads for them: the formulas on the `screen`,
    /// which are one job, then the diagrams there is room for, those `on_screen`
    /// first, then the other formulas. Formulas are drawn for `look`, or not at
    /// all. Whether it started one.
    fn begin_missing(
        &mut self,
        document: &Document,
        on_screen: &[DrawnId],
        screen: &Screen,
        look: Option<PictureLook>,
        jobs: &mut Jobs,
    ) -> bool {
        let begin = self.begin();
        // The slot's own and the one just taken are no thread's.
        let under_way = Arc::strong_count(&self.threads) - 2;
        let mut free = MAX_RUNNING.saturating_sub(under_way);
        let limits = self.limits;
        let known = self.of.get_mut(&document.path);
        let known = known.map(|known| {
            known.plan_within(limits);
            known.beside()
        });
        let Some((diagrams, Some(made))) = known else {
            return false;
        };
        let missing = &made.missing;
        diagrams.put_off = false;
        let mut begun = false;
        if let Some(look) = look.filter(|_| free > 0)
            && (diagrams.formulas).begin_on_screen(&missing.formulas, screen, look, &begin, jobs)
        {
            free -= 1;
            begun = true;
        } else if look.is_some() && free == 0 {
            diagrams.put_off = Formulas::is_one_on_screen(&missing.formulas, screen);
        }
        let to_make = made.plan.iter().flat_map(|plan| &plan.to_make);
        for (nth, at, size) in to_make {
            let (id, _) = &diagrams.blocks[*nth];
            let text = &mut diagrams.texts[*at];
            if !text.running.is_empty() {
                continue;
            }
            if free == 0 {
                diagrams.put_off = true;
                break;
            }
            let (begin, answer) = (begin.clone(), Arc::default());
            let running = spawn(jobs, begin, &id.block, &text.source, *size, answer, true);
            text.running.push(running);
            free -= 1;
            begun = true;
        }
        if let Some(look) = look.filter(|_| free > 0) {
            begun |=
                (diagrams.formulas).begin_others(&missing.formulas, screen, look, &begin, jobs);
        }
        let means = Means {
            sight: self.sight.clone(),
            hold: self.hold_images.clone(),
            patience: self.image_patience.unwrap_or(image_reader::PATIENCE),
            wake: jobs.waker(),
        };
        let (images, readers) = (&mut diagrams.images, &mut self.readers);
        let screen = images.screen(on_screen);
        begun |= images.begin(&missing.images, &screen, means, readers, jobs);
        begun
    }

    /// Drops the drawings of the document at `path`, which was closed.
    /// Returns the numbers of the jobs that were making more,
    /// for the caller to cancel them in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Vec<u64> {
        let closed = self.of.remove(path);
        closed.map_or_else(Vec::new, |known| known.jobs())
    }

    /// Sets what every worker calls before it draws.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    /// Has a test give other pictures. Each gives a formula the same size
    /// whenever it is asked: what one gives later cannot be seen here.
    fn give(&mut self, change: impl FnOnce(&mut Given)) {
        change(&mut self.given);
        for known in self.of.values_mut() {
            known.change();
        }
    }

    /// Sets what gives the formulas their pictures.
    pub(crate) fn set_pictures(
        &mut self,
        of: impl Fn(&str) -> Option<PictureSize> + Send + Sync + 'static,
    ) {
        self.give(|given| given.in_rooms = Some(Arc::new(of)));
    }

    /// Sets what gives the formulas within a line of text their pictures.
    pub(crate) fn set_pictures_in_lines(
        &mut self,
        of: impl Fn(&str) -> Option<PictureSize> + Send + Sync + 'static,
    ) {
        self.give(|given| given.in_lines = Some(Arc::new(of)));
    }
}

impl Diagrams {
    /// The diagrams of `document`, of which nothing is known.
    pub(crate) fn of(document: &Document) -> Diagrams {
        let (mut found, mut formulas, mut images) = (Vec::new(), Vec::new(), Vec::new());
        let text = document.text.text();
        each_block(&document.blocks, &mut |block| match &block.kind {
            BlockKind::Math { tex, .. } => {
                formulas.push((block.id.as_str().into(), Place::Room, tex.as_str()));
            }
            _ if is_diagram(block) => found.push(block),
            _ => {
                let there = formulas_in(text, block, 0..usize::MAX).into_iter();
                formulas.extend(there.filter_map(|formula| {
                    let place = Place::of(&formula);
                    Some((formula.id, place, formula.span.tex.as_deref()?))
                }));
                let there = images_in(block).take(MOST_IMAGES - images.len());
                images.extend(there.map(|image| (image.id, image.target)));
            }
        });
        let mut places: HashMap<Arc<str>, usize> = HashMap::new();
        let mut texts: Vec<Text> = Vec::new();
        let blocks = found.into_iter().map(|block| {
            let source: Arc<str> = source_of(document, block).into();
            let at = *places.entry(source).or_insert_with_key(|source| {
                texts.push(Text::new(Arc::clone(source)));
                texts.len() - 1
            });
            texts[at].blocks += 1;
            (block.id.as_str().into(), at)
        });
        let blocks = blocks.collect();
        Diagrams {
            revision: document.revision,
            blocks,
            texts,
            formulas: Formulas::of(formulas),
            images: Images::of(&document.path, images),
            rooms: None,
            on_screen: Vec::new(),
            put_off: false,
        }
    }

    /// Takes over what `before` knows of the texts that are here too; the limits
    /// are those of the pictures of formulas and of images. Returns the numbers
    /// of the jobs that draw the others.
    fn take_over(&mut self, before: Diagrams, (formulas, images): (usize, usize)) -> Vec<u64> {
        let mut gone = self.formulas.take_over(before.formulas, formulas);
        gone.extend(self.images.take_over(before.images, images));
        self.on_screen = before.on_screen;
        let texts = before.texts.into_iter();
        let mut known: HashMap<Arc<str>, Text> =
            texts.map(|text| (Arc::clone(&text.source), text)).collect();
        for text in &mut self.texts {
            if let Some(known) = known.remove(&text.source) {
                text.answers = known.answers;
                text.looked_for = known.looked_for;
                text.running = known.running;
            }
        }
        let running = known.into_values().flat_map(|text| text.running);
        gone.extend(running.map(|running| running.number));
        gone
    }

    /// The numbers of the jobs that draw one.
    fn jobs(&self) -> Vec<u64> {
        let running = self.texts.iter().flat_map(|text| &text.running);
        let running = running.map(|running| running.number);
        let pictures = self.formulas.jobs().chain(self.images.jobs());
        running.chain(pictures).collect()
    }

    /// Whether a job that draws one has ended, or a read that hung; `state` is
    /// that of a job.
    fn has_ended(&self, state: impl Fn(u64) -> Option<State>) -> bool {
        let running = self.texts.iter().flat_map(|text| &text.running);
        let running = running.map(|running| running.number);
        let pictures = self.formulas.jobs().chain(self.images.jobs());
        let mut all = running.chain(pictures);
        all.any(|job| state(job) != Some(State::Running)) || self.images.has_late()
    }

    /// Whether a job draws one, or is to be started for one of those `missing`;
    /// `to_make` is whether there is room for a diagram among them.
    fn is_under_way(&self, missing: Option<&Missing>, to_make: bool) -> bool {
        let to_start =
            |missing: &Missing| to_make || self.formulas.are_to_be_drawn(&missing.formulas);
        self.put_off
            || self.texts.iter().any(|text| !text.running.is_empty())
            || self.formulas.jobs().next().is_some()
            || (self.images).is_under_way(missing.map(|missing| &missing.images[..]))
            || missing.is_some_and(to_start)
    }

    /// Takes the answers of the jobs that have ended; `state` is that of a job. A
    /// drawing of more than `one` may take leaves its size only.
    fn settle(&mut self, state: impl Fn(u64) -> Option<State>, one: usize) {
        self.formulas.settle(&state);
        self.images.settle(&state);
        for text in &mut self.texts {
            let ended = |r: &mut Running| state(r.number) != Some(State::Running);
            let ended: Vec<_> = text.running.extract_if(.., ended).collect();
            for running in ended {
                let answer = match state(running.number) {
                    // Whoever asked for it does not want it any more.
                    Some(State::Cancelled) if !running.for_view => continue,
                    // Not started again and again: the block stays its
                    // source at this size.
                    Some(State::Cancelled | State::Error) => Err(NotDrawn::Invalid),
                    _ => {
                        let left = running.answer.get().cloned();
                        left.unwrap_or(Err(NotDrawn::Invalid))
                    }
                };
                text.keep(running.size, answer);
            }
        }
        self.drop_larger_than(one);
    }

    /// Drops the pictures over `limit`, for the rooms measured.
    fn drop_over(&mut self, limit: usize, screen: &Screen) {
        if let Some(rooms) = &self.rooms {
            self.formulas.drop_over(limit, &rooms.cells, screen);
        }
    }

    /// Whether the rooms are known in a layout as it is `asked` for, for what
    /// the client `shows`.
    fn is_measured(&self, asked: Asked, shows: Shows) -> bool {
        self.rooms.as_ref().is_some_and(|rooms| {
            let same = rooms.width == asked.width
                && rooms.glyphs == asked.glyphs
                && rooms.measured == asked.measured;
            // A document with nothing to draw has nothing at any width.
            rooms.shows == shows && (same || rooms.cells.is_empty())
        })
    }

    /// Finds the room of every diagram in a layout, and that of every formula
    /// and image that has one, if the client `shows` them.
    fn measure(&mut self, document: &Document, asked: Asked, shows: Shows) {
        let cells = self.rooms(document, asked, shows);
        self.rooms = Some(Rooms {
            of_formulas: self.formulas.cols(&cells),
            shows,
            width: asked.width,
            glyphs: asked.glyphs,
            measured: asked.measured,
            cells,
        });
    }

    /// The cells that every diagram has in a layout as it was `asked` for, and
    /// every formula and image that has a room, if the client `shows` them.
    fn rooms(&self, document: &Document, asked: Asked, shows: Shows) -> BTreeMap<BlockId, usize> {
        // What else a layout is made with changes no frame.
        let options = LayoutOptions {
            width: asked.measured,
            ..LayoutOptions::default()
        };
        let mut ids: Vec<BlockId> = self.blocks.iter().map(|(id, _)| id.block.clone()).collect();
        if shows.formulas {
            let in_rooms = self.formulas.those(Place::Room);
            ids.extend(in_rooms.map(|(id, _)| id.block.clone()));
            // The formulas of a paragraph have one room.
            ids.dedup();
        }
        if shows.images {
            ids.extend(self.images.blocks().cloned());
        }
        code_rooms(document, &ids, asked.width, &options, asked.glyphs)
    }

    /// The drawings that fit the rooms measured, with the formulas if theirs
    /// were, and those that are not made for them.
    fn look(&mut self) -> (layout::Drawings, Missing) {
        let (mut drawn, mut missing) = (Vec::new(), Missing::default());
        let Some(rooms) = &self.rooms else {
            return Default::default();
        };
        for text in &mut self.texts {
            text.looked_for.clear();
        }
        let glyphs = drawn_with(rooms.glyphs, rooms.measured);
        for (id, at) in &self.blocks {
            let Some(&width) = rooms.cells.get(&id.block) else {
                continue;
            };
            match self.texts[*at].shown(Size { width, glyphs }) {
                Ok(Some(drawing)) => {
                    drawn.push((id.clone(), drawing.into()));
                }
                Ok(None) => {}
                Err(_) => missing.has_diagram = true,
            }
        }
        if rooms.shows.formulas {
            missing.formulas = self.formulas.look(&rooms.of_formulas, &mut drawn);
        }
        if rooms.shows.images {
            missing.images = self.images.look(&rooms.cells, &mut drawn);
        }
        // Sorted at once, which costs far less than one after another: in the
        // order of the document most of them follow each other already.
        (drawn.into_iter().collect(), missing)
    }
}

/// What is not drawn, in document order.
#[derive(Default)]
struct Missing {
    /// Whether there is a diagram among them; [`Diagrams::plan`] says which.
    has_diagram: bool,
    formulas: Vec<formulas::Missing>,
    images: Vec<images::Missing>,
}

impl Text {
    fn new(source: Arc<str>) -> Text {
        Text {
            source,
            blocks: 0,
            answers: Vec::new(),
            looked_for: Vec::new(),
            running: Vec::new(),
        }
    }

    /// The answer at `size`, now the one asked for last. None when its drawing
    /// was dropped.
    fn answer(&mut self, size: Size) -> Option<Answer> {
        let at = self.answers.iter().position(|(of, _)| *of == size)?;
        self.answers[at..].rotate_left(1);
        match &self.answers.last()?.1 {
            Known::Drawn { drawing, .. } => Some(Ok(Arc::clone(drawing))),
            Known::Not(why) => Some(Err(*why)),
            Known::Dropped { .. } => None,
        }
    }

    /// What is known of the answer at `size`. Nothing is noted of that it was
    /// asked.
    fn at(&self, size: Size) -> Option<&Known> {
        let known = self.answers.iter().find(|(of, _)| *of == size);
        known.map(|(_, known)| known)
    }

    /// The size that a frame with room for `size` is drawn at, as far as it is
    /// known: one that needs more is drawn at the width it needs.
    fn room(&self, size: Size) -> Size {
        match self.at(size) {
            Some(Known::Not(NotDrawn::TooNarrow { needs })) => Size {
                width: *needs,
                ..size
            },
            _ => size,
        }
    }

    /// Keeps `answer`, and no more than [`KEPT`] for each block: they may
    /// all have another room, and none is to push out what another shows.
    /// What the client looks for stays, at most two sizes for each block.
    fn keep(&mut self, size: Size, answer: Answer) {
        self.answers.retain(|(of, _)| *of != size);
        self.answers.push((size, answer.into()));
        let most = KEPT * self.blocks.max(1);
        while self.answers.len() > most {
            let unseen = |(of, _): &(Size, Known)| !self.looked_for.contains(of);
            let oldest = self.answers.iter().position(unseen).unwrap_or(0);
            let _ = self.answers.remove(oldest);
        }
    }

    /// What a frame with room for `size` shows: the drawing, which may be
    /// wider, or nothing when it cannot be drawn. The size to draw it at
    /// when that is not known, or was dropped.
    fn shown(&mut self, size: Size) -> Result<Option<Arc<TextDrawing>>, Size> {
        self.looked_for.push(size);
        let needs = match self.answer(size) {
            None => return Err(size),
            Some(Err(NotDrawn::TooNarrow { needs })) => Size {
                width: needs,
                ..size
            },
            Some(answer) => return Ok(answer.ok()),
        };
        self.looked_for.push(needs);
        self.answer(needs).map(Result::ok).ok_or(needs)
    }

    /// The drawing that a frame with room for `size` shows, if it is known, as
    /// [`shown`](Text::shown) finds it. Nothing is noted of that it was asked.
    fn known(&self, size: Size) -> Option<Arc<TextDrawing>> {
        match self.at(self.room(size))? {
            Known::Drawn { drawing, .. } => Some(Arc::clone(drawing)),
            Known::Dropped { .. } | Known::Not(_) => None,
        }
    }
}

/// Starts a job that tells of `block` what `answer` holds, or only names it when
/// it is `for_view`. While the answer holds nothing, the job draws `source` first,
/// or waits for the job that does.
fn spawn(
    jobs: &mut Jobs,
    begin: Begin,
    block: &str,
    source: &Arc<str>,
    size: Size,
    answer: Arc<OnceLock<Answer>>,
    for_view: bool,
) -> Running {
    let work: Work = {
        let (source, block) = (Arc::clone(source), block.to_owned());
        let answer = Arc::clone(&answer);
        Box::new(move |_| {
            // Dropped before the end of the job is told, also by a panic.
            let _thread = begin.thread;
            let answer = answer.get_or_init(|| {
                if let Some(hold) = begin.hold {
                    hold();
                }
                mermaid_text(&source, size.width, size.glyphs).map(Arc::new)
            });
            Ok(if for_view {
                json!({"block": block})
            } else {
                told(&block, answer)
            })
        })
    };
    let job = if for_view {
        jobs.spawn_own(COMMAND, work)
    } else {
        jobs.spawn(COMMAND, work)
    };
    Running {
        block: block.to_owned(),
        size,
        number: number(&job.job).expect("a job's id has a number"),
        job,
        answer,
        for_view,
    }
}

/// Starts the job of the command `doc.draw` for `block`, a formula, that
/// tells its SVG.
pub(crate) fn start_formula(registry: &mut Registry, block: &Block, tex: &str) -> Option<Handle> {
    let (block, tex) = (block.id.clone(), tex.to_owned());
    // On the job's thread: a hostile formula takes much of the stack.
    let work: Work = Box::new(move |_| {
        Ok(match formula_svg(&tex, true) {
            Ok(set) => json!({
                "block": block,
                "svg": set.svg,
                "width": set.width,
                "height": set.height,
                "depth": set.depth,
            }),
            Err(why) => told_why(&block, &why),
        })
    });
    let jobs = registry.state_mut::<Jobs>()?;
    Some(jobs.spawn(COMMAND, work))
}

/// Starts the job of the command `doc.draw` for `block`, asked for as what
/// it cannot be.
pub(crate) fn start_unsupported(registry: &mut Registry, block: &Block) -> Option<Handle> {
    let told = told_why(&block.id, &NotDrawn::Unsupported);
    let jobs = registry.state_mut::<Jobs>()?;
    Some(jobs.spawn(COMMAND, Box::new(move |_| Ok(told))))
}

/// What a client that lays out with `glyphs` has its diagrams drawn with.
/// Box drawing characters are of ambiguous width, and a drawing is only
/// whole while each takes one cell; and the arrowheads are not among the
/// characters of [`Basic`](pathlamp_layout::Glyphs::Basic).
fn drawn_with(glyphs: layout::Glyphs, width: WidthOptions) -> Glyphs {
    match (glyphs, width.ambiguous) {
        (layout::Glyphs::Unicode, AmbiguousWidth::Narrow) => Glyphs::Unicode,
        _ => Glyphs::Ascii,
    }
}

/// Whether `block` is a diagram: a code block in the language `mermaid`.
pub(crate) fn is_diagram(block: &Block) -> bool {
    matches!(&block.kind, BlockKind::Code { lang: Some(lang), .. } if lang == LANGUAGE)
}

/// The kinds of what a client may show as a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawable {
    /// A code block in the language `mermaid`.
    Diagram,
    /// A formula: a block, in a fence or not, one on lines of its own in a
    /// paragraph, or one within a line of any text. It has a drawing only where
    /// there are pictures.
    Formula,
    /// An image alone on its line in a paragraph, with the link that is of
    /// nothing else. It has a drawing only where there are pictures and its file
    /// can be shown.
    Image,
}

/// What `id` of `document` is as a drawing, for a client; `None` for what is
/// never drawn. Whether there is a drawing of it is
/// [`Session::cannot_be_drawn`](crate::Session::cannot_be_drawn)'s to say.
/// Not part of the command API.
#[doc(hidden)]
pub fn drawable(document: &Document, id: impl Into<DrawnId>) -> Option<Drawable> {
    let id = id.into();
    if tex_of(document, &id).is_some() {
        return Some(Drawable::Formula);
    }
    let block = find(&document.blocks, &id.block)?;
    if id.span.is_some() {
        return image_at(block, &id).then_some(Drawable::Image);
    }
    is_diagram(block).then_some(Drawable::Diagram)
}

/// Whether `id` of `document` is a formula within a line of text, whose picture
/// has no row of its own. Not part of the command API.
#[doc(hidden)]
pub fn is_within_a_line(document: &Document, id: &DrawnId) -> bool {
    tex_of(document, id).is_some_and(|(_, place)| place == Place::InLine)
}

/// All that has a byte in `within` of `document` and is something to draw
/// ([`drawable`]), in order, with the source of each: blocks, at any depth, and
/// the formulas and images in their text. None but in markdown, and there it
/// costs what the text in `within` does: the viewer asks for each row of each
/// frame. Not part of the command API.
#[doc(hidden)]
pub fn drawables(document: &Document, within: Range<usize>) -> Vec<(DrawnId, Range<usize>)> {
    fn of(
        text: &str,
        blocks: &[Block],
        within: &Range<usize>,
        found: &mut Vec<(DrawnId, Range<usize>)>,
    ) {
        let first = blocks.partition_point(|block| block.source.end.offset <= within.start);
        let there = blocks[first..].iter();
        for block in there.take_while(|block| block.source.start.offset < within.end) {
            if is_diagram(block) || matches!(block.kind, BlockKind::Math { .. }) {
                let source = block.source.start.offset..block.source.end.offset;
                found.push((block.id.as_str().into(), source));
            } else {
                let first = found.len();
                let formulas = formulas_in(text, block, within.clone()).into_iter();
                let formulas = formulas.map(|Formula { id, span, .. }| (id, span));
                let images = images_within(block, within.clone());
                let all = formulas.chain(images.map(|Image { id, span, .. }| (id, span)));
                found.extend(
                    all.map(|(id, span)| (id, span.source.start.offset..span.source.end.offset)),
                );
                // None of them is in another.
                found[first..].sort_by_key(|(_, source)| source.start);
            }
            of(text, &block.children, within, found);
        }
    }
    let mut found = Vec::new();
    if document.kind == DocumentKind::Markdown {
        of(document.text.text(), &document.blocks, &within, &mut found);
    }
    found
}

/// Where a formula has its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    /// In a room of its own.
    Room,
    /// Within a line of text.
    InLine,
}

impl Place {
    /// That of `formula`, which is in a text.
    fn of(formula: &Formula) -> Place {
        if formula.has_lines {
            Place::Room
        } else {
            Place::InLine
        }
    }
}

/// The TeX of `id` of `document`, if it is a formula that may have a picture,
/// and where that is.
fn tex_of<'a>(document: &'a Document, id: &DrawnId) -> Option<(&'a str, Place)> {
    let block = find(&document.blocks, &id.block)?;
    let Some(place) = id.span else {
        return match &block.kind {
            BlockKind::Math { tex, .. } => Some((tex, Place::Room)),
            _ => None,
        };
    };
    let at = block.source.start.offset + place;
    let there = formulas_in(document.text.text(), block, at..at + 1);
    let formula = there.into_iter().find(|formula| formula.id == *id)?;
    Some((formula.span.tex.as_deref()?, Place::of(&formula)))
}

/// Whether `id` is an image in the text of `block` that may have a picture.
fn image_at(block: &Block, id: &DrawnId) -> bool {
    let Some(place) = id.span else {
        return false;
    };
    let at = block.source.start.offset + place;
    images_within(block, at..at + 1).any(|image| image.id == *id)
}

/// Hands each of `blocks`, at any depth, to `found`, in order.
fn each_block<'a>(blocks: &'a [Block], found: &mut impl FnMut(&'a Block)) {
    for block in blocks {
        found(block);
        each_block(&block.children, found);
    }
}

/// The block `id` in `blocks`, at any depth.
pub(crate) fn find<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
    blocks.iter().find_map(|block| {
        if block.id == id {
            return Some(block);
        }
        find(&block.children, id)
    })
}

/// The code of `block`, without the prefix its containers put before its
/// lines.
fn source_of(document: &Document, block: &Block) -> String {
    let text = document.text.text();
    code_lines(text, block)
        .into_iter()
        .flat_map(|line| [&text[line], "\n"])
        .collect()
}

/// The result of a job when `block` is not drawn: the reason.
fn told_why(block: &str, why: &NotDrawn) -> Value {
    let (reason, needs) = match why {
        NotDrawn::Unsupported => ("unsupported", None),
        NotDrawn::Invalid => ("invalid", None),
        // No command draws a formula within a line, which alone is too tall.
        NotDrawn::TooLarge | NotDrawn::TooTall => ("too_large", None),
        NotDrawn::TooNarrow { needs } => ("too_narrow", Some(needs)),
    };
    let mut told = json!({"block": block, "reason": reason});
    if let Some(needs) = needs {
        told["needs"] = json!(needs);
    }
    told
}

/// The result of a job: the rows of the drawing, or the reason why there
/// are none.
fn told(block: &str, answer: &Answer) -> Value {
    let drawing = match answer {
        Ok(drawing) => drawing,
        Err(why) => return told_why(block, why),
    };
    let role = |role| match role {
        Role::Node => "node",
        Role::Edge => "edge",
        Role::Label => "label",
        Role::Group => "group",
        Role::Blank => "blank",
    };
    let rows: Vec<Vec<Value>> = drawing
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|run| json!({"text": run.text, "role": role(run.role)}))
                .collect()
        })
        .collect();
    json!({"block": block, "width": drawing.width, "rows": rows})
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex};

    use pathlamp_layout::Glyphs as LayoutGlyphs;

    use super::*;
    use crate::Session;

    const AB: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n";

    /// A session with `text` open, and the document.
    fn opened(text: &str) -> (Session, Document, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::new();
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        let document = session.current_plain().unwrap().clone();
        (session, document, dir)
    }

    fn ask(session: &mut Session, document: &Document, width: usize) -> layout::Drawings {
        let measured = WidthOptions::default();
        let glyphs = LayoutGlyphs::Unicode;
        session.drawings(document, width, measured, glyphs, &[]).0
    }

    fn ask_all(session: &mut Session, document: &Document, width: usize) -> layout::Drawings {
        let measured = WidthOptions::default();
        session.all_drawings(document, width, measured, LayoutGlyphs::Unicode)
    }

    /// The states of the jobs there have been.
    fn states(session: &mut Session) -> Vec<String> {
        let jobs = session.dispatch("job.list", json!({})).unwrap();
        let jobs = jobs["jobs"].as_array().unwrap().iter();
        jobs.map(|job| job["state"].as_str().unwrap().to_owned())
            .collect()
    }

    /// A drawing whose worker fails is not tried again at that size.
    #[test]
    fn a_worker_that_panics_is_not_started_again() {
        let (mut session, document, _dir) = opened(AB);
        session.hold_drawing(|| panic!("held"));
        assert!(ask_all(&mut session, &document, 40).is_empty());
        assert!(ask(&mut session, &document, 40).is_empty());
        assert_eq!(states(&mut session), ["error"]);
    }

    #[test]
    fn a_cancelled_drawing_is_started_again_only_for_another_width() {
        let (mut session, document, _dir) = opened(AB);
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let held = Arc::clone(&gate);
        session.hold_drawing(move || {
            let mut open = held.0.lock().unwrap();
            while !*open {
                open = held.1.wait(open).unwrap();
            }
        });
        assert!(ask(&mut session, &document, 40).is_empty());
        session
            .dispatch("job.cancel", json!({"job": "j1"}))
            .unwrap();
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert!(ask_all(&mut session, &document, 40).is_empty());
        assert_eq!(states(&mut session), ["cancelled"]);
        assert_eq!(ask_all(&mut session, &document, 50).len(), 1);
    }

    #[test]
    fn many_diagrams_are_drawn_a_few_at_a_time() {
        let (mut session, document, _dir) = opened(&[AB; 11].join("\ntext\n\n"));
        let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::default());
        let count: Arc<AtomicUsize> = Arc::clone(&most);
        session.hold_drawing(move || {
            count.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(5));
            now.fetch_sub(1, Ordering::SeqCst);
        });
        assert!(ask(&mut session, &document, 40).len() < 11);
        assert!(states(&mut session).len() <= MAX_RUNNING);
        assert_eq!(ask_all(&mut session, &document, 40).len(), 11);
        assert!((1..=MAX_RUNNING).contains(&most.load(Ordering::SeqCst)));
    }

    /// One store: a client has at once what a command had drawn, at the
    /// room the block has in its frame.
    #[test]
    fn a_client_is_given_what_a_command_drew() {
        let (mut session, document, _dir) = opened(AB);
        let params = json!({"block": "b1", "width": 36});
        session.dispatch("doc.draw", params).unwrap();
        session.wait_job("j1", None).unwrap();
        assert_eq!(ask(&mut session, &document, 40).len(), 1);
        assert_eq!(states(&mut session), ["done"]);
    }

    /// Of a file that is not open nothing is kept.
    #[test]
    fn a_command_on_a_file_that_is_not_open_leaves_nothing() {
        let (mut session, document, _dir) = opened(AB);
        session.dispatch("doc.close", json!({})).unwrap();
        let params = json!({"path": document.path, "block": "b1"});
        session.dispatch("doc.draw", params).unwrap();
        session.wait_job("j1", None).unwrap();
        let slot = session.registry().state::<Drawings>().unwrap();
        assert!(slot.of.is_empty());
    }

    #[test]
    fn a_text_keeps_the_answers_it_was_asked_for_last() {
        let size = |width| Size {
            width,
            glyphs: Glyphs::Unicode,
        };
        let mut text = Text::new("".into());
        for width in 0..KEPT {
            text.keep(size(width), Err(NotDrawn::Invalid));
        }
        assert!(text.answer(size(0)).is_some());
        text.keep(size(KEPT), Err(NotDrawn::Invalid));
        assert!(text.answer(size(0)).is_some(), "asked for again");
        assert!(text.answer(size(1)).is_none(), "the oldest");
        assert!(text.answer(size(KEPT)).is_some());
    }

    #[test]
    fn only_full_glyphs_of_one_cell_draw_with_box_characters() {
        let (narrow, wide) = (
            WidthOptions::default(),
            WidthOptions {
                ambiguous: AmbiguousWidth::Wide,
            },
        );
        assert_eq!(drawn_with(LayoutGlyphs::Unicode, narrow), Glyphs::Unicode);
        assert_eq!(drawn_with(LayoutGlyphs::Unicode, wide), Glyphs::Ascii);
        assert_eq!(drawn_with(LayoutGlyphs::Basic, narrow), Glyphs::Ascii);
        assert_eq!(drawn_with(LayoutGlyphs::Ascii, narrow), Glyphs::Ascii);
    }

    const CD: &str = "```mermaid\nflowchart TD\n    c[Gamma] --> d[Delta]\n```\n";

    /// How often a drawing has been begun.
    fn counted(session: &mut Session) -> Arc<AtomicUsize> {
        let begun = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&begun);
        session.hold_drawing(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        begun
    }

    fn reload(session: &mut Session, document: &Document, text: &str) -> Document {
        std::fs::write(&document.path, text).unwrap();
        session.dispatch("doc.reload", json!({})).unwrap();
        session.current_plain().unwrap().clone()
    }

    /// Also while the first of them is under way: one drawing, and each
    /// job tells of the block it was asked for.
    #[test]
    fn a_text_that_is_there_twice_is_drawn_once_and_told_of_each_block() {
        let (mut session, _document, _dir) = opened(&[AB, AB].join("\ntext\n\n"));
        let begun = counted(&mut session);
        let blocks = ["b1", "b3", "b1", "b3"];
        let jobs = blocks.map(|block| {
            let handle = session.dispatch("doc.draw", json!({"block": block}));
            handle.unwrap()["job"].as_str().unwrap().to_owned()
        });
        for (job, block) in jobs.iter().zip(blocks) {
            let told = session.wait_job(job, None).unwrap();
            assert_eq!(told["block"], block);
            assert_eq!(told["rows"].as_array().unwrap().len(), 9);
        }
        assert_eq!(begun.load(Ordering::SeqCst), 1);
    }

    /// As a stream that is read on, or a file that is saved again: what is
    /// as it was is drawn once, what is gone is forgotten.
    #[test]
    fn a_reload_draws_only_the_texts_that_are_new() {
        let (mut session, document, _dir) = opened(&[AB, CD].join("\ntext\n\n"));
        let begun = counted(&mut session);
        assert_eq!(ask_all(&mut session, &document, 40).len(), 2);
        for text in ["one\n\n", "one\n\ntwo\n\n", "one\n\ntwo\n\nthree\n\n"] {
            let document = reload(&mut session, &document, &format!("{text}{AB}"));
            assert_eq!(ask_all(&mut session, &document, 40).len(), 1);
        }
        assert_eq!(begun.load(Ordering::SeqCst), 2, "kept");
        let document = reload(&mut session, &document, CD);
        assert_eq!(ask_all(&mut session, &document, 40).len(), 1);
        assert_eq!(begun.load(Ordering::SeqCst), 3, "dropped");
    }

    /// A drawing cannot be stopped: the threads of cancelled jobs count.
    #[test]
    fn fast_reloads_do_not_stack_threads() {
        let (mut session, mut document, _dir) = opened(AB);
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let held = Arc::clone(&gate);
        session.hold_drawing(move || {
            let mut open = held.0.lock().unwrap();
            while !*open {
                open = held.1.wait(open).unwrap();
            }
        });
        for n in 0..3 * MAX_RUNNING {
            let text = AB.replace("Alpha", &format!("Alpha {n}"));
            document = reload(&mut session, &document, &text);
            assert!(ask(&mut session, &document, 40).is_empty());
        }
        let begun = states(&mut session).len();
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert_eq!(begun, MAX_RUNNING);
        assert_eq!(ask_all(&mut session, &document, 40).len(), 1, "the last");
    }

    /// Turned off while one is under way: nothing is waited for.
    #[test]
    fn all_drawings_are_none_once_they_are_turned_off() {
        let (mut session, document, _dir) = opened(AB);
        assert!(ask(&mut session, &document, 40).is_empty());
        let off = json!({"name": "view.draw", "value": false});
        session.dispatch("config.set", off).unwrap();
        assert!(ask_all(&mut session, &document, 40).is_empty());
    }

    /// The loop collects the jobs that end, before the client catches up:
    /// one collected in the middle of that would be news to those parts of
    /// the client only that come after, and miss the frame.
    #[test]
    fn a_client_that_asks_collects_no_job() {
        let (mut session, document, _dir) = opened(AB);
        let (woken, ended) = std::sync::mpsc::channel();
        session.set_job_waker(move || {
            let _ = woken.send(());
        });
        let finished = session.registry().bus().subscribe("job.finished");
        let params = json!({"block": "b1", "width": 70});
        session.dispatch("doc.draw", params).unwrap();
        ended
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the job ends");
        ask(&mut session, &document, 40);
        assert_eq!(finished.try_iter().count(), 0);
        session.collect_jobs();
        assert!(finished.try_iter().count() > 0);
    }

    const FORMULAS: &str = "$$x$$\n\n> ```math\n> y\n> ```\n\n$z$ and `x`\n\n$$z$$\n";

    /// By their TeX, in a fence and in a container too; a formula within a
    /// paragraph has no room of its own.
    #[test]
    fn a_client_is_given_the_pictures_of_the_formulas_that_have_one() {
        let (mut session, document, _dir) = opened(&format!("{AB}\n{FORMULAS}"));
        assert_eq!(ask_all(&mut session, &document, 40).len(), 1);
        let size = |tex: &str| match tex.trim_end() {
            "x" => Some(PictureSize { cols: 3, rows: 1 }),
            "y" => Some(PictureSize { cols: 90, rows: 2 }),
            _ => None,
        };
        session.set_pictures(size);
        let expected = [("b2", "x"), ("b3.1", "y")];
        let expected = expected.map(|(id, tex)| {
            let picture = layout::Drawing::Picture(size(tex).unwrap());
            (layout::DrawnId::from(id), picture)
        });
        for known in [false, true] {
            let mut drawn = if known {
                let (measured, glyphs) = (WidthOptions::default(), LayoutGlyphs::Unicode);
                session.known_drawings(&document, 40, measured, glyphs)
            } else {
                ask(&mut session, &document, 40)
            };
            assert!(drawn.remove(&"b1".into()).is_some(), "the diagram");
            assert_eq!(
                drawn,
                layout::Drawings::from_iter(expected.clone()),
                "{known}"
            );
        }
        assert_eq!(states(&mut session), ["done"], "no job of theirs");
        let off = json!({"name": "view.draw", "value": false});
        session.dispatch("config.set", off).unwrap();
        assert!(ask(&mut session, &document, 40).is_empty());
    }

    /// A formula is one that can be drawn only while it has a picture.
    #[test]
    fn a_formula_without_a_picture_cannot_be_drawn() {
        let (mut session, document, _dir) = opened(&format!("{AB}\n{FORMULAS}"));
        let kinds = ["b1", "b2", "b3.1", "b4", "b5"].map(|id| drawable(&document, id));
        let formula = Some(Drawable::Formula);
        let diagram = Some(Drawable::Diagram);
        assert_eq!(kinds, [diagram, formula, formula, None, formula]);
        let cannot = |session: &Session| {
            ["b1", "b2", "b3.1", "b5"].map(|id| session.cannot_be_drawn(&document, id))
        };
        assert_eq!(cannot(&session), [false, true, true, true]);
        session.set_pictures(|tex| {
            let size = PictureSize { cols: 3, rows: 1 };
            (tex.trim_end() != "z").then_some(size)
        });
        assert_eq!(cannot(&session), [false, false, false, true]);
    }

    const LOOK: PictureLook = PictureLook {
        cell: pathlamp_draw::CellPixels {
            width: 9,
            height: 17,
        },
        ink: pathlamp_draw::Ink {
            red: 0,
            green: 0,
            blue: 0,
        },
    };

    /// Blocks at any depth and formulas in a text, those with a byte in the
    /// range alone; and each is a drawable by its id.
    #[test]
    fn what_may_be_drawn_is_found_by_where_it_is() {
        let text = "a\n$$x$$\nb $$n$$\n\n> ```mermaid\n> graph\n> ```\n>\n> c\n> $$y$$\n\n$$z$$\n";
        let (_, document, _dir) = opened(text);
        let place = |written: &str| {
            let start = text.find(written).unwrap();
            start..start + written.len()
        };
        let sources = |within: Range<usize>| -> Vec<_> {
            let found = drawables(&document, within).into_iter();
            found.map(|(id, source)| (id.block, source)).collect()
        };
        let all = [
            ("b1", place("$$x$$")),
            ("b1", place("$$n$$")),
            ("b2.1", place("```mermaid\n> graph\n> ```")),
            ("b2.2", place("$$y$$")),
            ("b3", place("$$z$$")),
        ]
        .map(|(id, source)| (id.to_owned(), source));
        assert_eq!(sources(0..usize::MAX), all);
        for one in &all {
            for at in one.1.clone() {
                assert_eq!(sources(at..at + 1), std::slice::from_ref(one));
            }
            assert_eq!(sources(one.1.end..one.1.end + 1), []);
        }
        assert_eq!(sources(place("graph\n> ```\n>\n> c\n> $")), all[2..4]);
        for (id, _) in drawables(&document, 0..usize::MAX) {
            let diagram = id.block == "b2.1";
            let kind = if diagram {
                Drawable::Diagram
            } else {
                Drawable::Formula
            };
            assert_eq!(drawable(&document, id.clone()), Some(kind), "{id:?}");
            let beside = DrawnId {
                span: Some(id.span.unwrap_or(0) + 1),
                ..id
            };
            assert_eq!(drawable(&document, beside), None);
        }
        assert_eq!(drawable(&document, "b1"), None, "the paragraph");
    }

    /// In a paragraph, other markup, a heading and the cells of a table; and it
    /// can be drawn only while it has a picture.
    #[test]
    fn a_formula_within_a_line_may_be_drawn_as_well() {
        let text = "so $x$ *in $y$*\n\n# [$x$](u)\n\n| a | $y$ |\n|---|---|\n| $z$ | b |\n";
        let (mut session, document, _dir) = opened(text);
        let found = drawables(&document, 0..usize::MAX);
        let written: Vec<&str> = found.iter().map(|(_, at)| &text[at.clone()]).collect();
        assert_eq!(written, ["$x$", "$y$", "$x$", "$y$", "$z$"]);
        for (id, _) in &found {
            let kind = drawable(&document, id.clone());
            assert_eq!(kind, Some(Drawable::Formula), "{id:?}");
        }
        let cannot = |session: &Session| -> Vec<bool> {
            let ids = found.iter().map(|(id, _)| id.clone());
            ids.map(|id| session.cannot_be_drawn(&document, id))
                .collect()
        };
        assert_eq!(cannot(&session), [true; 5]);
        session.set_pictures_in_lines(|tex| {
            let size = PictureSize { cols: 3, rows: 1 };
            (tex != "z").then_some(size)
        });
        assert_eq!(cannot(&session), [false, false, false, false, true]);
    }

    /// Where the rooms of `document` are: another place when they are measured
    /// again.
    #[cfg(feature = "pictures")]
    fn rooms_at(session: &Session, document: &Document) -> *const usize {
        let slot = session.registry().state::<Drawings>().unwrap();
        let rooms = slot.of[&document.path].rooms.as_ref().unwrap();
        rooms.cells.values().next().unwrap()
    }

    /// The room of each is a layout of its block.
    #[cfg(feature = "pictures")]
    #[test]
    fn many_formulas_that_are_all_there_are_measured_once() {
        let (mut session, document, _dir) = opened(&"$$x$$\n\n".repeat(2_000));
        session.show_pictures(Some(LOOK));
        assert!(ask(&mut session, &document, 40).is_empty());
        let rooms = rooms_at(&session, &document);
        session.wait_job("j1", None).unwrap();
        for _ in 0..3 {
            assert_eq!(ask(&mut session, &document, 40).len(), 2_000);
        }
        assert_eq!(rooms_at(&session, &document), rooms);
        assert_eq!(states(&mut session), ["done"]);
    }

    /// Whoever shows text is given none, also in a session that has them.
    #[test]
    fn all_drawings_are_without_pictures() {
        let (mut session, document, _dir) = opened(&format!("{AB}\n{FORMULAS}"));
        session.show_pictures(Some(LOOK));
        assert_eq!(ask_all(&mut session, &document, 40).len(), 1);
        assert_eq!(states(&mut session), ["done"], "the diagram");
        session.set_pictures(|_| Some(PictureSize { cols: 3, rows: 1 }));
        assert_eq!(ask_all(&mut session, &document, 40).len(), 1);
    }

    /// One in a line has no room that would be missing.
    #[cfg(feature = "pictures")]
    #[test]
    fn all_drawings_have_no_formula_in_a_line_that_the_session_shows() {
        let (mut session, document, _dir) = opened("so $x$\n");
        session.show_pictures(Some(LOOK));
        ask(&mut session, &document, 40);
        session.wait_job("j1", None).unwrap();
        assert_eq!(ask(&mut session, &document, 40).len(), 1, "the premise");
        assert!(ask_all(&mut session, &document, 40).is_empty());
    }

    /// What a test gives is instead of the bitmaps, not beside them.
    #[test]
    fn the_pictures_of_a_test_win_over_the_bitmaps() {
        let (mut session, document, _dir) = opened("$$x$$\n");
        session.show_pictures(Some(LOOK));
        let size = PictureSize { cols: 70, rows: 9 };
        session.set_pictures(move |_| Some(size));
        let drawn = ask(&mut session, &document, 40);
        assert_eq!(drawn[&"b1".into()], layout::Drawing::Picture(size));
        assert!(session.bitmap(&document, &"b1".into()).is_none());
        assert!(states(&mut session).is_empty());
    }
}
