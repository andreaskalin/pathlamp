//! A large file parsed beside the loop (`docs/decisions.md`, P128;
//! `docs/architecture.md`, Session and jobs).
//!
//! In a session that streams (one with a change poster) `doc.open` and
//! `nav.goto` open a file of more than [`INLINE_BYTES`] that needs a parser
//! as the plain text it is, at revision 1, and a job, `doc.read`, parses it
//! ([`start`]). Where the job's outcome is taken in, the parsed document
//! takes the place of the text, one revision higher, as a reload does
//! ([`take_in`]). Until then nothing is made of the text that would be
//! thrown away with it: whoever makes something of a document asks
//! [`job`] first.
//!
//! **What ends a job.** Closing the document and replacing it (a reload)
//! cancel its job ([`stop`]). The parsed document is taken in by the job's
//! follow-up ([`Jobs::after`]), which is not run for a job that was
//! cancelled, and only for the very text that was given to the job: one
//! that ends late changes nothing. A job that failed or was cancelled
//! leaves the text as the document it is, and nothing starts another but
//! a new opening; that it failed is remembered as long ([`has_failed`]).
//!
//! **How many run.** A parse that has begun goes on when its job is
//! cancelled, so files opened and closed one after another would all be in
//! memory together. [`AT_ONCE`] of them are parsed at a time; the other jobs
//! wait for a turn ([`Turns`]), and one that is cancelled meanwhile parses
//! nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use pathlamp_command::Registry;
use pathlamp_data::Kind;
use pathlamp_markdown::Heading;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_text::TextStore;
use serde_json::json;

use crate::aside::drop_aside;
use crate::commands::{Open, exchange, other_view, parse_text};
use crate::format::INLINE_BYTES;
use crate::jobs::{Jobs, State, Work, number};

/// The command of the job that parses; not dispatchable, as `doc.format`
/// is.
const COMMAND: &str = "doc.read";

/// How many files are parsed at a time.
const AT_ONCE: usize = 4;

/// What a worker calls before it parses; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// A large file that a job parses: its document is still the plain text.
/// Not part of the command API.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The job's id.
    pub job: String,
    /// How the parsed document can be shown but as it is written.
    pub other_view: Option<OtherView>,
}

/// The other view of a document that has two (`view.format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherView {
    /// Markdown, rendered.
    Rendered,
    /// Data, as rows.
    Rows(Kind),
}

/// The turns of the workers that parse: how many have one now.
#[derive(Default)]
struct Turns {
    taken: Mutex<usize>,
    given_back: Condvar,
}

/// A worker's turn, given back when it is dropped, by a panic too.
struct Turn<'a>(&'a Turns);

impl Turns {
    /// Waits until fewer than [`AT_ONCE`] workers have a turn.
    fn take(&self) -> Turn<'_> {
        let taken = self.taken.lock().unwrap_or_else(|e| e.into_inner());
        let mut taken = self
            .given_back
            .wait_while(taken, |taken| *taken >= AT_ONCE)
            .unwrap_or_else(|e| e.into_inner());
        *taken += 1;
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.taken.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        self.0.given_back.notify_one();
    }
}

/// The job of a reading.
struct Running {
    number: u64,
    reading: Reading,
    /// Set when the job ends in an error.
    failed: Arc<AtomicBool>,
}

/// A parsed document that took the place of its text.
struct Exchanged {
    revision: u64,
    /// The headings of a markdown document; none of any other.
    headings: Arc<Vec<Heading>>,
}

/// The jobs that parse the open documents, by path.
#[derive(Default)]
pub(crate) struct Readings {
    /// Until its document is parsed, closed or replaced; the job may have
    /// ended without a document.
    running: HashMap<String, Running>,
    /// What took the place of the text, until it is closed or replaced.
    exchanged: HashMap<String, Exchanged>,
    hold: Option<Hold>,
    turns: Arc<Turns>,
}

impl Readings {
    /// Sets what every worker calls before it parses.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

/// Whether a text is so large that parsing it takes more than a frame.
pub(crate) fn is_large(text: &TextStore) -> bool {
    text.text().len() > INLINE_BYTES
}

/// The job that parses the open document at `path`, while it runs: the
/// document is the plain text of its file. Not part of the command API.
#[doc(hidden)]
pub fn reading<'r>(registry: &'r Registry, path: &str) -> Option<&'r Reading> {
    let running = registry.state::<Readings>()?.running.get(path)?;
    let state = registry.state::<Jobs>()?.table().state(running.number);
    (state == Some(State::Running)).then_some(&running.reading)
}

/// Whether the open document at `path` is the plain text of a file whose job
/// failed.
pub(crate) fn has_failed(registry: &Registry, path: &str) -> bool {
    let running = registry
        .state::<Readings>()
        .and_then(|readings| readings.running.get(path));
    running.is_some_and(|running| running.failed.load(Ordering::SeqCst))
}

/// Whether the document at `path` came to `revision` when it was parsed, and
/// not by a reload: its text is the one it had. Not part of the command
/// API.
#[doc(hidden)]
pub fn was_exchanged(registry: &Registry, path: &str, revision: u64) -> bool {
    let readings = registry.state::<Readings>();
    readings.is_some_and(|readings| {
        let exchanged = readings.exchanged.get(path);
        exchanged.is_some_and(|exchanged| exchanged.revision == revision)
    })
}

/// The headings of the open markdown document at `path`, which its job made:
/// making those of a large one takes several frames. `None` for a document
/// that no job parsed.
pub(crate) fn headings(registry: &Registry, path: &str) -> Option<Arc<Vec<Heading>>> {
    let exchanged = registry.state::<Readings>()?.exchanged.get(path)?;
    Some(Arc::clone(&exchanged.headings))
}

/// Starts the job that parses the document at `path`, just opened as plain
/// text, with lines longer than `threshold` guarded.
pub(crate) fn start(registry: &mut Registry, path: &str, threshold: usize) {
    let document = registry.state::<Open>().and_then(|open| open.get(path));
    let Some((text, tab_width)) = document.map(|d| (d.text.clone(), d.tab_width)) else {
        return;
    };
    let other_view = other_view(path, text.text());
    let Some(readings) = registry.state::<Readings>() else {
        return;
    };
    let (hold, turns) = (readings.hold.clone(), Arc::clone(&readings.turns));
    let parsed = Arc::new(Mutex::new(None));
    let work: Work = {
        let (path, text, parsed) = (path.to_owned(), text.clone(), Arc::clone(&parsed));
        Box::new(move |worker| {
            let _turn = turns.take();
            if worker.is_cancelled() {
                return Ok(json!({ "path": path }));
            }
            if let Some(hold) = hold {
                hold();
            }
            let mut document = parse_text(&path, text, threshold);
            document.tab_width = tab_width;
            let headings = Arc::new(headings_of(&document));
            if !worker.is_cancelled() {
                *parsed.lock().unwrap_or_else(|e| e.into_inner()) = Some((document, headings));
            }
            Ok(json!({ "path": path }))
        })
    };
    let Some(jobs) = registry.state_mut::<Jobs>() else {
        return;
    };
    let job = jobs.spawn(COMMAND, work).job;
    let number = number(&job).expect("a job's id has a number");
    let failed = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&failed);
    jobs.when_failed(number, Box::new(move || told.store(true, Ordering::SeqCst)));
    let of = path.to_owned();
    jobs.after(
        number,
        Box::new(move |registry, result| {
            let parsed = parsed.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(parsed) = parsed {
                take_in(registry, &of, &text, parsed);
            }
            result
        }),
    );
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings.running.insert(
            path.to_owned(),
            Running {
                number,
                reading: Reading { job, other_view },
                failed,
            },
        );
    }
}

fn headings_of(document: &Document) -> Vec<Heading> {
    if document.kind != DocumentKind::Markdown {
        return Vec::new();
    }
    pathlamp_markdown::outline(document)
}

/// Puts the document `parsed` from `text`, with its headings, in the place of
/// the open document at `path`, when that still is this text.
fn take_in(
    registry: &mut Registry,
    path: &str,
    text: &TextStore,
    (document, headings): (Document, Arc<Vec<Heading>>),
) {
    let open = registry.state::<Open>().and_then(|open| open.get(path));
    let Some(old) = open.filter(|open| open.text.is_same(text)).cloned() else {
        return;
    };
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings.running.remove(path);
    }
    let revision = exchange(registry, document);
    if let (Some(revision), Some(readings)) = (revision, registry.state_mut::<Readings>()) {
        let exchanged = Exchanged { revision, headings };
        readings.exchanged.insert(path.to_owned(), exchanged);
    }
    drop_aside(old);
}

/// Cancels the job that parses the document at `path`, which is closed or
/// replaced, if one does.
pub(crate) fn stop(registry: &mut Registry, path: &str) {
    let readings = registry.state_mut::<Readings>();
    let stopped = readings.and_then(|readings| {
        readings.exchanged.remove(path);
        readings.running.remove(path)
    });
    if let (Some(stopped), Some(jobs)) = (stopped, registry.state_mut::<Jobs>()) {
        jobs.cancel(stopped.number);
    }
}
