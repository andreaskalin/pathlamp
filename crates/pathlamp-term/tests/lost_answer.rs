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

/// What a suspend waits for: each answer of the last second, though the
/// first of them has closed the question.
#[test]
fn an_answer_is_owed_to_each_question_of_the_last_timeout() {
    let start = Instant::now();
    let mut engine = one_answer_lost(start);
    assert_eq!(engine.owed_until(start), Some(start + TIMEOUT));
    let now = start + TIMEOUT * 10;
    assert_eq!(engine.owed_until(now), None, "lost long ago");
    let second = now + TIMEOUT / 2;
    for sent in [now, second] {
        engine.resized();
        assert!(engine.send(sent).is_some());
    }
    engine.answer(cells(10), second);
    assert_eq!(engine.deadline(second), None);
    assert_eq!(engine.owed_until(second), Some(second + TIMEOUT));
    assert_eq!(engine.owed_until(second + TIMEOUT), None);
    // Both have come: the one that was lost is not waited for.
    engine.answer(cells(11), second);
    assert_eq!(engine.owed_until(second), None);
}

#[test]
fn an_answer_is_owed_while_the_batch_is_not_over() {
    let now = Instant::now();
    let report = detect(&|_| None, &Overrides::default());
    let mut engine = Engine::new(report, vec![], TIMEOUT);
    assert_eq!(engine.owed_until(now), None, "not asked yet");
    engine.send(now);
    assert_eq!(engine.owed_until(now), Some(now + TIMEOUT));
    assert_eq!(engine.owed_until(now + TIMEOUT), None);
    engine.answer(Reply::PrimaryAttributes(vec![62]), now);
    assert_eq!(engine.owed_until(now), None);
}
