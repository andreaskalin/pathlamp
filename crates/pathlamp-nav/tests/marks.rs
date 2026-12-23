//! Marks: named locations, vi-style scoping.

use pathlamp_model::Location;
use pathlamp_nav::{InvalidName, Marks};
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

#[test]
fn a_lower_case_mark_is_local_to_its_document() {
    let mut marks = Marks::new();
    marks.set('a', at("/x", 3)).unwrap();
    assert_eq!(marks.get('a', Some("/x")), Some(&at("/x", 3)));
    assert_eq!(marks.get('a', Some("/y")), None);
    assert_eq!(marks.get('a', None), None);
}

#[test]
fn an_upper_case_mark_is_visible_from_anywhere() {
    let mut marks = Marks::new();
    marks.set('A', at("/x", 3)).unwrap();
    for current in [Some("/x"), Some("/y"), None] {
        assert_eq!(marks.get('A', current), Some(&at("/x", 3)));
    }
}

#[test]
fn setting_a_name_again_replaces_it() {
    let mut marks = Marks::new();
    marks.set('a', at("/x", 3)).unwrap();
    marks.set('a', at("/x", 9)).unwrap();
    assert_eq!(marks.get('a', Some("/x")), Some(&at("/x", 9)));
    assert_eq!(marks.list(Some("/x")).len(), 1);
}

#[test]
fn names_other_than_letters_are_invalid_and_the_previous_mark_is_not_settable() {
    let mut marks = Marks::new();
    for name in ['1', ' ', '\'', 'é', '[', '`'] {
        assert_eq!(marks.set(name, at("/x", 1)), Err(InvalidName(name)));
    }
    assert!(marks.list(Some("/x")).is_empty());
}

#[test]
fn list_has_globals_and_the_current_documents_locals_sorted_by_name() {
    let mut marks = Marks::new();
    marks.set('b', at("/x", 2)).unwrap();
    marks.set('a', at("/x", 1)).unwrap();
    marks.set('c', at("/y", 5)).unwrap();
    marks.set('Z', at("/y", 6)).unwrap();
    let names = |current| -> Vec<char> {
        marks
            .list(current)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    assert_eq!(names(Some("/x")), ['Z', 'a', 'b']);
    assert_eq!(names(Some("/y")), ['Z', 'c']);
    assert_eq!(names(None), ['Z']);
}

#[test]
fn delete_removes_only_the_visible_mark() {
    let mut marks = Marks::new();
    marks.set('a', at("/x", 1)).unwrap();
    marks.set('A', at("/x", 2)).unwrap();
    assert!(!marks.delete('a', Some("/y")));
    assert!(marks.delete('a', Some("/x")));
    assert!(!marks.delete('a', Some("/x")));
    assert!(marks.delete('A', None));
    assert_eq!(marks.get('A', None), None);
}

#[test]
fn the_previous_mark_is_set_by_the_jump_and_read_as_a_quote() {
    let mut marks = Marks::new();
    assert_eq!(marks.get('\'', Some("/x")), None);
    marks.set_previous(at("/x", 4));
    assert_eq!(marks.get('\'', Some("/y")), Some(&at("/x", 4)));
    marks.set_previous(at("/y", 8));
    assert_eq!(marks.get('\'', None), Some(&at("/y", 8)));
    assert!(marks.list(Some("/y")).iter().all(|(n, _)| *n != '\''));
}

proptest! {
    #[test]
    fn what_was_set_is_what_is_got(name in "[a-zA-Z]", line in 1usize..1000) {
        let name = name.chars().next().unwrap();
        let mut marks = Marks::new();
        marks.set(name, at("/d", line)).unwrap();
        prop_assert_eq!(marks.get(name, Some("/d")), Some(&at("/d", line)));
        prop_assert!(marks.delete(name, Some("/d")));
        prop_assert_eq!(marks.get(name, Some("/d")), None);
    }
}

#[test]
fn map_path_remaps_every_mark_of_that_document_and_no_other() {
    let mut marks = Marks::new();
    marks.set('a', at("/x", 1)).unwrap();
    marks.set('b', at("/y", 2)).unwrap();
    marks.set('A', at("/x", 3)).unwrap();
    marks.set('B', at("/y", 4)).unwrap();
    marks.set_previous(at("/x", 5));
    marks.map_path("/x", |l| at(&l.path, l.pos.line + 100));
    assert_eq!(marks.get('a', Some("/x")), Some(&at("/x", 101)));
    assert_eq!(marks.get('A', None), Some(&at("/x", 103)));
    assert_eq!(marks.get('\'', None), Some(&at("/x", 105)));
    assert_eq!(marks.get('b', Some("/y")), Some(&at("/y", 2)));
    assert_eq!(marks.get('B', None), Some(&at("/y", 4)));
}

#[test]
fn map_path_leaves_a_previous_mark_in_another_document_alone() {
    let mut marks = Marks::new();
    marks.set_previous(at("/y", 5));
    marks.map_path("/x", |l| at(&l.path, l.pos.line + 100));
    assert_eq!(marks.get('\'', None), Some(&at("/y", 5)));
}

#[test]
fn in_path_gives_every_mark_of_that_document_and_no_other() {
    let mut marks = Marks::new();
    marks.set('a', at("/x", 1)).unwrap();
    marks.set('b', at("/y", 2)).unwrap();
    marks.set('A', at("/x", 3)).unwrap();
    marks.set('B', at("/y", 4)).unwrap();
    marks.set_previous(at("/x", 5));
    let lines = |path| -> Vec<usize> { marks.in_path(path).map(|l| l.pos.line).collect() };
    assert_eq!(lines("/x"), [1, 3, 5]);
    assert_eq!(lines("/y"), [2, 4]);
    assert!(lines("/z").is_empty());
}
