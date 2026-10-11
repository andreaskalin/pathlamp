//! Token colours: the code of the document shown, each token in its
//! class's style from the theme.
//!
//! The core highlights as a job (`Session::highlight`) and publishes
//! each chunk's token spans as `doc.progressed`. The client subscribes
//! to the session's `doc.*` events inside the process, and after each
//! dispatch [`refresh`] takes what has arrived and keeps the spans of
//! the document it shows; [`paint`] maps them to cells through the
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
//! that the chunks around what is read come first. With no colour to
//! draw it is never started.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::mpsc::Receiver;
use std::thread;

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_core::runtime::Event;
use ratatui::buffer::Buffer;
use serde_json::Value;

use crate::EventLoop;
use crate::style::{cell_style, overlaid};
use crate::view::ViewState;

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
    /// The 1-based source lines, end excluded, the job was last started
    /// for; `None` until it was.
    viewport: Option<Range<usize>>,
}

/// The spans of one `doc.progressed`, in source order.
struct Chunk {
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
    /// that revision is kept, any other is dropped.
    pub(crate) fn take(&mut self, name: &str, data: &Value) {
        if name == "doc.progressed" {
            self.progressed(&data["progress"]);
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
        // A chunk says which lines it covers.
        if number(&progress["first_line"]).is_none() || number(&progress["last_line"]).is_none() {
            return;
        }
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
        held.insert(Chunk { spans });
    }

    /// Makes `shown` the document held, holding nothing for it when it
    /// is new or at another revision than the one held. Returns whether
    /// the job is to be started.
    fn show(&mut self, shown: &Shown) -> bool {
        self.held
            .retain(|held| held.path == shown.path && held.revision == shown.revision);
        if self.held.is_empty() {
            self.held.push(Held::new(shown));
        }
        self.held[0].viewport.is_none()
    }

    /// Notes that the job was started for `shown`, with its lines as
    /// the viewport.
    fn started(&mut self, shown: &Shown) {
        if let Some(held) = self.of(&shown.path, shown.revision) {
            held.viewport = Some(shown.lines.clone());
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
            viewport: None,
        }
    }

    /// Keeps `chunk`, in place of the one that started at the same
    /// offset.
    fn insert(&mut self, chunk: Chunk) {
        let Some(key) = chunk.spans.first().map(|span| span.start) else {
            return;
        };
        self.chunks.insert(key, chunk);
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
        .expect("the session has the view extension (codeless_tui::register)")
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
    if session
        .highlight(Some(&shown.path), Some(shown.lines.clone()))
        .is_ok()
    {
        view_of(session).tokens.started(&shown);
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
    crate::search_marks::paint_source(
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use codeless_layout::Cell;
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
    fn show(tokens: &mut Tokens, shown: &Shown, _job: &str) -> bool {
        let start = tokens.show(shown);
        if start {
            tokens.started(shown);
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
    fn viewing(text: &str, width: u16) -> (Session, Size, String) {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-tui-tokens-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let size = Size { width, height: 60 };
        view_of(&mut session).attach(size);
        let opened = session
            .dispatch("doc.open", json!({ "path": path.to_str().unwrap() }))
            .unwrap();
        crate::view::follow(&mut session);
        (session, size, opened["path"].as_str().unwrap().to_owned())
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
            let (mut session, size, path) = viewing(&text, width);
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
