//! The visited list: distinct paths, newest first, capped.

use pathlamp_nav::{CAPACITY, Visit, Visited};
use proptest::prelude::*;

fn paths(visited: &Visited) -> Vec<&str> {
    visited.entries().iter().map(|v| v.path.as_str()).collect()
}

#[test]
fn a_new_list_is_empty() {
    assert!(Visited::new().entries().is_empty());
}

#[test]
fn the_newest_visit_is_first_with_its_time() {
    let mut visited = Visited::new();
    visited.push("/a", 1);
    visited.push("/b", 2);
    assert_eq!(paths(&visited), ["/b", "/a"]);
    assert_eq!(visited.entries()[0].at, 2);
}

#[test]
fn a_path_visited_again_moves_to_the_front_once() {
    let mut visited = Visited::new();
    visited.push("/a", 1);
    visited.push("/b", 2);
    visited.push("/a", 3);
    assert_eq!(paths(&visited), ["/a", "/b"]);
    assert_eq!(visited.entries()[0].at, 3);
}

#[test]
fn the_oldest_is_dropped_past_the_capacity() {
    let mut visited = Visited::new();
    for n in 0..=CAPACITY {
        visited.push(&format!("/f{n}"), n as u64);
    }
    assert_eq!(visited.entries().len(), CAPACITY);
    assert_eq!(visited.entries()[0].path, format!("/f{CAPACITY}"));
    assert!(!paths(&visited).contains(&"/f0"));
}

#[test]
fn from_entries_keeps_the_first_of_a_repeated_path_and_the_capacity() {
    let kept = Visited::from_entries([
        Visit {
            path: "/a".into(),
            at: 3,
        },
        Visit {
            path: "/b".into(),
            at: 2,
        },
        Visit {
            path: "/a".into(),
            at: 1,
        },
    ]);
    assert_eq!(paths(&kept), ["/a", "/b"]);
    let many = (0..CAPACITY + 5).map(|n| Visit {
        path: format!("/f{n}"),
        at: 0,
    });
    assert_eq!(Visited::from_entries(many).entries().len(), CAPACITY);
}

proptest! {
    #[test]
    fn any_sequence_of_visits_has_distinct_paths_capped_newest_first(
        visits in prop::collection::vec(0usize..1500, 0..3000)
    ) {
        let mut visited = Visited::new();
        for (time, n) in visits.iter().enumerate() {
            visited.push(&format!("/f{n}"), time as u64);
        }
        let entries = visited.entries();
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            prop_assert!(seen.insert(entry.path.clone()));
        }
        prop_assert!(entries.len() <= CAPACITY);
        if let Some(last) = visits.last() {
            prop_assert_eq!(&entries[0].path, &format!("/f{last}"));
        }
    }
}
