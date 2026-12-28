//! The implicit links of the open documents: file names written in
//! prose that name a file (`docs/architecture.md`, story
//! nav 4, `path-detection`). The scan and the weave are
//! `pathlamp_nav::implicit`; this is the part that touches the
//! filesystem and the session.
//!
//! **A job per document and revision.** A worker scans the document
//! ([`pathlamp_nav::candidates`]) and verifies each candidate with
//! [`pathlamp_fs::resolve`], so that only a name that exists becomes a
//! link. Its command, as `job.status` reports it, is
//! `doc.implicit_links`, so it finishes with `doc.finished`, with
//! `path`, `revision` and the number of `links` in its result. The
//! found links reach the [`Links`] store through a hook the job leaves
//! with [`Jobs::when_done`]: on the main thread, when the job is
//! collected. A cancelled job stores nothing. [`extract`] is the same
//! in the calling thread, for a file that is not open and for a session
//! with no loop.
//!
//! **A name that is not found as written** is tried as a path suffix
//! against the files of the project ([`pathlamp_fs::walk`], ignore
//! rules on), walked once per job and only when a candidate needs it
//! (`basename-resolution`). One match is a link to that file; several
//! are a link that keeps the name and the matches, which `nav.follow`
//! lists.
//!
//! **Who starts it.** `doc.links` of an open markdown document in a
//! session with a loop, when nothing is stored for the revision and
//! none runs: once for a document and revision ([`Links::first_ask`]),
//! so a job that was cancelled or failed is not started again by the
//! next ask. An ask that comes while a job runs for the document, which
//! looks at the text before a reload or knows another index, waits, and
//! one more job carries it out when that one has ended, for the text that
//! is open then. Closing the document stops the job and drops the entry
//! and the ask.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use pathlamp_command::Registry;
use pathlamp_fs::{Ask, WalkOptions};
use pathlamp_index::{Index, Match};
use pathlamp_model::{Document, DocumentKind, SymbolRole};
use pathlamp_nav::Found;
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;
use serde_json::json;

use crate::commands::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Done, Handle, Jobs, Work, Worker, number};
use crate::stream::place_of;

/// The command a detection job reports.
const COMMAND: &str = "doc.implicit_links";

/// How many candidates of one document are verified, in document
/// order; the rest are not linked. A `doc.links` of this many entries
/// is the size a request line may be on the socket.
pub(crate) const LINKS_AT_MOST: usize = 10_000;

/// What a test holds a detection job with.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// What the session knows of the project's symbols when a job is
/// planned: the index of the document's project, if it has one, and
/// the names defined in the open `source` documents whose symbols are
/// extracted.
#[derive(Default)]
pub(crate) struct Known {
    pub(crate) index: Option<Arc<Index>>,
    pub(crate) open: HashSet<String>,
}

impl Known {
    fn defines(&self, name: &str) -> bool {
        self.open.contains(name)
            || self.index.as_ref().is_some_and(|index| {
                index
                    .lookup(name, SymbolRole::Definition, Match::Exact)
                    .next()
                    .is_some()
            })
    }
}

/// What was found in one revision of a document, and the index the
/// names were checked against.
struct Entry {
    revision: u64,
    found: Vec<Found>,
    index: Option<Arc<Index>>,
    /// The revision with `found` woven in, when a job wove it.
    woven: Option<Arc<Document>>,
}

/// What has been found, by document path.
#[derive(Default)]
struct Store {
    entries: HashMap<String, Entry>,
}

/// The session's detection: what the finished jobs found and the job
/// of each document.
#[derive(Default)]
pub(crate) struct Links {
    /// Shared with the jobs' completion hooks, which run on the main
    /// thread as every other user of it does: the lock is never
    /// contended.
    store: Arc<Mutex<Store>>,
    /// The job last started for each document.
    running: HashMap<String, u64>,
    /// The revision of each document its links were last asked for, and
    /// the index there was then.
    asked: HashMap<String, (u64, Option<Weak<Index>>)>,
    /// The documents whose last ask waits for the job that runs.
    waiting: HashSet<String>,
    hold: Option<Hold>,
    /// Takes the woven documents the store lets go of, to free them
    /// off the main thread; unset, a thread of the store's own does.
    aside: Option<Aside>,
}

/// What takes a woven document the store let go of.
type Aside = Arc<dyn Fn(Arc<Document>) + Send + Sync>;

/// Frees `doc` off the calling thread: the `aside` hook takes it when
/// set, else a thread of its own drops it (in place when none starts).
fn drop_aside(aside: &Option<Aside>, doc: Arc<Document>) {
    if let Some(aside) = aside {
        aside(doc);
        return;
    }
    let slot = Arc::new(Mutex::new(Some(doc)));
    let taken = Arc::clone(&slot);
    let spawned = std::thread::Builder::new()
        .name("drop".into())
        .spawn(move || drop(taken.lock().unwrap_or_else(|e| e.into_inner()).take()));
    if spawned.is_err() {
        drop(slot.lock().unwrap_or_else(|e| e.into_inner()).take());
    }
}

/// What a detection job found, and its document with that woven in.
type Detected = (Vec<Found>, Option<Arc<Document>>);

/// A detection job that [`Links::plan`] planned and nothing has
/// started yet.
pub(crate) struct Plan {
    path: String,
    work: Work,
    done: Done,
}

impl Plan {
    /// Starts the job in `jobs`.
    pub(crate) fn spawn(self, jobs: &mut Jobs) -> (Handle, Started) {
        let handle = jobs.spawn(COMMAND, self.work);
        if let Some(n) = number(&handle.job) {
            jobs.when_done(n, self.done);
        }
        let started = Started {
            path: self.path,
            job: number(&handle.job),
        };
        (handle, started)
    }
}

/// A detection job that runs, for [`Links::started`].
pub(crate) struct Started {
    path: String,
    job: Option<u64>,
}

impl Links {
    /// The links found in the document at `path` as of `revision`:
    /// `None` until a job was collected, or [`store`](Links::store)
    /// was called, for that revision.
    pub(crate) fn of(&self, path: &str, revision: u64) -> Option<Vec<Found>> {
        self.entry(path, revision).map(|(found, _)| found)
    }

    /// Like [`of`](Links::of), with the index the symbols were checked
    /// against: none when the session had none.
    pub(crate) fn entry(
        &self,
        path: &str,
        revision: u64,
    ) -> Option<(Vec<Found>, Option<Arc<Index>>)> {
        let store = self.entries();
        let entry = store.entries.get(path)?;
        (entry.revision == revision).then(|| (entry.found.clone(), entry.index.clone()))
    }

    /// The document at `path` as of `revision` with the links found
    /// woven in, as the job that found them wove them: `None` when
    /// none did, or it found none.
    pub(crate) fn woven(&self, path: &str, revision: u64) -> Option<Arc<Document>> {
        let store = self.entries();
        let entry = store.entries.get(path)?;
        (entry.revision == revision)
            .then(|| entry.woven.clone())
            .flatten()
    }

    /// The open `document` with the links found for its revision woven in: as
    /// the job wove it, else made here; as it is when none are. Only for
    /// [`current`]: a parse made of an open document has a revision of its own,
    /// which may be that of another text there was at the path.
    fn weave(&self, document: Arc<Document>) -> Arc<Document> {
        let (path, revision) = (&document.path, document.revision);
        if let Some(woven) = self.woven(path, revision) {
            return woven;
        }
        let found = self.of(path, revision).unwrap_or_default();
        woven(document, &found)
    }

    /// Keeps `found` as the links of the document at `path` as of
    /// `revision`, its symbols checked against `index`.
    pub(crate) fn store(
        &self,
        path: &str,
        revision: u64,
        found: Vec<Found>,
        index: Option<Arc<Index>>,
    ) {
        let old = self.entries().entries.insert(
            path.to_owned(),
            Entry {
                revision,
                found,
                index,
                woven: None,
            },
        );
        if let Some(woven) = old.and_then(|old| old.woven) {
            drop_aside(&self.aside, woven);
        }
    }

    /// Lets go of every woven document the store holds, off the
    /// calling thread, and keeps what was found: the option
    /// `nav.implicit_links` went off.
    pub(crate) fn release_woven(&self) {
        let old: Vec<_> = self
            .entries()
            .entries
            .values_mut()
            .filter_map(|entry| entry.woven.take())
            .collect();
        for woven in old {
            drop_aside(&self.aside, woven);
        }
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Plans the job that detects the links of the open `document`,
    /// resolving against `root` where its own directory has no such
    /// file, and checking identifiers against `known`. Given the
    /// `paths` it found before, the job looks at the identifiers only.
    /// The job weaves what it found into a copy of `document`, on its own
    /// thread, for [`woven`](Links::woven). Files are looked at in
    /// `sight`.
    pub(crate) fn plan(
        &self,
        document: Arc<Document>,
        root: PathBuf,
        known: Known,
        paths: Option<Vec<Found>>,
        sight: Sight,
    ) -> Plan {
        let path = document.path.clone();
        let revision = document.revision;
        let found: Arc<Mutex<Option<Detected>>> = Arc::default();
        let hold = self.hold.clone();
        let index = known.index.clone();
        let work = {
            let found = Arc::clone(&found);
            move |worker: &Worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let verified = verify(&document, &root, &known, paths, &sight, || {
                    worker.is_cancelled()
                });
                let count = verified.len();
                let result = json!({"path": document.path, "revision": revision, "links": count});
                // Weaving here, not when the client asks, keeps the copy
                // and the weave of a large document off the main loop.
                let woven = (!verified.is_empty()).then(|| woven(document, &verified));
                *found.lock().unwrap_or_else(|e| e.into_inner()) = Some((verified, woven));
                Ok(result)
            }
        };
        let done: Done = {
            let store = Arc::clone(&self.store);
            let aside = self.aside.clone();
            let path = path.clone();
            Box::new(move || {
                let found = found.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some((found, woven)) = found {
                    let old = store
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .entries
                        .insert(
                            path,
                            Entry {
                                revision,
                                found,
                                index,
                                woven,
                            },
                        );
                    if let Some(old) = old.and_then(|old| old.woven) {
                        drop_aside(&aside, old);
                    }
                }
            })
        };
        Plan {
            path,
            work: Box::new(work),
            done,
        }
    }

    /// The job `started` runs is the one detecting its document.
    pub(crate) fn started(&mut self, started: Started) {
        if let Some(job) = started.job {
            self.running.insert(started.path, job);
        }
    }

    /// The number of the job last started for the document at `path`
    /// and not stopped since; it may have finished.
    pub(crate) fn job(&self, path: &str) -> Option<u64> {
        self.running.get(path).copied()
    }

    /// Whether this is the first `doc.links` of the document at `path`
    /// for its `revision` and the session's `index` of its project: true
    /// once for each.
    pub(crate) fn first_ask(
        &mut self,
        path: &str,
        revision: u64,
        index: Option<&Arc<Index>>,
    ) -> bool {
        let weak = index.map(Arc::downgrade);
        let before = self.asked.insert(path.to_owned(), (revision, weak));
        !before.is_some_and(|(asked, was)| {
            asked == revision
                && match (index, was) {
                    (Some(index), Some(was)) => {
                        was.upgrade().is_some_and(|was| Arc::ptr_eq(&was, index))
                    }
                    (None, None) => true,
                    _ => false,
                }
        })
    }

    /// The last ask for the document at `path` was dropped: the next one
    /// is the first again.
    pub(crate) fn forget_ask(&mut self, path: &str) {
        self.asked.remove(path);
    }

    /// The ask for the document at `path` waits for the job that runs.
    pub(crate) fn wait(&mut self, path: &str) {
        self.waiting.insert(path.to_owned());
    }

    /// The documents an ask waits for.
    pub(crate) fn waiting(&self) -> Vec<String> {
        self.waiting.iter().cloned().collect()
    }

    /// Whether an ask waited for the document at `path`; it no longer
    /// does.
    pub(crate) fn take_waiting(&mut self, path: &str) -> bool {
        self.waiting.remove(path)
    }

    /// The document at `path` was closed: drops what was found for it
    /// and forgets its job, whose number is returned for the caller to
    /// cancel it in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Option<u64> {
        let old = self.entries().entries.remove(path);
        if let Some(woven) = old.and_then(|old| old.woven) {
            drop_aside(&self.aside, woven);
        }
        self.asked.remove(path);
        self.waiting.remove(path);
        self.running.remove(path)
    }

    /// Sets what takes every woven document the store lets go of, in
    /// place of the thread that frees it. A test sees where the last
    /// reference is dropped with it.
    pub(crate) fn set_aside(&mut self, hook: impl Fn(Arc<Document>) + Send + Sync + 'static) {
        self.aside = Some(Arc::new(hook));
    }

    /// Sets what every worker calls before it reads anything.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

/// What the check of one candidate found.
enum Check {
    /// `fs.resolve` finds it as written.
    Exists,
    /// It names these files of the project by suffix (`candidates`,
    /// relative to the root, in path order) and is the target given.
    Named(String, Vec<String>),
    None,
}

/// The files of the project, walked once and only when a candidate
/// needs them.
struct Project<'a> {
    root: PathBuf,
    files: Option<Vec<String>>,
    cancelled: &'a dyn Fn() -> bool,
}

impl Project<'_> {
    /// The files under the root, ignore rules on, relative to it and
    /// `/` separated, in path order.
    fn files(&mut self) -> &[String] {
        self.files.get_or_insert_with(|| {
            let mut files: Vec<String> =
                pathlamp_fs::walk_while(&self.root, WalkOptions::default(), || !(self.cancelled)())
                    .filter_map(|path| {
                        let relative = paths::below(&path, &self.root)?;
                        let parts: Vec<_> = relative
                            .components()
                            .map(|c| c.as_os_str().to_str())
                            .collect::<Option<_>>()?;
                        Some(parts.join("/"))
                    })
                    .collect();
            files.sort();
            files
        })
    }
}

/// How `candidate` (a target, with its position) names a file: as
/// written, as `fs.resolve` finds it, or else by suffix. One on another
/// server than the document names none: it is not looked at.
fn check(
    target: &str,
    from: &Path,
    root: &Path,
    project: &mut Project<'_>,
    sight: &Sight,
) -> Check {
    let resolved = pathlamp_fs::resolve_in(sight, Ask::Text, target, from, root);
    if resolved.exists {
        return Check::Exists;
    }
    if resolved.unchecked {
        return Check::None;
    }
    let (name, position) = pathlamp_nav::split_position(target);
    let mut matches = pathlamp_nav::suffix_matches(name, project.files());
    match matches.len() {
        0 => Check::None,
        1 => {
            let only = matches.remove(0);
            Check::Named(
                format!("{}{position}", pathlamp_nav::encode_path(&only)),
                Vec::new(),
            )
        }
        _ => Check::Named(target.to_owned(), matches),
    }
}

/// The candidates of `document` that name a file: from the document's
/// directory first and then `root`, as `fs.resolve` finds them, and
/// else by path suffix over the project's files; then the identifiers
/// in inline code, those that are not such a file, that `known`
/// defines; of each kind the first [`LINKS_AT_MOST`] candidates in
/// document order. Given the `paths` found before, only the identifiers are
/// looked at. Stops early, with what it has, once `cancelled` says so.
fn verify(
    document: &Document,
    root: &Path,
    known: &Known,
    paths: Option<Vec<Found>>,
    sight: &Sight,
    cancelled: impl Fn() -> bool,
) -> Vec<Found> {
    let mut found = match paths {
        Some(paths) => paths,
        None => verify_paths(document, root, sight, &cancelled),
    };
    if known.index.is_some() || !known.open.is_empty() {
        let taken: HashSet<(usize, usize)> = found.iter().map(|f| (f.start, f.end)).collect();
        let mut defined: HashMap<String, bool> = HashMap::new();
        for identifier in pathlamp_nav::identifiers(document)
            .into_iter()
            .take(LINKS_AT_MOST)
        {
            if cancelled() {
                break;
            }
            if taken.contains(&(identifier.start, identifier.end)) {
                continue;
            }
            let name = identifier.name.clone();
            if *defined
                .entry(name)
                .or_insert_with_key(|name| known.defines(name))
            {
                found.push(identifier.found());
            }
        }
        found.sort_by_key(|f| (f.start, f.end));
    }
    found
}

fn verify_paths(
    document: &Document,
    root: &Path,
    sight: &Sight,
    cancelled: &impl Fn() -> bool,
) -> Vec<Found> {
    let from = &place_of(Path::new(&document.path));
    let mut project = Project {
        root: pathlamp_fs::project_root_of(from, root),
        files: None,
        cancelled,
    };
    let mut checked: HashMap<String, Check> = HashMap::new();
    let mut found = Vec::new();
    for candidate in pathlamp_nav::candidates(document)
        .into_iter()
        .take(LINKS_AT_MOST)
    {
        if cancelled() {
            break;
        }
        let verdict = checked
            .entry(candidate.path.clone())
            .or_insert_with(|| check(&candidate.path, from, root, &mut project, sight));
        match verdict {
            Check::Exists => found.push(candidate.found()),
            Check::Named(target, candidates) => {
                let mut link = candidate.found();
                link.target.clone_from(target);
                link.candidates.clone_from(candidates);
                found.push(link);
            }
            Check::None => {}
        }
    }
    found
}

/// The current document, with the links found for its revision woven in
/// when they are [`shown_in`] it.
pub(crate) fn current(registry: &Registry) -> Option<Arc<Document>> {
    let document = Arc::clone(registry.state::<Open>()?.current()?);
    let links = registry.state::<Links>();
    Some(match links.filter(|_| shown_in(registry, &document)) {
        Some(links) => links.weave(document),
        None => document,
    })
}

/// Whether the links found are woven into the open `document`: a markdown
/// document, unless the option `nav.implicit_links` is off.
pub(crate) fn shown_in(registry: &Registry, document: &Document) -> bool {
    let config = registry.state::<ConfigLoad>();
    config.is_none_or(ConfigLoad::implicit_links) && document.kind == DocumentKind::Markdown
}

/// `document` with the `found` links woven in: a copy when it is held
/// elsewhere too, and as it is when none are found.
pub(crate) fn woven(document: Arc<Document>, found: &[Found]) -> Arc<Document> {
    if found.is_empty() {
        return document;
    }
    let mut document = Arc::unwrap_or_clone(document);
    pathlamp_nav::weave(&mut document, found);
    Arc::new(document)
}

/// [`verify`] in the calling thread.
pub(crate) fn extract(
    document: &Document,
    root: &Path,
    known: &Known,
    sight: &Sight,
) -> Vec<Found> {
    verify(document, root, known, None, sight, || false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(start: usize) -> Vec<Found> {
        vec![Found {
            start,
            end: start + 3,
            target: "a.md".to_owned(),
            candidates: Vec::new(),
            kind: pathlamp_model::LinkKind::ImplicitPath,
        }]
    }

    #[test]
    fn links_stored_for_a_revision_are_not_given_for_another() {
        let links = Links::default();
        links.store("/p/a.md", 1, found(0), None);
        assert_eq!(links.of("/p/a.md", 1), Some(found(0)));
        assert_eq!(links.of("/p/a.md", 2), None);
        assert_eq!(links.of("/p/b.md", 1), None);
    }

    #[test]
    fn a_second_revision_replaces_the_first() {
        let links = Links::default();
        links.store("/p/a.md", 1, found(0), None);
        links.store("/p/a.md", 2, found(5), None);
        assert_eq!(links.of("/p/a.md", 1), None);
        assert_eq!(links.of("/p/a.md", 2), Some(found(5)));
    }

    #[test]
    fn closing_a_path_drops_what_was_found_for_it_and_only_for_it() {
        let mut links = Links::default();
        links.store("/p/a.md", 1, found(0), None);
        links.store("/p/b.md", 1, found(1), None);
        assert!(links.first_ask("/p/a.md", 1, None));
        links.close("/p/a.md");
        assert_eq!(links.of("/p/a.md", 1), None);
        assert_eq!(links.of("/p/b.md", 1), Some(found(1)));
        assert!(
            links.first_ask("/p/a.md", 1, None),
            "asked afresh once closed"
        );
    }

    #[test]
    fn a_revision_is_asked_for_once_and_a_new_one_again() {
        let mut links = Links::default();
        assert!(links.first_ask("/p/a.md", 1, None));
        assert!(!links.first_ask("/p/a.md", 1, None));
        assert!(links.first_ask("/p/a.md", 2, None));
    }
}
