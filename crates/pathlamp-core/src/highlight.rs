//! Lazy highlighting of an open document's code, as a job
//! (`docs/command-api.md`, Jobs): the fenced code blocks and the formulas of a
//! markdown document, the whole of a `source` document in its language.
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
//! **Formulas** are read as LaTeX, each by itself: one that is not finished
//! changes nothing after it. The highlighter is given the dollar signs before
//! the TeX, `$$` for a `math` fence, and the signs have no span. Formulas with
//! no code between them are published together, up to [`FORMULAS_IN_CHUNK`] and
//! [`TEX_IN_CHUNK`], so that a document of thousands has not as many events, and
//! none holds the main loop.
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
//!
//! **Symbols.** The highlighter has the symbol rules in effect (the
//! shipped files, and the user's over them; `config.reload` puts new
//! ones in effect, dropping the stored symbols), so the pass that
//! classes a `source` document's tokens finds its symbols too (`docs/architecture.md`, Symbols; P50). The worker gathers them
//! chunk by chunk and sorts them into source order. The job's result
//! says only how many there are, as `symbols`: it is copied for
//! `job.status` and for each finished event, on the main thread, so it
//! stays small. The session gets the symbols through a hook the job
//! leaves with [`Jobs::when_done`]: on the main thread, when the job
//! is collected, it moves them into the [`Symbols`] store and
//! publishes `sym.upgraded` with the document's `sym.outline` result,
//! which the worker built. A cancelled job stores and publishes
//! nothing. [`Highlights::extract`] is the same extraction for a file
//! that is not open, in the calling thread.
//!
//! **Who starts it.** A client that paints colour, with its viewport
//! ([`Session::highlight`](crate::Session::highlight)); and the session
//! itself when `doc.outline` or `sym.outline` is asked of an open
//! `source` document in a language with symbol rules whose symbols are
//! not stored, unless a job for its revision is running, so that a
//! client without colour and a script get the outline too; a job that
//! still works on the text before a reload is cancelled for it. That is
//! done once for a document and revision ([`Highlights::first_ask`]): a
//! job that was cancelled or failed is not started again by the next
//! outline.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use pathlamp_command::{Bus, Error, Registry};
use pathlamp_highlight::{
    CHECKPOINT_INTERVAL, Checkpointed, HighlightedLine, Highlighter, LanguageId, RuleSet,
    SyntectHighlighter, chunk_lines, resolve_language, viewport_order,
};
use pathlamp_index::{QueryIssue, Sources, SymbolSource, UserQuery, located};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind, Location, Span, SpanKind, Symbol};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

use crate::commands::Open;
use crate::config_files::ConfigLoad;
use crate::index::unguarded;
use crate::jobs::{Done, Handle, Jobs, Work, Worker, number};
use crate::symbols::{Outline, Source, Symbols};

/// The command a highlighting job reports.
const COMMAND: &str = "doc.highlight";

/// The session's highlighting: its highlighter, loaded on first use,
/// the job running for each document, and the symbols the finished
/// jobs extracted.
pub(crate) struct Highlights {
    /// The symbol rules in effect, which the highlighter is built with.
    rules: Arc<RuleSet>,
    /// The user's tags queries in effect, and those of them refused.
    queries: Vec<UserQuery>,
    query_issues: Vec<QueryIssue>,
    highlighter: Arc<OnceLock<SyntectHighlighter>>,
    /// The chooser over the same rules: which source reads a document,
    /// and with tree-sitter chosen, its symbols.
    sources: Arc<Sources>,
    running: HashMap<String, Running>,
    /// Shared with the jobs' completion hooks, which run on the main
    /// thread as every other user of it does: the lock is never
    /// contended.
    symbols: Arc<Mutex<Symbols>>,
    /// The revision of each document an outline has started a job for
    /// ([`first_ask`](Highlights::first_ask)).
    asked: HashMap<String, u64>,
    /// Called by every worker before it highlights anything
    /// ([`Session::hold_highlighting`](crate::Session::hold_highlighting)).
    hold: Option<Hold>,
    /// Where a collected job's `sym.upgraded` is published.
    bus: Bus,
}

/// What a test holds a highlighting job with.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// A document's highlighting job.
struct Running {
    job: String,
    /// The revision of the document it highlights.
    revision: u64,
    /// Cleared by [`Highlights::stop`]; a chunk is published only while it is set.
    live: Arc<Mutex<bool>>,
}

/// What a worker leaves for its job's completion hook.
struct Extracted {
    symbols: Vec<Symbol>,
    /// The document's `sym.outline` result, for `sym.upgraded`.
    outline: Value,
}

/// The highlighter of a session: syntect with the symbol rules in
/// effect.
fn load(rules: &RuleSet) -> SyntectHighlighter {
    SyntectHighlighter::new().with_rules(rules.rules())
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
    let document = Arc::clone(match path {
        Some(path) => open.get(path).ok_or_else(|| {
            Error::not_found("doc.not_open", format!("`{path}` is not open"))
                .with_data("path", path.into())
        })?,
        None => open
            .current()
            .ok_or_else(|| Error::not_found("doc.no_current", "no document is open"))?,
    });
    let threshold = registry
        .state::<ConfigLoad>()
        .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
            config.long_line_threshold()
        });
    let plan = registry
        .state_mut::<Highlights>()
        .expect("the highlighting slot is inserted at registration")
        .plan(document, threshold, viewport);
    let (handle, started) = plan.spawn(
        registry
            .state_mut::<Jobs>()
            .expect("the jobs slot is inserted at registration"),
    );
    registry
        .state_mut::<Highlights>()
        .expect("the highlighting slot is inserted at registration")
        .started(started);
    Ok(handle)
}

/// A highlighting job that [`Highlights::plan`] planned and nothing has
/// started yet.
pub(crate) struct Plan {
    path: String,
    revision: u64,
    /// The job that was highlighting the document, to cancel.
    stopped: Option<u64>,
    work: Work,
    done: Option<Done>,
    live: Arc<Mutex<bool>>,
}

/// A highlighting job that runs, for [`Highlights::started`].
pub(crate) struct Started {
    path: String,
    running: Running,
}

impl Plan {
    /// Starts the job in `jobs`, cancelling the one it replaces.
    pub(crate) fn spawn(self, jobs: &mut Jobs) -> (Handle, Started) {
        if let Some(n) = self.stopped {
            jobs.cancel(n);
        }
        let handle = jobs.spawn(COMMAND, self.work);
        if let (Some(done), Some(n)) = (self.done, number(&handle.job)) {
            jobs.when_done(n, done);
        }
        let started = Started {
            path: self.path,
            running: Running {
                job: handle.job.clone(),
                revision: self.revision,
                live: self.live,
            },
        };
        (handle, started)
    }
}

impl Highlights {
    /// The highlighting of a session that publishes on `bus`.
    pub(crate) fn new(bus: Bus) -> Self {
        Highlights {
            rules: Arc::new(RuleSet::shipped()),
            queries: Vec::new(),
            query_issues: Vec::new(),
            highlighter: Arc::default(),
            sources: Arc::new(Sources::shipped()),
            running: HashMap::new(),
            symbols: Arc::default(),
            asked: HashMap::new(),
            hold: None,
            bus,
        }
    }

    /// The symbol rules in effect.
    pub(crate) fn rules(&self) -> Arc<RuleSet> {
        Arc::clone(&self.rules)
    }

    /// The user's queries the chooser refused, with the reason.
    pub(crate) fn query_issues(&self) -> &[QueryIssue] {
        &self.query_issues
    }

    /// The chooser of the rules in effect.
    pub(crate) fn sources(&self) -> Arc<Sources> {
        Arc::clone(&self.sources)
    }

    /// Puts `rules` and the user's tags `queries` in effect. The same
    /// files and queries as those in effect change nothing but where
    /// the files came from, and give
    /// `None`. Otherwise the highlighter is built again with them when
    /// next needed, the stored symbols and the record of what an
    /// outline asked for are dropped, and the jobs running, which began
    /// under the old rules, are stopped: `Some` of the documents they
    /// were highlighting with their job numbers, for the caller to
    /// cancel in [`Jobs`], which also drops what a finished one has not
    /// yet handed over, and to start the highlighting of again.
    pub(crate) fn set_rules(
        &mut self,
        rules: Arc<RuleSet>,
        queries: &[UserQuery],
    ) -> Option<Vec<(String, u64)>> {
        let same = self.rules.files() == rules.files() && self.queries == queries;
        self.rules = rules;
        if same {
            return None;
        }
        self.highlighter = Arc::default();
        let (sources, issues) = Sources::with_queries(self.rules.as_ref().clone(), queries);
        self.sources = Arc::new(sources);
        self.queries = queries.to_vec();
        self.query_issues = issues;
        self.symbols().clear();
        self.asked.clear();
        let paths: Vec<String> = self.running.keys().cloned().collect();
        Some(
            paths
                .into_iter()
                .filter_map(|path| Some((path.clone(), self.stop(&path)?)))
                .collect(),
        )
    }

    /// Plans the highlighting of `document`, nearest the 1-based
    /// document lines `viewport` first, and stops the job already
    /// highlighting it. The caller starts the plan with [`Plan::spawn`]
    /// and reports it with [`started`](Highlights::started): the jobs
    /// are another slot of the session.
    pub(crate) fn plan(
        &mut self,
        document: Arc<Document>,
        threshold: usize,
        viewport: Option<Range<usize>>,
    ) -> Plan {
        let stopped = self.stop(&document.path);
        let highlighter = Arc::clone(&self.highlighter);
        let rules = Arc::clone(&self.rules);
        let sources = Arc::clone(&self.sources);
        let source = symbol_source(&document, &sources);
        let hold = self.hold.clone();
        let live = Arc::new(Mutex::new(true));
        let path = document.path.clone();
        let revision = document.revision;
        // A `source` document's symbols go to the store when the job is
        // collected; no other kind has any.
        let extracted = (document.kind == DocumentKind::Source).then(|| Arc::new(Mutex::new(None)));
        let done = extracted.clone().map(|extracted| {
            let symbols = Arc::clone(&self.symbols);
            let bus = self.bus.clone();
            let path = path.clone();
            let done: Done = Box::new(move || {
                let extracted: Option<Extracted> =
                    extracted.lock().unwrap_or_else(|e| e.into_inner()).take();
                let Some(extracted) = extracted else {
                    return;
                };
                symbols.lock().unwrap_or_else(|e| e.into_inner()).store(
                    &path,
                    revision,
                    extracted.symbols,
                );
                bus.publish(
                    "sym.upgraded",
                    json!({
                        "command": "sym.outline",
                        "query": {"path": path},
                        "result": extracted.outline,
                    }),
                );
            });
            done
        });
        let work = {
            let live = Arc::clone(&live);
            move |worker: &Worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let highlighter = highlighter.get_or_init(|| load(&rules));
                let tree_sitter = (source == Source::TreeSitter).then_some(sources.as_ref());
                let (result, symbols) = run(
                    highlighter,
                    &document,
                    threshold,
                    viewport,
                    tree_sitter,
                    worker,
                    &live,
                )?;
                if let Some(extracted) = extracted {
                    let outline = Outline::complete(&symbols, source);
                    *extracted.lock().unwrap_or_else(|e| e.into_inner()) = Some(Extracted {
                        symbols,
                        outline: serde_json::to_value(outline).expect("an outline serialises"),
                    });
                }
                Ok(result)
            }
        };
        Plan {
            path,
            revision,
            stopped,
            work: Box::new(work),
            done,
            live,
        }
    }

    /// The job `started` runs is the one highlighting its document.
    pub(crate) fn started(&mut self, started: Started) {
        self.running.insert(started.path, started.running);
    }

    /// The number of the job last started for the document at `path`
    /// and not stopped since, when it was started for this `revision`; it
    /// may have finished.
    pub(crate) fn job(&self, path: &str, revision: u64) -> Option<u64> {
        let running = self.running.get(path)?;
        number(&running.job).filter(|_| running.revision == revision)
    }

    /// Whether an outline of the document at `path` may start a job
    /// for its `revision`: true once, so a job that was cancelled or
    /// failed is not started again by every outline asked after it.
    pub(crate) fn first_ask(&mut self, path: &str, revision: u64) -> bool {
        self.asked.insert(path.to_owned(), revision) != Some(revision)
    }

    /// Stops the highlighting of the document at `path`, if any: its
    /// worker publishes nothing more. Returns the job's number, for the
    /// caller to cancel it in [`Jobs`].
    pub(crate) fn stop(&mut self, path: &str) -> Option<u64> {
        let running = self.running.remove(path)?;
        *running.live.lock().unwrap_or_else(|e| e.into_inner()) = false;
        number(&running.job)
    }

    /// The document at `path` was closed: stops its highlighting as
    /// [`stop`](Highlights::stop) does, and drops its symbols.
    pub(crate) fn close(&mut self, path: &str) -> Option<u64> {
        self.symbols().forget(path);
        self.asked.remove(path);
        self.stop(path)
    }

    /// Sets what every worker calls before it highlights anything.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    fn symbols(&self) -> std::sync::MutexGuard<'_, Symbols> {
        self.symbols.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The outline of the open `source` document at `path` as the
    /// highlighting job of its `revision` extracted it; empty and not
    /// complete until that job has been collected. A document no
    /// symbol source reads has none to wait for: empty and complete.
    pub(crate) fn outline(&self, path: &str, revision: u64, source: Source) -> Outline {
        match self.symbols().of(path, revision) {
            Some(symbols) => Outline::complete(symbols, source),
            None if source == Source::None => Outline::complete(&[], source),
            None => Outline::pending(source),
        }
    }

    /// The symbols `keep` picks of the open document at `path`, as the
    /// highlighting job of its `revision` extracted them, in source
    /// order; `None` until that job has been collected.
    pub(crate) fn symbols_where(
        &self,
        path: &str,
        revision: u64,
        keep: impl Fn(&Symbol) -> bool,
    ) -> Option<Vec<Symbol>> {
        let symbols = self.symbols();
        let extracted = symbols.of(path, revision)?;
        Some(extracted.iter().filter(|s| keep(s)).cloned().collect())
    }

    /// The outline of the `source` document `document`, which is not
    /// open: extracted here, in the calling thread, in one pass over
    /// the whole of it: with tree-sitter chosen, one parse, and no
    /// highlighting, which nothing would see.
    pub(crate) fn extract(&self, document: &Document, threshold: usize) -> Outline {
        let source = symbol_source(document, &self.sources);
        if source == Source::TreeSitter {
            return Outline::complete(&parsed(&self.sources, document), source);
        }
        let highlighter = self.highlighter.get_or_init(|| load(&self.rules));
        let mut symbols = Vec::new();
        let extracted: Result<usize, Error> = highlight_chunks(
            highlighter,
            document,
            threshold,
            None,
            || true,
            |chunk| {
                symbols.extend(chunk.parts.iter().flat_map(|part| part.symbols(document)));
                Ok(())
            },
        );
        debug_assert!(extracted.is_ok(), "nothing cancels the pass");
        Outline::complete(&symbols, source)
    }
}

/// Which symbol source reads `document`, as the chooser `sources`
/// picks it for a `source` document's language; none for a document
/// of any other kind or in a language no source covers.
pub(crate) fn symbol_source(document: &Document, sources: &Sources) -> Source {
    match (document.kind, document.language.as_deref()) {
        (DocumentKind::Source, Some(language)) => Source::from(sources.which(language)),
        _ => Source::None,
    }
}

/// The symbols of the `source` document `document` as the chooser
/// `sources` reads its text, in source order: what a tree-sitter
/// grammar finds, nested. A line too long to highlight is blank to
/// it, as it is to the scopes and to the index.
fn parsed(sources: &Sources, document: &Document) -> Vec<Symbol> {
    let language = document.language.as_deref().unwrap_or_default();
    let found = sources.symbols(&document.path, language, &unguarded(document));
    found.map_or_else(Vec::new, |found| {
        located(&document.path, &document.text, found)
    })
}

/// A run of code to highlight, a fenced block, a formula or a whole
/// source file: its language, and its code lines as byte
/// ranges of the document text with the 0-based document line of each.
struct Unit {
    language: LanguageId,
    /// Of a formula.
    tex: Option<Tex>,
    lines: Vec<Range<usize>>,
    /// Per line: too long to give to the highlighter, which sees an
    /// empty line in its place.
    guarded: Vec<bool>,
    doc_lines: Vec<usize>,
}

/// What the highlighter is given of a formula that is not in its lines as
/// they are written.
struct Tex {
    /// The dollar signs before the first line: without them the syntax reads
    /// TeX as text.
    sign: &'static str,
    /// Where a bar is written with a backslash that is not of the TeX, as in a
    /// table: the places of the backslashes, in order.
    bars: Vec<usize>,
}

impl Tex {
    /// The bars on the line at `line`.
    fn bars_on(&self, line: &Range<usize>) -> &[usize] {
        let first = self.bars.partition_point(|&bar| bar < line.start);
        let after = self.bars.partition_point(|&bar| bar < line.end);
        &self.bars[first..after]
    }
}

impl Unit {
    /// The lines as the highlighter is given them, but for those that
    /// [`rewritten`](Unit::rewritten) has.
    fn written<'t>(&self, text: &'t str) -> Vec<&'t str> {
        let lines = self.lines.iter().zip(&self.guarded);
        lines
            .map(|(line, &guarded)| if guarded { "" } else { &text[line.clone()] })
            .collect()
    }

    /// The lines that the highlighter is given otherwise than they are
    /// written, by their place in the unit.
    fn rewritten(&self, text: &str) -> Vec<(usize, String)> {
        let Some(tex) = &self.tex else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (n, line) in self.lines.iter().enumerate() {
            let end = if self.guarded[n] {
                line.start
            } else {
                line.end
            };
            let bars = tex.bars_on(&(line.start..end));
            if n > 0 && bars.is_empty() {
                continue;
            }
            let mut given = if n == 0 { tex.sign } else { "" }.to_owned();
            let mut from = line.start;
            for &bar in bars {
                given.push_str(&text[from..bar]);
                from = bar + 1;
            }
            given.push_str(&text[from..end]);
            out.push((n, given));
        }
        out
    }

    /// The bytes of the document that the bytes `given` of the line `n` are,
    /// as the highlighter was given it; `None` if they are in the sign.
    fn place(&self, n: usize, given: &Range<usize>) -> Option<Range<usize>> {
        let line = &self.lines[n];
        let Some(tex) = &self.tex else {
            return Some(line.start + given.start..line.start + given.end);
        };
        let sign = if n == 0 { tex.sign.len() } else { 0 };
        if given.end <= sign {
            return None;
        }
        let bars = tex.bars_on(line);
        let place = |at: usize| {
            let mut place = line.start + at.saturating_sub(sign);
            for &bar in bars {
                if bar >= place {
                    break;
                }
                // Its backslash was not given.
                place += 1;
            }
            place
        };
        Some(place(given.start)..place(given.end))
    }
}

/// How many formulas there are in a chunk at most: a screen has the colours of
/// its own soon, and a document of thousands not as many events.
const FORMULAS_IN_CHUNK: usize = 100;

/// How many bytes of TeX there are in a chunk of several formulas at most: about
/// a screen of them.
const TEX_IN_CHUNK: usize = 4 * 1024;

/// What is highlighted and published at once.
struct Chunk<'a> {
    /// Its 1-based document lines, the end excluded.
    doc: Range<usize>,
    /// In the order of the text.
    parts: Vec<Part<'a>>,
}

/// Lines of a unit, highlighted.
struct Part<'a> {
    unit: &'a Unit,
    /// The lines of the unit, and what the highlighter found in each.
    lines: Range<usize>,
    highlighted: Vec<HighlightedLine>,
}

impl Part<'_> {
    /// The part's token spans, as `doc.progressed` gives them.
    fn tokens(&self) -> Vec<Value> {
        self.lines
            .clone()
            .zip(&self.highlighted)
            .flat_map(|(line, highlighted)| {
                highlighted.spans.iter().filter_map(move |s| {
                    let place = self.unit.place(line, &s.range)?;
                    Some(json!({"start": place.start, "end": place.end, "class": s.class}))
                })
            })
            .collect()
    }

    /// The part's symbols, in the order of `document`'s text, each at
    /// its name. The scope tier knows no extent and no nesting.
    fn symbols<'a>(&'a self, document: &'a Document) -> impl Iterator<Item = Symbol> + 'a {
        self.lines
            .clone()
            .zip(&self.highlighted)
            .flat_map(move |(line, highlighted)| {
                let base = self.unit.lines[line].start;
                highlighted.symbols.iter().filter_map(move |s| {
                    let pos = document.text.offset_to_pos(base + s.range.start).ok()?;
                    Some(Symbol {
                        name: s.name.clone(),
                        kind: s.kind,
                        role: s.role,
                        location: Location::new(document.path.as_str(), pos),
                        extent: None,
                        level: 1,
                        stale: None,
                    })
                })
            })
    }
}

/// The worker: highlights every chunk of every unit in viewport order,
/// publishing each as it is done. Returns the job's result, and the
/// symbols of a `source` document in source order: those the chunks'
/// scopes found, or with `tree_sitter`, the chooser's with tree-sitter
/// chosen, from one parse of the whole text after the last chunk, so
/// that the colours of the viewport do not wait for it.
fn run(
    highlighter: &SyntectHighlighter,
    document: &Document,
    threshold: usize,
    viewport: Option<Range<usize>>,
    tree_sitter: Option<&Sources>,
    worker: &Worker,
    live: &Mutex<bool>,
) -> Result<(Value, Vec<Symbol>), Error> {
    let scopes = document.kind == DocumentKind::Source && tree_sitter.is_none();
    let mut symbols = Vec::new();
    let go_on = || *live.lock().unwrap_or_else(|e| e.into_inner()) && !worker.is_cancelled();
    let highlighted =
        highlight_chunks(highlighter, document, threshold, viewport, go_on, |chunk| {
            let tokens: Vec<Value> = chunk.parts.iter().flat_map(Part::tokens).collect();
            if scopes {
                symbols.extend(chunk.parts.iter().flat_map(|part| part.symbols(document)));
            }
            let live = live.lock().unwrap_or_else(|e| e.into_inner());
            if !*live || worker.is_cancelled() {
                return Err(cancelled());
            }
            worker.progress(json!({
                "path": document.path,
                "revision": document.revision,
                "first_line": chunk.doc.start,
                "last_line": chunk.doc.end - 1,
                "tokens": tokens,
            }));
            Ok(())
        })?;
    if let Some(sources) = tree_sitter {
        symbols = parsed(sources, document);
        let live = live.lock().unwrap_or_else(|e| e.into_inner());
        if !*live || worker.is_cancelled() {
            return Err(cancelled());
        }
    }
    // The chunks came in viewport order.
    symbols.sort_by_key(|symbol| symbol.location.pos.offset);
    let result = json!({
        "path": document.path,
        "revision": document.revision,
        "lines": highlighted,
        "symbols": symbols.len(),
    });
    Ok((result, symbols))
}

/// Why a highlighting job that was stopped ended.
fn cancelled() -> Error {
    Error::cancelled("job.cancelled", "highlighting was cancelled")
}

/// Highlights every chunk of every unit of `document` in viewport order
/// and hands `publish` each chunk as it is done; an error from
/// `publish` ends the work. `go_on` is asked before each piece of at
/// most [`CHECKPOINT_INTERVAL`] lines, those above a chunk as those of
/// it; `false` ends the work as cancelled. Returns how many lines were
/// highlighted.
fn highlight_chunks<H: Highlighter>(
    highlighter: &H,
    document: &Document,
    threshold: usize,
    viewport: Option<Range<usize>>,
    go_on: impl Fn() -> bool,
    mut publish: impl FnMut(Chunk<'_>) -> Result<(), Error>,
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
    let chunks = planned(&units);
    let spans: Vec<Range<usize>> = chunks.iter().map(|chunk| chunk.doc.clone()).collect();
    let rewritten: Vec<Vec<(usize, String)>> = units.iter().map(|u| u.rewritten(text)).collect();
    let code: Vec<Vec<&str>> = units
        .iter()
        .zip(&rewritten)
        .map(|(u, rewritten)| {
            let mut lines = u.written(text);
            for (n, line) in rewritten {
                lines[*n] = line;
            }
            lines
        })
        .collect();
    let mut highlighted = 0;
    for at in viewport_order(&spans, viewport.as_ref()) {
        let chunk = &chunks[at];
        // A chunk far down has all the lines above it to go over first.
        for (i, lines) in &chunk.parts {
            loop {
                if !go_on() {
                    return Err(cancelled());
                }
                if !caches[*i].approach(highlighter, &code[*i], lines.start) {
                    break;
                }
            }
        }
        let mut part = |(i, lines): &(usize, Range<usize>)| {
            highlighted += lines.len();
            Part {
                unit: &units[*i],
                lines: lines.clone(),
                highlighted: caches[*i].highlight_lines(highlighter, &code[*i], lines.clone()),
            }
        };
        publish(Chunk {
            doc: chunk.doc.clone(),
            parts: chunk.parts.iter().map(&mut part).collect(),
        })?;
    }
    Ok(highlighted)
}

/// A [`Chunk`] that is to be highlighted.
struct Planned {
    /// Its 1-based document lines, the end excluded.
    doc: Range<usize>,
    /// The units in it by their place, each with its lines of the unit.
    parts: Vec<(usize, Range<usize>)>,
}

/// The chunks of `units`, in their order. One of code is lines of one unit,
/// and formulas with no code between them are together in one, within the
/// bounds on their number, their lines and their bytes.
fn planned(units: &[Unit]) -> Vec<Planned> {
    let mut chunks: Vec<Planned> = Vec::new();
    // Whether the last chunk is of formulas.
    let mut of_formulas = false;
    // The bytes of the last chunk.
    let mut bytes = 0;
    for (i, unit) in units.iter().enumerate() {
        for lines in chunk_lines(unit.lines.len(), CHECKPOINT_INTERVAL) {
            let own: usize = unit.lines[lines.clone()].iter().map(Range::len).sum();
            let first = unit.doc_lines[lines.start] + 1;
            let end = unit.doc_lines[lines.end - 1] + 2;
            match chunks.last_mut() {
                Some(last)
                    if of_formulas
                        && unit.tex.is_some()
                        && last.parts.len() < FORMULAS_IN_CHUNK
                        && end <= last.doc.start + CHECKPOINT_INTERVAL
                        && bytes + own <= TEX_IN_CHUNK =>
                {
                    bytes += own;
                    last.doc.end = end;
                    last.parts.push((i, lines));
                }
                _ => {
                    bytes = own;
                    chunks.push(Planned {
                        doc: first..end,
                        parts: vec![(i, lines)],
                    });
                }
            }
            of_formulas = unit.tex.is_some();
        }
    }
    chunks
}

/// What `document` has to highlight: the whole of a `source` document
/// as one unit, in its language when the highlighter knows it; the
/// fenced code blocks and the formulas of any other kind, in document order.
/// A line of a fence or of a formula longer than `threshold` bytes is guarded,
/// as a `line` block of a `source` document is when the parser marks it.
fn units(document: &Document, threshold: usize) -> Vec<Unit> {
    if document.kind == DocumentKind::Source {
        return source_unit(document).into_iter().collect();
    }
    if document.kind == DocumentKind::Blame {
        return blame_unit(document, threshold).into_iter().collect();
    }
    if document.kind == DocumentKind::Diff {
        return diff_units(document, threshold);
    }
    let mut finder = Finder {
        store: &document.text,
        threshold,
        latex: resolve_language("latex"),
        units: Vec::new(),
    };
    finder.in_blocks(&document.blocks);
    finder.units
}

/// Finds the code and the formulas among the blocks of a document.
struct Finder<'d> {
    store: &'d TextStore,
    threshold: usize,
    latex: Option<LanguageId>,
    units: Vec<Unit>,
}

impl Finder<'_> {
    fn in_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match &block.kind {
                BlockKind::Code {
                    lang: Some(lang), ..
                } => self.add_fence(block, resolve_language(lang), None),
                BlockKind::Math { fence: Some(_), .. } => {
                    let tex = Tex {
                        sign: "$$",
                        bars: Vec::new(),
                    };
                    self.add_fence(block, self.latex, Some(tex));
                }
                BlockKind::Math { tex, fence: None } => self.add_formula(&block.spans, tex),
                _ => self.in_spans(&block.spans),
            }
            for cell in block.rows.iter().flatten() {
                self.in_spans(cell);
            }
            self.in_blocks(&block.children);
        }
    }

    fn in_spans(&mut self, spans: &[Span]) {
        for span in spans {
            match (span.kind, &span.tex) {
                (SpanKind::Math, Some(tex)) => self.add_formula(&span.children, tex),
                _ => self.in_spans(&span.children),
            }
        }
    }

    /// The lines within the fence of `block`.
    fn add_fence(&mut self, block: &Block, language: Option<LanguageId>, tex: Option<Tex>) {
        let Some(language) = language else { return };
        let lines = pathlamp_layout::code_lines(self.store.text(), block);
        let line_of =
            |r: &Range<usize>| self.store.offset_to_pos(r.start).map_or(0, |p| p.line - 1);
        let doc_lines = lines.iter().map(line_of).collect();
        self.add(language, tex, lines, doc_lines);
    }

    /// The formula `tex`, of which `written` is what is written, its marks
    /// included.
    fn add_formula(&mut self, written: &[Span], tex: &str) {
        let (Some(language), Some(first)) = (self.latex, written.first()) else {
            return;
        };
        let text = self.store.text();
        let mut lines = Vec::new();
        let mut doc_lines = Vec::new();
        let mut bars = Vec::new();
        for on_line in written.split_inclusive(|leaf| leaf.kind == SpanKind::Break) {
            let (start, end) = (
                on_line[0].source.start,
                on_line[on_line.len() - 1].source.end,
            );
            // The blanks at the end of the line are the break's.
            let line = text[start.offset..end.offset].trim_end_matches(['\r', '\n']);
            lines.push(start.offset..start.offset + line.len());
            doc_lines.push(start.line - 1);
            let is_bar = |leaf: &&Span| leaf.text == "|" && bytes_of(leaf).len() == 2;
            bars.extend(
                on_line
                    .iter()
                    .filter(is_bar)
                    .map(|leaf| bytes_of(leaf).start),
            );
        }
        let (sign, marks) = marks(&text[bytes_of(first).start..], tex);
        if let Some(line) = lines.first_mut() {
            line.start = (line.start + marks).min(line.end);
        }
        if let Some(line) = lines.last_mut() {
            line.end = line.end.saturating_sub(marks).max(line.start);
        }
        self.add(language, Some(Tex { sign, bars }), lines, doc_lines);
    }

    fn add(
        &mut self,
        language: LanguageId,
        tex: Option<Tex>,
        lines: Vec<Range<usize>>,
        doc_lines: Vec<usize>,
    ) {
        if lines.is_empty() {
            return;
        }
        self.units.push(Unit {
            language,
            tex,
            guarded: lines.iter().map(|r| r.len() > self.threshold).collect(),
            lines,
            doc_lines,
        });
    }
}

fn bytes_of(span: &Span) -> Range<usize> {
    span.source.start.offset..span.source.end.offset
}

/// The dollar signs of the formula `tex`, with which `written` starts, and how
/// long the marks at each end of it are: `$`, `$$`, or `$` and backticks.
fn marks(written: &str, tex: &str) -> (&'static str, usize) {
    if written.starts_with("$$") {
        return ("$$", 2);
    }
    let ticks = |text: &str| text.len() - text.trim_start_matches('`').len();
    let sign = written.strip_prefix('$').unwrap_or(written);
    ("$", 1 + ticks(sign).saturating_sub(ticks(tex)))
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
        tex: None,
        doc_lines: (0..lines.len()).collect(),
        guarded: document.blocks.iter().map(|block| block.guarded).collect(),
        lines,
    })
}

/// A `blame` document's code as one unit in the file's language: the
/// last span of each `line` block, which is the file's line without the
/// gutter. `None` without a language the highlighter knows. A line
/// longer than `threshold` bytes is guarded.
fn blame_unit(document: &Document, threshold: usize) -> Option<Unit> {
    let language = resolve_language(document.language.as_deref()?)?;
    let lines: Vec<Range<usize>> = document
        .blocks
        .iter()
        .map(|block| {
            block.spans.last().map_or_else(
                || block.source.end.offset..block.source.end.offset,
                |span| span.source.start.offset..span.source.end.offset,
            )
        })
        .collect();
    (!lines.is_empty()).then(|| Unit {
        language,
        tex: None,
        doc_lines: (0..lines.len()).collect(),
        guarded: lines.iter().map(|r| r.len() > threshold).collect(),
        lines,
    })
}

/// The class and the text, without its terminator, of a `diff` line of
/// one span: a header, a hunk header or a prelude line.
fn diff_line<'t, 'b>(text: &'t str, block: &'b Block) -> Option<(&'b str, &'t str)> {
    match block.spans.as_slice() {
        [span] => Some((
            span.class.as_deref()?,
            text[block.source.start.offset..block.source.end.offset].trim_end_matches(['\r', '\n']),
        )),
        _ => None,
    }
}

/// A `diff` document's hunks, each one unit in the language of its
/// file: the code span (the last) of each added and context line, which
/// are the new file's lines in order. A file's section starts at its
/// `diff --git` line and its language comes from the path that line
/// names; a document with no such line (`git.diff` of one file) has the
/// language its own `language` says. A removed line is in no unit:
/// mixed in, a line that opens a string or a comment would colour the
/// new lines after it. No unit without a language the highlighter
/// knows. A line longer than `threshold` bytes is guarded.
fn diff_units(document: &Document, threshold: usize) -> Vec<Unit> {
    let text = document.text.text();
    let file_line = |block: &Block| {
        diff_line(text, block)
            .filter(|(class, line)| *class == "diff.meta" && line.starts_with("diff --git "))
            .map(|(_, line)| line)
    };
    let mut language = document.language.as_deref().and_then(resolve_language);
    let mut units: Vec<Unit> = Vec::new();
    // Whether the hunk being read has a unit, the last one.
    let mut in_unit = false;
    for (i, block) in document.blocks.iter().enumerate() {
        if let Some(line) = file_line(block) {
            let after = document.blocks[i + 1..]
                .iter()
                .take_while(|b| file_line(b).is_none())
                .map_while(|b| diff_line(text, b))
                .take_while(|(class, _)| *class != "diff.hunk")
                .map(|(_, line)| line);
            let path = crate::commands::diff_file_path(line, after);
            language = pathlamp_source::detect_language(&path, "").and_then(resolve_language);
            in_unit = false;
            continue;
        }
        let class = block.spans.last().and_then(|span| span.class.as_deref());
        match (class, units.last_mut()) {
            (Some("diff.hunk"), _) => {
                in_unit = language.is_some();
                if let Some(language) = language {
                    units.push(Unit {
                        language,
                        tex: None,
                        lines: Vec::new(),
                        guarded: Vec::new(),
                        doc_lines: Vec::new(),
                    });
                }
            }
            // A line of a hunk: its code is its last span. `git show`'s
            // message lines, classed `diff.context` too, come before
            // the first hunk.
            (Some("diff.added" | "diff.context"), Some(unit))
                if in_unit && block.spans.len() == 2 =>
            {
                let code = &block.spans[1].source;
                unit.doc_lines.push(code.start.line - 1);
                unit.guarded
                    .push(code.end.offset - code.start.offset > threshold);
                unit.lines.push(code.start.offset..code.end.offset);
            }
            _ => {}
        }
    }
    units.retain(|unit| !unit.lines.is_empty());
    units
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;

    use pathlamp_highlight::Highlighted;
    use proptest::prelude::*;

    use super::*;
    use crate::in_turns::in_turns;
    use crate::thread_time::thread_time;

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
        pathlamp_source::parse(
            "big.rs",
            pathlamp_text::TextStore::from_bytes(text.as_bytes()),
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
            || true,
            |chunk| {
                order.push(chunk.doc.start);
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

    /// A job that is cancelled at any line, wherever the view is, goes
    /// over no more than an interval of lines after it.
    #[test]
    fn a_cancelled_pass_ends_within_one_interval_of_lines() {
        let document = source(LINES);
        let views = [
            None,
            Some(1..40),
            Some(6_000..6_040),
            Some(LINES - 40..LINES),
        ];
        for view in views {
            for at in [0, 1, CHECKPOINT_INTERVAL + 1, 5_250, LINES - 700] {
                let counting = Counting::default();
                let ended = highlight_chunks(
                    &counting,
                    &document,
                    20_000,
                    view.clone(),
                    || counting.lines.get() < at,
                    |_| Ok(()),
                );
                let gone_over = counting.lines.get();
                assert!(
                    gone_over <= at + CHECKPOINT_INTERVAL,
                    "cancelled at line {at}, the view {view:?}: {gone_over} lines were gone over"
                );
                assert!(ended.is_err(), "cancelled at line {at}, the view {view:?}");
            }
        }
    }

    /// Lines that carry a state on to those after them, among plain ones.
    fn stateful_source(openers: &[(usize, usize)], lines: usize) -> Document {
        let mut text: Vec<String> = (0..lines).map(|i| format!("fn f{i}() {{}}")).collect();
        for &(at, kind) in openers {
            let line = [
                "/* a comment",
                "*/ fn closed() {}",
                "let s = \"a string",
                "\";",
            ][kind];
            text[at % lines] = line.to_owned();
        }
        let text = text.join("\n");
        pathlamp_source::parse("big.rs", TextStore::from_bytes(text.as_bytes()), 20_000)
    }

    /// The tokens and the symbols of each chunk, by its first line.
    fn coloured(
        highlighter: &SyntectHighlighter,
        document: &Document,
        viewport: Option<Range<usize>>,
    ) -> BTreeMap<usize, (Vec<Value>, Vec<Symbol>)> {
        let mut found = BTreeMap::new();
        highlight_chunks(
            highlighter,
            document,
            20_000,
            viewport,
            || true,
            |chunk| {
                let tokens = chunk.parts.iter().flat_map(Part::tokens).collect();
                let symbols = chunk.parts.iter().flat_map(|p| p.symbols(document));
                found.insert(chunk.doc.start, (tokens, symbols.collect()));
                Ok(())
            },
        )
        .unwrap();
        found
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(8))]

        /// A screen far down has the same colours and symbols after
        /// jobs cancelled anywhere as after a pass from line 1.
        #[test]
        fn cancelled_jobs_leave_the_colours_of_later_ones_alone(
            openers in proptest::collection::vec((0..1_700_usize, 0..4_usize), 0..12),
            cancelled in proptest::collection::vec(0..9_usize, 1..5),
            view in 1_000..1_660_usize,
        ) {
            let document = stateful_source(&openers, 1_700);
            let highlighter = load(&RuleSet::shipped());
            for asked in cancelled {
                let left = Cell::new(asked);
                let go_on = || {
                    let go_on = left.get() > 0;
                    left.set(left.get().saturating_sub(1));
                    go_on
                };
                let view = Some(view..view + 40);
                // It may end, when it is not asked so often.
                let _ = highlight_chunks(&highlighter, &document, 20_000, view, go_on, |_| Ok(()));
            }
            let after = coloured(&highlighter, &document, Some(view..view + 40));
            let fresh = coloured(&load(&RuleSet::shipped()), &document, None);
            prop_assert_eq!(after, fresh);
        }
    }

    /// The diff document of one file with a `rust` language, as git
    /// prints it; the code of its hunk lines is `a`, `bbbbb` and
    /// `cccccc`, 1, 5 and 6 bytes.
    fn rust_diff() -> Document {
        let text = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -1,3 +1,4 @@\n a\n-gone\n+bbbbb\n+cccccc\n";
        let hunks = pathlamp_git::diff::parse(text);
        let mut document = pathlamp_git::diff::diff_document("f.rs", text, &hunks);
        document.language = Some("rust".to_owned());
        document
    }

    #[test]
    fn a_hunk_s_lines_are_its_added_and_context_code_at_their_document_lines() {
        let document = rust_diff();
        let units = diff_units(&document, 5);
        assert_eq!(units.len(), 1);
        let text = document.text.text();
        let code: Vec<&str> = units[0].lines.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(
            code,
            ["a", "bbbbb", "cccccc"],
            "the removed line is in none"
        );
        assert_eq!(units[0].doc_lines, [4, 6, 7]);
    }

    #[test]
    fn a_line_is_guarded_when_its_code_is_longer_than_the_threshold_and_only_then() {
        let document = rust_diff();
        let units = diff_units(&document, 5);
        assert_eq!(units[0].guarded, [false, false, true], "1, 5 and 6 bytes");
    }

    #[test]
    fn a_line_with_one_span_is_in_no_unit_though_classed_added() {
        let mut document = rust_diff();
        let block = document
            .blocks
            .iter_mut()
            .find(|b| b.spans.last().and_then(|s| s.class.as_deref()) == Some("diff.added"))
            .unwrap();
        block.spans.remove(0);
        let units = diff_units(&document, 5);
        let text = document.text.text();
        let code: Vec<&str> = units[0].lines.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(code, ["a", "cccccc"]);
    }

    /// A commit of `a.rs`, `b.py` and `c.xyz`, as `git show` prints it
    /// (no language on the document): each hunk line's code is its
    /// file's line.
    fn commit_diff() -> Document {
        let text = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n let a = 1;\n-gone\n+let b = 2;\ndiff --git a/b.py b/b.py\n--- a/b.py\n+++ b/b.py\n@@ -1 +1 @@\n-old\n+def f(): pass\ndiff --git a/c.xyz b/c.xyz\n--- a/c.xyz\n+++ b/c.xyz\n@@ -1 +1 @@\n-old\n+plain\n";
        let hunks = pathlamp_git::diff::parse(text);
        pathlamp_git::diff::diff_document("commit", text, &hunks)
    }

    #[test]
    fn each_file_of_a_commit_is_a_unit_in_its_own_language() {
        let document = commit_diff();
        let units = diff_units(&document, 100);
        let text = document.text.text();
        let seen: Vec<(LanguageId, Vec<&str>)> = units
            .iter()
            .map(|u| {
                (
                    u.language,
                    u.lines.iter().map(|r| &text[r.clone()]).collect(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (
                    resolve_language("rust").unwrap(),
                    vec!["let a = 1;", "let b = 2;"]
                ),
                (resolve_language("python").unwrap(), vec!["def f(): pass"]),
            ],
            "the file of an unknown language has no unit"
        );
    }

    fn markdown(text: &str) -> Document {
        pathlamp_markdown::parse("doc.md", TextStore::from_bytes(text.as_bytes()))
    }

    /// The lines and the number of formulas or fences of each chunk of `text`.
    fn chunks_of(text: &str) -> Vec<(Range<usize>, usize)> {
        let mut chunks = Vec::new();
        let counting = Counting::default();
        highlight_chunks(
            &counting,
            &markdown(text),
            20_000,
            None,
            || true,
            |chunk| {
                chunks.push((chunk.doc, chunk.parts.len()));
                Ok(())
            },
        )
        .unwrap();
        chunks
    }

    /// A subscriber to the events has a queue with a bound: formulas are many
    /// more than fences, and have not an event each.
    #[test]
    fn formulas_that_are_neighbours_are_in_one_chunk() {
        assert_eq!(chunks_of("$a$ b $c$\n\n$$\nd\n$$\n"), [(1..6, 3)]);
        let many = chunks_of(&"$a$ ".repeat(FORMULAS_IN_CHUNK * 2 + 1));
        assert_eq!(
            many,
            [
                (1..2, FORMULAS_IN_CHUNK),
                (1..2, FORMULAS_IN_CHUNK),
                (1..2, 1)
            ]
        );
    }

    #[test]
    fn a_chunk_of_formulas_is_over_no_more_lines_than_one_of_code() {
        let blank = |lines: usize| "\n".repeat(lines);
        let within = format!("$a${}$b$\n", blank(CHECKPOINT_INTERVAL - 1));
        assert_eq!(chunks_of(&within), [(1..CHECKPOINT_INTERVAL + 1, 2)]);
        let over = format!("$a${}$b$\n", blank(CHECKPOINT_INTERVAL));
        let second = CHECKPOINT_INTERVAL + 1;
        assert_eq!(chunks_of(&over), [(1..2, 1), (second..second + 1, 1)]);
    }

    /// Long formulas are few in a chunk, and one that is longer than the bound
    /// is alone, in pieces by its lines as code is.
    #[test]
    fn a_chunk_of_formulas_ends_at_a_number_of_bytes() {
        let formula = |bytes: usize| format!("${}$\n\n", "x".repeat(bytes));
        let halves = formula(TEX_IN_CHUNK / 2).repeat(3);
        assert_eq!(chunks_of(&halves), [(1..4, 2), (5..6, 1)]);
        let over = formula(TEX_IN_CHUNK / 2) + &formula(TEX_IN_CHUNK / 2 + 1);
        assert_eq!(chunks_of(&over), [(1..2, 1), (3..4, 1)]);
        let long = format!("$a$\n\n{}$b$ $c$\n", formula(TEX_IN_CHUNK + 1));
        assert_eq!(chunks_of(&long), [(1..2, 1), (3..4, 1), (5..6, 2)]);
        let line = "x".repeat(99) + "\n";
        let lines = format!("```math\n{}```\n", line.repeat(CHECKPOINT_INTERVAL * 2));
        let first = 2 + CHECKPOINT_INTERVAL;
        let second = first + CHECKPOINT_INTERVAL;
        assert_eq!(chunks_of(&lines), [(2..first, 1), (first..second, 1)]);
    }

    /// The colours of a screen, about 4 kB of text, of long formulas take no
    /// more than twice those of as many fences of the same TeX.
    #[test]
    fn a_screen_of_long_formulas_has_its_colours_as_soon_as_one_of_fences() {
        let highlighter = load(&RuleSet::shipped());
        // The time to the last chunk of the `lines` on the screen.
        let screen = |document: &Document, lines: usize| {
            let viewport = 1..lines + 1;
            let mut near = 0;
            let work = || {
                highlight_chunks(
                    &highlighter,
                    document,
                    20_000,
                    Some(viewport.clone()),
                    || true,
                    |c| {
                        near += usize::from(c.doc.start < viewport.end);
                        if c.doc.start < viewport.end {
                            Ok(())
                        } else {
                            Err(Error::cancelled("job.cancelled", "the screen is done"))
                        }
                    },
                )
            };
            let (ended, took) = thread_time(work);
            assert!(ended.is_err() && near > 0, "the document is longer");
            took
        };
        for bytes in [300, 2_000] {
            let tex = "x_1 + ".repeat(bytes / 6);
            let on_screen = (4_000 / bytes).max(1);
            let formulas = markdown(&format!("${tex}y$\n\n").repeat(150));
            let fences = markdown(&format!("```latex\n${tex}y$\n```\n\n").repeat(150));
            let took = in_turns(
                2,
                || {
                    [
                        screen(&fences, on_screen * 4),
                        screen(&formulas, on_screen * 2),
                    ]
                },
                |[fences, formulas]| *formulas < *fences * 2,
            );
            println!("a screen of fences and of formulas of {bytes} bytes: {took:.1?}");
            assert!(took.is_ok(), "of {bytes} bytes: {took:.1?}");
        }
    }

    #[test]
    fn a_fence_has_a_chunk_of_its_own_among_formulas() {
        let fence = "```rust\nx\n```\n";
        let text = format!("$a$ $b$\n\n{fence}{fence}\n$c$\n");
        assert_eq!(
            chunks_of(&text),
            [(1..2, 2), (4..5, 1), (7..8, 1), (10..11, 1)]
        );
    }

    /// What the highlighter is given of the one formula in `text`.
    fn given(text: &str, threshold: usize) -> Vec<String> {
        let document = markdown(text);
        let units = units(&document, threshold);
        let [unit] = &units[..] else {
            panic!("{} units in {text:?}", units.len());
        };
        let text = document.text.text();
        let mut lines: Vec<String> = unit.written(text).into_iter().map(Into::into).collect();
        for (n, line) in unit.rewritten(text) {
            lines[n] = line;
        }
        lines
    }

    #[test]
    fn a_formula_whose_first_line_is_guarded_still_starts_with_its_sign() {
        let text = "$$long + 1\nx_1$$\n";
        assert_eq!(given(text, 8), ["$$long + 1", "x_1"]);
        assert_eq!(given(text, 7), ["$$", "x_1"]);
    }

    /// Without the blank the command would be another.
    #[test]
    fn the_blanks_at_the_end_of_a_line_are_given_and_the_marks_are_not() {
        assert_eq!(given("> a $x\\ \r\n> y$ b\r\n", 99), ["$x\\ ", "y"]);
        assert_eq!(given("$`` `x` ``$", 99), ["$ `x` "]);
    }
}
