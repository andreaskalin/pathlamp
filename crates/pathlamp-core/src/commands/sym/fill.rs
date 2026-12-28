//! Filling a list in: `sym.references`, `sym.callers`, `sym.callees`
//! and `sym.definition` with several candidates make a `results`
//! document at once, also while the project is indexed or a provider is
//! still asked. What was asked is kept with such a list ([`Unfinished`]),
//! and [`fill`] answers it again with what is known by then and puts the
//! answer in the list's place, with no jump
//! ([`Open::refill`]). A client calls it for the list its reader
//! has in front; what a script asked it asks again itself.
//!
//! The session has the index of one project. When that is not the list's,
//! the list keeps the entries it has until its own project is indexed
//! again.
//!
//! A provider that answers later was asked by the command, in a job that
//! is not started a second time: what it said is kept with the list, one
//! that failed has nothing to say, and one still running fills the list
//! itself when it ends ([`super::upgraded`]). One whose job was cancelled,
//! by another question or the reader, or ended in an error, has not
//! answered: the list is not complete then, and an empty one of callers or
//! callees says so.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use pathlamp_command::{Error, Registry};
use pathlamp_index::Query;
use pathlamp_model::Document;

use super::super::open::Open;
use super::super::providers::{Hints, Providers};
use super::{
    Later, Named, Uses, calls, definitions, ensure_index, index_of, none_found, slot, uses,
};
use crate::index::Indexing;
use crate::jobs::{Jobs, State, id};

/// A list as [`Session::fill_list`](crate::Session::fill_list) has made
/// it again.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilledList {
    /// Whether nothing is awaited any more: the index is there, and every
    /// provider has answered.
    pub complete: bool,
    /// The sources of the entries, as the commands' `source`.
    pub source: String,
    /// How many entries it has that link to a place.
    pub entries: usize,
    /// The jobs that will bring more: `sym.index`, and a provider's.
    pub awaits: Vec<String>,
}

/// What was asked for each list whose answer was not complete, by the
/// path of its document.
#[derive(Default)]
pub(super) struct Unfinished(HashMap<String, Question>);

/// A question a list answers.
pub(super) struct Question {
    pub(super) named: Named,
    pub(super) query: Query,
    /// What the providers that answer later said, once they have.
    pub(super) heard: Option<Hints>,
    /// The sources of the entries the list has.
    pub(super) source: String,
    /// Whether the list was made with an index of its project.
    pub(super) indexed: bool,
}

impl Unfinished {
    /// Notes that the list `path` was just made for `question`, in place
    /// of what was asked for it before; nothing is kept when the answer
    /// was `complete`.
    pub(super) fn made(&mut self, path: &str, question: Question, complete: bool) {
        if complete {
            self.0.remove(path);
        } else {
            self.0.insert(path.to_owned(), question);
        }
    }
}

/// Makes the list `path` again in place, when its answer was not
/// complete; `None` for any other. An error, and the list as it was, when
/// a list of definitions would be empty now. With no index of the list's
/// project there is nothing to make it from: it is left as it is, and
/// [`awaited_index`] says what it waits for.
pub(crate) fn fill(registry: &mut Registry, path: &str) -> Option<Result<FilledList, Error>> {
    let mut question = slot::<Unfinished>(registry).0.remove(path)?;
    let index = awaited_index(registry, &question.named.root);
    let provider = asked_in(registry, &question);
    let unheard = match provider {
        Some(_) => Later::Take,
        None => Later::Unanswered,
    };
    let awaits = index.into_iter().chain(provider).map(id).collect();
    let mut complete = false;
    if index_of(registry, &question.named.root).0.is_some() {
        match again(registry, &mut question, unheard) {
            Ok((document, whole)) => {
                complete = whole;
                slot::<Open>(registry).refill(document);
            }
            Err(error) => {
                slot::<Unfinished>(registry).made(path, question, false);
                return Some(Err(error));
            }
        }
    }
    let list = slot::<Open>(registry).get(path);
    let filled = FilledList {
        complete,
        source: question.source.clone(),
        entries: list.map_or(0, |list| list.links().count()),
        awaits,
    };
    slot::<Unfinished>(registry).made(path, question, complete);
    Some(Ok(filled))
}

/// Answers `question` with what is known now: its document, and whether
/// the answer is complete. A provider whose job runs, or was cancelled, has
/// not answered, which of them is `unheard`; no job is started for it.
fn again(
    registry: &mut Registry,
    question: &mut Question,
    unheard: Later<'_>,
) -> Result<(Arc<Document>, bool), Error> {
    let Question { named, query, .. } = &*question;
    let later = question.heard.as_ref().map_or(unheard, Later::Ran);
    let (document, complete, source, heard) = match (calls::direction_of(query), query) {
        (Some(direction), _) => {
            let found = calls::answer(registry, named, direction, later);
            let complete = found.result.complete && found.later.is_empty();
            let result = found.result;
            (result.document, complete, result.source, found.heard)
        }
        (None, Query::References(_)) => {
            let Uses { result, heard, .. } = uses(registry, named, later);
            (result.document, result.complete, result.source, heard)
        }
        _ => {
            let found = definitions(registry, named, later);
            let document = found.document(named);
            let document = document.ok_or_else(|| none_found(&found.result))?;
            let complete = found.result.complete && found.later.is_empty();
            (document, complete, found.result.source, found.heard)
        }
    };
    question.source = source;
    question.heard = heard;
    question.indexed = true;
    Ok((document, complete))
}

/// Puts the answer that a later job, whose providers `said` what they
/// know, has made of the list `path` in its place: `document`, from
/// `source`. The list stays as it is with no document, and when it was made
/// with the index of its project and another project's has replaced that:
/// the entries from it are not in `document`.
pub(super) fn upgrade(
    registry: &mut Registry,
    path: &str,
    said: Hints,
    document: Option<Arc<Document>>,
    source: &str,
) {
    let question = slot::<Unfinished>(registry).0.remove(path);
    if let Some(mut question) = question {
        question.heard = Some(said);
        let indexed = index_of(registry, &question.named.root).0.is_some();
        let stays = document.is_none() || (question.indexed && !indexed);
        if !stays {
            question.source = source.to_owned();
            question.indexed = indexed;
        }
        slot::<Unfinished>(registry).made(path, question, false);
        if stays {
            return;
        }
    }
    if let Some(document) = document {
        slot::<Open>(registry).refill(document);
    }
}

/// Drops what is kept with the list `path`, which was closed.
pub(in crate::commands) fn forget(registry: &mut Registry, path: &str) {
    if let Some(unfinished) = registry.state_mut::<Unfinished>() {
        unfinished.0.remove(path);
    }
}

/// The `sym.index` job that a list of the project at `root` waits for: the
/// one that runs, of whatever project, since its end is when to look again.
/// With none running and no index of `root`, because another project's took
/// its place, one is started, as asking anew would do; not after the last
/// job was one of `root` that was cancelled or failed.
fn awaited_index(registry: &mut Registry, root: &Path) -> Option<u64> {
    let (index, running) = index_of(registry, root);
    if index.is_none() && !running {
        let ended = slot::<Indexing>(registry).job_of(root);
        let ended = ended.and_then(|job| slot::<Jobs>(registry).table().state(job));
        if matches!(ended, Some(State::Cancelled | State::Error)) {
            return None;
        }
        ensure_index(registry, root);
    }
    let job = slot::<Indexing>(registry).job()?;
    is_running(registry, job).then_some(job)
}

/// The later job that still asks the providers `question`.
fn asked_in(registry: &mut Registry, question: &Question) -> Option<u64> {
    let job = slot::<Providers>(registry).running(&question.named.root, &question.query)?;
    is_running(registry, job).then_some(job)
}

fn is_running(registry: &mut Registry, job: u64) -> bool {
    slot::<Jobs>(registry).table().state(job) == Some(State::Running)
}
