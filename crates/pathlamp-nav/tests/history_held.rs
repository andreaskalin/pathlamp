//! The entry a client holds on to (`HistoryStack::hold`), to come back
//! to it: the stack keeps its number right whatever is added, joined,
//! evicted or removed, also when other entries look the same.

use pathlamp_model::Location;
use pathlamp_nav::{CAPACITY, HistoryStack};
use pathlamp_text::Pos;

fn at(path: &str, line: usize) -> Location {
    Location::new(
        path,
        Pos {
            offset: line,
            line,
            col: 1,
        },
    )
}

/// A stack of `places`, held at its last entry.
fn held(places: &[(&str, usize)]) -> HistoryStack {
    let mut stack = HistoryStack::new();
    for (path, line) in places {
        stack.push(None, at(path, *line));
    }
    stack.hold();
    stack
}

#[test]
fn nothing_is_held_at_first() {
    assert_eq!(HistoryStack::new().held(), None);
}

#[test]
fn held_in_an_empty_stack_it_is_the_entry_the_stack_gets_first() {
    let mut stack = HistoryStack::new();
    stack.hold();
    // Closing a document that has no entry changes nothing.
    stack.remove_path("help");
    assert_eq!(stack.held(), Some(0));
    stack.push(Some(at("/a", 1)), at("/b", 5));
    assert_eq!(stack.held(), Some(0));
    assert_eq!(stack.entries()[0], at("/a", 1));
}

#[test]
fn removed_as_the_last_entry_it_stays_gone_when_another_is_added() {
    let mut stack = held(&[("help", 1)]);
    stack.remove_path("help");
    assert!(stack.is_empty());
    assert_eq!(stack.held(), None);
    stack.remove_path("help");
    stack.push(Some(at("/a", 1)), at("/b", 5));
    assert_eq!(stack.held(), None);
}

#[test]
fn the_entry_held_stays_held_when_the_stack_moves_or_a_jump_rewrites_it() {
    let mut stack = held(&[("/a", 1), ("/b", 2)]);
    stack.step(None, -1);
    assert_eq!(stack.held(), Some(1));
    stack.step(None, 1);
    stack.push(Some(at("/b", 40)), at("/c", 5));
    assert_eq!(stack.held(), Some(1));
    assert_eq!(stack.entries()[1], at("/b", 40));
}

#[test]
fn removing_entries_before_it_moves_it_by_as_many_also_past_one_that_is_alike() {
    let mut stack = held(&[("/a", 1), ("help", 1), ("/a", 1)]);
    stack.push(Some(at("/a", 40)), at("/b", 5));
    stack.remove_path("help");
    assert_eq!(stack.held(), Some(1));
    assert_eq!(stack.entries()[1], at("/a", 40));
}

#[test]
fn joined_with_a_neighbour_it_is_the_entry_that_is_left() {
    for held_at in [0, 2] {
        let mut stack = held(&[("/a", 1), ("help", 1), ("/a", 1)]);
        stack.jump_to(None, held_at);
        stack.hold();
        stack.remove_path("help");
        assert_eq!(stack.held(), Some(0), "held at {held_at}");
    }
    let mut stack = held(&[("/a", 1), ("/a", 2)]);
    stack.push(Some(at("/a", 1)), at("/b", 1));
    assert_eq!(stack.entries().len(), 2);
    assert_eq!(stack.held(), Some(0));
}

#[test]
fn removed_or_discarded_by_a_jump_from_before_it_nothing_is_held() {
    let mut stack = held(&[("/a", 1), ("help", 1)]);
    stack.remove_path("help");
    assert_eq!(stack.held(), None);
    let mut stack = held(&[("/a", 1), ("/b", 1)]);
    stack.step(None, -1);
    stack.push(None, at("/c", 1));
    assert_eq!(stack.held(), None);
}

#[test]
fn evicting_the_oldest_moves_it_until_it_is_evicted_itself() {
    let places: Vec<(&str, usize)> = (1..=CAPACITY).map(|line| ("/a", line)).collect();
    let mut stack = held(&places);
    stack.push(None, at("/b", 1));
    assert_eq!(stack.held(), Some(CAPACITY - 2));
    assert_eq!(stack.entries()[CAPACITY - 2], at("/a", CAPACITY));
    stack.jump_to(None, 0);
    stack.hold();
    stack.jump_to(None, CAPACITY - 1);
    stack.push(None, at("/c", 1));
    assert_eq!(stack.held(), None);
}
