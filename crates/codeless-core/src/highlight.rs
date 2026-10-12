//! Lazy highlighting of an open document's code, as a job
//! (`docs/command-api.md`, Jobs): the fenced code blocks of a markdown
//! document, the whole of a `source` document in its language.
//! [`start`] returns the job's handle at once; the worker highlights
//! each block's code a chunk of
//! [`CHECKPOINT_INTERVAL`] lines at a time, the chunks nearest the
//! viewport first, and publishes each chunk's token spans as
//! `doc.progressed`:
//!
//! ```json
//! {"job":"j3","progress":{"path":"/a/README.md","revision":1,
//!   "first_line":120,"last_line":160,
//!   "tokens":[{"start":2051,"end":2053,"class":"token.keyword"}]}}
//! ```
//!
//! Lines are the document's, 1-based and inclusive; `start` and `end`
//! are byte offsets in its text. The job's result says how many code
//! lines were highlighted. Its command, as `job.status` reports it, is
//! `doc.highlight`, so it finishes with `doc.finished` too.
//!
//! **Where the highlighter lives.** Loading the syntax set costs a
//! millisecond or two, so it is loaded once per session, not per job:
//! the [`Highlights`] slot holds it, and the first worker to need it
//! loads it, off the main thread. Nothing is process-global.
//!
//! **Cancellation.** A document's highlighting is cancelled when the
//! document is closed or highlighted again (a new revision, a new
//! viewport): the job is `cancelled` at once, and the worker publishes
//! no further chunk. A worker publishes a chunk only while holding its
//! job's `live` flag, which [`Highlights::stop`] clears under the same lock, so no
//! chunk is published once `stop` returns.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use codeless_command::{Error, Registry};
use codeless_highlight::{
    CHECKPOINT_INTERVAL, Checkpointed, Highlighter, LanguageId, SyntectHighlighter, chunk_lines,
    resolve_language, viewport_order,
};
use codeless_model::{Block, BlockKind, Document, DocumentKind};
use serde_json::{Value, json};

use crate::commands::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs, Worker, number};

/// The command a highlighting job reports.
const COMMAND: &str = "doc.highlight";

/// The session's highlighting: its highlighter, loaded on first use,
/// and the job running for each document.
#[derive(Default)]
pub(crate) struct Highlights {
    highlighter: Arc<OnceLock<SyntectHighlighter>>,
    running: HashMap<String, Running>,
}

/// A document's highlighting job.
struct Running {
    job: String,
    /// Cleared by [`Highlights::stop`]; a chunk is published only while it is set.
    live: Arc<Mutex<bool>>,
}

/// Starts highlighting the code of the open document `path`
/// (`None`: the current one), nearest the 1-based document lines
/// `viewport` first. A job already highlighting that document is
/// cancelled first.
pub(crate) fn start(
    registry: &mut Registry,
    path: Option<&str>,
    viewport: Option<Range<usize>>,
) -> Result<Handle, Error> {
    let open = registry
        .state::<Open>()
        .expect("the session slot is inserted at registration");
    let document = match path {
        Some(path) => open.get(path).ok_or_else(|| {
            Error::not_found("doc.not_open", format!("`{path}` is not open"))
                .with_data("path", path.into())
        })?,
        None => open
            .current()
            .ok_or_else(|| Error::not_found("doc.no_current", "no document is open"))?,
    }
    .clone();
    let threshold = registry
        .state::<ConfigLoad>()
        .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
            config.long_line_threshold()
        });
    let highlights = registry
        .state_mut::<Highlights>()
        .expect("the highlighting slot is inserted at registration");
    let stopped = highlights.stop(&document.path);
    let highlighter = Arc::clone(&highlights.highlighter);
    let live = Arc::new(Mutex::new(true));
    let path = document.path.clone();
    let work = {
        let live = Arc::clone(&live);
        move |worker: &Worker| {
            let highlighter = highlighter.get_or_init(SyntectHighlighter::new);
            run(highlighter, &document, threshold, viewport, worker, &live)
        }
    };
    let jobs = registry
        .state_mut::<Jobs>()
        .expect("the jobs slot is inserted at registration");
    if let Some(n) = stopped {
        jobs.cancel(n);
    }
    let handle = jobs.spawn(COMMAND, Box::new(work));
    registry
        .state_mut::<Highlights>()
        .expect("the highlighting slot is inserted at registration")
        .running
        .insert(
            path,
            Running {
                job: handle.job.clone(),
                live,
            },
        );
    Ok(handle)
}

impl Highlights {
    /// Stops the highlighting of the document at `path`, if any: its
    /// worker publishes nothing more. Returns the job's number, for the
    /// caller to cancel it in [`Jobs`].
    pub(crate) fn stop(&mut self, path: &str) -> Option<u64> {
        let running = self.running.remove(path)?;
        *running.live.lock().unwrap_or_else(|e| e.into_inner()) = false;
        number(&running.job)
    }
}

/// A run of code to highlight, a fenced block or a whole source file:
/// its language, and its code lines as byte
/// ranges of the document text with the 0-based document line of each.
struct Unit {
    language: LanguageId,
    lines: Vec<Range<usize>>,
    /// Per line: too long to give to the highlighter, which sees an
    /// empty line in its place.
    guarded: Vec<bool>,
    doc_lines: Vec<usize>,
}

/// The worker: highlights every chunk of every unit in viewport order,
/// publishing each as it is done.
fn run(
    highlighter: &SyntectHighlighter,
    document: &Document,
    threshold: usize,
    viewport: Option<Range<usize>>,
    worker: &Worker,
    live: &Mutex<bool>,
) -> Result<Value, Error> {
    let highlighted =
        highlight_chunks(highlighter, document, threshold, viewport, |doc, tokens| {
            let live = live.lock().unwrap_or_else(|e| e.into_inner());
            if !*live || worker.is_cancelled() {
                return Err(Error::cancelled(
                    "job.cancelled",
                    "highlighting was cancelled",
                ));
            }
            worker.progress(json!({
                "path": document.path,
                "revision": document.revision,
                "first_line": doc.start,
                "last_line": doc.end - 1,
                "tokens": tokens,
            }));
            Ok(())
        })?;
    Ok(json!({
        "path": document.path,
        "revision": document.revision,
        "lines": highlighted,
    }))
}

/// Highlights every chunk of every unit of `document` in viewport order
/// and hands `publish` each chunk's 1-based document lines (the end
/// excluded) and token spans; an error from `publish` ends the work.
/// Returns how many lines were highlighted.
fn highlight_chunks<H: Highlighter>(
    highlighter: &H,
    document: &Document,
    threshold: usize,
    viewport: Option<Range<usize>>,
    mut publish: impl FnMut(&Range<usize>, Vec<Value>) -> Result<(), Error>,
) -> Result<usize, Error>
where
    H::State: Clone,
{
    let text = document.text.text();
    let units = units(document, threshold);
    let mut caches: Vec<Checkpointed<H::State>> = units
        .iter()
        .map(|u| Checkpointed::new(u.language))
        .collect();
    // Every chunk: its unit, its code lines, its 1-based document lines.
    let chunks: Vec<(usize, Range<usize>, Range<usize>)> = units
        .iter()
        .enumerate()
        .flat_map(|(i, unit)| {
            chunk_lines(unit.lines.len(), CHECKPOINT_INTERVAL)
                .into_iter()
                .map(move |lines| {
                    let first = unit.doc_lines[lines.start] + 1;
                    let last = unit.doc_lines[lines.end - 1] + 1;
                    (i, lines, first..last + 1)
                })
        })
        .collect();
    let spans: Vec<Range<usize>> = chunks.iter().map(|(_, _, d)| d.clone()).collect();
    let code: Vec<Vec<&str>> = units
        .iter()
        .map(|u| {
            u.lines
                .iter()
                .zip(&u.guarded)
                .map(|(r, &guarded)| if guarded { "" } else { &text[r.clone()] })
                .collect()
        })
        .collect();
    let mut highlighted = 0;
    for at in viewport_order(&spans, viewport.as_ref()) {
        let (i, lines, doc) = &chunks[at];
        let unit = &units[*i];
        let classes = caches[*i].highlight(highlighter, &code[*i], lines.clone());
        let tokens: Vec<Value> = lines
            .clone()
            .zip(classes)
            .flat_map(|(line, spans)| {
                let base = unit.lines[line].start;
                spans.into_iter().map(move |s| {
                    json!({"start": base + s.range.start, "end": base + s.range.end, "class": s.class})
                })
            })
            .collect();
        publish(doc, tokens)?;
        highlighted += lines.len();
    }
    Ok(highlighted)
}

/// What `document` has to highlight: the whole of a `source` document
/// as one unit, in its language when the highlighter knows it; the
/// fenced code blocks of any other kind, in document order. A line of a
/// fence longer than `threshold` bytes is guarded, as a `line` block of a
/// `source` document is when the parser marks it.
fn units(document: &Document, threshold: usize) -> Vec<Unit> {
    if document.kind == DocumentKind::Source {
        return source_unit(document).into_iter().collect();
    }
    let mut blocks = Vec::new();
    code_blocks(&document.blocks, &mut blocks);
    let store = &document.text;
    blocks
        .into_iter()
        .filter_map(|block| {
            let BlockKind::Code {
                lang: Some(lang), ..
            } = &block.kind
            else {
                return None;
            };
            let language = resolve_language(lang)?;
            let lines = codeless_layout::code_lines(store.text(), block);
            let doc_lines = lines
                .iter()
                .map(|r| store.offset_to_pos(r.start).map_or(0, |p| p.line - 1))
                .collect();
            let guarded = lines.iter().map(|r| r.len() > threshold).collect();
            Some(Unit {
                language,
                lines,
                guarded,
                doc_lines,
            })
        })
        .filter(|unit| !unit.lines.is_empty())
        .collect()
}

/// A `source` document's lines as one unit: each `line` block's text,
/// without its terminator. `None` without a language the highlighter
/// knows, as for a fence with an unknown info string.
fn source_unit(document: &Document) -> Option<Unit> {
    let language = resolve_language(document.language.as_deref()?)?;
    let lines: Vec<Range<usize>> = document
        .blocks
        .iter()
        .map(|block| block.source.start.offset..block.source.end.offset)
        .collect();
    (!lines.is_empty()).then(|| Unit {
        language,
        doc_lines: (0..lines.len()).collect(),
        guarded: document.blocks.iter().map(|block| block.guarded).collect(),
        lines,
    })
}

fn code_blocks<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
    for block in blocks {
        if matches!(block.kind, BlockKind::Code { .. }) {
            out.push(block);
        }
        code_blocks(&block.children, out);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use codeless_highlight::Highlighted;

    use super::*;

    /// A highlighter that classes nothing and counts the lines it is given.
    #[derive(Default)]
    struct Counting {
        lines: Cell<usize>,
    }

    impl Highlighter for Counting {
        type State = ();

        fn highlight(&self, _: LanguageId, _: &str, _: Option<&()>) -> Highlighted<Self::State> {
            self.lines.set(self.lines.get() + 1);
            Highlighted {
                spans: Vec::new(),
                symbols: Vec::new(),
                state: (),
            }
        }
    }

    const LINES: usize = 12_000;

    fn source(lines: usize) -> Document {
        let text: String = (0..lines).map(|i| format!("let x{i} = {i};\n")).collect();
        codeless_source::parse(
            "big.rs",
            codeless_text::TextStore::from_bytes(text.as_bytes()),
            20_000,
        )
    }

    /// The chunk at the end, asked for first from cold, replays the
    /// lines before it once; every later chunk, anywhere in the file,
    /// starts from a checkpoint and replays nothing. Without
    /// checkpoints each chunk would replay all the lines before it.
    #[test]
    fn a_chunk_far_down_a_large_source_file_starts_from_the_nearest_checkpoint() {
        let document = source(LINES);
        let counting = Counting::default();
        let mut order = Vec::new();
        let highlighted = highlight_chunks(
            &counting,
            &document,
            20_000,
            Some(LINES - 10..LINES),
            |doc, _| {
                order.push(doc.start);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(highlighted, LINES);
        assert_eq!(
            order[0],
            LINES - CHECKPOINT_INTERVAL + 1,
            "the viewport first"
        );
        assert_eq!(
            counting.lines.get(),
            LINES + (LINES - CHECKPOINT_INTERVAL),
            "the cold start replays the lines before the viewport's chunk, once"
        );
    }
}
