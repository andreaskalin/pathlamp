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
//! **Markdown as it is written** ([`crate::written`]) has the same code at
//! the same places in the file, so the spans held are good for both views,
//! and one job is. It has the look of all else that is rendered too, off
//! the markdown document ([`pathlamp_core::written_pieces`]): [`Colours`]
//! has both for the source on the screen, and the renderer draws each run
//! in them, before a hint is drawn on it.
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
//! ([`crate::toc::refresh`]).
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
use pathlamp_core::written_pieces;
use pathlamp_layout::{Cell, PositionMap};
use pathlamp_theme::Style;
use ratatui::buffer::{self, Buffer};
use serde_json::Value;

use crate::EventLoop;
use crate::style::{cell_style, overlaid};
use crate::view::ViewState;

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
    /// Whether the client draws colours, as it said last.
    coloured: bool,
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
    view.tokens.coloured = coloured;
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

/// The token spans held of the document in the area, with the style of each
/// class.
struct Styled<'v> {
    held: &'v Held,
    styles: Vec<Style>,
}

impl<'v> Styled<'v> {
    /// `None` while there are none.
    fn of(view: &'v ViewState) -> Option<Styled<'v>> {
        let (tokens, area) = (&view.tokens, view.area());
        let held = tokens.held.iter().find(|held| {
            Some(held.path.as_str()) == area.path.as_deref()
                && Some(held.revision) == area.revision()
        })?;
        let classes = tokens.classes.iter();
        (!held.chunks.is_empty()).then(|| Styled {
            held,
            styles: classes.map(|class| view.theme.resolve(class)).collect(),
        })
    }

    fn at(&self, offset: usize) -> Option<Style> {
        Some(self.styles[self.held.class_at(offset)?])
    }
}

/// The colours of markdown shown as it is written, for the source on the
/// screen.
pub(crate) struct Colours<'v> {
    map: &'v PositionMap,
    /// The pieces that are not plain, in the order of the text and apart.
    pieces: Vec<(Range<usize>, Style)>,
    tokens: Option<Styled<'v>>,
}

impl<'v> Colours<'v> {
    /// `None` where the area shows something else, and for a client that
    /// draws no colours.
    pub(crate) fn of(view: &'v ViewState) -> Option<Colours<'v>> {
        let area = view.area();
        if !area.written || !view.tokens.coloured {
            return None;
        }
        let document = &area.other.as_ref()?.document;
        let shown = crate::search_marks::area_source(view).into_iter();
        let pieces = shown.flat_map(|source| written_pieces(document, source));
        let styled = pieces.map(|piece| {
            let style = view.theme.resolve_run(&piece.class, piece.linked);
            (piece.bytes, style)
        });
        Some(Colours {
            map: &area.layout.map,
            pieces: styled.collect(),
            tokens: Styled::of(view),
        })
    }

    /// The style of what the column `col` of the layout line `line` shows,
    /// if it is not plain.
    pub(crate) fn at(&self, line: usize, col: usize) -> Option<Style> {
        let offset = self.map.to_source(Cell { line, col })?;
        let token = self.tokens.as_ref().and_then(|tokens| tokens.at(offset));
        token.or_else(|| {
            let after = self.pieces.partition_point(|(at, _)| at.start <= offset);
            let (at, style) = self.pieces.get(after.checked_sub(1)?)?;
            (offset < at.end).then_some(*style)
        })
    }
}

/// Colours the code of the document rows already in `buffer`: the
/// document starts at column `left`, `rows` rows from row 0.
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    let area = view.area();
    // Markdown as it is written is drawn in its colours.
    if area.written {
        return;
    }
    let Some(tokens) = Styled::of(view) else {
        return;
    };
    let overlay = view.theme.resolve("cursor.line");
    crate::search_marks::paint_source(
        view,
        buffer,
        left,
        rows,
        |line, offset| {
            let style = tokens.at(offset)?;
            // The code of a drawn diagram is not in its cells.
            if area.is_drawn(line) {
                return None;
            }
            Some(if line == area.cursor {
                overlaid(style, &overlay)
            } else {
                style
            })
        },
        |cell, style| set_style(cell, &style),
    );
}

/// Draws `cell` in `style` and in nothing else.
pub(crate) fn set_style(cell: &mut buffer::Cell, style: &Style) {
    let style = cell_style(style);
    cell.fg = style.fg.unwrap_or_default();
    cell.modifier = style.add_modifier;
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::Size;
    use crate::view::{render, text_lines};

    fn document(path: &str, lines: Range<usize>) -> Shown {
        Shown {
            path: path.to_owned(),
            revision: 1,
            lines,
        }
    }

    /// Shows `shown` as [`refresh`] does, the job started when it is
    /// due as `job`; whether it was.
    fn show(tokens: &mut Tokens, shown: &Shown, job: &str) -> bool {
        let start = tokens.show(shown);
        if start {
            tokens.started(shown, job.to_owned());
        }
        start
    }

    fn progressed(
        path: &str,
        revision: u64,
        lines: (usize, usize),
        tokens: &[(usize, usize, &str)],
    ) -> Value {
        let tokens: Vec<Value> = tokens
            .iter()
            .map(|(start, end, class)| json!({"start": start, "end": end, "class": class}))
            .collect();
        json!({"job": "j1", "progress": {
            "path": path, "revision": revision,
            "first_line": lines.0, "last_line": lines.1, "tokens": tokens,
        }})
    }

    fn finished(tokens: &mut Tokens, job: &str, state: &str) {
        tokens.take("doc.finished", &json!({"job": job, "state": state}));
    }

    /// The class name of the span at `offset` of the document at `path`.
    fn class_of<'a>(tokens: &'a Tokens, path: &str, offset: usize) -> Option<&'a str> {
        let held = tokens.held.iter().find(|held| held.path == path)?;
        Some(tokens.classes[held.class_at(offset)?].as_str())
    }

    #[test]
    fn a_span_colours_its_bytes_and_not_the_one_after() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        let chunk = [(14, 16, "token.string"), (10, 12, "token.keyword")];
        tokens.take("doc.progressed", &progressed("/a", 1, (1, 3), &chunk));
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (7, 7), &[(40, 41, "token.keyword")]),
        );
        let classes: Vec<_> = (8..18)
            .map(|offset| class_of(&tokens, "/a", offset))
            .collect();
        let (keyword, string) = (Some("token.keyword"), Some("token.string"));
        assert_eq!(
            classes,
            [
                None, None, keyword, keyword, None, None, string, string, None, None
            ]
        );
        assert_eq!(class_of(&tokens, "/a", 39), None);
        assert_eq!(class_of(&tokens, "/a", 40), keyword);
        assert_eq!(class_of(&tokens, "/a", 41), None);
        assert_eq!(tokens.classes, ["token.string", "token.keyword"]);
    }

    #[test]
    fn a_chunk_is_kept_only_for_a_document_held_at_its_revision() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        tokens.take(
            "doc.progressed",
            &progressed("/b", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        tokens.take(
            "doc.progressed",
            &progressed("/a", 2, (1, 1), &[(0, 9, "token.keyword")]),
        );
        assert_eq!(class_of(&tokens, "/a", 3), None);
        assert_eq!(tokens.held.len(), 1);
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        assert_eq!(class_of(&tokens, "/a", 3), Some("token.keyword"));
        let malformed = [
            json!({"progress": {"path": "/a", "revision": 1, "last_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "revision": 1, "first_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "first_line": 1, "last_line": 1,
                "tokens": [{"start": 20, "end": 29, "class": "token.keyword"}]}}),
            json!({"progress": {"path": "/a", "revision": 1, "first_line": 1, "last_line": 1,
                "tokens": [{"start": 20, "class": "token.keyword"}, {"start": 20, "end": 29}]}}),
        ];
        for data in &malformed {
            tokens.take("doc.progressed", data);
            assert_eq!(class_of(&tokens, "/a", 23), None, "{data}");
        }
    }

    #[test]
    fn the_job_is_started_for_a_document_new_to_the_client_or_at_a_new_revision() {
        let mut tokens = Tokens::default();
        assert!(show(&mut tokens, &document("/a", 1..40), "j1"));
        assert!(!show(&mut tokens, &document("/a", 1..40), "j2"), "it runs");
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        let revised = Shown {
            revision: 2,
            ..document("/a", 1..40)
        };
        assert!(show(&mut tokens, &revised, "j2"));
        assert_eq!(class_of(&tokens, "/a", 3), None, "the old spans are gone");
        assert_eq!(tokens.held.len(), 1);
    }

    #[test]
    fn a_view_far_from_the_viewport_given_starts_a_running_job_again() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1000..1040), "j1");
        for near in [1000..1040, 1039..1079, 1539..1579, 461..501, 1..1100] {
            assert!(
                !show(&mut tokens, &document("/a", near.clone()), "j2"),
                "{near:?}"
            );
        }
        assert!(show(&mut tokens, &document("/a", 1540..1580), "j2"));
        assert!(!show(&mut tokens, &document("/a", 2079..2119), "j3"));
        assert!(show(&mut tokens, &document("/a", 1000..1040), "j3"));
        assert!(show(&mut tokens, &document("/a", 460..500), "j4"));
    }

    #[test]
    fn a_job_that_ran_to_its_end_is_not_started_again() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        finished(&mut tokens, "j9", "done");
        tokens.take("doc.finished", &json!({"state": "done"}));
        assert!(
            show(&mut tokens, &document("/a", 5000..5040), "j2"),
            "another job's end"
        );
        finished(&mut tokens, "j2", "done");
        assert!(!show(&mut tokens, &document("/a", 1..40), "j3"));
        assert!(!show(&mut tokens, &document("/a", 9000..9040), "j3"));
    }

    #[test]
    fn a_job_that_was_cancelled_or_failed_is_started_again_by_a_far_view_only() {
        for state in ["cancelled", "error"] {
            let mut tokens = Tokens::default();
            show(&mut tokens, &document("/a", 1..40), "j1");
            finished(&mut tokens, "j1", state);
            assert!(!show(&mut tokens, &document("/a", 30..70), "j2"), "{state}");
            assert!(
                show(&mut tokens, &document("/a", 5000..5040), "j2"),
                "{state}"
            );
            // The job started again is the one whose end counts.
            finished(&mut tokens, "j1", "done");
            assert!(show(&mut tokens, &document("/a", 1..40), "j3"), "{state}");
        }
    }

    #[test]
    fn a_closed_document_loses_its_spans_and_is_highlighted_when_shown_again() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        show(&mut tokens, &document("/b", 1..40), "j2");
        tokens.take(
            "doc.progressed",
            &progressed("/a", 1, (1, 1), &[(0, 9, "token.keyword")]),
        );
        tokens.take("doc.closed", &json!({"path": "/a"}));
        tokens.take("doc.opened", &json!({"path": "/b"}));
        assert_eq!(tokens.held.len(), 1);
        assert_eq!(tokens.held[0].path, "/b");
        assert!(show(&mut tokens, &document("/a", 1..40), "j3"));
        assert_eq!(class_of(&tokens, "/a", 3), None);
    }

    #[test]
    fn the_documents_shown_most_recently_are_held_and_no_more() {
        let mut tokens = Tokens::default();
        for n in 0..MAX_DOCUMENTS {
            assert!(show(&mut tokens, &document(&format!("/{n}"), 1..40), "j"));
        }
        assert_eq!(tokens.held.len(), MAX_DOCUMENTS);
        assert!(
            !show(&mut tokens, &document("/0", 1..40), "j"),
            "still held"
        );
        assert!(show(&mut tokens, &document("/new", 1..40), "j"));
        let held: Vec<&str> = tokens.held.iter().map(|held| held.path.as_str()).collect();
        assert_eq!(held, ["/2", "/3", "/4", "/5", "/6", "/7", "/0", "/new"]);
        assert!(
            show(&mut tokens, &document("/1", 1..40), "j"),
            "dropped, so again"
        );
    }

    /// A chunk of `count` one-byte spans over the 500 lines from
    /// `first`, at offsets that follow the lines.
    fn chunk(first: usize, count: usize) -> Chunk {
        let spans = (0..count)
            .map(|n| Span {
                start: first * 1000 + n * 2,
                end: first * 1000 + n * 2 + 1,
                class: 0,
            })
            .collect();
        Chunk {
            first,
            last: first + 499,
            spans,
        }
    }

    /// A document with the viewport `viewport` and five chunks of a
    /// quarter of [`MAX_TOKENS`] spans each, from lines 1, 501, 1001,
    /// 1501 and 2001, of which four fit: the first lines of those kept.
    fn kept(viewport: Option<Range<usize>>) -> (Held, Vec<usize>) {
        let mut held = Held::new(&document("/a", 1..2));
        held.viewport = viewport;
        for first in [1, 501, 1001, 1501] {
            held.insert(chunk(first, MAX_TOKENS / 4));
        }
        assert!(!held.trimmed, "the bound itself is kept");
        held.insert(chunk(2001, MAX_TOKENS / 4));
        let firsts = held.chunks.values().map(|chunk| chunk.first).collect();
        (held, firsts)
    }

    #[test]
    fn the_chunks_farthest_from_the_viewport_are_dropped_beyond_the_bound() {
        let (held, firsts) = kept(Some(1000..1040));
        assert_eq!(firsts, [1, 501, 1001, 1501], "the last is 962 lines away");
        assert!(held.trimmed);
        assert_eq!(held.count, MAX_TOKENS);
        assert_eq!(held.class_at(1_501_000), Some(0));
        assert_eq!(held.class_at(2_001_000), None);

        assert_eq!(kept(Some(2400..2440)).1, [501, 1001, 1501, 2001]);
        assert_eq!(kept(Some(1260..1300)).1, [501, 1001, 1501, 2001]);
        let top = kept(None).1;
        assert_eq!(top, [1, 501, 1001, 1501], "before a job is started");
    }

    #[test]
    fn of_two_chunks_equally_far_the_later_is_dropped() {
        // Lines 1..=500 end 750 lines before 1250; 2001.. starts 750
        // after 1251, the last line of the viewport.
        let (held, firsts) = kept(Some(1250..1252));
        assert_eq!(held.distance(&chunk(1, 1)), 750);
        assert_eq!(held.distance(&chunk(2001, 1)), 750);
        assert_eq!(held.distance(&chunk(1001, 1)), 0);
        assert_eq!(
            held.distance(&chunk(751, 1)),
            0,
            "its last line is the first in view"
        );
        assert_eq!(held.distance(&chunk(1252, 1)), 1);
        assert_eq!(firsts, [1, 501, 1001, 1501]);
    }

    #[test]
    fn a_chunk_that_arrives_again_takes_the_place_of_the_first() {
        let mut held = Held::new(&document("/a", 1..2));
        held.insert(chunk(1, MAX_TOKENS));
        held.insert(chunk(1, MAX_TOKENS));
        held.insert(chunk(501, 0));
        assert_eq!(held.count, MAX_TOKENS);
        assert_eq!(held.chunks.len(), 1);
        assert!(!held.trimmed, "the bound is not passed at the bound");
        held.insert(chunk(501, 1));
        assert!(held.trimmed);
        assert_eq!(held.count, MAX_TOKENS);
    }

    #[test]
    fn starting_the_job_again_forgets_that_chunks_were_dropped() {
        let mut tokens = Tokens::default();
        show(&mut tokens, &document("/a", 1..40), "j1");
        tokens.held[0].insert(chunk(1, MAX_TOKENS));
        tokens.held[0].insert(chunk(501, 1));
        finished(&mut tokens, "j1", "done");
        assert!(!show(&mut tokens, &document("/a", 100..140), "j2"), "near");
        assert!(
            show(&mut tokens, &document("/a", 5000..5040), "j2"),
            "cut, and far"
        );
        finished(&mut tokens, "j2", "done");
        assert!(!show(&mut tokens, &document("/a", 9000..9040), "j3"));
    }

    const POOL: [&str; 6] = [
        "fn main() { let s = \"text\"; }",
        "// a comment that is long enough to wrap in a narrow view of the code",
        "    let wide = \"日本語\"; // wide",
        "\tindented(with, a, tab);",
        "x",
        "let y = 1 + 2 * 3; let z = y; let w = z; let v = w; let u = v; let t = u;",
    ];

    const CLASSES: [&str; 4] = [
        "token.keyword",
        "token.string",
        "token.comment",
        "token.none",
    ];

    /// A markdown text of the code blocks `blocks` (lines of `POOL`)
    /// between paragraphs, and the tokens of its code: each word of
    /// each code line a span, classed by `picks` in turn, as
    /// `(line, start, end, class)`.
    fn generated(
        blocks: &[Vec<usize>],
        picks: &[usize],
    ) -> (String, Vec<(usize, usize, usize, &'static str)>) {
        let mut text = String::from("Prose first, with fn and \"text\" in it.\n\n");
        let mut tokens = Vec::new();
        let mut picks = picks.iter().cycle();
        for block in blocks {
            text.push_str("```nolang\n");
            for &line in block {
                let code = POOL[line % POOL.len()];
                let number = text.lines().count() + 1;
                let mut at = 0;
                for word in code.split(' ').filter(|word| !word.is_empty()) {
                    let start = at + code[at..].find(word).expect("the word is in the line");
                    at = start + word.len();
                    let class = CLASSES[picks.next().expect("picks is not empty") % CLASSES.len()];
                    tokens.push((number, text.len() + start, text.len() + at, class));
                }
                text.push_str(code);
                text.push('\n');
            }
            text.push_str("```\n\nProse between, with let in it.\n\n");
        }
        (text, tokens)
    }

    /// A session showing `text` at `width` columns.
    fn viewing(text: &str, width: u16) -> (Session, Size, String, tempfile::TempDir) {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-tui-tokens-")
            .tempdir()
            .unwrap();
        let path = tmp.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let size = Size { width, height: 60 };
        view_of(&mut session).attach(size);
        let opened = session
            .dispatch("doc.open", json!({ "path": path.to_str().unwrap() }))
            .unwrap();
        crate::view::follow(&mut session);
        (
            session,
            size,
            opened["path"].as_str().unwrap().to_owned(),
            tmp,
        )
    }

    #[test]
    fn the_viewport_is_the_source_lines_on_screen_with_the_end_excluded() {
        let text: String = (1..=100).map(|n| format!("Paragraph {n}.\n\n")).collect();
        let (mut session, _, path, _tmp) = viewing(&text, 40);
        let view = view_of(&mut session);
        // 58 document rows: 29 paragraphs and the blank lines between.
        let top = shown(view).expect("a document is shown");
        assert_eq!((top.path, top.revision), (path, 1));
        assert_eq!(top.lines, 1..59);
        view.area_mut().top = 10;
        assert_eq!(shown(view).unwrap().lines, 11..69);
        view.area_mut().top = view.area().layout.lines.len() - 3;
        let end = shown(view).unwrap().lines;
        assert_eq!(end.len(), 3, "{end:?}: the rows the document still has");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// Whatever chunks arrive in whatever order, the text drawn is
        /// the text drawn without tokens, a cell that shows a byte of
        /// an arrived token has that token's class's style, and every
        /// other cell is as it was.
        #[test]
        fn chunks_in_any_order_colour_their_tokens_cells_and_change_no_text(
            blocks in prop::collection::vec(prop::collection::vec(0..POOL.len(), 1..6), 1..4),
            picks in prop::collection::vec(0..CLASSES.len(), 1..12),
            sizes in prop::collection::vec(1..4usize, 1..6),
            order in prop::collection::vec(any::<prop::sample::Index>(), 0..12),
            width in prop::sample::select(vec![24u16, 40, 100]),
            cursor in 0..12usize,
        ) {
            let (text, tokens) = generated(&blocks, &picks);
            let (mut session, size, path, _tmp) = viewing(&text, width);
            let view = view_of(&mut session);
            view.area_mut().cursor = cursor.min(view.area().layout.lines.len() - 1);
            let shown = shown(view).expect("a document is shown");
            prop_assert!(view.tokens.show(&shown));
            let plain = render(view, size);

            // Chunks of consecutive code lines, as many lines as `sizes` say in turn.
            let mut lines: Vec<usize> = tokens.iter().map(|token| token.0).collect();
            lines.dedup();
            let mut chunks: Vec<&[usize]> = Vec::new();
            let mut rest = lines.as_slice();
            for size in sizes.iter().cycle() {
                if rest.is_empty() {
                    break;
                }
                let (chunk, after) = rest.split_at((*size).min(rest.len()));
                chunks.push(chunk);
                rest = after;
            }
            let mut arrived: Vec<(usize, usize, &str)> = Vec::new();
            for index in &order {
                let chunk = chunks[index.index(chunks.len())];
                let spans: Vec<_> = tokens
                    .iter()
                    .filter(|token| chunk.contains(&token.0))
                    .map(|&(_, start, end, class)| (start, end, class))
                    .collect();
                let lines = (chunk[0], chunk[chunk.len() - 1]);
                view.tokens.take("doc.progressed", &progressed(&path, 1, lines, &spans));
                view.tokens.take("doc.progressed", &progressed(&path, 2, (1, 1), &[(0, 30, "token.string")]));
                arrived.extend(spans);

                let drawn = render(view, size);
                prop_assert_eq!(text_lines(&drawn), text_lines(&plain));
                let area = view.area();
                let overlay = view.theme.resolve("cursor.line");
                for y in 1..size.height - 1 {
                    for x in 0..size.width {
                        let cell = Cell { line: area.top + usize::from(y - 1), col: usize::from(x) };
                        let class = area
                            .layout
                            .map
                            .to_source(cell)
                            .and_then(|offset| arrived.iter().find(|span| (span.0..span.1).contains(&offset)))
                            .map(|span| span.2);
                        let Some(class) = class else {
                            prop_assert_eq!(&drawn[(x, y)], &plain[(x, y)], "cell {},{}", x, y);
                            continue;
                        };
                        let mut style = view.theme.resolve(class);
                        if cell.line == area.cursor {
                            style = overlaid(style, &overlay);
                        }
                        let mut expected = plain[(x, y)].clone();
                        expected.fg = cell_style(&style).fg.expect("a cell style has a colour");
                        expected.modifier = cell_style(&style).add_modifier;
                        prop_assert_eq!(&drawn[(x, y)], &expected, "cell {},{} of {}", x, y, class);
                    }
                }
            }
        }
    }
}
