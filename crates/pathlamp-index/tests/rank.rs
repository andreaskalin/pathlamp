//! The order of the candidates of a go to definition: the reader's
//! file first, then its directory, then everything else, each by
//! path, then position.

use pathlamp_index::rank;
use pathlamp_model::{Location, Symbol, SymbolKind, SymbolRole};
use pathlamp_text::Pos;
use proptest::prelude::*;

fn at(path: &str, offset: usize) -> Symbol {
    Symbol {
        name: "dispatch".to_owned(),
        kind: SymbolKind::Function,
        role: SymbolRole::Definition,
        location: Location::new(
            path,
            Pos {
                offset,
                line: offset + 1,
                col: 1,
            },
        ),
        extent: None,
        level: 1,
        stale: None,
    }
}

fn places(symbols: &[Symbol]) -> Vec<(String, usize)> {
    symbols
        .iter()
        .map(|s| (s.location.path.clone(), s.location.pos.offset))
        .collect()
}

fn ranked(candidates: &[(&str, usize)], from: Option<&str>) -> Vec<(String, usize)> {
    let mut symbols: Vec<Symbol> = candidates.iter().map(|(p, o)| at(p, *o)).collect();
    rank(&mut symbols, from);
    places(&symbols)
}

fn owned(places: &[(&str, usize)]) -> Vec<(String, usize)> {
    places.iter().map(|(p, o)| ((*p).to_owned(), *o)).collect()
}

#[test]
fn the_readers_file_comes_before_its_directory_which_comes_before_the_rest() {
    let candidates = [
        ("/p/a/z.rs", 0),
        ("/p/b/x.rs", 0),
        ("/p/a/y.rs", 0),
        ("/p/a/x.rs", 0),
        ("/p/c/x.rs", 0),
    ];
    assert_eq!(
        ranked(&candidates, Some("/p/a/y.rs")),
        owned(&[
            ("/p/a/y.rs", 0),
            ("/p/a/x.rs", 0),
            ("/p/a/z.rs", 0),
            ("/p/b/x.rs", 0),
            ("/p/c/x.rs", 0),
        ])
    );
}

#[test]
fn within_a_file_the_earlier_position_comes_first() {
    let candidates = [("/p/a.rs", 40), ("/p/a.rs", 3), ("/p/a.rs", 12)];
    assert_eq!(
        ranked(&candidates, Some("/p/a.rs")),
        owned(&[("/p/a.rs", 3), ("/p/a.rs", 12), ("/p/a.rs", 40)])
    );
}

#[test]
fn a_subdirectory_is_not_the_readers_directory() {
    let candidates = [("/p/a/sub/x.rs", 0), ("/p/a/z.rs", 0), ("/p/b/x.rs", 0)];
    assert_eq!(
        ranked(&candidates, Some("/p/a/y.rs")),
        owned(&[("/p/a/z.rs", 0), ("/p/a/sub/x.rs", 0), ("/p/b/x.rs", 0)])
    );
}

#[test]
fn without_a_file_the_candidates_are_by_path_then_position() {
    let candidates = [("/p/b.rs", 1), ("/p/a.rs", 9), ("/p/a.rs", 2)];
    assert_eq!(
        ranked(&candidates, None),
        owned(&[("/p/a.rs", 2), ("/p/a.rs", 9), ("/p/b.rs", 1)])
    );
}

#[test]
fn a_reader_in_a_file_with_no_candidate_still_ranks_its_directory_first() {
    let candidates = [("/p/b/x.rs", 0), ("/p/a/x.rs", 0)];
    assert_eq!(
        ranked(&candidates, Some("/p/b/other.rs")),
        owned(&[("/p/b/x.rs", 0), ("/p/a/x.rs", 0)])
    );
}

const DIRS: [&str; 4] = ["/p", "/p/a", "/p/a/sub", "/q"];
const FILES: [&str; 3] = ["x.rs", "y.rs", "z.rs"];

fn path() -> impl Strategy<Value = String> {
    (0..DIRS.len(), 0..FILES.len()).prop_map(|(d, f)| format!("{}/{}", DIRS[d], FILES[f]))
}

/// Candidates that differ in path or position, as the index has them.
fn candidates() -> impl Strategy<Value = Vec<(String, usize)>> {
    prop::collection::vec((path(), 0usize..6), 0..14).prop_map(|mut all| {
        all.sort();
        all.dedup();
        all
    })
}

fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// 0 for the reader's file, 1 for its directory, 2 for the rest.
fn rank_of(path: &str, from: Option<&str>) -> u8 {
    match from {
        Some(from) if from == path => 0,
        Some(from) if directory(from) == directory(path) => 1,
        _ => 2,
    }
}

fn symbols(all: &[(String, usize)]) -> Vec<Symbol> {
    all.iter().map(|(p, o)| at(p, *o)).collect()
}

proptest! {
    #[test]
    fn every_same_file_candidate_comes_before_every_same_directory_one_before_the_rest(
        all in candidates(),
        from in prop::option::of(path()),
    ) {
        let mut list = symbols(&all);
        rank(&mut list, from.as_deref());
        let ranks: Vec<u8> = list
            .iter()
            .map(|s| rank_of(&s.location.path, from.as_deref()))
            .collect();
        prop_assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{ranks:?}");
    }

    #[test]
    fn within_a_rank_the_order_is_by_path_then_position(
        all in candidates(),
        from in prop::option::of(path()),
    ) {
        let mut list = symbols(&all);
        rank(&mut list, from.as_deref());
        let keys: Vec<(u8, String, usize)> = list
            .iter()
            .map(|s| {
                (
                    rank_of(&s.location.path, from.as_deref()),
                    s.location.path.clone(),
                    s.location.pos.offset,
                )
            })
            .collect();
        prop_assert!(keys.windows(2).all(|pair| pair[0] <= pair[1]), "{keys:?}");
    }

    #[test]
    fn ranking_keeps_the_candidates_and_is_a_total_order(
        all in candidates(),
        from in prop::option::of(path()),
    ) {
        let mut once = symbols(&all);
        rank(&mut once, from.as_deref());
        let mut kept = places(&once);
        kept.sort();
        prop_assert_eq!(&kept, &all, "the same candidates");

        let mut twice = once.clone();
        rank(&mut twice, from.as_deref());
        prop_assert_eq!(&once, &twice, "ranking twice gives the same list");

        let mut backwards = symbols(&all);
        backwards.reverse();
        rank(&mut backwards, from.as_deref());
        prop_assert_eq!(&once, &backwards, "the input order does not matter");
    }
}
