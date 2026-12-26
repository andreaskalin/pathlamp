//! Filling a list in: `sym.references`, `sym.callers`, `sym.callees`
//! and `sym.definition` with several candidates make a `results`
//! document at once, also while the project is indexed or a provider is
//! still asked. What was asked is kept with such a list ([`Unfinished`]),
//! and [`fill`] answers it again with what is known by then and puts the
//! answer in the list's place, with no jump
//! ([`Open::refill`]). A client calls it for the list its reader
//! has in front; what a script asked it asks again itself.
//!
//! A provider that answers later was asked by the command, in a job that
//! is not started a second time: what it said is kept with the list, one
//! that failed has nothing to say, and one still running fills the list
//! itself when it ends ([`super::upgraded`]).

use std::collections::HashMap;

use pathlamp_command::{Error, Registry};
use pathlamp_index::Query;
use pathlamp_index::codegraph::Direction;

use super::super::open::Open;
use super::super::providers::{Hints, Providers};
use super::{Later, Named, calls, definitions, definitions_document, none_found, slot, uses};
use crate::jobs::{Jobs, State};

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

    /// Notes what the later job that the list `path` waited for `said`.
    pub(super) fn heard(&mut self, path: &str, said: Hints) {
        if let Some(question) = self.0.get_mut(path) {
            question.heard = Some(said);
        }
    }
}

/// Makes the list `path` again in place, when its answer was not
/// complete; `None` for any other. An error, and the list as it was, when
/// a list of definitions would be empty now.
pub(crate) fn fill(registry: &mut Registry, path: &str) -> Option<Result<FilledList, Error>> {
    let mut question = slot::<Unfinished>(registry).0.remove(path)?;
    if question.heard.is_none() && !is_asked(registry, &question) {
        let Question { named, query, .. } = &question;
        let kept = slot::<Providers>(registry).take(&named.root, query);
        question.heard = Some(kept.unwrap_or_default());
    }
    let Question {
        named,
        query,
        heard,
    } = &question;
    let later = heard.as_ref().map_or(Later::Take, Later::Ran);
    let (document, complete, source) = match query {
        Query::Callers(_) | Query::Callees(_) => {
            let direction = match query {
                Query::Callers(_) => Direction::Callers,
                _ => Direction::Callees,
            };
            let calls::Answer { result, later, .. } =
                calls::answer(registry, named, direction, later);
            let complete = result.complete && later.is_empty();
            (Ok(result.document), complete, result.source)
        }
        Query::References(_) => {
            let result = uses(registry, named, later).result;
            (Ok(result.document), result.complete, result.source)
        }
        _ => {
            let found = definitions(registry, named, later);
            let document = if found.checked.is_empty() {
                Err(none_found(&found.result))
            } else {
                let name = &found.result.name;
                Ok(definitions_document(
                    name,
                    &found.checked,
                    &named.root,
                    found.unread,
                ))
            };
            let complete = found.result.complete && found.later.is_empty();
            (document, complete, found.result.source)
        }
    };
    slot::<Unfinished>(registry).made(path, question, complete);
    Some(document.map(|document| {
        let entries = document.links().count();
        slot::<Open>(registry).refill(document);
        FilledList {
            complete,
            source,
            entries,
        }
    }))
}

/// Whether a later job still asks the providers `question`.
fn is_asked(registry: &mut Registry, question: &Question) -> bool {
    let job = slot::<Providers>(registry).running(&question.named.root, &question.query);
    job.is_some_and(|job| slot::<Jobs>(registry).table().state(job) == Some(State::Running))
}
