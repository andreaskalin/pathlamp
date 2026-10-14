//! The implicit links of the open documents: file names written in
//! prose that name a file (`docs/architecture.md`, story
//! nav 4, `path-detection`). The scan and the weave are
//! `codeless_nav::implicit`; this is the part that touches the
//! filesystem and the session.
//!
//! **A job per document and revision.** A worker scans the document
//! ([`codeless_nav::candidates`]) and verifies each candidate with
//! [`codeless_fs::resolve`], so that only a name that exists becomes a
//! link. Its command, as `job.status` reports it, is
//! `doc.implicit_links`, so it finishes with `doc.finished`, with
//! `path`, `revision` and the number of `links` in its result. The
//! found links reach the [`Links`] store through a hook the job leaves
//! with [`Jobs::when_done`]: on the main thread, when the job is
//! collected. A cancelled job stores nothing. [`extract`] is the same
//! in the calling thread, for a file that is not open and for a session
//! with no loop.
//!
//! **Who starts it.** `doc.links` of an open markdown document in a
//! session with a loop, when nothing is stored for the revision and
//! none runs: once for a document and revision ([`Links::first_ask`]),
//! so a job that was cancelled or failed is not started again by the
//! next ask. Closing the document stops the job and drops the entry.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use codeless_model::Document;
use codeless_nav::Found;
use serde_json::json;

use crate::jobs::{Done, Handle, Jobs, Work, Worker, number};

/// The command a detection job reports.
const COMMAND: &str = "doc.implicit_links";

/// What a test holds a detection job with.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// What has been found, by document path: the verified candidates of
/// one revision of each document.
#[derive(Default)]
struct Store {
    entries: HashMap<String, (u64, Vec<Found>)>,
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
    /// The revision of each document a job was started for.
    asked: HashMap<String, u64>,
    hold: Option<Hold>,
}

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
        let store = self.entries();
        let (stored, found) = store.entries.get(path)?;
        (*stored == revision).then(|| found.clone())
    }

    /// Keeps `found` as the links of the document at `path` as of
    /// `revision`.
    pub(crate) fn store(&self, path: &str, revision: u64, found: Vec<Found>) {
        self.entries()
            .entries
            .insert(path.to_owned(), (revision, found));
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Plans the job that detects the links of the open `document`,
    /// resolving against `root` where its own directory has no such
    /// file.
    pub(crate) fn plan(&self, document: Document, root: PathBuf) -> Plan {
        let path = document.path.clone();
        let revision = document.revision;
        let found: Arc<Mutex<Option<Vec<Found>>>> = Arc::default();
        let hold = self.hold.clone();
        let work = {
            let found = Arc::clone(&found);
            move |worker: &Worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let verified = verify(&document, &root, || worker.is_cancelled());
                let count = verified.len();
                *found.lock().unwrap_or_else(|e| e.into_inner()) = Some(verified);
                Ok(json!({"path": document.path, "revision": revision, "links": count}))
            }
        };
        let done: Done = {
            let store = Arc::clone(&self.store);
            let path = path.clone();
            Box::new(move || {
                let found = found.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some(found) = found {
                    store
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .entries
                        .insert(path, (revision, found));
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

    /// Whether `doc.links` of the document at `path` may start a job
    /// for its `revision`: true once.
    pub(crate) fn first_ask(&mut self, path: &str, revision: u64) -> bool {
        self.asked.insert(path.to_owned(), revision) != Some(revision)
    }

    /// The document at `path` was closed: drops what was found for it
    /// and forgets its job, whose number is returned for the caller to
    /// cancel it in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Option<u64> {
        self.entries().entries.remove(path);
        self.asked.remove(path);
        self.running.remove(path)
    }

    /// Sets what every worker calls before it reads anything.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

/// The candidates of `document` that name a file: from the document's
/// directory first and then `root`, as `fs.resolve` finds them. Stops
/// early, with what it has, once `cancelled` says so.
fn verify(document: &Document, root: &Path, cancelled: impl Fn() -> bool) -> Vec<Found> {
    let from = Path::new(&document.path);
    let mut checked: HashMap<String, bool> = HashMap::new();
    let mut found = Vec::new();
    for candidate in codeless_nav::candidates(document) {
        if cancelled() {
            break;
        }
        let exists = *checked
            .entry(candidate.path.clone())
            .or_insert_with(|| codeless_fs::resolve(&candidate.path, from, root).exists);
        if exists {
            found.push(candidate.found());
        }
    }
    found
}

/// [`verify`] in the calling thread.
pub(crate) fn extract(document: &Document, root: &Path) -> Vec<Found> {
    verify(document, root, || false)
}
