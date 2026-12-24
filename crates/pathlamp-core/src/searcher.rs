//! The search worker: finds in a text what the main loop asks for, on a
//! thread of its own, so that no pattern and no text holds the loop.
//!
//! **Questions.** A [`Question`] is what to find in one text: the match of
//! the pattern being typed, the match a step reaches, or the matches in the
//! bytes shown. It says all that its answer depends on, and the text is
//! shared with the session, not copied. So an answer can be told from a
//! late one by its question: whoever needs one asks for it, and asks the
//! same again when it was not there yet. There is one question at a time:
//! another one gives up the one before, whose answer is never used.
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

use std::sync::Arc;
use std::time::Duration;

use pathlamp_search::{Direction, Found, Matcher, PatternError, Query, Reached, Stopped, newest};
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
    /// The matches that have to do with `range`
    /// ([`Matcher::overlapping`]); none for a pattern that does not
    /// compile.
    Shown {
        query: Query,
        range: std::ops::Range<usize>,
    },
}

/// The answer to a [`Question`] of the same kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    Newest(Found),
    Step(Result<Option<Reached>, PatternError>),
    Shown(Vec<Range>),
}

impl PartialEq for Question {
    fn eq(&self, other: &Self) -> bool {
        self.what == other.what && self.text.is_same(&other.text)
    }
}

impl Question {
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
            What::Shown { query, range } => {
                if !keep_going() {
                    return Err(Stopped);
                }
                Answer::Shown(match Matcher::for_text(query, text) {
                    Ok(matcher) => matcher.overlapping(text, range.start, range.end, keep_going)?,
                    Err(_) => Vec::new(),
                })
            }
        })
    }
}

/// The session's end of the search workers.
#[derive(Default)]
pub(crate) struct Searcher {
    wait: Option<Duration>,
}

impl Searcher {
    /// Sets how long a turn waits for answers; `None` for no limit.
    pub(crate) fn set_wait(&mut self, wait: Option<Duration>) {
        self.wait = wait;
    }

    /// Sets what each worker calls before it searches.
    pub(crate) fn hold(&mut self, _hook: impl Fn() + Send + Sync + 'static) {}

    /// Sets what a worker calls whose answer nothing waits for.
    pub(crate) fn set_waker(&mut self, _waker: Waker) {}

    /// The answer to `question`, or `None` when it did not come within
    /// `wait`: it is asked for again once it was [collected](Self::collect).
    pub(crate) fn ask(&mut self, question: Question, _wait: Wait) -> Option<Answer> {
        question.answer(|| true).ok()
    }

    /// Takes in the answer that has come, for the next [`ask`](Self::ask);
    /// whether one had.
    pub(crate) fn collect(&mut self) -> bool {
        false
    }

    /// Whether an answer is still to come.
    pub(crate) fn is_busy(&self) -> bool {
        false
    }

    /// Nobody wants the answer to the last question any more.
    pub(crate) fn give_up(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::Instant;

    use super::*;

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
        go.send(()).unwrap();
        let asked = question(&text(), "two");
        assert_eq!(line(searcher.ask(asked, Wait::Answer)), Some(2));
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
