//! A large file parsed beside the loop (`docs/decisions.md`, P128;
//! `docs/architecture.md`, Session and jobs).
//!
//! In a session that streams (one with a change poster) a job, `doc.read`,
//! parses a file of more than [`INLINE_BYTES`] that needs a parser:
//!
//! * **At the opening** (`doc.open`, `nav.goto`) the file is opened as the
//!   plain text it is, at revision 1 ([`start`]). Where the job's outcome is
//!   taken in, the parsed document takes the place of the text, one revision
//!   higher, as at a reload. Until then nothing is made of the text that would
//!   be thrown away with it: whoever makes something of a document asks
//!   [`reading`] first.
//! * **At a reload** (`doc.reload`) the document that is open stays, whole,
//!   until the job has ended ([`read_again`]): [`reading`] does not name it,
//!   and nothing is held back for it. Where the outcome is taken in, that is a
//!   reload like any other, which finds the places again from where they are
//!   then. That a job runs is told by [`job`].
//!
//! **A reload while a job reads the file** starts none. It is remembered,
//! once, and made when the job has ended: in the turn that takes the job's
//! document in ([`ended`]), so that nobody sees the file without a job
//! between the two. When the file cannot be read then, the job is done all
//! the same, and its result has the error beside the document, in `unread`.
//!
//! **What ends a job.** Closing the document and replacing it (a reload that
//! needs no job) cancel its job and forget what was remembered ([`stop`]). A
//! job's follow-up ([`Jobs::after_end`]) is not run when it was cancelled, so
//! one that ends late changes nothing. A job that failed or was cancelled
//! leaves the document as it is, and nothing starts another but a new
//! opening, a reload or the one remembered; that the text of an opening has
//! failed to be parsed is remembered as long as it is open ([`has_failed`]).
//!
//! **How many run.** A parse that has begun goes on when its job is
//! cancelled, so files opened and closed one after another would all be in
//! memory together. [`AT_ONCE`] of them are parsed at a time; the other jobs
//! wait for a turn ([`Turns`]), and one that is cancelled meanwhile parses
//! nothing.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use pathlamp_command::{Error, Registry};
use pathlamp_data::Kind;
use pathlamp_ext::hooks::Causes;
use pathlamp_fs::Stamp;
use pathlamp_markdown::Heading;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

use crate::aside::drop_aside;
use crate::commands::{
    Compared, Open, Reloaded, caused_by, causes, exchange, is_no_reload, note_unread, other_view,
    parse_text, reload_parsed,
};
use crate::format::INLINE_BYTES;
use crate::jobs::{Jobs, Outcome, State, Work, number};

/// The command of the job that parses; not dispatchable, as `doc.format`
/// is.
const COMMAND: &str = "doc.read";

/// How many files are parsed at a time.
const AT_ONCE: usize = 4;

/// What a worker calls before it parses; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// A large file that a job parses.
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

/// Who a reload is for.
#[derive(Clone, Copy, PartialEq)]
enum Asker {
    /// A reader or a script.
    Somebody,
    /// Nobody asked: the watcher's reload.
    Nobody,
}

impl Asker {
    /// Of two reloads that are made as one.
    fn or(self, other: Asker) -> Asker {
        if other == Asker::Somebody {
            other
        } else {
            self
        }
    }
}

/// A read of a file: when it was made, and what the file looked like just
/// before, where that was taken.
#[derive(Clone)]
pub(crate) struct ReadAt {
    pub(crate) at: Instant,
    pub(crate) stamp: Option<Stamp>,
}

impl From<Instant> for ReadAt {
    fn from(at: Instant) -> Self {
        ReadAt { at, stamp: None }
    }
}

/// A job that reads a file.
struct Running {
    number: u64,
    reading: Reading,
    /// Whether the open document is the plain text that the job parses.
    stand_in: bool,
    /// The read of the file.
    read: ReadAt,
    asker: Asker,
    /// The hooks that the opening or the reload was caused by.
    causes: Causes,
    /// The reload that came meanwhile, to be made when the job has ended.
    again: Option<Again>,
}

/// A remembered reload: one for all who asked for it.
#[derive(Clone)]
struct Again {
    asker: Asker,
    causes: Causes,
}

impl Again {
    /// Of two reloads that are made as one.
    fn or(self, other: &Again) -> Again {
        Again {
            asker: self.asker.or(other.asker),
            causes: self.causes.or(&other.causes),
        }
    }
}

/// How a document came to its revision by the end of a job.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// It took the place of its text.
    Opening,
    Reload(Asker),
}

/// A document that is there since a job ended.
struct Exchanged {
    revision: u64,
    by: By,
    /// The headings of a markdown document, none of any other, when the job
    /// made them.
    headings: Option<Arc<Vec<Heading>>>,
}

/// What a worker made of a text.
struct Made {
    document: Document,
    headings: Arc<Vec<Heading>>,
    /// Beside the document that was open when the file was read again.
    compared: Option<Compared>,
}

/// The jobs that parse the open documents, by path.
#[derive(Default)]
pub(crate) struct Readings {
    /// Until the job has ended.
    running: HashMap<String, Running>,
    /// The documents that are the plain text of a file still to be parsed,
    /// and whether a job failed on it. Until they are closed or replaced.
    unparsed: HashMap<String, bool>,
    /// What a job came to, until it is closed or replaced.
    exchanged: HashMap<String, Exchanged>,
    /// The files that a remembered reload could not read, until asked for.
    unread: HashSet<String>,
    /// Whether nobody asked for the command that runs.
    unasked: bool,
    hold: Option<Hold>,
    turns: Arc<Turns>,
}

impl Readings {
    /// Sets what every worker calls before it parses.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    /// Says whether nobody asked for the commands that run from now on;
    /// what was said before.
    pub(crate) fn set_unasked(&mut self, unasked: bool) -> bool {
        std::mem::replace(&mut self.unasked, unasked)
    }

    /// The files that a remembered reload could not read since the last call.
    pub(crate) fn take_unread(&mut self) -> HashSet<String> {
        std::mem::take(&mut self.unread)
    }

    fn asker(&self) -> Asker {
        if self.unasked {
            Asker::Nobody
        } else {
            Asker::Somebody
        }
    }
}

/// Whether a text is so large that parsing it takes more than a frame.
pub(crate) fn is_large(text: &TextStore) -> bool {
    text.text().len() > INLINE_BYTES
}

/// The job that reads the file of the open document at `path`, while it runs.
fn running<'r>(registry: &'r Registry, path: &str) -> Option<&'r Running> {
    let running = registry.state::<Readings>()?.running.get(path)?;
    let state = registry.state::<Jobs>()?.table().state(running.number);
    (state == Some(State::Running)).then_some(running)
}

/// The job that parses the open document at `path`, while it runs and the
/// document is the plain text of its file: `None` while a file is read again,
/// whose document is whole ([`job`]). Not part of the command API.
#[doc(hidden)]
pub fn reading<'r>(registry: &'r Registry, path: &str) -> Option<&'r Reading> {
    running(registry, path)
        .filter(|running| running.stand_in)
        .map(|running| &running.reading)
}

/// The id of the job that reads the file of the open document at `path`, for
/// the first time or again, while it runs. Not part of the command API.
#[doc(hidden)]
pub fn job<'r>(registry: &'r Registry, path: &str) -> Option<&'r str> {
    running(registry, path).map(|running| &*running.reading.job)
}

/// Whether the open document at `path` is the plain text of a file whose job
/// failed.
pub(crate) fn has_failed(registry: &Registry, path: &str) -> bool {
    let readings = registry.state::<Readings>();
    readings.is_some_and(|readings| readings.unparsed.get(path) == Some(&true))
}

fn exchanged<'r>(registry: &'r Registry, path: &str) -> Option<&'r Exchanged> {
    registry.state::<Readings>()?.exchanged.get(path)
}

/// Whether the document at `path` came to `revision` when it was parsed, and
/// not by a reload: its text is the one it had. Not part of the command
/// API.
#[doc(hidden)]
pub fn was_exchanged(registry: &Registry, path: &str, revision: u64) -> bool {
    exchanged(registry, path)
        .is_some_and(|exchanged| exchanged.revision == revision && exchanged.by == By::Opening)
}

/// Whether nobody asked for the reload by which the document at `path` came
/// to `revision` when a job ended; `None` when it came to it otherwise. Not
/// part of the command API.
#[doc(hidden)]
pub fn was_unasked(registry: &Registry, path: &str, revision: u64) -> Option<bool> {
    let exchanged = exchanged(registry, path)?;
    match exchanged.by {
        By::Reload(asker) if exchanged.revision == revision => Some(asker == Asker::Nobody),
        _ => None,
    }
}

/// The headings of the open markdown document at `path`, which its job made:
/// making those of a large one takes several frames. `None` for a document
/// that no job parsed.
pub(crate) fn headings(registry: &Registry, path: &str) -> Option<Arc<Vec<Heading>>> {
    exchanged(registry, path)?.headings.clone()
}

/// Starts the job that parses the document at `path`, just opened as plain
/// text, with lines longer than `threshold` guarded.
pub(crate) fn start(registry: &mut Registry, path: &str, threshold: usize) {
    let document = registry.state::<Open>().and_then(|open| open.get(path));
    let Some((text, tab_width)) = document.map(|d| (d.text.clone(), d.tab_width)) else {
        return;
    };
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings.unparsed.insert(path.to_owned(), false);
    }
    let file = File {
        text,
        tab_width,
        threshold,
        read: Instant::now().into(),
    };
    spawn(registry, path, file, None);
}

/// Has a job parse `file`, which the file at `path` was read again as, for
/// the open document there; or remembers that it is to be read again, when a
/// job reads it already.
pub(crate) fn read_again(registry: &mut Registry, path: &str, file: File) {
    if running(registry, path).is_none() {
        let old = registry.state::<Open>().and_then(|open| open.get(path));
        let old = old.cloned();
        return spawn(registry, path, file, old);
    }
    let causes = causes(registry);
    let Some(readings) = registry.state_mut::<Readings>() else {
        return;
    };
    let asker = readings.asker();
    if let Some(running) = readings.running.get_mut(path) {
        let asked = Again { asker, causes };
        running.again = Some(match running.again.take() {
            Some(again) => again.or(&asked),
            None => asked,
        });
    }
}

/// A file that was read, for a job to parse.
pub(crate) struct File {
    pub(crate) text: TextStore,
    pub(crate) tab_width: Option<u8>,
    /// The length over which a line is guarded.
    pub(crate) threshold: usize,
    pub(crate) read: ReadAt,
}

/// Starts the job that parses `file`, read from `path`, whose open document
/// is its plain text, or else `old`.
fn spawn(registry: &mut Registry, path: &str, file: File, old: Option<Arc<Document>>) {
    let File {
        text,
        tab_width,
        threshold,
        read,
    } = file;
    let other_view = other_view(path, text.text());
    let stand_in = old.is_none();
    let Some(readings) = registry.state::<Readings>() else {
        return;
    };
    let asker = readings.asker();
    let (hold, turns) = (readings.hold.clone(), Arc::clone(&readings.turns));
    let made = Arc::new(Mutex::new(None));
    let work: Work = {
        let (path, made) = (path.to_owned(), Arc::clone(&made));
        Box::new(move |worker| {
            let _turn = turns.take();
            if worker.is_cancelled() {
                return Ok(Value::Null);
            }
            if let Some(hold) = hold {
                hold();
            }
            let mut document = parse_text(&path, text, threshold);
            document.tab_width = tab_width;
            let headings = Arc::new(headings_of(&document));
            let compared = old.map(|old| Compared::of(&old, &document, &headings));
            if !worker.is_cancelled() {
                *made.lock().unwrap_or_else(|e| e.into_inner()) = Some(Made {
                    document,
                    headings,
                    compared,
                });
            }
            Ok(Value::Null)
        })
    };
    let Some(jobs) = registry.state_mut::<Jobs>() else {
        return;
    };
    let job = jobs.spawn(COMMAND, work).job;
    let number = number(&job).expect("a job's id has a number");
    let of = path.to_owned();
    jobs.after_end(
        number,
        Box::new(move |registry, outcome| {
            let made = made.lock().unwrap_or_else(|e| e.into_inner()).take();
            ended(registry, &of, outcome.map(|_| made))
        }),
    );
    let causes = causes(registry);
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings.running.insert(
            path.to_owned(),
            Running {
                number,
                reading: Reading { job, other_view },
                stand_in,
                read,
                asker,
                causes,
                again: None,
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

/// The job that read the file at `path` has ended, and not by a cancel: takes
/// in what it `made`, and makes the reload that was remembered meanwhile. The
/// job's result is what that reload answers when it is there at once, else
/// the info of the document taken in, with the job of that reload, or with
/// its error in `unread`.
fn ended(registry: &mut Registry, path: &str, made: Result<Option<Made>, Error>) -> Outcome {
    let readings = registry.state_mut::<Readings>();
    let Some(running) = readings.and_then(|readings| readings.running.remove(path)) else {
        return made.map(|_| Value::Null);
    };
    let taken_in = made.map(|made| {
        let made = made?;
        caused_by(registry, running.causes.clone(), |registry| {
            take_in(registry, path, &running, made)
        })
    });
    if taken_in.is_err() {
        let readings = registry.state_mut::<Readings>();
        if let Some(failed) = readings.and_then(|readings| readings.unparsed.get_mut(path)) {
            *failed = true;
        }
        if running.again.is_none() {
            note_unread(registry, path, !running.stand_in);
        }
    }
    let again = running.again.map(|again| {
        let causes = if taken_in.is_err() && !running.stand_in {
            // It is made for those too who asked for the one that failed.
            again.causes.or(&running.causes)
        } else {
            again.causes
        };
        caused_by(registry, causes, |registry| {
            reload_now(registry, path, again.asker)
        })
    });
    let mut result = taken_in?.unwrap_or_default();
    match again {
        Some(Ok(again)) if again.get("job").is_none() => return Ok(again),
        Some(Ok(mut again)) => {
            for key in ["complete", "job"] {
                result[key] = again[key].take();
            }
        }
        Some(Err(error)) => result["unread"] = json!(error),
        None => {}
    }
    Ok(result)
}

/// Puts what a job `made` in the place of the open document at `path`. The
/// answer of that reload.
fn take_in(registry: &mut Registry, path: &str, job: &Running, made: Made) -> Option<Value> {
    let old = registry.state::<Open>()?.get(path)?.clone();
    let (by, reloaded) = if job.stand_in {
        (By::Opening, exchange(registry, made.document))
    } else {
        let reloaded = reload_parsed(registry, made.document, made.compared, job.read.clone());
        (By::Reload(job.asker), reloaded)
    };
    let Reloaded { revision, answer } = reloaded?;
    if by == By::Opening {
        is_no_reload(registry, path, revision);
    }
    let headings = Some(made.headings);
    note_exchanged(registry, path, revision, by, headings);
    drop_aside(old);
    Some(answer)
}

fn note_exchanged(
    registry: &mut Registry,
    path: &str,
    revision: u64,
    by: By,
    headings: Option<Arc<Vec<Heading>>>,
) {
    if let Some(readings) = registry.state_mut::<Readings>() {
        let exchanged = Exchanged {
            revision,
            by,
            headings,
        };
        readings.exchanged.insert(path.to_owned(), exchanged);
    }
}

/// Makes the reload of the file at `path` that was remembered for `asker`.
/// Its answer; the error when the file cannot be read, which leaves the
/// document as it is.
fn reload_now(registry: &mut Registry, path: &str, asker: Asker) -> Outcome {
    let before = set_unasked(registry, asker == Asker::Nobody);
    let answer = registry.dispatch("doc.reload", json!({ "path": path }));
    set_unasked(registry, before);
    match &answer {
        Ok(info) if info.get("job").is_none() => {
            if let Some(revision) = info["revision"].as_u64() {
                note_exchanged(registry, path, revision, By::Reload(asker), None);
            }
        }
        Ok(_) => {}
        Err(_) => {
            if let Some(readings) = registry.state_mut::<Readings>() {
                readings.unread.insert(path.to_owned());
            }
        }
    }
    answer
}

/// [`Readings::set_unasked`].
fn set_unasked(registry: &mut Registry, unasked: bool) -> bool {
    let readings = registry.state_mut::<Readings>();
    readings.is_some_and(|readings| readings.set_unasked(unasked))
}

/// The causes of the reloads of the file at `path` that a job makes, or that
/// are remembered, for one that takes their place; `None` when there is none.
pub(crate) fn asked_for(registry: &Registry, path: &str) -> Option<Causes> {
    let running = running(registry, path)?;
    let of_the_job = (!running.stand_in).then(|| running.causes.clone());
    let again = running.again.as_ref().map(|again| &again.causes);
    match (of_the_job, again) {
        (Some(causes), Some(again)) => Some(causes.or(again)),
        (causes, again) => causes.or_else(|| again.cloned()),
    }
}

/// Forgets the jobs that were cancelled, and the reloads remembered with
/// them. A change of such a file does not wait for a reload any more.
pub(crate) fn forget_cancelled(registry: &mut Registry) {
    let Some(readings) = registry.state::<Readings>() else {
        return;
    };
    let paths = readings.running.keys();
    let cancelled = paths.filter(|path| running(registry, path).is_none());
    let cancelled: Vec<String> = cancelled.cloned().collect();
    for path in cancelled {
        let readings = registry.state_mut::<Readings>();
        let job = readings.and_then(|readings| readings.running.remove(&path));
        let reload = job.is_some_and(|job| !job.stand_in || job.again.is_some());
        note_unread(registry, &path, reload);
    }
}

/// Cancels the job that reads the file of the document at `path`, which is
/// closed or replaced, if one does, and forgets what is known of it.
pub(crate) fn stop(registry: &mut Registry, path: &str) {
    let readings = registry.state_mut::<Readings>();
    let stopped = readings.and_then(|readings| {
        readings.exchanged.remove(path);
        readings.unparsed.remove(path);
        readings.unread.remove(path);
        readings.running.remove(path)
    });
    if let (Some(stopped), Some(jobs)) = (stopped, registry.state_mut::<Jobs>()) {
        jobs.cancel(stopped.number);
    }
}
