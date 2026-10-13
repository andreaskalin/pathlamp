//! The index by file and by name.

use std::collections::BTreeMap;

use codeless_index::{FileEntry, Index, Match, Stamp};
use codeless_model::{Location, Symbol, SymbolKind, SymbolRole};
use codeless_text::Pos;
use proptest::prelude::*;

use SymbolRole::{Definition, Reference};

fn symbol(path: &str, name: &str, role: SymbolRole, line: usize) -> Symbol {
    Symbol {
        name: name.to_owned(),
        kind: SymbolKind::Function,
        role,
        location: Location::new(
            path,
            Pos {
                offset: line * 10,
                line,
                col: 1,
            },
        ),
        extent: None,
        level: 1,
    }
}

/// A file of `path` whose symbols are `(name, role)` on lines 1, 2, …
fn entry(path: &str, symbols: &[(&str, SymbolRole)]) -> FileEntry {
    FileEntry {
        stamp: Stamp {
            mtime: 1_000,
            size: symbols.len() as u64,
        },
        symbols: symbols
            .iter()
            .enumerate()
            .map(|(i, (name, role))| symbol(path, name, *role, i + 1))
            .collect(),
    }
}

fn index(files: &[(&str, &[(&str, SymbolRole)])]) -> Index {
    let mut index = Index::new();
    for (path, symbols) in files {
        index.insert(path, entry(path, symbols));
    }
    index
}

/// What a lookup found, as `path:line name`.
fn found(
    index: &Index,
    name: &str,
    role: SymbolRole,
    matching: Match,
    limit: usize,
) -> Vec<String> {
    index
        .lookup(name, role, matching, limit)
        .into_iter()
        .map(|s| format!("{}:{} {}", s.location.path, s.location.pos.line, s.name))
        .collect()
}

fn project() -> Index {
    index(&[
        (
            "/p/b.rs",
            &[
                ("dispatch", Definition),
                ("run", Reference),
                ("display", Definition),
            ],
        ),
        (
            "/p/a.py",
            &[
                ("run", Definition),
                ("dispatch", Reference),
                ("dispatch", Definition),
                ("dispatch", Definition),
            ],
        ),
        ("/p/notes.txt", &[]),
    ])
}

#[test]
fn an_index_knows_its_files_and_counts_them_and_their_symbols() {
    let index = project();
    assert_eq!(index.file_count(), 3);
    assert_eq!(index.symbol_count(), 7);
    assert_eq!(
        index.files().map(|(path, _)| path).collect::<Vec<_>>(),
        ["/p/a.py", "/p/b.rs", "/p/notes.txt"]
    );
    assert_eq!(
        index.file("/p/b.rs"),
        Some(&entry(
            "/p/b.rs",
            &[
                ("dispatch", Definition),
                ("run", Reference),
                ("display", Definition)
            ]
        ))
    );
    assert_eq!(index.file("/p/notes.txt").unwrap().symbols, []);
    assert_eq!(index.file("/p/gone.rs"), None);
}

#[test]
fn an_exact_lookup_gives_the_definitions_of_the_name_by_path_then_position() {
    assert_eq!(
        found(&project(), "dispatch", Definition, Match::Exact, 100),
        [
            "/p/a.py:3 dispatch",
            "/p/a.py:4 dispatch",
            "/p/b.rs:1 dispatch"
        ]
    );
}

#[test]
fn references_are_looked_up_apart_from_definitions() {
    let index = project();
    assert_eq!(
        found(&index, "dispatch", Reference, Match::Exact, 100),
        ["/p/a.py:2 dispatch"]
    );
    assert_eq!(
        found(&index, "run", Reference, Match::Exact, 100),
        ["/p/b.rs:2 run"]
    );
    assert_eq!(
        found(&index, "display", Reference, Match::Exact, 100),
        [] as [&str; 0]
    );
}

#[test]
fn a_prefix_lookup_gives_every_name_that_starts_with_it_by_name_first() {
    let index = project();
    assert_eq!(
        found(&index, "dis", Definition, Match::Prefix, 100),
        [
            "/p/a.py:3 dispatch",
            "/p/a.py:4 dispatch",
            "/p/b.rs:1 dispatch",
            "/p/b.rs:3 display"
        ]
    );
    assert_eq!(
        found(&index, "dispatch", Definition, Match::Prefix, 100).len(),
        3,
        "a name is a prefix of itself"
    );
    assert_eq!(found(&index, "", Definition, Match::Prefix, 100).len(), 5);
}

#[test]
fn an_exact_lookup_does_not_find_a_longer_or_a_shorter_name() {
    let index = project();
    assert_eq!(
        found(&index, "dis", Definition, Match::Exact, 100),
        [] as [&str; 0]
    );
    assert_eq!(
        found(&index, "dispatcher", Definition, Match::Exact, 100),
        [] as [&str; 0]
    );
    assert_eq!(
        found(&index, "dispatcher", Definition, Match::Prefix, 100),
        [] as [&str; 0]
    );
}

#[test]
fn a_lookup_stops_at_its_limit() {
    let index = project();
    assert_eq!(
        found(&index, "dis", Definition, Match::Prefix, 2),
        ["/p/a.py:3 dispatch", "/p/a.py:4 dispatch"]
    );
    assert_eq!(
        found(&index, "dispatch", Definition, Match::Exact, 0),
        [] as [&str; 0]
    );
}

#[test]
fn inserting_a_file_again_replaces_its_symbols_and_its_names() {
    let mut index = project();
    index.insert("/p/b.rs", entry("/p/b.rs", &[("discard", Definition)]));
    assert_eq!(index.file_count(), 3);
    assert_eq!(index.symbol_count(), 5);
    assert_eq!(
        found(&index, "dis", Definition, Match::Prefix, 100),
        [
            "/p/b.rs:1 discard",
            "/p/a.py:3 dispatch",
            "/p/a.py:4 dispatch"
        ]
    );
    assert_eq!(
        found(&index, "run", Reference, Match::Exact, 100),
        [] as [&str; 0]
    );
}

#[test]
fn removing_a_file_takes_its_names_with_it_and_no_other_files() {
    let mut index = project();
    let removed = index.remove("/p/a.py").unwrap();
    assert_eq!(removed.symbols.len(), 4);
    assert_eq!(index.file("/p/a.py"), None);
    assert_eq!(index.file_count(), 2);
    assert_eq!(
        found(&index, "dispatch", Definition, Match::Exact, 100),
        ["/p/b.rs:1 dispatch"]
    );
    assert_eq!(
        found(&index, "run", Definition, Match::Exact, 100),
        [] as [&str; 0]
    );
    assert_eq!(index.remove("/p/a.py"), None);
    assert_eq!(index.remove("/p/never.rs"), None);
}

#[test]
fn an_index_with_every_file_removed_equals_a_new_one() {
    let mut index = project();
    for path in ["/p/a.py", "/p/b.rs", "/p/notes.txt"] {
        index.remove(path);
    }
    assert_eq!(index, Index::new());
}

#[derive(Debug, Clone)]
enum Op {
    Insert(usize, Vec<(usize, bool)>),
    Remove(usize),
}

const PATHS: [&str; 4] = ["/p/a.rs", "/p/b.rs", "/p/dir/c.py", "/q/d.go"];
const NAMES: [&str; 5] = ["a", "ab", "abc", "b", "run"];

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..PATHS.len(), prop::collection::vec((0..NAMES.len(), any::<bool>()), 0..6))
            .prop_map(|(path, symbols)| Op::Insert(path, symbols)),
        1 => (0..PATHS.len()).prop_map(Op::Remove),
    ]
}

fn generated(path: &str, symbols: &[(usize, bool)]) -> FileEntry {
    let symbols: Vec<(&str, SymbolRole)> = symbols
        .iter()
        .map(|(name, definition)| {
            (
                NAMES[*name],
                if *definition { Definition } else { Reference },
            )
        })
        .collect();
    entry(path, &symbols)
}

proptest! {
    /// Whatever was inserted and removed on the way, the index is the
    /// one built from the files it ends with, and its lookups find
    /// what a scan of those files finds.
    #[test]
    fn an_index_is_what_its_files_are_whatever_the_order_of_changes(
        ops in prop::collection::vec(op(), 0..24),
        prefix in "a?b?",
    ) {
        let mut index = Index::new();
        let mut model: BTreeMap<&str, FileEntry> = BTreeMap::new();
        for op in &ops {
            match op {
                Op::Insert(path, symbols) => {
                    let entry = generated(PATHS[*path], symbols);
                    index.insert(PATHS[*path], entry.clone());
                    model.insert(PATHS[*path], entry);
                }
                Op::Remove(path) => {
                    prop_assert_eq!(index.remove(PATHS[*path]), model.remove(PATHS[*path]));
                }
            }
        }
        let mut fresh = Index::new();
        for (path, entry) in &model {
            fresh.insert(path, entry.clone());
        }
        prop_assert_eq!(&index, &fresh);
        prop_assert_eq!(index.file_count(), model.len());
        prop_assert_eq!(
            index.symbol_count(),
            model.values().map(|entry| entry.symbols.len()).sum::<usize>()
        );
        for role in [Definition, Reference] {
            for (matching, matches) in [
                (Match::Exact, (|name, text| name == text) as fn(&str, &str) -> bool),
                (Match::Prefix, |name, text| name.starts_with(text)),
            ] {
                let mut scanned: Vec<&Symbol> = model
                    .values()
                    .flat_map(|entry| &entry.symbols)
                    .filter(|s| s.role == role && matches(&s.name, &prefix))
                    .collect();
                scanned.sort_by_key(|s| (&s.name, &s.location.path, s.location.pos.offset));
                prop_assert_eq!(index.lookup(&prefix, role, matching, usize::MAX), scanned);
            }
        }
    }
}
