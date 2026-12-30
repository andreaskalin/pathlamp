//! The plan of formatted data (`view.format`, code 6): whether a
//! document is JSON, JSON Lines or XML, valid, and at what depth each
//! of its lines starts ([`pathlamp_data::plan`]).
//!
//! The plan does not depend on the width of any view, so it is made once
//! for a document and revision, here, and a client lays the document out
//! with it. The [`Formats`] slot keeps the last one made for each open
//! document; closing or reloading the document drops it, and a new
//! revision makes it again when it is asked for.
//!
//! **Where the plan is made.** One pass over the whole text. Up to
//! [`INLINE_BYTES`] it is made on the spot (a frame is not much more
//! than it costs); a larger document gets a job, `doc.format`, as the
//! highlighting does, and [`Format::Pending`] with its id until the job
//! is collected. A JSON Lines text is made on the spot whatever its
//! size: its plan stores nothing per line. A text with a line longer
//! than the option `format.max_line` is [`Format::TooLong`] and never
//! formatted: a line is one block, laid out whole on the main thread,
//! and no job helps there. Closing or reloading the document cancels
//! its job, and a new revision starts a new one. A job that was cancelled
//! or failed leaves nothing, and the next question starts another; a
//! client that asks at every turn [looks](Formats::look) first, which
//! starts none.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pathlamp_command::Registry;
use pathlamp_data::{Kind, Plan};
use pathlamp_model::{Document, DocumentKind};
use serde_json::json;

use crate::commands::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Done, Jobs, State, Work, number};
use crate::reading::reading;

/// The command of the job that makes a plan; not dispatchable, as
/// `doc.highlight` is, it names the job and its `doc.finished`.
const COMMAND: &str = "doc.format";

/// The size in bytes up to which a plan is made on the spot, not by a
/// job. Measured (notes of milestone 6): the pass takes about 30 ms per
/// MiB in a debug build, so a quarter of a MiB is well within a frame.
pub const INLINE_BYTES: usize = 256 * 1024;

/// The default of `format.max_line`, in bytes.
pub(crate) const DEFAULT_MAX_LINE: usize = 65_536;

/// What a worker calls before it makes a plan; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// What a document is as formatted data.
#[derive(Debug, Clone)]
pub enum Format {
    /// Not a document of data: markdown, a directory, a diff, a source
    /// file in another language, text that does not look like data.
    NotData,
    /// Valid: the plan to lay the document out with.
    Ready(Arc<Plan>),
    /// Of a kind of data, and not valid.
    Invalid {
        kind: Kind,
        /// The byte offset in the text where the check stopped.
        offset: usize,
        /// Its line, from 1.
        line: usize,
        /// Its column, in characters from 1.
        col: usize,
        /// In our own words; never a piece of the text.
        message: String,
    },
    /// A line is longer than `format.max_line`: shown as written.
    TooLong {
        /// The length in bytes of the longest line.
        bytes: usize,
    },
    /// The plan is being made by a job.
    Pending {
        /// The job's id, for `job.wait`.
        job: String,
        /// The length in bytes of the document's longest line.
        longest: usize,
    },
}

/// What is known of a document's plan, asked without starting a job.
#[derive(Debug, Clone)]
pub enum Looked {
    /// What was made of it, or [`Format::Pending`] with the running job.
    Known(Format),
    /// Its job was cancelled or failed.
    Ended,
    /// Nothing for this revision and `format.max_line`.
    Unknown,
}

/// What was made for a document: for one revision, under one cap.
struct Made {
    revision: u64,
    max_line: usize,
    format: Format,
}

/// A job that makes a document's plan.
struct Running {
    revision: u64,
    max_line: usize,
    job: String,
    number: u64,
    longest: usize,
}

impl Running {
    fn is_for(&self, revision: u64, max_line: usize) -> bool {
        self.revision == revision && self.max_line == max_line
    }
}

/// The plans made so far, by document path, and the jobs making them.
#[derive(Default)]
pub struct Formats {
    /// Shared with the completion hooks of the jobs.
    made: Arc<Mutex<HashMap<String, Made>>>,
    running: HashMap<String, Running>,
    hold: Option<Hold>,
}

impl Formats {
    /// The document as formatted data, made once for its path and
    /// revision: a plan, [`Format::Pending`] with the job making it
    /// when the document is large, or what is wrong with it.
    /// `document` must not be one the registry holds borrowed.
    /// Not data while a job parses the document, whose text will be
    /// another document's.
    pub fn make(registry: &mut Registry, document: &Document) -> Format {
        if !matches!(document.kind, DocumentKind::Source | DocumentKind::Text)
            || reading(registry, &document.path).is_some()
        {
            return Format::NotData;
        }
        let max_line = max_line(registry);
        Self::with(registry, |formats, jobs| {
            formats.of(document, max_line, jobs)
        })
        .unwrap_or(Format::NotData)
    }

    /// [`make`](Formats::make) for the document the session has open as
    /// current: without copying it when the answer is known.
    pub(crate) fn make_current(registry: &mut Registry) -> Format {
        let Some((path, revision, data)) = registry
            .state::<Open>()
            .and_then(Open::current)
            .map(|d| (d.path.clone(), d.revision, is_data(d)))
        else {
            return Format::NotData;
        };
        if !data || reading(registry, &path).is_some() {
            return Format::NotData;
        }
        let max_line = max_line(registry);
        let known = Self::with(registry, |formats, jobs| {
            formats.known(&path, revision, max_line, jobs)
        })
        .flatten();
        if let Some(known) = known {
            return known;
        }
        let Some(document) = registry.state::<Open>().and_then(Open::current).cloned() else {
            return Format::NotData;
        };
        Self::make(registry, &document)
    }

    /// What is known of the plan of the session's current document, for
    /// its revision and the cap as they are now, from one look at the
    /// jobs. Starts nothing.
    pub(crate) fn look(registry: &mut Registry) -> Looked {
        let Some((path, revision)) = registry
            .state::<Open>()
            .and_then(Open::current)
            .map(|d| (d.path.clone(), d.revision))
        else {
            return Looked::Unknown;
        };
        let max_line = max_line(registry);
        Self::with(registry, |formats, jobs| {
            if formats.running.contains_key(&path) {
                jobs.collect();
            }
            if let Some(made) = formats.made_for(&path, revision, max_line) {
                return Looked::Known(made);
            }
            match formats.running.get(&path) {
                Some(job) if job.is_for(revision, max_line) => {
                    if jobs.table().state(job.number) == Some(State::Running) {
                        Looked::Known(Format::Pending {
                            job: job.job.clone(),
                            longest: job.longest,
                        })
                    } else {
                        Looked::Ended
                    }
                }
                _ => Looked::Unknown,
            }
        })
        .unwrap_or(Looked::Unknown)
    }

    /// Runs `f` with the slot and the jobs, the slot taken out while it
    /// runs: both are slots of the same registry.
    fn with<T>(registry: &mut Registry, f: impl FnOnce(&mut Formats, &mut Jobs) -> T) -> Option<T> {
        let mut formats = std::mem::take(registry.state_mut::<Formats>()?);
        let made = registry
            .state_mut::<Jobs>()
            .map(|jobs| f(&mut formats, jobs));
        *registry
            .state_mut::<Formats>()
            .expect("the format slot was taken out above") = formats;
        made
    }

    /// What was made of the document at `path` at `revision` under
    /// `max_line`.
    fn made_for(&self, path: &str, revision: u64, max_line: usize) -> Option<Format> {
        let made = self.made();
        let made = made.get(path)?;
        (made.revision == revision && made.max_line == max_line).then(|| made.format.clone())
    }

    /// What is known of the document at `path` at `revision`: the plan
    /// made, or the job making it. `None` when nothing is, or when the
    /// job that was is gone (cancelled or failed), and a new one is to be
    /// started.
    fn known(
        &mut self,
        path: &str,
        revision: u64,
        max_line: usize,
        jobs: &mut Jobs,
    ) -> Option<Format> {
        if self.running.contains_key(path) {
            jobs.collect();
        }
        if let Some(made) = self.made_for(path, revision, max_line) {
            return Some(made);
        }
        let running = self.running.get(path)?;
        if running.is_for(revision, max_line)
            && jobs.table().state(running.number) == Some(State::Running)
        {
            return Some(Format::Pending {
                job: running.job.clone(),
                longest: running.longest,
            });
        }
        // A job for another revision or cap, or one that was cancelled.
        let stale = self.running.remove(path)?;
        jobs.cancel(stale.number);
        None
    }

    fn of(&mut self, document: &Document, max_line: usize, jobs: &mut Jobs) -> Format {
        let path = document.path.clone();
        if let Some(known) = self.known(&path, document.revision, max_line, jobs) {
            return known;
        }
        let text = document.text.text();
        let Some(kind) = Kind::of(&document.path, document.language.as_deref(), text) else {
            return Format::NotData;
        };
        let longest = document.text.longest_line_len();
        let store = |format: Format| {
            self.made().insert(
                path.clone(),
                Made {
                    revision: document.revision,
                    max_line,
                    format: format.clone(),
                },
            );
            format
        };
        if longest > max_line {
            return store(Format::TooLong { bytes: longest });
        }
        if text.len() <= INLINE_BYTES || kind == Kind::JsonLines {
            return store(plan_of(text, kind));
        }
        let job = self.start(jobs, document, kind, max_line, longest);
        Format::Pending { job, longest }
    }

    /// Starts the job that makes the plan of `document`.
    fn start(
        &mut self,
        jobs: &mut Jobs,
        document: &Document,
        kind: Kind,
        max_line: usize,
        longest: usize,
    ) -> String {
        let text = document.text.clone();
        let hold = self.hold.clone();
        let made = Arc::new(Mutex::new(None));
        let work: Work = {
            let made = Arc::clone(&made);
            Box::new(move |worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let format = plan_of(text.text(), kind);
                let ready = matches!(format, Format::Ready(_));
                if !worker.is_cancelled() {
                    *made.lock().unwrap_or_else(|e| e.into_inner()) = Some(format);
                }
                Ok(json!({"ready": ready}))
            })
        };
        let handle = jobs.spawn(COMMAND, work);
        let number = number(&handle.job).expect("a job's id has a number");
        let done: Done = {
            let store = Arc::clone(&self.made);
            let path = document.path.clone();
            let revision = document.revision;
            Box::new(move || {
                let format = made.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some(format) = format {
                    store.lock().unwrap_or_else(|e| e.into_inner()).insert(
                        path,
                        Made {
                            revision,
                            max_line,
                            format,
                        },
                    );
                }
            })
        };
        jobs.when_done(number, done);
        self.running.insert(
            document.path.clone(),
            Running {
                revision: document.revision,
                max_line,
                job: handle.job.clone(),
                number,
                longest,
            },
        );
        handle.job
    }

    fn made(&self) -> std::sync::MutexGuard<'_, HashMap<String, Made>> {
        self.made.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drops what was made for the document at `path`, which was closed
    /// or reloaded. Returns the number of the job that was making its
    /// plan, for the caller to cancel it in [`Jobs`].
    pub(crate) fn close(&mut self, path: &str) -> Option<u64> {
        self.made().remove(path);
        Some(self.running.remove(path)?.number)
    }

    /// Sets what every worker calls before it makes a plan.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

/// Whether the document may be formatted data: a `source` or `text`
/// document that [`Kind::of`] takes for data.
fn is_data(document: &Document) -> bool {
    matches!(document.kind, DocumentKind::Source | DocumentKind::Text)
        && Kind::of(
            &document.path,
            document.language.as_deref(),
            document.text.text(),
        )
        .is_some()
}

/// The value of `format.max_line`.
fn max_line(registry: &Registry) -> usize {
    registry
        .state::<ConfigLoad>()
        .map_or(DEFAULT_MAX_LINE, ConfigLoad::max_line)
}

/// The plan of `text` of `kind`, or what is wrong with it.
fn plan_of(text: &str, kind: Kind) -> Format {
    match pathlamp_data::plan(text, kind) {
        Ok(plan) => Format::Ready(Arc::new(plan)),
        Err(stopped) => {
            let before = &text[..stopped.offset.min(text.len())];
            let line = before.matches('\n').count() + 1;
            let col = before
                .rsplit('\n')
                .next()
                .map_or(0, |last| last.chars().count())
                + 1;
            Format::Invalid {
                kind,
                offset: stopped.offset,
                line,
                col,
                message: stopped.message,
            }
        }
    }
}
