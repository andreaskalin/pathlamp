//! The history stack: browser semantics over `Location`s, the current
//! entry included at `index`.

use pathlamp_model::{Location, View};
use pathlamp_nav::{CAPACITY, HistoryStack};
use pathlamp_text::Pos;
use proptest::prelude::*;

fn at(path: &str, line: usize) -> Location {
    Location::new(
        path,
        Pos {
            offset: line * 10,
            line,
            col: 1,
        },
    )
}

fn viewed(path: &str, line: usize, top_line: usize) -> Location {
    let mut location = at(path, line);
    location.view = Some(View {
        top_line,
        hscroll: 0,
        ..View::default()
    });
    location
}

fn places(history: &HistoryStack) -> Vec<(String, usize)> {
    history
        .entries()
        .iter()
        .map(|l| (l.path.clone(), l.pos.line))
        .collect()
}

#[test]
fn a_new_stack_is_empty() {
    let history = HistoryStack::new();
    assert!(history.is_empty());
    assert_eq!(history.index(), None);
    assert_eq!(history.current(), None);
    assert_eq!(history.peek(-1), None);
}

#[test]
fn seeding_an_empty_stack_makes_the_location_its_only_entry() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    assert_eq!(places(&history), [("/a".into(), 1)]);
    assert_eq!(history.index(), Some(0));
}

#[test]
fn seeding_a_stack_that_has_entries_does_nothing() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.seed(at("/b", 1));
    assert_eq!(places(&history), [("/a".into(), 1)]);
}

#[test]
fn push_rewrites_the_entry_left_and_appends_the_destination() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(Some(viewed("/a", 30, 25)), at("/b", 40));
    assert_eq!(history.entries(), [viewed("/a", 30, 25), at("/b", 40)]);
    assert_eq!(history.index(), Some(1));
    assert_eq!(history.current(), Some(&at("/b", 40)));
}

#[test]
fn push_on_an_empty_stack_keeps_both_the_location_left_and_the_destination() {
    let mut history = HistoryStack::new();
    history.push(Some(at("/a", 3)), at("/b", 1));
    assert_eq!(places(&history), [("/a".into(), 3), ("/b".into(), 1)]);
    history = HistoryStack::new();
    history.push(None, at("/b", 1));
    assert_eq!(places(&history), [("/b".into(), 1)]);
}

#[test]
fn back_then_forward_returns_to_the_destination() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(Some(viewed("/a", 30, 25)), at("/b", 40));
    assert_eq!(
        history.step(Some(at("/b", 41)), -1),
        Some(&viewed("/a", 30, 25))
    );
    assert_eq!(history.index(), Some(0));
    assert_eq!(
        history.step(Some(viewed("/a", 30, 25)), 1),
        Some(&at("/b", 41))
    );
    assert_eq!(history.index(), Some(1));
}

#[test]
fn a_step_past_either_end_moves_nothing_and_rewrites_nothing() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 2));
    let before = history.clone();
    assert_eq!(history.step(Some(at("/z", 9)), -2), None);
    assert_eq!(history.step(Some(at("/z", 9)), 1), None);
    assert_eq!(history, before);
}

#[test]
fn a_step_on_an_empty_stack_is_none() {
    let mut history = HistoryStack::new();
    assert_eq!(history.step(Some(at("/a", 1)), 0), None);
    assert_eq!(history.step(None, -1), None);
}

#[test]
fn step_moves_by_count_in_one_call() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 1));
    history.push(None, at("/c", 1));
    assert_eq!(history.peek(-2), Some(&at("/a", 1)));
    assert_eq!(history.step(None, -2), Some(&at("/a", 1)));
    assert_eq!(history.step(None, 2), Some(&at("/c", 1)));
}

#[test]
fn a_push_after_going_back_discards_the_entries_ahead() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 1));
    history.push(None, at("/c", 1));
    history.step(None, -2);
    history.push(None, at("/d", 1));
    assert_eq!(places(&history), [("/a".into(), 1), ("/d".into(), 1)]);
    assert_eq!(history.peek(1), None);
}

#[test]
fn pushing_the_same_place_twice_in_a_row_stores_it_once() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 7));
    let mut again = at("/b", 7);
    again.pos.col = 4;
    history.push(None, again.clone());
    assert_eq!(places(&history), [("/a".into(), 1), ("/b".into(), 7)]);
    assert_eq!(history.current(), Some(&again));
    assert_eq!(history.index(), Some(1));
}

#[test]
fn a_rewrite_onto_the_place_before_it_is_stored_once() {
    let mut history = HistoryStack::new();
    history.seed(at("/f", 1));
    history.push(None, at("/f", 7));
    // The reader went back to /f line 1 without a jump (a `nav.update`
    // and a move within the file), then jumped: the entry left now equals
    // the one before it.
    history.push(Some(viewed("/f", 1, 1)), at("/c", 1));
    assert_eq!(places(&history), [("/f".into(), 1), ("/c".into(), 1)]);
    assert_eq!(history.entries()[0], viewed("/f", 1, 1));
}

#[test]
fn a_location_in_another_file_than_the_current_entry_never_overwrites_it() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 7));
    let before = history.entries().to_vec();

    // The current entry is /b:7; the location left is in /a (the current
    // document was closed, and the session moved to another one).
    history.step(Some(viewed("/a", 3, 1)), -1);
    assert_eq!(history.entries(), before);
    history.jump_to(Some(viewed("/z", 5, 1)), 1);
    assert_eq!(history.entries(), before);
}

#[test]
fn the_stack_keeps_the_most_recent_entries_up_to_its_capacity() {
    let mut history = HistoryStack::new();
    history.seed(at("/f", 1));
    for line in 2..=CAPACITY + 5 {
        history.push(None, at("/f", line));
    }
    assert_eq!(history.entries().len(), CAPACITY);
    assert_eq!(history.index(), Some(CAPACITY - 1));
    assert_eq!(history.entries()[0].pos.line, 6);
    assert_eq!(history.current().unwrap().pos.line, CAPACITY + 5);
    assert_eq!(CAPACITY, 1000);
}

#[derive(Debug, Clone)]
enum Op {
    Goto(usize, usize),
    Back(usize),
    Forward(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..3usize, 1..6usize).prop_map(|(f, l)| Op::Goto(f, l)),
        (1..4usize).prop_map(Op::Back),
        (1..4usize).prop_map(Op::Forward),
    ]
}

/// Runs `ops` on a seeded stack, the way the session does: each op
/// leaves the location it is at. Steps out of bounds are skipped.
fn run(ops: &[Op]) -> (HistoryStack, Location) {
    let mut history = HistoryStack::new();
    let mut here = at("/0", 1);
    history.seed(here.clone());
    for op in ops {
        match *op {
            Op::Goto(file, line) => {
                let to = at(&format!("/{file}"), line);
                history.push(Some(here.clone()), to.clone());
                here = to;
            }
            Op::Back(n) | Op::Forward(n) => {
                let delta = if matches!(op, Op::Back(_)) {
                    -(n as i64)
                } else {
                    n as i64
                };
                if let Some(to) = history.step(Some(here.clone()), delta) {
                    here = to.clone();
                }
            }
        }
    }
    (history, here)
}

proptest! {
    #[test]
    fn back_then_as_many_forwards_returns_to_where_it_started(
        ops in prop::collection::vec(op(), 0..30),
        n in 1..5usize,
    ) {
        let (mut history, here) = run(&ops);
        let available = history.index().unwrap();
        let n = n.min(available);
        let mut at_now = here.clone();
        for _ in 0..n {
            at_now = history.step(Some(at_now), -1).unwrap().clone();
        }
        for _ in 0..n {
            at_now = history.step(Some(at_now), 1).unwrap().clone();
        }
        prop_assert_eq!(at_now, here);
    }

    #[test]
    fn a_push_after_going_back_leaves_nothing_ahead(
        ops in prop::collection::vec(op(), 0..30),
        back in 1..5usize,
        file in 0..3usize,
        line in 1..6usize,
    ) {
        let (mut history, here) = run(&ops);
        let back = back.min(history.index().unwrap());
        let left = if back == 0 {
            here
        } else {
            history.step(Some(here), -(back as i64)).unwrap().clone()
        };
        history.push(Some(left), at(&format!("/{file}"), line));
        prop_assert_eq!(history.index(), Some(history.entries().len() - 1));
        prop_assert_eq!(history.peek(1), None);
        prop_assert_eq!(history.current(), Some(&at(&format!("/{file}"), line)));
    }

    #[test]
    fn pushes_never_leave_two_consecutive_entries_at_the_same_place(
        gotos in prop::collection::vec((0..2usize, 1..3usize), 0..40),
    ) {
        let ops: Vec<Op> = gotos.into_iter().map(|(f, l)| Op::Goto(f, l)).collect();
        let (history, _) = run(&ops);
        for pair in history.entries().windows(2) {
            prop_assert!(!pair[0].same_place(&pair[1]));
        }
    }
}

#[test]
fn jump_to_moves_to_an_absolute_index_rewriting_the_entry_left() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 2));
    history.push(None, at("/c", 3));
    assert_eq!(history.jump_to(Some(at("/c", 9)), 0), Some(&at("/a", 1)));
    assert_eq!(history.index(), Some(0));
    assert_eq!(
        places(&history),
        [("/a".into(), 1), ("/b".into(), 2), ("/c".into(), 9)]
    );
}

#[test]
fn jump_to_an_index_out_of_range_changes_nothing() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 2));
    assert_eq!(history.jump_to(Some(at("/z", 9)), 2), None);
    assert_eq!(history.index(), Some(1));
    assert_eq!(places(&history), [("/a".into(), 1), ("/b".into(), 2)]);
    assert_eq!(HistoryStack::new().jump_to(None, 0), None);
}

#[test]
fn map_path_remaps_the_entries_of_that_document_and_keeps_the_index() {
    let mut history = HistoryStack::new();
    history.seed(at("/x", 1));
    history.push(Some(at("/x", 2)), at("/y", 3));
    history.push(Some(at("/y", 4)), at("/x", 5));
    let index = history.index();
    history.map_path("/x", |l| at(&l.path, l.pos.line + 100));
    assert_eq!(
        places(&history),
        [("/x".into(), 102), ("/y".into(), 4), ("/x".into(), 105)]
    );
    assert_eq!(history.index(), index);
}

#[test]
fn a_push_from_another_file_than_the_current_entry_records_the_place_left_as_an_entry() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 7));

    // The current entry is /b:7; the location left is in /z (the current
    // document was closed, and the session moved to another one).
    history.push(Some(viewed("/z", 3, 1)), at("/c", 2));

    assert_eq!(
        history.entries(),
        [at("/a", 1), at("/b", 7), viewed("/z", 3, 1), at("/c", 2)]
    );
    assert_eq!(history.index(), Some(3));
    assert_eq!(
        history.step(Some(at("/c", 2)), -1),
        Some(&viewed("/z", 3, 1))
    );
    assert_eq!(history.step(None, -1), Some(&at("/b", 7)));
}

#[test]
fn a_push_from_another_file_after_going_back_discards_only_the_entries_ahead() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 1));
    history.push(None, at("/c", 1));
    history.step(None, -1);

    history.push(Some(at("/z", 3)), at("/d", 1));

    assert_eq!(
        places(&history),
        [
            ("/a".into(), 1),
            ("/b".into(), 1),
            ("/z".into(), 3),
            ("/d".into(), 1)
        ]
    );
    assert_eq!(history.index(), Some(3));
}

#[test]
fn a_push_from_another_file_to_the_place_left_records_it_once() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 7));

    history.push(Some(at("/z", 3)), at("/z", 3));

    assert_eq!(
        places(&history),
        [("/a".into(), 1), ("/b".into(), 7), ("/z".into(), 3)]
    );
    assert_eq!(history.index(), Some(2));
}

#[test]
fn a_push_from_the_file_of_the_current_entry_still_rewrites_it() {
    let mut history = HistoryStack::new();
    history.seed(at("/a", 1));
    history.push(None, at("/b", 7));

    history.push(Some(viewed("/b", 9, 4)), at("/c", 2));

    assert_eq!(
        history.entries(),
        [at("/a", 1), viewed("/b", 9, 4), at("/c", 2)]
    );
}
