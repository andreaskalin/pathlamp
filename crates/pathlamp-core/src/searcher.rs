//! The search worker: finds in a text what the main loop asks for, on a
//! thread of its own, so that no pattern and no text holds the loop.
//!
//! **Questions.** A [`Question`] is what to find in one text: the match of
//! the pattern being typed, the match a step reaches, the match the
//! column cursor begins on, the matches in the bytes shown, or the lines that
//! match. It says all that its answer depends on, and the text is
//! shared with the session, not copied. So an answer can be told from a
//! late one by its question: whoever needs one asks for it, and asks the
//! same again when it was not there yet. There is one question at a time:
//! another one gives up the one before, whose answer is never used.
//!
//! **A text that grows.** When text is only added at the end of the one a
//! question is about, the search goes on in the text there was, and its
//! answer counts for the new one ([`Searcher::grow`]): it says what there was
//! when it was asked. A document that grows faster than it is searched would
//! else never have an answer. Who needs that of the new text asks again
//! ([`Searcher::ask_anew`]).
//!
//! **Waiting.** [`Searcher::ask`] waits for the answer: without a limit
//! ([`Wait::Answer`]), or for what is left of the wait of the turn
//! ([`Wait::Turn`]). An answer that comes later wakes the loop, which then
//! [collects](Searcher::collect) it. In a session without a limit, which
//! nothing waits beside, the answer is found on the spot, without a worker.
//!
//! **Workers.** A question given up is told to stop, but a worker inside
//! one long call of the engine cannot be stopped. The next question gets a
//! worker of its own, until [`MAX_WORKERS`] run: then the newest waits for
//! the first of them to end, and those before it are never looked at. No
//! one waits for a worker given up, at the end of the session either.
//!
//! When the system has no thread to give, the question waits for a worker
//! that runs; without one the answer is that the search failed. It is not
//! looked for on the main loop: that would hold the keys for as long as the
//! search takes, and the key can be pressed again.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_search::{
    Direction, Found, MatchedLine, Matcher, PatternError, Query, Reached, Stopped, newest,
};
use pathlamp_text::{Range, TextStore};

/// The most search workers at one time.
const MAX_WORKERS: usize = 4;

/// What a worker calls before it searches; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// What a worker calls when the loop does not wait for its answer.
pub(crate) type Waker = Arc<dyn Fn() + Send + Sync>;

/// How long an answer is waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// Until it is there.
    Answer,
    /// For what is left of the wait of the turn.
    Turn,
}

/// What to find in a text.
#[derive(Debug, Clone)]
pub(crate) struct Question {
    pub(crate) text: TextStore,
    pub(crate) what: What,
}

/// The kinds of [`Question`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum What {
    /// The match of a pattern being typed ([`newest`]).
    Newest {
        queries: Vec<Query>,
        origin: usize,
        direction: Direction,
    },
    /// The match `count` steps on ([`Matcher::step`]).
    Step {
        query: Query,
        origin: usize,
        direction: Direction,
        count: usize,
    },
    /// Where the match starts that is at `at`, when that is in one of `ranges`,
    /// else the first that starts in the first of them that has one
    /// ([`Matcher::first_starting_in`]).
    Starting {
        query: Query,
        ranges: Vec<std::ops::Range<usize>>,
        at: Option<usize>,
    },
    /// The matches that have to do with one of `ranges`
    /// ([`Matcher::overlapping_any`]); none for a pattern that does not
    /// compile.
    Shown {
        query: Query,
        ranges: Vec<std::ops::Range<usize>>,
    },
    /// The lines that match ([`Matcher::lines`]).
    Lines(Query),
}

/// The answer to a [`Question`] of the same kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    Newest(Found),
    Step(Result<Option<Reached>, PatternError>),
    Starting(Option<usize>),
    Shown(Vec<Range>),
    Lines(Result<Vec<MatchedLine>, PatternError>),
}

impl PartialEq for Question {
    fn eq(&self, other: &Self) -> bool {
        self.what == other.what && self.text.is_same(&other.text)
    }
}

impl Question {
    /// The answer when looking for it panicked, or no worker could.
    fn failed(&self) -> Answer {
        let fault = PatternError {
            offset: 0,
            message: "the search failed".to_owned(),
        };
        match self.what {
            What::Newest { .. } => Answer::Newest(Found {
                valid: None,
                current: None,
                fault: Some(fault),
            }),
            What::Step { .. } => Answer::Step(Err(fault)),
            What::Starting { .. } => Answer::Starting(None),
            What::Shown { .. } => Answer::Shown(Vec::new()),
            What::Lines(_) => Answer::Lines(Err(fault)),
        }
    }

    /// Whether answering costs nothing: an empty pattern matches nowhere.
    fn is_answered_at_once(&self) -> bool {
        match &self.what {
            What::Newest { queries, .. } => queries.first(),
            What::Step { query, .. }
            | What::Starting { query, .. }
            | What::Shown { query, .. }
            | What::Lines(query) => Some(query),
        }
        .is_none_or(|query| query.pattern.is_empty())
    }

    /// The answer, found on the spot however long it takes.
    pub(crate) fn answer_now(&self) -> Answer {
        self.answer(|| true).expect("it is never told to stop")
    }

    fn answer(&self, mut keep_going: impl FnMut() -> bool) -> Result<Answer, Stopped> {
        let text = &self.text;
        Ok(match &self.what {
            What::Newest {
                queries,
                origin,
                direction,
            } => Answer::Newest(newest(text, queries, *origin, *direction, keep_going)?),
            What::Step {
                query,
                origin,
                direction,
                count,
            } => Answer::Step(match Matcher::for_text(query, text) {
                Ok(matcher) => Ok(matcher.step(text, *origin, *direction, *count, keep_going)?),
                Err(error) => Err(error),
            }),
            What::Starting { query, ranges, at } => {
                if !keep_going() {
                    return Err(Stopped);
                }
                let Ok(matcher) = Matcher::for_text(query, text) else {
                    return Ok(Answer::Starting(None));
                };
                let at = at.filter(|at| ranges.iter().any(|range| range.contains(at)));
                let mut found = None;
                let at = at.map(|at| at..at + 1);
                for range in at.into_iter().chain(ranges.iter().cloned()) {
                    if found.is_none() {
                        found = matcher.first_starting_in(text, range, &mut keep_going)?;
                    }
                }
                Answer::Starting(found.map(|found| found.start.offset))
            }
            What::Shown { query, ranges } => {
                if !keep_going() {
                    return Err(Stopped);
                }
                Answer::Shown(match Matcher::for_text(query, text) {
                    Ok(matcher) => matcher.overlapping_any(text, ranges, keep_going)?,
                    Err(_) => Vec::new(),
                })
            }
            What::Lines(query) => {
                if !keep_going() {
                    return Err(Stopped);
                }
                Answer::Lines(match Matcher::for_text(query, text) {
                    Ok(matcher) => Ok(matcher.lines(text, keep_going)?),
                    Err(error) => Err(error),
                })
            }
        })
    }
}

/// The last question asked of a worker, while its answer is to come.
struct Asked {
    question: Question,
    /// Whether the worker looks in an earlier text, which has grown since.
    grown: bool,
    /// Tells the worker to stop.
    stop: Arc<AtomicBool>,
}

/// Starts a worker thread; a test has it fail.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<()>;

fn spawn(work: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    thread::Builder::new().spawn(work).map(drop)
}

/// The session's end of the search workers.
pub(crate) struct Searcher {
    /// How long a turn waits for answers; `None` for no limit.
    wait: Option<Duration>,
    /// How much of that this turn has waited.
    waited: Duration,
    hold: Option<Hold>,
    waker: Option<Waker>,
    asked: Option<Asked>,
    /// The answer that came and was not asked for again yet.
    known: Option<(Asked, Answer)>,
    /// How many questions have been asked of a worker.
    numbered: u64,
    spawn: Spawn,
    shared: Arc<Shared>,
}

impl Default for Searcher {
    fn default() -> Self {
        Searcher {
            wait: None,
            waited: Duration::ZERO,
            hold: None,
            waker: None,
            asked: None,
            known: None,
            numbered: 0,
            spawn,
            shared: Arc::default(),
        }
    }
}

impl Searcher {
    /// Sets how long a turn waits for answers; `None` for no limit.
    pub(crate) fn set_wait(&mut self, wait: Option<Duration>) {
        self.wait = wait;
    }

    /// A turn of the loop begins.
    pub(crate) fn new_turn(&mut self) {
        self.waited = Duration::ZERO;
    }

    /// Sets what each worker calls before it searches.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }

    /// Sets what a worker calls whose answer nothing waits for.
    pub(crate) fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// The answer to `question`, or `None` when it did not come within
    /// `wait`: it is asked for again once it was [collected](Self::collect).
    pub(crate) fn ask(&mut self, question: Question, wait: Wait) -> Option<Answer> {
        let Some(limit) = self.wait.filter(|_| !question.is_answered_at_once()) else {
            self.give_up();
            return Some(question.answer_now());
        };
        let known = &mut self.known;
        if let Some((_, answer)) = known.take_if(|(known, _)| known.question == question) {
            return Some(answer);
        }
        let asked = self.asked.as_ref();
        if asked.is_none_or(|asked| asked.question != question) {
            self.start(question);
        }
        let answer = match wait {
            Wait::Answer => self.shared.wait(None),
            Wait::Turn => {
                let started = Instant::now();
                let left = limit.saturating_sub(self.waited);
                let answer = self.shared.wait(Some(left));
                self.waited += started.elapsed();
                answer
            }
        }?;
        self.asked = None;
        Some(answer)
    }

    /// [`ask`](Self::ask) for the answer in the very text of `question`, not
    /// in one that has grown to it.
    pub(crate) fn ask_anew(&mut self, question: Question, wait: Wait) -> Option<Answer> {
        if self.last().is_some_and(|last| last.grown) {
            self.give_up();
        }
        self.ask(question, wait)
    }

    /// The last question asked, until its answer is given.
    fn last(&self) -> Option<&Asked> {
        self.asked
            .as_ref()
            .or(self.known.as_ref().map(|(known, _)| known))
    }

    /// The text `old` has grown to `new` ([`TextStore::extends`]): a question
    /// about it is one about `new` from now on.
    pub(crate) fn grow(&mut self, old: &TextStore, new: &TextStore) {
        let known = self.known.as_mut().map(|(known, _)| known);
        for asked in self.asked.as_mut().into_iter().chain(known) {
            if asked.question.text.is_same(old) {
                asked.question.text = new.clone();
                asked.grown = true;
            }
        }
    }

    /// The last question, when it is where the column cursor begins and was
    /// asked before its text grew to `text`.
    pub(crate) fn begins_in(&self, text: &TextStore) -> Option<&Question> {
        let question = &self.last().filter(|last| last.grown)?.question;
        let begins = matches!(question.what, What::Starting { .. });
        (begins && question.text.is_same(text)).then_some(question)
    }

    /// Gives `question` to a worker, in the place of the last one.
    fn start(&mut self, question: Question) {
        self.give_up();
        self.numbered += 1;
        let stop = Arc::default();
        let task = Task {
            question: question.clone(),
            number: self.numbered,
            stop: Arc::clone(&stop),
            hold: self.hold.clone(),
            waker: self.waker.clone(),
        };
        self.asked = Some(Asked {
            question,
            grown: false,
            stop,
        });
        let mut state = self.shared.state();
        state.newest = Some(self.numbered);
        if state.workers < MAX_WORKERS {
            let (shared, work) = (Arc::clone(&self.shared), task.clone());
            if (self.spawn)(Box::new(move || shared.work(work))).is_ok() {
                state.workers += 1;
                return;
            }
        }
        if state.workers > 0 {
            state.next = Some(task);
        } else {
            state.answer = Some(task.question.failed());
        }
    }

    /// Takes in the answer that has come, for the next [`ask`](Self::ask);
    /// whether one had.
    pub(crate) fn collect(&mut self) -> bool {
        let Some(answer) = self.shared.state().answer.take() else {
            return false;
        };
        let asked = self.asked.take();
        self.known = asked.map(|asked| (asked, answer));
        true
    }

    /// Whether more than matches to show is looked for.
    pub(crate) fn has_more_urgent(&self) -> bool {
        self.last()
            .is_some_and(|last| !matches!(last.question.what, What::Shown { .. }))
    }

    /// Whether `question` is the last one asked.
    pub(crate) fn looks_for(&self, question: Option<&Question>) -> bool {
        let asked = self.asked.as_ref();
        question.is_some_and(|question| asked.is_some_and(|asked| asked.question == *question))
    }

    /// Whether an answer is still to come.
    pub(crate) fn is_busy(&self) -> bool {
        self.asked.is_some()
    }

    /// Nobody wants the answer to the last question any more.
    pub(crate) fn give_up(&mut self) {
        self.known = None;
        let Some(asked) = self.asked.take() else {
            return;
        };
        asked.stop.store(true, Ordering::Relaxed);
        let mut state = self.shared.state();
        state.newest = None;
        state.answer = None;
        state.next = None;
    }
}

/// A question for a worker, with what it needs to answer it.
#[derive(Clone)]
struct Task {
    question: Question,
    number: u64,
    stop: Arc<AtomicBool>,
    hold: Option<Hold>,
    waker: Option<Waker>,
}

impl Task {
    /// The answer; `None` when it was given up.
    fn run(&self) -> Option<Answer> {
        if let Some(hold) = &self.hold {
            hold();
        }
        let wanted = || !self.stop.load(Ordering::Relaxed);
        self.question.answer(wanted).ok()
    }

    /// [`run`](Self::run), or that the search failed when it panics: the
    /// loop may wait for the answer.
    fn run_caught(&self) -> Option<Answer> {
        let answer = catch_unwind(AssertUnwindSafe(|| self.run()));
        answer.unwrap_or_else(|_| Some(self.question.failed()))
    }
}

/// What the loop and the workers have between them.
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    answered: Condvar,
}

#[derive(Default)]
struct State {
    /// The workers that run, those given up too.
    workers: usize,
    /// The question that waits for one of them to end.
    next: Option<Task>,
    /// The number of the question whose answer is wanted.
    newest: Option<u64>,
    /// Its answer, until the loop takes it.
    answer: Option<Answer>,
    /// Whether the loop waits for it now, and need not be woken.
    awaited: bool,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A worker: answers `task`, and then the question that waits, if any.
    fn work(&self, mut task: Task) {
        loop {
            let answer = task.run_caught();
            let mut state = self.state();
            let wanted = answer.filter(|_| state.newest == Some(task.number));
            let wakes = wanted.is_some() && !state.awaited;
            if wanted.is_some() {
                state.answer = wanted;
                self.answered.notify_all();
            }
            let next = state.next.take();
            if next.is_none() {
                state.workers -= 1;
            }
            drop(state);
            if let Some(wake) = task.waker.as_ref().filter(|_| wakes) {
                wake();
            }
            match next {
                Some(next) => task = next,
                None => return,
            }
        }
    }

    /// The answer to the newest question, when it comes within `limit`.
    fn wait(&self, limit: Option<Duration>) -> Option<Answer> {
        let mut state = self.state();
        state.awaited = true;
        let missing = |state: &mut State| state.answer.is_none();
        let mut state = match limit {
            None => self.answered.wait_while(state, missing),
            Some(limit) => self
                .answered
                .wait_timeout_while(state, limit, missing)
                .map(|(state, _)| state)
                .map_err(|e| std::sync::PoisonError::new(e.into_inner().0)),
        }
        .unwrap_or_else(|e| e.into_inner());
        state.awaited = false;
        state.answer.take()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver, Sender};

    use super::*;
    use crate::in_turns::in_turns;

    const WAIT: Duration = Duration::from_millis(8);
    /// How long anything may take that only a fault delays.
    const DEADLINE: Duration = Duration::from_secs(10);

    fn question(text: &TextStore, pattern: &str) -> Question {
        Question {
            text: text.clone(),
            what: What::Newest {
                queries: vec![Query {
                    pattern: pattern.into(),
                    ..Query::default()
                }],
                origin: 0,
                direction: Direction::Forward,
            },
        }
    }

    fn text() -> TextStore {
        TextStore::from_bytes(b"one\ntwo\nthree\n")
    }

    fn line(answer: Option<Answer>) -> Option<usize> {
        match answer? {
            Answer::Newest(found) => Some(found.current?.range.start.line),
            other => panic!("{other:?}"),
        }
    }

    /// A searcher whose workers each wait for a message, and what hears
    /// that the loop is woken.
    fn held() -> (Searcher, Sender<()>, Receiver<()>) {
        let (go, gate) = mpsc::channel();
        let gate = std::sync::Mutex::new(gate);
        let mut searcher = Searcher::default();
        searcher.set_wait(Some(WAIT));
        searcher.hold(move || {
            let _dropped = gate.lock().unwrap_or_else(|e| e.into_inner()).recv();
        });
        let (woken, wakes) = mpsc::channel();
        searcher.set_waker(Arc::new(move || {
            let _ = woken.send(());
        }));
        (searcher, go, wakes)
    }

    /// Lets one worker of `searcher` go on once the asker waits for it,
    /// so that the answer cannot come before: it would wake the loop.
    fn go_once_awaited(searcher: &Searcher, go: &Sender<()>) -> thread::JoinHandle<()> {
        let (shared, go) = (Arc::clone(&searcher.shared), go.clone());
        thread::spawn(move || {
            let started = Instant::now();
            while !shared.state().awaited && started.elapsed() < DEADLINE {
                thread::yield_now();
            }
            go.send(()).unwrap();
        })
    }

    #[test]
    fn an_answer_not_there_within_the_wait_wakes_the_loop_and_is_there_when_asked_again() {
        let (mut searcher, go, wakes) = held();
        let text = text();
        let asked = question(&text, "two");
        assert_eq!(searcher.ask(asked.clone(), Wait::Turn), None);
        assert!(searcher.is_busy() && !searcher.collect());
        go.send(()).unwrap();
        wakes.recv_timeout(DEADLINE).unwrap();
        assert!(searcher.collect() && !searcher.is_busy());
        assert_eq!(line(searcher.ask(asked, Wait::Turn)), Some(2));
    }

    #[test]
    fn a_late_answer_is_not_given_for_another_question() {
        let (mut searcher, go, wakes) = held();
        let text = text();
        assert_eq!(searcher.ask(question(&text, "two"), Wait::Turn), None);
        assert_eq!(searcher.ask(question(&text, "three"), Wait::Turn), None);
        go.send(()).unwrap();
        go.send(()).unwrap();
        wakes.recv_timeout(DEADLINE).unwrap();
        assert!(searcher.collect());
        let again = question(&text, "three");
        assert_eq!(line(searcher.ask(again, Wait::Turn)), Some(3));
        // Nor for the same text read again.
        assert_eq!(searcher.ask(question(&text, "two"), Wait::Turn), None);
        go.send(()).unwrap();
        wakes.recv_timeout(DEADLINE).unwrap();
        assert!(searcher.collect());
        let read_again = question(&self::text(), "two");
        assert_eq!(searcher.ask(read_again, Wait::Turn), None);
    }

    #[test]
    fn an_answer_waited_for_without_a_limit_does_not_wake_the_loop() {
        let (mut searcher, go, wakes) = held();
        let released = go_once_awaited(&searcher, &go);
        let asked = question(&text(), "two");
        assert_eq!(line(searcher.ask(asked, Wait::Answer)), Some(2));
        released.join().unwrap();
        assert!(!searcher.is_busy());
        assert!(wakes.recv_timeout(Duration::from_millis(50)).is_err());
    }

    #[test]
    fn an_empty_pattern_needs_no_worker() {
        let (mut searcher, _go, _wakes) = held();
        let answer = searcher.ask(question(&text(), ""), Wait::Turn);
        assert_eq!(line(answer.clone()), None);
        assert!(answer.is_some());
    }

    #[test]
    fn a_worker_that_panics_answers_that_the_search_failed() {
        let mut searcher = Searcher::default();
        // Longer than the test waits: without an answer it is `None`.
        searcher.set_wait(Some(Duration::from_secs(2)));
        searcher.hold(|| panic!("a fault in the engine"));
        let text = text();
        let Some(Answer::Newest(found)) = searcher.ask(question(&text, "two"), Wait::Turn) else {
            panic!("no answer");
        };
        assert_eq!((found.valid, found.current), (None, None));
        assert_eq!(found.fault.unwrap().message, "the search failed");
        // And its place is free for others.
        for _ in 0..=MAX_WORKERS {
            assert!(searcher.ask(question(&text, "two"), Wait::Turn).is_some());
        }
    }

    #[test]
    fn without_a_thread_a_question_is_answered_as_failed() {
        let (mut searcher, go, wakes) = held();
        searcher.set_wait(Some(Duration::from_secs(2)));
        let starts = searcher.spawn;
        searcher.spawn = |_| Err(io::Error::other("no thread to give"));
        let text = text();
        let Some(Answer::Newest(found)) = searcher.ask(question(&text, "two"), Wait::Turn) else {
            panic!("no answer");
        };
        assert_eq!(found.fault.unwrap().message, "the search failed");
        // Later there is one again.
        searcher.spawn = starts;
        let released = go_once_awaited(&searcher, &go);
        let again = searcher.ask(question(&text, "two"), Wait::Turn);
        assert_eq!(line(again), Some(2));
        released.join().unwrap();

        // While a worker runs, the question waits for that one to end.
        searcher.set_wait(Some(WAIT));
        searcher.new_turn();
        assert_eq!(searcher.ask(question(&text, "three"), Wait::Turn), None);
        searcher.spawn = |_| Err(io::Error::other("no thread to give"));
        assert_eq!(searcher.ask(question(&text, "one"), Wait::Turn), None);
        go.send(()).unwrap();
        go.send(()).unwrap();
        wakes.recv_timeout(DEADLINE).unwrap();
        assert!(searcher.collect());
        assert_eq!(
            line(searcher.ask(question(&text, "one"), Wait::Turn)),
            Some(1)
        );
    }

    #[test]
    fn a_turn_waits_once_however_much_it_asks() {
        let wait = Duration::from_millis(200);
        // A busy machine can make the one wait longer: the fastest turn of
        // some counts.
        let turns = || {
            let (mut searcher, _go, _wakes) = held();
            searcher.set_wait(Some(wait));
            let text = text();
            let started = Instant::now();
            for pattern in ["t", "tw", "two", "two"] {
                assert_eq!(searcher.ask(question(&text, pattern), Wait::Turn), None);
            }
            let turn = started.elapsed();
            assert!(turn >= wait, "{turn:?}");
            searcher.new_turn();
            assert_eq!(searcher.ask(question(&text, "two"), Wait::Turn), None);
            assert!(started.elapsed() >= 2 * wait, "the next one waits again");
            [turn]
        };
        in_turns(1, turns, |&[turn]| turn < 2 * wait)
            .unwrap_or_else(|[turn]| panic!("{turn:?} for one wait of {wait:?}"));
    }

    #[test]
    fn a_search_given_up_is_not_waited_for_at_the_end_either() {
        let (mut searcher, _go, _wakes) = held();
        let started = Instant::now();
        assert_eq!(searcher.ask(question(&text(), "two"), Wait::Turn), None);
        searcher.give_up();
        assert!(!searcher.is_busy());
        drop(searcher);
        assert!(started.elapsed() < DEADLINE);
    }
}
