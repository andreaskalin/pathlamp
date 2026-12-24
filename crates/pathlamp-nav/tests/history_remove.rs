//! `HistoryStack::remove_path`: a closed document that cannot be opened
//! again leaves the history (P103, `docs/decisions.md`).

use pathlamp_model::{Location, View};
use pathlamp_nav::HistoryStack;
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

/// A stack of `places`, at `index`.
fn stack(places: &[Location], index: usize) -> HistoryStack {
    let mut history = HistoryStack::new();
    for place in places {
        history.push(None, place.clone());
    }
    assert_eq!(history.entries(), places);
    history.jump_to(None, index);
    history
}

#[test]
fn an_entry_that_is_not_removed_stays_the_current_one() {
    let places = [at("/a", 1), at("help", 2), at("/b", 3), at("help", 4)];
    for (index, wanted) in [(0, 0), (2, 1)] {
        let mut history = stack(&places, index);
        history.remove_path("help");
        assert_eq!(history.entries(), [at("/a", 1), at("/b", 3)]);
        assert_eq!(history.index(), Some(wanted), "from {index}");
    }
}

#[test]
fn a_current_entry_removed_gives_the_one_before_it() {
    let places = [at("/a", 1), at("help", 2), at("help", 4), at("/b", 3)];
    for index in [1, 2] {
        let mut history = stack(&places, index);
        history.remove_path("help");
        assert_eq!(history.current(), Some(&at("/a", 1)), "from {index}");
    }
}

#[test]
fn a_current_entry_removed_with_none_before_it_gives_the_first_left() {
    let mut history = stack(&[at("help", 2), at("/a", 1), at("/b", 3)], 0);
    history.remove_path("help");
    assert_eq!(history.entries(), [at("/a", 1), at("/b", 3)]);
    assert_eq!(history.index(), Some(0));
}

#[test]
fn neighbours_left_at_the_same_place_are_joined_and_the_newer_kept() {
    let mut newer = at("/b", 5);
    newer.view = Some(View {
        top_line: 4,
        hscroll: 0,
        ..View::default()
    });
    let places = [at("/a", 1), at("/b", 5), at("help", 1), newer.clone()];
    for (index, wanted) in [(0, 0), (1, 1), (2, 1), (3, 1)] {
        let mut history = stack(&places, index);
        history.remove_path("help");
        assert_eq!(history.entries(), [at("/a", 1), newer.clone()]);
        assert_eq!(history.index(), Some(wanted), "from {index}");
    }
}

#[test]
fn the_only_entry_removed_leaves_an_empty_stack_that_a_push_starts() {
    let mut history = stack(&[at("help", 1)], 0);
    history.remove_path("help");
    assert_eq!(history, HistoryStack::new());
    history.push(None, at("/a", 1));
    assert_eq!(history.index(), Some(0));
}

#[test]
fn a_path_with_no_entry_changes_nothing() {
    let mut history = stack(&[at("/a", 1), at("/b", 3)], 1);
    let before = history.clone();
    history.remove_path("help");
    assert_eq!(history, before);
}

proptest! {
    #[test]
    fn the_rest_stays_in_order_with_an_entry_current(
        places in prop::collection::vec((0..3usize, 1..4usize), 1..12),
        index in 0..12usize,
    ) {
        let mut history = HistoryStack::new();
        for (file, line) in places {
            history.push(None, at(&format!("/{file}"), line));
        }
        history.jump_to(None, index);
        let current = history.current().cloned();
        let mut wanted: Vec<Location> = history.entries().to_vec();
        wanted.retain(|e| e.path != "/0");
        wanted.dedup();

        history.remove_path("/0");

        prop_assert_eq!(history.entries(), wanted);
        prop_assert_eq!(history.current().is_none(), history.is_empty());
        if let Some(current) = current.filter(|c| c.path != "/0") {
            prop_assert_eq!(history.current(), Some(&current));
        }
    }
}
