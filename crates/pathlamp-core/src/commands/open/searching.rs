//! The search in progress and the search worker
//! ([`crate::searcher`]): what is asked of it, and what becomes of the
//! answer.
//!
//! A search in progress is **settled** when its match is that of the last
//! pattern typed, in the text its document has. Typing a pattern and a
//! change of the text unsettle it: the worker is asked, and until it has
//! answered the search stays at the match it had. Its state says what is
//! still to be found, so it is asked again when the question was given up
//! or the text has changed again.
//!
//! A command that needs a match waits for the answer, or is put back
//! ([`Patience`]) without having changed anything. A key whose command was
//! put back is run again by the main loop ([`crate::runtime`]).

use pathlamp_command::{Error, Registry};
use pathlamp_model::Location;
use pathlamp_search::{Found, MatchedLine, PatternError, Query, Reached, Session};

use super::{LiveSearch, Open};
use crate::searcher::{Answer, Question, Searcher, Wait, What};

/// How the command that runs takes an answer of the search worker that is
/// not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Patience {
    /// It waits for the answer when it needs it, and no longer than a turn
    /// may when it only has the search go on.
    #[default]
    Command,
    /// It waits for every answer: what is run after it, as the next line of
    /// a program or a script, finds everything done.
    Script,
    /// It is run by a key, waits no longer than a turn may, and is put
    /// back.
    Key,
    /// As a key's, for what the client draws: it does not have the search
    /// go on, which moves the location.
    Drawing,
}

/// What the searches have done, in counts that a client compares with those
/// it saw last. Not part of the command API.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchTrail {
    /// Which of the searches begun is in progress, one begun over another
    /// told from that; `None` without a search.
    pub begun: Option<u64>,
    /// How often the pattern of a search in progress has become another, or
    /// was as if typed again in the text of a reload.
    pub patterns: u64,
    /// How many searches were given up, their place given back.
    pub aborts: u64,
    /// How many `search.clear` there were.
    pub clears: u64,
    /// The generation of the last move to a match, by any `search.*`; `None`
    /// before the first, after a `search.clear` and when a reload has taken
    /// that match away.
    pub led: Option<u64>,
    /// Where that match starts in the text its document has now, wherever in
    /// it the reader has gone since. Without `led` it says nothing.
    pub led_to: usize,
    /// Where it ends.
    pub led_end: usize,
}

/// The kind of the error of a command that was put back; it reaches no
/// client.
const PUT_BACK: &str = "search.put_back";

fn put_back() -> Error {
    Error::cancelled(PUT_BACK, "the search is not done yet")
}

/// Whether `error` says that the command was put back: it has changed
/// nothing, and is to be run again when the search worker has answered.
/// For a command handler of the client. Not part of the command API.
#[doc(hidden)]
pub fn is_put_back(error: &Error) -> bool {
    error.kind() == PUT_BACK
}

/// Runs `run` with `patience`.
pub(crate) fn with_patience<T>(
    registry: &mut Registry,
    patience: Patience,
    run: impl FnOnce(&mut Registry) -> T,
) -> T {
    let set = |registry: &mut Registry, patience| {
        let open = registry.state_mut::<Open>();
        open.map(|open| open.set_patience(patience))
    };
    let before = set(registry, patience).unwrap_or_default();
    let ran = run(registry);
    set(registry, before);
    ran
}

impl LiveSearch {
    /// What is to be found for it to be settled, the newest first: the
    /// patterns typed, and the query it has when the match it has is not of
    /// the text shown.
    fn wanted(&self) -> Vec<Query> {
        let typed = self.typed.iter().rev().map(|pattern| Query {
            pattern: pattern.clone(),
            ..self.session.query().clone()
        });
        let own = self.stale.then(|| self.session.query().clone());
        typed.chain(own).collect()
    }
}

impl Open {
    pub(crate) fn searcher_mut(&mut self) -> &mut Searcher {
        &mut self.searcher
    }

    /// Sets how the command that runs takes an answer that is not there;
    /// what it was.
    pub(crate) fn set_patience(&mut self, patience: Patience) -> Patience {
        std::mem::replace(&mut self.patience, patience)
    }

    /// How long the command that runs waits for an answer it needs.
    pub(super) fn need(&self) -> Wait {
        match self.patience {
            Patience::Command | Patience::Script => Wait::Answer,
            Patience::Key | Patience::Drawing => Wait::Turn,
        }
    }

    /// The answer to `question`, which the command that runs needs; `None`
    /// when it is to be put back. A key's is that of the moment it was
    /// pressed, also when the text has grown since.
    fn answer(&mut self, question: Question) -> Option<Answer> {
        match self.need() {
            Wait::Answer => self.searcher.ask_anew(question, Wait::Answer),
            Wait::Turn => self.searcher.ask(question, Wait::Turn),
        }
    }

    /// The question that settles the search in progress with `pattern`
    /// typed; `None` when it is settled, or its document closed.
    fn unsettled(&self, pattern: Option<&str>) -> Option<Question> {
        let live = self.search.as_ref()?;
        let mut queries = live.wanted();
        if let Some(pattern) = pattern {
            let query = live.session.query().clone();
            let pattern = pattern.to_owned();
            queries.insert(0, Query { pattern, ..query });
        }
        let document = self.get(&live.start.path)?;
        (!queries.is_empty()).then(|| Question {
            text: document.text.clone(),
            what: What::Newest {
                queries,
                origin: live.start.pos.offset,
                direction: live.session.direction(),
            },
        })
    }

    /// Has the search in progress go on until it is settled, or for `wait`;
    /// whether it was not and is now.
    fn go_on(&mut self, wait: Wait) -> bool {
        let Some(question) = self.unsettled(None) else {
            return false;
        };
        let Some(Answer::Newest(found)) = self.searcher.ask(question, wait) else {
            return false;
        };
        self.settle(found);
        true
    }

    /// The search in progress has what was wanted. A pattern typed moves
    /// the location, unless another command has since.
    pub(crate) fn settle(&mut self, found: Found) {
        let Some(live) = self.search.as_mut() else {
            return;
        };
        let mut wanted = live.wanted();
        let typed = !std::mem::take(&mut live.typed).is_empty();
        let stale = std::mem::take(&mut live.stale);
        let of = match found.valid {
            Some(index) => Some(wanted.swap_remove(index)),
            None => stale.then(|| live.session.query().clone()),
        };
        if let Some(query) = of {
            if query != *live.session.query() {
                self.trail.patterns += 1;
            }
            live.session = Session::new(query, live.session.direction(), found.current);
        }
        if !typed {
            return;
        }
        live.fault = found.fault;
        if live.typed_at != self.moved {
            return;
        }
        let location = live.location();
        self.follow_search(location);
    }

    /// What the searches have done.
    pub(crate) fn search_trail(&self) -> SearchTrail {
        let begun = self.trail.begun.filter(|_| self.search.is_some());
        SearchTrail {
            begun,
            ..self.trail
        }
    }

    /// `search`, which begins, is the one in progress.
    pub(crate) fn begin_search(&mut self, search: LiveSearch) {
        self.trail.begun = Some(self.trail.begun.unwrap_or(0) + 1);
        self.set_search(search);
    }

    /// A search has moved the location, last, to a match, which ends at the
    /// offset `end`.
    pub(crate) fn led_to_match(&mut self, end: usize) {
        self.trail.led = Some(self.moved);
        self.trail.led_to = self.location().map_or(0, |location| location.pos.offset);
        self.trail.led_end = end;
    }

    /// Moves the cursor to where the search in progress is, as if its pattern
    /// had been typed again; nothing when that is not known.
    pub(crate) fn show_search(&mut self) {
        if let Some(location) = self.search_location() {
            self.trail.patterns += 1;
            self.follow_search(location);
        }
    }

    /// A search was given up, and the location is where it began.
    pub(crate) fn gave_up_search(&mut self) {
        self.trail.aborts += 1;
    }

    /// `search.clear`.
    pub(crate) fn clear_search(&mut self) {
        self.trail.clears += 1;
        self.trail.led = None;
        self.highlight(false);
    }

    /// Moves the cursor to `location`, where the search in progress is, for
    /// the search itself: that is no move by another command, for a
    /// pattern typed before nor for a key's command that waits.
    pub(crate) fn follow_search(&mut self, location: Location) {
        let before = self.moved;
        self.move_to_search(location);
        let typed_at = self.search.as_mut().map(|live| &mut live.typed_at);
        for since in typed_at.into_iter().chain(&mut self.awaited) {
            if *since == before {
                *since = self.moved;
            }
        }
    }

    /// The answer to `question`, which settles a search that a command
    /// begins or changes.
    pub(crate) fn newest(&mut self, question: Question) -> Result<Found, Error> {
        match self.answer(question) {
            Some(Answer::Newest(found)) => Ok(found),
            _ => Err(put_back()),
        }
    }

    /// The answer to `question` about a step.
    pub(crate) fn step_to(
        &mut self,
        question: Question,
    ) -> Result<Result<Option<Reached>, PatternError>, Error> {
        match self.answer(question) {
            Some(Answer::Step(reached)) => Ok(reached),
            _ => Err(put_back()),
        }
    }

    /// The answer to `question` about the lines that match, in the text of a
    /// document that `is_open` or in one that was read for it. Only a key's
    /// command in an open one is put back: another text would be another one
    /// each time the command runs. Any other finds the lines on the spot, and
    /// what the search in progress looks for goes on.
    pub(crate) fn lines(
        &mut self,
        question: Question,
        is_open: bool,
    ) -> Result<Result<Vec<MatchedLine>, PatternError>, Error> {
        let answer = if is_open && self.need() == Wait::Turn {
            // Each would give up what the other looks for.
            self.settled()?;
            self.answer(question)
        } else {
            Some(question.answer_now())
        };
        match answer {
            Some(Answer::Lines(lines)) => Ok(lines),
            _ => Err(put_back()),
        }
    }

    /// The answer to `question` about the match the column cursor begins on.
    pub(super) fn starting(&mut self, question: Question) -> Result<Option<usize>, Error> {
        match self.answer(question) {
            Some(Answer::Starting(found)) => Ok(found),
            _ => Err(put_back()),
        }
    }

    /// The question of `search.update pattern=PATTERN`.
    pub(crate) fn update_question(&self, pattern: &str) -> Option<Question> {
        self.unsettled(Some(pattern))
    }

    /// `pattern` is typed: the search in progress is that of it, once it is
    /// settled.
    pub(crate) fn type_pattern(&mut self, pattern: &str) {
        let moved = self.moved;
        if let Some(live) = self.search.as_mut() {
            live.typed.push(pattern.to_owned());
            live.typed_at = moved;
            live.cleared = false;
        }
    }

    /// Starts to look for what the search in progress wants, and has it
    /// when it is there soon enough.
    pub(crate) fn search_on(&mut self) {
        let wait = match self.patience {
            Patience::Script => Wait::Answer,
            _ => Wait::Turn,
        };
        self.go_on(wait);
    }

    /// Has the search in progress settled for a command that needs its
    /// match. A key's command is put back also when the answer is there: the
    /// view follows the match before the command runs.
    pub(crate) fn settled(&mut self) -> Result<(), Error> {
        if self.unsettled(None).is_none() {
            return Ok(());
        }
        if self.need() == Wait::Turn {
            return Err(put_back());
        }
        self.go_on(Wait::Answer);
        Ok(())
    }

    /// Takes in what the search worker has found; whether that settled the
    /// search in progress.
    pub(crate) fn collect_search(&mut self) -> bool {
        self.searcher.collect();
        self.go_on(Wait::Turn)
    }

    /// The matches `question` asks for; the client may draw without them,
    /// and what else is looked for goes first then.
    pub(super) fn shown(&mut self, question: Question) -> Result<Vec<pathlamp_text::Range>, Error> {
        if self.patience == Patience::Drawing && self.searcher.has_more_urgent() {
            return Err(put_back());
        }
        match self.answer(question) {
            Some(Answer::Shown(matches)) => Ok(matches),
            _ => Err(put_back()),
        }
    }

    /// Whether an answer of the search worker is still to come, or a key's
    /// command waits for one.
    pub(crate) fn is_searching(&self) -> bool {
        self.searcher.is_busy() || self.awaited.is_some()
    }

    /// Whether the match of the search in progress is of a text its document
    /// no longer has, where the location is that search's.
    pub(crate) fn is_search_behind(&self) -> bool {
        self.live_here().is_some_and(|live| live.stale) && self.searched_at == self.moved
    }

    /// A key's command waits, or no longer does. `anew` says that one of the
    /// same key ran before it now: what that moved is the key's own.
    pub(crate) fn set_awaited(&mut self, waits: bool, anew: bool) {
        let since = self.awaited.filter(|_| !anew).unwrap_or(self.moved);
        self.awaited = waits.then_some(since);
    }

    /// Whether a key's command waits for the search worker.
    pub(crate) fn is_awaited(&self) -> bool {
        self.awaited.is_some()
    }

    /// Whether another command has moved the location since the key's
    /// command began to wait: closing a document that is current does too.
    pub(crate) fn is_overtaken(&self) -> bool {
        self.awaited.is_some_and(|at| at != self.moved)
    }

    /// What a key's command waited for is not wanted any more; the search
    /// in progress is.
    pub(crate) fn stop_awaiting(&mut self) {
        self.awaited = None;
        self.give_up_other_searches();
        self.go_on(Wait::Turn);
    }

    /// Gives up what is looked for, unless it is what the search in
    /// progress wants.
    pub(super) fn give_up_other_searches(&mut self) {
        let wanted = self.unsettled(None);
        if !self.searcher.looks_for(wanted.as_ref()) {
            self.searcher.give_up();
        }
    }

    /// Where the location is once the search in progress has ended as
    /// `search.abort` ends it.
    pub(crate) fn location_without_search(&self) -> Option<&Location> {
        self.live_here().map(|live| &live.start).or(self.location())
    }
}
