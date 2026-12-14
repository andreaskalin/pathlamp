//! The outline of a JSON or XML document (code 6): its keys or
//! elements, from the structure of the data and not from symbols, so
//! that a minified file has one and the project index holds none
//! ([`pathlamp_data::outline`]).
//!
//! **Where it is made.** One pass over the text. Up to
//! [`INLINE_BYTES`] it is made on the spot; a larger document gets a
//! job, `doc.data_outline`, and [`Outlined::Pending`] until it is
//! collected, when `sym.upgraded` carries the outline, as it does for
//! the symbols of a source document. It does not depend on the plan of
//! a view (a line longer than `format.max_line` has an outline too), so
//! it has a job of its own. Closing or reloading the document cancels
//! the job, and a new revision or a new `format.outline_depth` makes
//! the outline again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pathlamp_command::Bus;
use pathlamp_data::Kind;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_text::{Pos, TextStore, sanitise_line};
use serde_json::{Value, json};

use crate::format::INLINE_BYTES;
use crate::jobs::{Done, Jobs, State, Work, number};

/// The job's command name; not dispatchable, as `doc.format` is.
const COMMAND: &str = "doc.data_outline";

/// The default of `format.outline_depth`.
pub(crate) const DEFAULT_DEPTH: u8 = 3;

/// What kind of data the document is, if it is: a `source` or `text`
/// document that [`Kind::of`] takes for JSON, JSON Lines or XML.
pub(crate) fn data_kind(document: &Document) -> Option<Kind> {
    match document.kind {
        DocumentKind::Source | DocumentKind::Text => Kind::of(
            &document.path,
            document.language.as_deref(),
            document.text.text(),
        ),
        _ => None,
    }
}

/// A hook the worker calls before it starts; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// One heading of the outline.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub level: u8,
    pub slug: String,
    pub text: String,
    pub pos: Pos,
}

/// What asking for the outline of a document gives.
pub(crate) enum Outlined {
    Ready(Arc<Vec<Item>>),
    /// A job is making it.
    Pending,
}

/// The outline of a document at a revision, for one depth.
struct Made {
    revision: u64,
    depth: u8,
    items: Arc<Vec<Item>>,
}

struct Running {
    revision: u64,
    depth: u8,
    number: u64,
}

#[derive(Default)]
struct Inner {
    made: HashMap<String, Made>,
    running: HashMap<String, Running>,
    hold: Option<Hold>,
}

/// The outlines made so far, by document path, and the jobs making
/// them. A handle: clones share the slot.
#[derive(Clone)]
pub(crate) struct DataOutlines {
    inner: Arc<Mutex<Inner>>,
    bus: Bus,
}

impl DataOutlines {
    pub(crate) fn new(bus: Bus) -> Self {
        DataOutlines {
            inner: Arc::default(),
            bus,
        }
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What is known of the outline of the document at `path` at
    /// `revision` down to `depth`: made, or being made by a job. A
    /// finished job is collected first. `None` when nothing is, or when
    /// the job that was is gone (cancelled), and a new one is to be
    /// started.
    pub(crate) fn known(
        &self,
        jobs: &mut Jobs,
        path: &str,
        revision: u64,
        depth: u8,
    ) -> Option<Outlined> {
        if self.inner().running.contains_key(path) {
            jobs.collect();
        }
        let mut inner = self.inner();
        if let Some(made) = inner.made.get(path)
            && made.revision == revision
            && made.depth == depth
        {
            return Some(Outlined::Ready(Arc::clone(&made.items)));
        }
        let running = inner.running.get(path)?;
        if running.revision == revision
            && running.depth == depth
            && jobs.table().state(running.number) == Some(State::Running)
        {
            return Some(Outlined::Pending);
        }
        let stale = inner.running.remove(path)?;
        jobs.cancel(stale.number);
        None
    }

    /// The outline of the document at `path` whose text is `text`, of
    /// `kind`, down to `depth`: made now when the text is small, else by
    /// a job.
    pub(crate) fn ask(
        &self,
        jobs: &mut Jobs,
        (path, revision): (&str, u64),
        text: &TextStore,
        kind: Kind,
        depth: u8,
    ) -> Outlined {
        if let Some(known) = self.known(jobs, path, revision, depth) {
            return known;
        }
        if text.text().len() <= INLINE_BYTES {
            let items = Arc::new(items_of(text, kind, depth));
            self.inner().made.insert(
                path.to_owned(),
                Made {
                    revision,
                    depth,
                    items: Arc::clone(&items),
                },
            );
            return Outlined::Ready(items);
        }
        let hold = self.inner().hold.clone();
        let text = text.clone();
        let made = Arc::new(Mutex::new(None));
        let work: Work = {
            let made = Arc::clone(&made);
            Box::new(move |worker| {
                if let Some(hold) = hold {
                    hold();
                }
                let items = items_of(&text, kind, depth);
                if !worker.is_cancelled() {
                    *made.lock().unwrap_or_else(|e| e.into_inner()) = Some(items);
                }
                Ok(json!({}))
            })
        };
        let handle = jobs.spawn(COMMAND, work);
        let number = number(&handle.job).expect("a job's id has a number");
        let done: Done = {
            let slot = Arc::clone(&self.inner);
            let bus = self.bus.clone();
            let path = path.to_owned();
            Box::new(move || {
                let Some(items) = made.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                    return;
                };
                let items = Arc::new(items);
                let result = result_of(&path, &items);
                slot.lock().unwrap_or_else(|e| e.into_inner()).made.insert(
                    path.clone(),
                    Made {
                        revision,
                        depth,
                        items,
                    },
                );
                bus.publish(
                    "sym.upgraded",
                    json!({
                        "command": "doc.outline",
                        "query": {"path": path},
                        "result": result,
                    }),
                );
            })
        };
        jobs.when_done(number, done);
        self.inner().running.insert(
            path.to_owned(),
            Running {
                revision,
                depth,
                number,
            },
        );
        Outlined::Pending
    }

    /// Drops what was made for the document at `path`, which was closed
    /// or reloaded. Returns the number of the job that was making it.
    pub(crate) fn close(&self, path: &str) -> Option<u64> {
        let mut inner = self.inner();
        inner.made.remove(path);
        Some(inner.running.remove(path)?.number)
    }

    /// Sets what every worker calls before it makes an outline.
    pub(crate) fn hold(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.inner().hold = Some(Arc::new(hook));
    }
}

/// The headings of `text`: the entries of [`pathlamp_data::outline`]
/// with a slug each (a name that comes again gets the first free
/// suffix, as heading slugs do) and the position of its offset.
pub(crate) fn items_of(text: &TextStore, kind: Kind, depth: u8) -> Vec<Item> {
    let mut slugs = Slugs::default();
    pathlamp_data::outline(text.text(), kind, depth)
        .into_iter()
        .filter_map(|entry| {
            let name = sanitise_line(&entry.name);
            Some(Item {
                level: entry.level,
                slug: slugs.make(&name),
                text: name,
                pos: text.offset_to_pos(entry.offset).ok()?,
            })
        })
        .collect()
}

/// Makes names unique the way github-slugger does: a slug already
/// handed out gets the first free suffix `-1`, `-2`, …
#[derive(Default)]
pub(crate) struct Slugs(HashMap<String, usize>);

impl Slugs {
    pub(crate) fn make(&mut self, name: &str) -> String {
        let mut slug = name.to_owned();
        while self.0.contains_key(&slug) {
            let n = self.0.entry(name.to_owned()).or_insert(0);
            *n += 1;
            slug = format!("{name}-{n}");
        }
        self.0.insert(slug.clone(), 0);
        slug
    }
}

/// The `doc.outline` result of `items`, as `sym.upgraded` carries it.
fn result_of(path: &str, items: &[Item]) -> Value {
    let headings: Vec<Value> = items
        .iter()
        .map(|item| {
            json!({
                "level": item.level,
                "slug": item.slug,
                "text": item.text,
                "location": {"path": path, "pos": item.pos},
                "kind": "section",
            })
        })
        .collect();
    json!({"headings": headings, "complete": true})
}
