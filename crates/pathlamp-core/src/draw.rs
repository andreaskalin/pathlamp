//! The drawings of a document's diagrams (`doc.draw`, `view.draw`): the
//! code blocks in the language [`LANGUAGE`] as rows of text
//! ([`pathlamp_draw::mermaid_text`]).
//!
//! **Always a job.** A hard diagram takes many frames, and nothing says
//! beforehand which is one. A command and a client get their drawings
//! from the same worker and the same store, [`Drawings`]: one answer (a
//! drawing, or why there is none) for a block of a document and revision
//! at a width and with a glyph set. A command always starts a job, one
//! that has nothing to draw when the answer is known. A client asks for
//! what there is ([`Drawings::of_view`]), which starts the jobs that are
//! missing, and asks again when a job has ended.
//!
//! **What a client starts.** At most one drawing of a block is under way,
//! whoever started it, and [`MAX_RUNNING`] of all: a drawing cannot be
//! stopped halfway, so of the widths a window is dragged over only the
//! first and the last are drawn. A block that does not fit its frame
//! ([`NotDrawn::TooNarrow`]) is drawn at the width it needs.
//!
//! **What ends an answer.** Closing or reloading the document drops all
//! of its answers and cancels its jobs. A block keeps those of the last
//! [`KEPT`] widths it was asked for at.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use pathlamp_command::Registry;
use pathlamp_draw::{Glyphs, NotDrawn, Role, TextDrawing, mermaid_text};
use pathlamp_layout::{self as layout, BlockId, LayoutOptions, code_lines, code_rooms};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind};
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use serde_json::{Value, json};

use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs, State, Work, number};

/// The command of the jobs, also of those a client starts.
const COMMAND: &str = "doc.draw";

/// The language of the code blocks that are diagrams.
const LANGUAGE: &str = "mermaid";

/// How many drawings of all documents are under way before a client
/// starts no more: each has a thread of its own.
const MAX_RUNNING: usize = 4;

/// How many answers are kept of one block.
const KEPT: usize = 8;

/// What a worker calls before it draws; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// A drawing, or why there is none.
type Answer = Result<Arc<TextDrawing>, NotDrawn>;

/// What a block is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    /// The most cells a row may take.
    pub(crate) width: usize,
    pub(crate) glyphs: Glyphs,
}

/// A job that draws a block.
struct Running {
    block: BlockId,
    size: Size,
    job: Handle,
    number: u64,
    /// Where the worker leaves its answer.
    answer: Arc<Mutex<Option<Answer>>>,
    /// Whether a client's need started it, not a command.
    for_view: bool,
}

/// The cells each diagram of a document has in its frame, and what the
/// layout was that they were measured in.
struct Rooms {
    width: usize,
    glyphs: layout::Glyphs,
    measured: WidthOptions,
    cells: BTreeMap<BlockId, usize>,
}

/// What is known of the diagrams of one revision of a document.
#[derive(Default)]
struct Diagrams {
    revision: u64,
    /// The answers of each block, the one asked for last at the end.
    answers: HashMap<BlockId, Vec<(Size, Answer)>>,
    running: Vec<Running>,
    rooms: Option<Rooms>,
}

/// The slot of the drawings, by document path, and of the jobs making
/// them.
#[derive(Default)]
pub(crate) struct Drawings {
    of: HashMap<String, Diagrams>,
    hold: Option<Hold>,
}

impl Drawings {
    /// The drawings there are for a client that lays `document` out at
    /// `width` columns with `glyphs`, its text `measured` so
    /// ([`LayoutOptions::drawings`]), each at the width its block has
    /// there or the more it needs; and starts those that are missing.
    /// None, and nothing started, while `view.draw` is false and for a
    /// document that is not markdown. `document` must not be one the
    /// registry holds borrowed.
    pub(crate) fn of_view(
        registry: &mut Registry,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: layout::Glyphs,
    ) -> layout::Drawings {
        let on = registry
            .state::<ConfigLoad>()
            .is_none_or(ConfigLoad::draws_diagrams);
        if !on || document.kind != DocumentKind::Markdown {
            return layout::Drawings::new();
        }
        Self::with(registry, |drawings, jobs| {
            jobs.collect();
            drawings.settle(jobs);
            drawings.view(document, width, measured, glyphs, jobs)
        })
        .unwrap_or_default()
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
            if !open {
                return drawings.spawn(jobs, document, block, size, None, false).job;
            }
            let diagrams = drawings.diagrams(document, jobs);
            let same = |r: &&Running| r.block == block.id && r.size == size;
            if let Some(running) = diagrams.running.iter().find(same) {
                return running.job.clone();
            }
            let known = diagrams.answer(&block.id, size);
            let running = drawings.spawn(jobs, document, block, size, known, false);
            let job = running.job.clone();
            drawings.diagrams(document, jobs).running.push(running);
            job
        })
    }

    /// The id of a job under way for the client of `document`, if any.
    pub(crate) fn awaited(&self, document: &Document) -> Option<&str> {
        let diagrams = self.of.get(&document.path)?;
        diagrams.running.first().map(|r| r.job.job.as_str())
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

    /// Takes the answers of the jobs that have ended.
    fn settle(&mut self, jobs: &Jobs) {
        for diagrams in self.of.values_mut() {
            let ended = |r: &mut Running| jobs.table().state(r.number) != Some(State::Running);
            let ended: Vec<_> = diagrams.running.extract_if(.., ended).collect();
            for running in ended {
                let state = jobs.table().state(running.number);
                let left = running
                    .answer
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                let answer = match state {
                    // Whoever asked for it does not want it any more.
                    Some(State::Cancelled) if !running.for_view => continue,
                    // Not started again and again: the block stays its
                    // source at this size.
                    Some(State::Cancelled | State::Error) => Err(NotDrawn::Invalid),
                    _ => left.unwrap_or(Err(NotDrawn::Invalid)),
                };
                diagrams.keep(running.block, running.size, answer);
            }
        }
    }

    /// What is known of the diagrams of `document` as it is now: what was
    /// of another revision is dropped and its jobs cancelled.
    fn diagrams(&mut self, document: &Document, jobs: &mut Jobs) -> &mut Diagrams {
        let known = self.of.get(&document.path);
        if known.is_some_and(|known| known.revision != document.revision) {
            for number in self.close(&document.path) {
                jobs.cancel(number);
            }
        }
        self.of
            .entry(document.path.clone())
            .or_insert_with(|| Diagrams {
                revision: document.revision,
                ..Diagrams::default()
            })
    }

    fn view(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: layout::Glyphs,
        jobs: &mut Jobs,
    ) -> layout::Drawings {
        let mut under_way: usize = self.of.values().map(|of| of.running.len()).sum();
        let diagrams = self.diagrams(document, jobs);
        diagrams.measure(document, width, measured, glyphs);
        let rooms = diagrams.rooms.iter().flat_map(|rooms| &rooms.cells);
        let sizes: Vec<_> = rooms
            .map(|(id, &width)| {
                let glyphs = drawn_with(glyphs, measured);
                (id.clone(), Size { width, glyphs })
            })
            .collect();
        let mut drawn = layout::Drawings::new();
        let mut missing = Vec::new();
        for (id, size) in sizes {
            match diagrams.shown(&id, size) {
                Ok(Some(drawing)) => {
                    drawn.insert(id, drawing);
                }
                Ok(None) => {}
                Err(size) if diagrams.running.iter().all(|r| r.block != id) => {
                    missing.push((id, size));
                }
                Err(_) => {}
            }
        }
        for (id, size) in missing {
            if under_way >= MAX_RUNNING {
                break;
            }
            let Some(block) = find(&document.blocks, &id) else {
                continue;
            };
            let running = self.spawn(jobs, document, block, size, None, true);
            self.diagrams(document, jobs).running.push(running);
            under_way += 1;
        }
        drawn
    }

    /// Starts the job that draws `block`, or that tells the answer that
    /// is `known`.
    fn spawn(
        &self,
        jobs: &mut Jobs,
        document: &Document,
        block: &Block,
        size: Size,
        known: Option<Answer>,
        for_view: bool,
    ) -> Running {
        let source = source_of(document, block);
        let hold = self.hold.clone();
        let left = Arc::new(Mutex::new(None));
        let work: Work = {
            let left = Arc::clone(&left);
            let id = block.id.clone();
            Box::new(move |_| {
                let answer = known.unwrap_or_else(|| {
                    if let Some(hold) = hold {
                        hold();
                    }
                    mermaid_text(&source, size.width, size.glyphs).map(Arc::new)
                });
                let told = told(&id, &answer);
                *left.lock().unwrap_or_else(|e| e.into_inner()) = Some(answer);
                Ok(told)
            })
        };
        let job = jobs.spawn(COMMAND, work);
        Running {
            block: block.id.clone(),
            size,
            number: number(&job.job).expect("a job's id has a number"),
            job,
            answer: left,
            for_view,
        }
    }

    /// Drops the drawings of the document at `path`, which was closed or
    /// reloaded. Returns the numbers of the jobs that were making more,
    /// for the caller to cancel them in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Vec<u64> {
        let closed = self.of.remove(path);
        let running = closed.into_iter().flat_map(|diagrams| diagrams.running);
        running.map(|running| running.number).collect()
    }

    /// Sets what every worker calls before it draws.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

impl Diagrams {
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
        let mut ids = Vec::new();
        diagrams_in(&document.blocks, &mut ids);
        self.rooms = Some(Rooms {
            width,
            glyphs,
            measured,
            cells: code_rooms(document, &ids, width, &options, glyphs),
        });
    }

    /// The answer for `block` at `size`, now the one asked for last.
    fn answer(&mut self, block: &str, size: Size) -> Option<Answer> {
        let answers = self.answers.get_mut(block)?;
        let at = answers.iter().position(|(of, _)| *of == size)?;
        answers[at..].rotate_left(1);
        answers.last().map(|(_, answer)| answer.clone())
    }

    /// Keeps `answer`, and no more than [`KEPT`] of the block.
    fn keep(&mut self, block: BlockId, size: Size, answer: Answer) {
        let answers = self.answers.entry(block).or_default();
        answers.retain(|(of, _)| *of != size);
        answers.push((size, answer));
        answers.drain(..answers.len().saturating_sub(KEPT));
    }

    /// What a frame with room for `size` shows of `block`: its drawing,
    /// which may be wider, or nothing when it cannot be drawn. The size
    /// to draw it at when that is not known.
    fn shown(&mut self, block: &str, size: Size) -> Result<Option<Arc<TextDrawing>>, Size> {
        let needs = match self.answer(block, size) {
            None => return Err(size),
            Some(Err(NotDrawn::TooNarrow { needs })) => Size {
                width: needs,
                ..size
            },
            Some(answer) => return Ok(answer.ok()),
        };
        self.answer(block, needs).map(Result::ok).ok_or(needs)
    }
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

/// The ids of the diagrams in `blocks`, at any depth.
fn diagrams_in(blocks: &[Block], ids: &mut Vec<BlockId>) {
    for block in blocks {
        if is_diagram(block) {
            ids.push(block.id.clone());
        }
        diagrams_in(&block.children, ids);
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

/// The result of a job: the rows of the drawing, or the reason why there
/// are none.
fn told(block: &str, answer: &Answer) -> Value {
    let drawing = match answer {
        Ok(drawing) => drawing,
        Err(why) => {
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
            return told;
        }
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
    use std::sync::Condvar;
    use std::sync::atomic::{AtomicUsize, Ordering};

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
        session.drawings(document, width, measured, LayoutGlyphs::Unicode)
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
    fn a_block_keeps_the_answers_it_was_asked_for_last() {
        let size = |width| Size {
            width,
            glyphs: Glyphs::Unicode,
        };
        let mut diagrams = Diagrams::default();
        for width in 0..KEPT {
            diagrams.keep("b1".into(), size(width), Err(NotDrawn::Invalid));
        }
        assert!(diagrams.answer("b1", size(0)).is_some());
        diagrams.keep("b1".into(), size(KEPT), Err(NotDrawn::Invalid));
        assert!(diagrams.answer("b1", size(0)).is_some(), "asked for again");
        assert!(diagrams.answer("b1", size(1)).is_none(), "the oldest");
        assert!(diagrams.answer("b1", size(KEPT)).is_some());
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
}
