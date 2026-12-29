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
//! a new opening.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pathlamp_command::Registry;
use pathlamp_text::TextStore;
use serde_json::json;

use crate::commands::{Open, exchange, parse_text};
use crate::format::INLINE_BYTES;
use crate::jobs::{Jobs, State, Work, number};

/// The command of the job that parses; not dispatchable, as `doc.format`
/// is.
const COMMAND: &str = "doc.read";

/// What a worker calls before it parses; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// A job that parses an open document's text.
struct Running {
    job: String,
    number: u64,
}

/// The jobs that parse the open documents, by path.
#[derive(Default)]
pub(crate) struct Readings {
    /// Until its document is parsed, closed or replaced; the job may have
    /// ended without a document.
    running: HashMap<String, Running>,
    hold: Option<Hold>,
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

/// The id of the job that parses the open document at `path`, while it
/// runs: the document is the plain text of its file.
pub(crate) fn job<'r>(registry: &'r Registry, path: &str) -> Option<&'r str> {
    let running = registry.state::<Readings>()?.running.get(path)?;
    let state = registry.state::<Jobs>()?.table().state(running.number);
    (state == Some(State::Running)).then_some(running.job.as_str())
}

/// Starts the job that parses the document at `path`, just opened as plain
/// text, with lines longer than `threshold` guarded.
pub(crate) fn start(registry: &mut Registry, path: &str, threshold: usize) {
    let document = registry.state::<Open>().and_then(|open| open.get(path));
    let Some((text, tab_width)) = document.map(|d| (d.text.clone(), d.tab_width)) else {
        return;
    };
    let hold = registry
        .state::<Readings>()
        .and_then(|readings| readings.hold.clone());
    let parsed = Arc::new(Mutex::new(None));
    let work: Work = {
        let (path, text, parsed) = (path.to_owned(), text.clone(), Arc::clone(&parsed));
        Box::new(move |worker| {
            if let Some(hold) = hold {
                hold();
            }
            let mut document = parse_text(&path, text, threshold);
            document.tab_width = tab_width;
            if !worker.is_cancelled() {
                *parsed.lock().unwrap_or_else(|e| e.into_inner()) = Some(document);
            }
            Ok(json!({ "path": path }))
        })
    };
    let Some(jobs) = registry.state_mut::<Jobs>() else {
        return;
    };
    let job = jobs.spawn(COMMAND, work).job;
    let number = number(&job).expect("a job's id has a number");
    let of = path.to_owned();
    jobs.after(
        number,
        Box::new(move |registry, result| {
            let document = parsed.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(document) = document {
                take_in(registry, &of, &text, document);
            }
            result
        }),
    );
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings
            .running
            .insert(path.to_owned(), Running { job, number });
    }
}

/// Puts `document`, parsed from `text`, in the place of the open document
/// at `path`, when that still is this text.
fn take_in(registry: &mut Registry, path: &str, text: &TextStore, document: crate::Document) {
    let open = registry.state::<Open>().and_then(|open| open.get(path));
    if !open.is_some_and(|open| open.text.is_same(text)) {
        return;
    }
    if let Some(readings) = registry.state_mut::<Readings>() {
        readings.running.remove(path);
    }
    exchange(registry, document);
}

/// Cancels the job that parses the document at `path`, which was closed or
/// replaced, if one does.
pub(crate) fn stop(registry: &mut Registry, path: &str) {
    let readings = registry.state_mut::<Readings>();
    let stopped = readings.and_then(|readings| readings.running.remove(path));
    if let (Some(stopped), Some(jobs)) = (stopped, registry.state_mut::<Jobs>()) {
        jobs.cancel(stopped.number);
    }
}
