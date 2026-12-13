//! Token colours: the code of the document shown, each token in its
//! class's style from the theme.
//!
//! The core highlights as a job (`Session::highlight`) and publishes
//! each chunk's token spans as `doc.progressed`. The client subscribes
//! to the session's `doc.*` events inside the process, and after each
//! dispatch [`refresh`] takes what has arrived and keeps the spans of
//! the documents it holds; [`paint`] maps them to cells through the
//! layout's position map, as search marks are, so only cells that show
//! a token's bytes change: never a frame, a gutter or prose. A token's
//! style replaces the code's own on its cells; the cursor line's
//! overlay stays, and search marks, the selection and the column cursor
//! are painted after it. Nothing waits for the job: a document is shown
//! at once without colour, and a chunk colours its rows at the next
//! frame after it arrives, where the client's diff writes only the rows
//! that changed.
//!
//! **Waking the loop.** A chunk is published on the job's worker
//! thread, and the loop sleeps until an event comes. [`listen`] starts
//! a thread that posts the loop an event for every chunk; the loop
//! then catches up as after any dispatch. The core's loop has no event
//! of its own for this, so the thread posts the one a finished job
//! does, which collects nothing when no job has finished.
//!
//! **When the job is started.** For the document shown, when the client
//! holds nothing for its revision (it became the one shown, or its
//! revision changed), with the view's source lines as the viewport, so
//! that the chunks around what is read come first. It is started again
//! with a new viewport only when the view has moved [`FAR_LINES`] or
//! more past the viewport last given while spans are still missing: the
//! job is running, was stopped, or its spans were cut to the bound.
//! Starting it cancels the one running for the document (the core
//! does). With no colour to draw the client never starts it; the
//! session does, when the client asks for a source document's outline
//! ([`crate::window_tests::oracle::toc::refresh`]).
//!
//! **What is kept.** The spans of the [`MAX_DOCUMENTS`] documents shown
//! most recently, so coming back to one of them shows its colours at
//! once; of one document at most [`MAX_TOKENS`] spans, the chunks
//! farthest from the viewport last given dropped first. A document
//! that is closed, or shown at another revision, loses its spans.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::mpsc::Receiver;
use std::thread;

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_core::runtime::Event;
use ratatui::buffer::Buffer;
use serde_json::Value;

use crate::window_tests::oracle::EventLoop;
use crate::window_tests::oracle::style::{cell_style, overlaid};
use crate::window_tests::oracle::view::ViewState;

/// How many documents' spans are kept: the ones shown most recently.
pub(crate) const MAX_DOCUMENTS: usize = 8;

/// How many spans are kept of one document.
pub(crate) const MAX_TOKENS: usize = 200_000;

/// How many source lines past the viewport last given the view must be
/// for the job to be started again: one chunk of the job's.
pub(crate) const FAR_LINES: usize = 500;

/// The token spans the client holds, and its subscription to the
/// events that bring them.
#[derive(Default)]
pub(crate) struct Tokens {
    /// The session's `doc.*` events, once subscribed.
    events: Option<Receiver<Published>>,
    /// Whether [`listen`] started its thread.
    listening: bool,
    /// The documents held, the one shown most recently last.
    held: Vec<Held>,
    /// The token classes seen; a span names its class by its place here.
    classes: Vec<String>,
}

/// One document's spans.
struct Held {
    path: String,
    revision: u64,
    /// The chunks that arrived, by the offset of their first span.
    chunks: BTreeMap<usize, Chunk>,
    /// How many spans the chunks hold.
    count: usize,
    /// The job highlighting the document, while it runs.
    job: Option<String>,
    /// The 1-based source lines, end excluded, the job was last started
    /// for; `None` until it was.
    viewport: Option<Range<usize>>,
    /// Whether the job ran to its end.
    complete: bool,
    /// Whether chunks were dropped to stay within [`MAX_TOKENS`].
    trimmed: bool,
}

/// The spans of one `doc.progressed`: the 1-based source lines it
/// covers, both included, and its spans in source order.
struct Chunk {
    first: usize,
    last: usize,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    end: usize,
    /// The class, as its place in [`Tokens::classes`].
    class: usize,
}

/// The document the area shows: what the session calls it, and the
/// 1-based source lines on screen, end excluded.
struct Shown {
    path: String,
    revision: u64,
    lines: Range<usize>,
}

impl Tokens {
    /// Takes one of the session's events: a chunk of a document held at
    /// that revision is kept, any other is dropped; a job that finished
    /// or a document that was closed is noted.
    pub(crate) fn take(&mut self, name: &str, data: &Value) {
        match name {
            "doc.progressed" => self.progressed(&data["progress"]),
            "doc.finished" => self.finished(data),
            "doc.closed" => self
                .held
                .retain(|held| Some(held.path.as_str()) != data["path"].as_str()),
            _ => {}
        }
    }

    fn progressed(&mut self, progress: &Value) {
        let number = |value: &Value| usize::try_from(value.as_u64()?).ok();
        let (Some(path), Some(revision)) =
            (progress["path"].as_str(), progress["revision"].as_u64())
        else {
            return;
        };
        let Some(held) = self
            .held
            .iter_mut()
            .find(|held| held.path == path && held.revision == revision)
        else {
            return;
        };
        let (Some(first), Some(last)) = (
            number(&progress["first_line"]),
            number(&progress["last_line"]),
        ) else {
            return;
        };
        let classes = &mut self.classes;
        let mut spans: Vec<Span> = progress["tokens"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|token| {
                Some(Span {
                    start: number(&token["start"])?,
                    end: number(&token["end"])?,
                    class: class(classes, token["class"].as_str()?),
                })
            })
            .collect();
        spans.sort_by_key(|span| span.start);
        held.insert(Chunk { first, last, spans });
    }

    fn finished(&mut self, status: &Value) {
        let Some(job) = status["job"].as_str() else {
            return;
        };
        if let Some(held) = self
            .held
            .iter_mut()
            .find(|held| held.job.as_deref() == Some(job))
        {
            held.job = None;
            held.complete = status["state"] == "done";
        }
    }

    /// Makes `shown` the document shown most recently, holding nothing
    /// for it when it is new or at another revision than the one held,
    /// and dropping the document shown longest ago beyond
    /// [`MAX_DOCUMENTS`]. Returns whether the job is to be started.
    fn show(&mut self, shown: &Shown) -> bool {
        let at = self.held.iter().position(|held| held.path == shown.path);
        let held = match at.map(|at| self.held.remove(at)) {
            Some(held) if held.revision == shown.revision => held,
            _ => Held::new(shown),
        };
        let start = held.wants(&shown.lines);
        self.held.push(held);
        if self.held.len() > MAX_DOCUMENTS {
            self.held.remove(0);
        }
        start
    }

    /// Notes that `job` was started for `shown`, with its lines as the
    /// viewport.
    fn started(&mut self, shown: &Shown, job: String) {
        if let Some(held) = self.of(&shown.path, shown.revision) {
            held.job = Some(job);
            held.viewport = Some(shown.lines.clone());
            held.complete = false;
            held.trimmed = false;
        }
    }

    fn of(&mut self, path: &str, revision: u64) -> Option<&mut Held> {
        self.held
            .iter_mut()
            .find(|held| held.path == path && held.revision == revision)
    }
}

/// The place of `name` among `classes`, added when it is new.
fn class(classes: &mut Vec<String>, name: &str) -> usize {
    classes
        .iter()
        .position(|known| known == name)
        .unwrap_or_else(|| {
            classes.push(name.to_owned());
            classes.len() - 1
        })
}

impl Held {
    fn new(shown: &Shown) -> Held {
        Held {
            path: shown.path.clone(),
            revision: shown.revision,
            chunks: BTreeMap::new(),
            count: 0,
            job: None,
            viewport: None,
            complete: false,
            trimmed: false,
        }
    }

    /// Whether the job is to be started with `lines` on screen: it never
    /// was, or the view is far from the viewport it was given and spans
    /// are missing.
    fn wants(&self, lines: &Range<usize>) -> bool {
        let Some(viewport) = &self.viewport else {
            return true;
        };
        let far =
            lines.start >= viewport.end + FAR_LINES || lines.end + FAR_LINES <= viewport.start;
        far && (!self.complete || self.trimmed)
    }

    /// Keeps `chunk`, in place of the one that started at the same
    /// offset, then drops the chunks farthest from the viewport while
    /// there are more than [`MAX_TOKENS`] spans.
    fn insert(&mut self, chunk: Chunk) {
        let Some(key) = chunk.spans.first().map(|span| span.start) else {
            return;
        };
        self.count += chunk.spans.len();
        if let Some(replaced) = self.chunks.insert(key, chunk) {
            self.count -= replaced.spans.len();
        }
        while self.count > MAX_TOKENS {
            let first = self.chunks.first_key_value().map(|(_, c)| self.distance(c));
            let last = self.chunks.last_key_value().map(|(_, c)| self.distance(c));
            let dropped = if first > last {
                self.chunks.pop_first()
            } else {
                self.chunks.pop_last()
            };
            let Some((_, dropped)) = dropped else { return };
            self.count -= dropped.spans.len();
            self.trimmed = true;
        }
    }

    /// How many lines `chunk` is from the viewport last given; 0 when
    /// they overlap.
    fn distance(&self, chunk: &Chunk) -> usize {
        let viewport = self.viewport.clone().unwrap_or(1..2);
        if chunk.last < viewport.start {
            viewport.start - chunk.last
        } else {
            (chunk.first + 1).saturating_sub(viewport.end)
        }
    }

    /// The class of the span `offset` is in, if any.
    fn class_at(&self, offset: usize) -> Option<usize> {
        let (_, chunk) = self.chunks.range(..=offset).next_back()?;
        let after = chunk.spans.partition_point(|span| span.start <= offset);
        let span = chunk.spans.get(after.checked_sub(1)?)?;
        (offset < span.end).then_some(span.class)
    }
}

/// The document the area shows and the source lines on screen; `None`
/// without a client, or while the area shows no document of the
/// session's.
fn shown(view: &ViewState) -> Option<Shown> {
    let area = view.area();
    let path = area.path.clone()?;
    let revision = area.revision()?;
    let rows = view.doc_rows().ok()?;
    let lines = area.layout.lines.get(area.top..)?;
    let first = lines.first()?;
    let last = lines.get(rows.saturating_sub(1)).or(lines.last())?;
    Some(Shown {
        path,
        revision,
        lines: first.source.start.line..last.source.end.line + 1,
    })
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Subscribes the client to the session's `doc.*` events, once. The
/// queue has no bound: [`refresh`] empties it after every dispatch.
fn subscribe(session: &mut Session) {
    if view_of(session).tokens.events.is_some() {
        return;
    }
    let events = session.registry().bus().subscribe_in_process("doc.*");
    view_of(session).tokens.events = Some(events);
}

/// Takes the events that arrived since the last dispatch, and starts
/// the highlighting of the document shown when it is due; see the
/// module documentation. A client that is not `coloured` starts
/// nothing and holds nothing.
pub(crate) fn refresh(session: &mut Session, coloured: bool) {
    subscribe(session);
    let view = view_of(session);
    let arrived: Vec<Published> = view
        .tokens
        .events
        .iter()
        .flat_map(Receiver::try_iter)
        .collect();
    for event in &arrived {
        view.tokens.take(&event.name, &event.data);
    }
    if !coloured {
        return;
    }
    let Some(shown) = shown(view) else { return };
    if !view.tokens.show(&shown) {
        return;
    }
    // A document the session no longer has open is not highlighted.
    if let Ok(handle) = session.highlight(Some(&shown.path), Some(shown.lines.clone())) {
        view_of(session).tokens.started(&shown, handle.job);
    }
}

/// Has every chunk the session publishes wake `event_loop`, which then
/// [`refresh`]es; once per loop. The thread ends with the loop or the
/// session, whichever goes first.
pub(crate) fn listen(event_loop: &mut EventLoop) {
    let sender = event_loop.sender();
    let session = event_loop.session_mut();
    if std::mem::replace(&mut view_of(session).tokens.listening, true) {
        return;
    }
    // The client's own subscription comes first: a chunk is in its
    // queue before the loop is woken for it.
    subscribe(session);
    let chunks = session.registry().bus().subscribe("doc.progressed");
    thread::spawn(move || {
        for _ in chunks {
            if sender.send(Event::JobFinished).is_err() {
                return;
            }
        }
    });
}

/// Colours the code of the document rows already in `buffer`: the
/// document starts at column `left`, `rows` rows from row 0.
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    let area = view.area();
    let tokens = &view.tokens;
    let Some(held) = tokens.held.iter().find(|held| {
        Some(held.path.as_str()) == area.path.as_deref() && Some(held.revision) == area.revision()
    }) else {
        return;
    };
    if held.chunks.is_empty() {
        return;
    }
    let styles: Vec<_> = tokens
        .classes
        .iter()
        .map(|class| view.theme.resolve(class))
        .collect();
    let overlay = view.theme.resolve("cursor.line");
    crate::window_tests::oracle::search_marks::paint_source(
        view,
        buffer,
        left,
        rows,
        |line, offset| {
            let style = styles[held.class_at(offset)?];
            Some(if line == area.cursor {
                overlaid(style, &overlay)
            } else {
                style
            })
        },
        |cell, style| {
            let style = cell_style(&style);
            cell.fg = style.fg.unwrap_or_default();
            cell.modifier = style.add_modifier;
        },
    );
}
