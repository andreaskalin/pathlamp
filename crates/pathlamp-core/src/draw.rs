//! The drawings of a document's diagrams (`doc.draw`, `view.draw`): the
//! code blocks in the language [`LANGUAGE`] as rows of text
//! ([`pathlamp_draw::mermaid_text`]).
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
//! **Formulas are not in the store.** `doc.draw` of a `math` block has a job
//! of its own ([`start_formula`]) and its answer is not kept: it takes a
//! millisecond or so, does not depend on a width, and no client asks for it.
//! So a formula is never taken for a diagram with the same text.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use pathlamp_command::Registry;
use pathlamp_draw::{Glyphs, NotDrawn, Role, TextDrawing, formula_svg, mermaid_text};
use pathlamp_layout::{
    self as layout, BlockId, LayoutOptions, PictureSize, code_lines, code_rooms,
};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind};
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use serde_json::{Value, json};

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

/// How many answers are kept of a text for each block that has it.
const KEPT: usize = 8;

/// What a worker calls before it draws; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The size of the picture of the formula in TeX, if there is one: what a
/// test gives in the place of whoever draws formulas.
type Pictures = Arc<dyn Fn(&str) -> Option<PictureSize> + Send + Sync>;

/// What a worker has while it draws: the hook to call first, and what its
/// thread is counted by.
#[derive(Clone)]
struct Begin {
    hold: Option<Hold>,
    thread: Arc<()>,
}

/// A drawing, or why there is none.
type Answer = Result<Arc<TextDrawing>, NotDrawn>;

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
    answers: Vec<(Size, Answer)>,
    /// The sizes the client looked for last: those answers are not pushed
    /// out by what commands ask for.
    looked_for: Vec<Size>,
    running: Vec<Running>,
}

/// The cells each diagram of a document has in its frame, and what the
/// layout was that they were measured in.
struct Rooms {
    width: usize,
    glyphs: layout::Glyphs,
    measured: WidthOptions,
    cells: BTreeMap<BlockId, usize>,
}

/// The diagrams and formulas of one revision of a document.
struct Diagrams {
    revision: u64,
    /// Each block in document order, and the place in `texts` of its
    /// source.
    blocks: Vec<(BlockId, usize)>,
    texts: Vec<Text>,
    /// Each formula that is a block, in document order, with its TeX.
    formulas: Vec<(BlockId, String)>,
    rooms: Option<Rooms>,
    /// Whether a drawing was not started, for [`MAX_RUNNING`].
    put_off: bool,
}

/// The slot of the drawings, by document path, and of the jobs making
/// them.
#[derive(Default)]
pub(crate) struct Drawings {
    of: HashMap<String, Diagrams>,
    hold: Option<Hold>,
    pictures: Option<Pictures>,
    /// Held by every worker for as long as its thread draws.
    threads: Arc<()>,
}

impl Drawings {
    /// The drawings there are for a client that lays `document` out at
    /// `width` columns with `glyphs`, its text `measured` so
    /// ([`LayoutOptions::drawings`]), each at the width its block has
    /// there or the more it needs. With `on_screen` those that have come
    /// since are among them and those that are missing are started, the
    /// blocks of `on_screen` first; and it is told whether there was one
    /// of either. None, and nothing started, while `view.draw` is false and for a
    /// document that is not markdown. `document` must not be one the
    /// registry holds borrowed.
    pub(crate) fn of_view(
        registry: &mut Registry,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: layout::Glyphs,
        on_screen: Option<&[BlockId]>,
    ) -> (layout::Drawings, bool) {
        if !Self::are_wanted(registry) || document.kind != DocumentKind::Markdown {
            return Default::default();
        }
        Self::with(registry, |drawings, jobs| {
            let Some(on_screen) = on_screen else {
                let diagrams = drawings.diagrams(document, jobs);
                diagrams.measure(document, width, measured, glyphs);
                let mut drawn = diagrams.look().0;
                drawings.add_pictures(document, &mut drawn);
                return (drawn, false);
            };
            // Not collected here: whoever turns the session has done it.
            let came = drawings.settle(jobs);
            let diagrams = drawings.diagrams(document, jobs);
            diagrams.measure(document, width, measured, glyphs);
            let (mut drawn, missing) = diagrams.look();
            let begun = drawings.begin_missing(document, missing, on_screen, jobs);
            drawings.add_pictures(document, &mut drawn);
            (drawn, came || begun)
        })
        .unwrap_or_default()
    }

    /// Whether a client shows drawings: `view.draw`.
    pub(crate) fn are_wanted(registry: &Registry) -> bool {
        let config = registry.state::<ConfigLoad>();
        config.is_none_or(ConfigLoad::draws_diagrams)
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
            drawings.settle(jobs);
            let begin = drawings.begin();
            if !open {
                let source = source_of(document, block).into();
                let answer = Arc::default();
                let running = spawn(jobs, begin, &block.id, &source, size, answer, false);
                return Some(running.job);
            }
            let diagrams = drawings.diagrams(document, jobs);
            let mut blocks = diagrams.blocks.iter();
            let (_, at) = blocks.find(|(id, _)| *id == block.id)?;
            let text = &mut diagrams.texts[*at];
            let same = || text.running.iter().filter(|r| r.size == size);
            if let Some(running) = same().find(|r| r.block == block.id) {
                jobs.hand_out(running.number);
                return Some(running.job.clone());
            }
            // The job of another block with this text draws it for both.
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

    /// Has `drawn` the pictures there are of the formulas of `document`, whose
    /// diagrams have been found.
    fn add_pictures(&self, document: &Document, drawn: &mut layout::Drawings) {
        let known = self.of.get(&document.path);
        let formulas = known.into_iter().flat_map(|known| &known.formulas);
        for (id, tex) in formulas {
            if let Some(size) = self.picture(tex) {
                drawn.insert(id.clone().into(), layout::Drawing::Picture(size));
            }
        }
    }

    /// The size of the picture of the formula `tex`, if there is one.
    fn picture(&self, tex: &str) -> Option<PictureSize> {
        self.pictures.as_ref()?(tex)
    }

    /// Whether it is known that the block `id` of `document` cannot be drawn,
    /// however wide: a formula without a picture is one.
    pub(crate) fn cannot_be_drawn(&self, document: &Document, id: &str) -> bool {
        if let Some(BlockKind::Math { tex, .. }) = find(&document.blocks, id).map(|b| &b.kind) {
            return self.picture(tex).is_none();
        }
        let known = self.of.get(&document.path);
        known.is_some_and(|known| {
            let block = known.blocks.iter().find(|(of, _)| of == id);
            let mut answers = block
                .into_iter()
                .flat_map(|(_, at)| &known.texts[*at].answers);
            known.revision == document.revision
                && answers.any(|(_, answer)| {
                    matches!(answer, Err(NotDrawn::Invalid | NotDrawn::Unsupported))
                })
        })
    }

    /// Whether a drawing for the client of `document` waits for a thread to
    /// end, maybe of a job that is cancelled and so can not be waited for.
    pub(crate) fn puts_off(&self, document: &Document) -> bool {
        self.of.get(&document.path).is_some_and(|of| of.put_off)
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

    /// Takes the answers of the jobs that have ended. Whether one had.
    fn settle(&mut self, jobs: &Jobs) -> bool {
        let mut came = false;
        for text in self.of.values_mut().flat_map(|of| &mut of.texts) {
            let state = |r: &Running| jobs.table().state(r.number);
            let ended = |r: &mut Running| state(r) != Some(State::Running);
            let ended: Vec<_> = text.running.extract_if(.., ended).collect();
            for running in ended {
                came = true;
                let answer = match state(&running) {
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
        came
    }

    /// The diagrams of `document` as it is now; what was known of its
    /// texts in another revision is kept.
    fn diagrams(&mut self, document: &Document, jobs: &mut Jobs) -> &mut Diagrams {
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
    /// cancelled.
    pub(crate) fn reloaded(registry: &mut Registry, path: &str) {
        let known = |slot: &Drawings| slot.of.contains_key(path);
        if !registry.state::<Drawings>().is_some_and(known) {
            return;
        }
        let Some(document) = registry.state::<Open>().and_then(|open| open.get(path)) else {
            return;
        };
        let now = Diagrams::of(document);
        Self::with(registry, |drawings, jobs| drawings.revise(path, now, jobs));
    }

    /// Has the document at `path` the diagrams `now`, with what is known
    /// of their texts, and cancels the jobs that draw others.
    fn revise(&mut self, path: &str, mut now: Diagrams, jobs: &mut Jobs) {
        let before = self.of.remove(path);
        for running in before.into_iter().flat_map(|before| now.take_over(before)) {
            jobs.cancel(running.number);
        }
        self.of.insert(path.to_owned(), now);
    }

    /// Starts the jobs of the diagrams of `document` that are `missing`,
    /// those `on_screen` first, as far as there are threads for them.
    /// Whether it started one.
    fn begin_missing(
        &mut self,
        document: &Document,
        mut missing: Vec<Missing>,
        on_screen: &[BlockId],
        jobs: &mut Jobs,
    ) -> bool {
        missing.sort_by_key(|(id, ..)| !on_screen.contains(id));
        let begin = self.begin();
        // The slot's own and the one just taken are no thread's.
        let mut under_way = Arc::strong_count(&self.threads) - 2;
        let diagrams = self.diagrams(document, jobs);
        diagrams.put_off = false;
        let mut begun = false;
        for (id, at, size) in missing {
            let text = &mut diagrams.texts[at];
            if !text.running.is_empty() {
                continue;
            }
            if under_way >= MAX_RUNNING {
                diagrams.put_off = true;
                break;
            }
            let (begin, answer) = (begin.clone(), Arc::default());
            let running = spawn(jobs, begin, &id, &text.source, size, answer, true);
            text.running.push(running);
            under_way += 1;
            begun = true;
        }
        begun
    }

    /// Drops the drawings of the document at `path`, which was closed.
    /// Returns the numbers of the jobs that were making more,
    /// for the caller to cancel them in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Vec<u64> {
        let closed = self.of.remove(path);
        let texts = closed.into_iter().flat_map(|diagrams| diagrams.texts);
        let running = texts.flat_map(|text| text.running);
        running.map(|running| running.number).collect()
    }

    /// Sets what every worker calls before it draws.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    /// Sets what gives the formulas their pictures.
    pub(crate) fn set_pictures(
        &mut self,
        of: impl Fn(&str) -> Option<PictureSize> + Send + Sync + 'static,
    ) {
        self.pictures = Some(Arc::new(of));
    }
}

impl Diagrams {
    /// The diagrams of `document`, of which nothing is known.
    fn of(document: &Document) -> Diagrams {
        let (mut found, mut formulas) = (Vec::new(), Vec::new());
        drawables_in(&document.blocks, &mut |block| match &block.kind {
            BlockKind::Math { tex, .. } => formulas.push((block.id.clone(), tex.clone())),
            _ => found.push(block),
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
            (block.id.clone(), at)
        });
        let blocks = blocks.collect();
        Diagrams {
            revision: document.revision,
            blocks,
            texts,
            formulas,
            rooms: None,
            put_off: false,
        }
    }

    /// Takes over what `before` knows of the texts that are here too.
    /// Returns the jobs that draw the others.
    fn take_over(&mut self, before: Diagrams) -> Vec<Running> {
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
        known.into_values().flat_map(|text| text.running).collect()
    }

    /// Finds the room of every diagram in a layout, unless it is known.
    fn measure(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: layout::Glyphs,
    ) {
        let known = self.rooms.as_ref().is_some_and(|rooms| {
            // A document without diagrams has none at any width.
            rooms.cells.is_empty()
                || (rooms.width == width && rooms.glyphs == glyphs && rooms.measured == measured)
        });
        if known {
            return;
        }
        // What else a layout is made with changes no frame.
        let options = LayoutOptions {
            width: measured,
            ..LayoutOptions::default()
        };
        let ids: Vec<BlockId> = self.blocks.iter().map(|(id, _)| id.clone()).collect();
        self.rooms = Some(Rooms {
            width,
            glyphs,
            measured,
            cells: code_rooms(document, &ids, width, &options, glyphs),
        });
    }

    /// The drawings that fit the rooms measured, and the diagrams that are
    /// not drawn for them, in document order.
    fn look(&mut self) -> (layout::Drawings, Vec<Missing>) {
        let (mut drawn, mut missing) = (layout::Drawings::new(), Vec::new());
        let Some(rooms) = &self.rooms else {
            return (drawn, missing);
        };
        for text in &mut self.texts {
            text.looked_for.clear();
        }
        let glyphs = drawn_with(rooms.glyphs, rooms.measured);
        for (id, at) in &self.blocks {
            let Some(&width) = rooms.cells.get(id) else {
                continue;
            };
            match self.texts[*at].shown(Size { width, glyphs }) {
                Ok(Some(drawing)) => {
                    drawn.insert(id.clone().into(), drawing.into());
                }
                Ok(None) => {}
                Err(size) => missing.push((id.clone(), *at, size)),
            }
        }
        (drawn, missing)
    }
}

/// A diagram that is not drawn: its block, the place of its text, and the
/// size it is wanted at.
type Missing = (BlockId, usize, Size);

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

    /// The answer at `size`, now the one asked for last.
    fn answer(&mut self, size: Size) -> Option<Answer> {
        let at = self.answers.iter().position(|(of, _)| *of == size)?;
        self.answers[at..].rotate_left(1);
        self.answers.last().map(|(_, answer)| answer.clone())
    }

    /// Keeps `answer`, and no more than [`KEPT`] for each block: they may
    /// all have another room, and none is to push out what another shows.
    /// What the client looks for stays, at most two sizes for each block.
    fn keep(&mut self, size: Size, answer: Answer) {
        self.answers.retain(|(of, _)| *of != size);
        self.answers.push((size, answer));
        let most = KEPT * self.blocks.max(1);
        while self.answers.len() > most {
            let unseen = |(of, _): &(Size, Answer)| !self.looked_for.contains(of);
            let oldest = self.answers.iter().position(unseen).unwrap_or(0);
            let _ = self.answers.remove(oldest);
        }
    }

    /// What a frame with room for `size` shows: the drawing, which may be
    /// wider, or nothing when it cannot be drawn. The size to draw it at
    /// when that is not known.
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
}

/// Starts a job that tells of `block` what `answer` holds; when that is
/// nothing yet, it draws `source` first, or waits for the job that does.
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
            Ok(told(&block, answer))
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

/// The kinds of blocks that a client may show as a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawable {
    /// A code block in the language `mermaid`.
    Diagram,
    /// A formula that is a block, in a fence or not. It has a drawing only
    /// where there are pictures.
    Formula,
}

impl Drawable {
    fn of(block: &Block) -> Option<Drawable> {
        match block.kind {
            BlockKind::Math { .. } => Some(Drawable::Formula),
            _ => is_diagram(block).then_some(Drawable::Diagram),
        }
    }
}

/// What the block `id` of `document` is as a drawing, for a client; `None`
/// for a block that is never drawn. Whether there is a drawing of it is
/// [`Session::cannot_be_drawn`](crate::Session::cannot_be_drawn)'s to say.
/// Not part of the command API.
#[doc(hidden)]
pub fn drawable(document: &Document, id: &str) -> Option<Drawable> {
    Drawable::of(find(&document.blocks, id)?)
}

/// Hands the blocks among `blocks` that may be drawn, at any depth, to
/// `found`, in order.
fn drawables_in<'a>(blocks: &'a [Block], found: &mut impl FnMut(&'a Block)) {
    for block in blocks {
        if Drawable::of(block).is_some() {
            found(block);
        }
        drawables_in(&block.children, found);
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
        NotDrawn::TooLarge => ("too_large", None),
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
            assert_eq!(drawn, expected.clone().into(), "{known}");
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
}
