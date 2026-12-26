//! An answer that never comes, as one that came to the shell after
//! Ctrl-Z, says nothing about the questions after it.

use std::time::{Duration, Instant};

use pathlamp_term::query::{Engine, Query, Reply};
use pathlamp_term::{CellSize, Overrides, detect};

const TIMEOUT: Duration = Duration::from_millis(1000);

fn cells(width: u16) -> Reply {
    Reply::CellSize(Some(CellSize { width, height: 20 }))
}

/// An engine whose batch is answered, and whose first question after a
/// resize, asked at `start`, never is.
fn one_answer_lost(start: Instant) -> Engine {
    let report = detect(
        &|name| (name == "TERM").then(|| "xterm-kitty".into()),
        &Overrides::default(),
    );
    let mut engine = Engine::new(report, vec![Query::Graphics, Query::CellSize], TIMEOUT);
    engine.send(start);
    engine.answer(Reply::Graphics { id: 31, ok: true }, start);
    engine.answer(cells(9), start);
    engine.answer(Reply::PrimaryAttributes(vec![62]), start);
    assert_eq!(engine.deadline(start), None);
    engine.resized();
    assert!(engine.send(start).is_some(), "not asked");
    engine
}

fn width(engine: &Engine, now: Instant) -> u16 {
    engine.report(now).caps.cell_size.unwrap().width
}

#[test]
fn an_answer_that_was_lost_once_does_not_keep_later_questions_open() {
    let start = Instant::now();
    let mut engine = one_answer_lost(start);
    let mut open = Vec::new();
    for n in 1..=5 {
        let now = start + TIMEOUT * 10 * n;
        assert_eq!(engine.deadline(now), None);
        engine.resized();
        assert!(engine.send(now).is_some());
        assert!(engine.deadline(now).is_some());
        engine.answer(cells(10), now);
        open.push(engine.deadline(now).is_some());
    }
    assert_eq!(open, [false; 5], "open although it was answered");
}

/// The first answer after the question may be to the one before: the
/// waiting is over, but the answer to the last one still counts.
#[test]
fn an_answer_still_owed_counts_within_the_time_of_the_last_question() {
    let start = Instant::now();
    let mut engine = one_answer_lost(start);
    let now = start + TIMEOUT * 10;
    engine.resized();
    assert!(engine.send(now).is_some());
    assert!(engine.answer(cells(10), now));
    assert_eq!(engine.deadline(now), None);
    let last = now + TIMEOUT - Duration::from_millis(1);
    assert!(engine.answer(cells(11), last));
    assert_eq!(width(&engine, last), 11);
    // Two were asked: a third was asked for by nobody.
    assert!(!engine.answer(cells(12), last));
    assert_eq!(width(&engine, last), 11);
}

#[test]
fn an_answer_still_owed_after_the_time_of_the_last_question_counts_for_nothing() {
    let start = Instant::now();
    let mut engine = one_answer_lost(start);
    let now = start + TIMEOUT * 10;
    engine.resized();
    assert!(engine.send(now).is_some());
    assert!(engine.answer(cells(10), now));
    assert!(!engine.answer(cells(11), now + TIMEOUT));
    assert_eq!(width(&engine, now + TIMEOUT), 10);
}

/// Suspending waits for quiet only if one may still be on its way.
#[test]
fn an_answer_is_owed_until_as_many_have_come_as_were_asked_for() {
    let start = Instant::now();
    let mut engine = one_answer_lost(start);
    assert!(engine.is_owed_an_answer());
    let later = start + TIMEOUT * 10;
    engine.resized();
    assert!(engine.send(later).is_some());
    engine.answer(cells(10), later);
    assert!(engine.is_owed_an_answer(), "one of two");
    engine.answer(cells(11), later);
    assert!(!engine.is_owed_an_answer());
}

#[test]
fn an_answer_is_owed_while_the_batch_is_not_answered() {
    let now = Instant::now();
    let report = detect(&|_| None, &Overrides::default());
    let mut engine = Engine::new(report, vec![], TIMEOUT);
    assert!(!engine.is_owed_an_answer(), "not asked yet");
    engine.send(now);
    assert!(engine.is_owed_an_answer());
    engine.answer(Reply::PrimaryAttributes(vec![62]), now);
    assert!(!engine.is_owed_an_answer());
}
