//! After a search all cells of its hit are on the screen or, of one that is
//! wider than what the screen has for it, the first (release 5,
//! search-shows-a-far-hit): in random lines that are not wrapped and random
//! tables, from any place and any sideways scroll.
//!
//! The hit is a word that nothing else in the document has, so it is found on
//! the screen by its text.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use proptest::prelude::*;
use serde_json::json;

/// What the hit begins with, and no other text has.
const START: &str = "Q";

/// The fewest columns that a first column that stays leaves the others.
const BESIDE_FIRST: usize = 9;

#[derive(Debug, Clone)]
struct Case {
    /// The cells of a table, or lines of one cell.
    cells: Vec<Vec<String>>,
    table: bool,
    hit: String,
    /// The line the cursor is on before, from 1, and the sideways scroll.
    line: usize,
    sideways: usize,
    /// Whether the cursor mode is on.
    column: bool,
    typed: bool,
}

impl Case {
    fn doc(&self) -> Doc {
        if self.table {
            Doc {
                wraps: Some(1),
                ..csv("cells.csv", &self.cells)
            }
        } else {
            let lines = self.cells.iter().map(|line| line[0].clone() + "\n");
            chopped(&lines.collect::<String>())
        }
    }

    /// The columns that stay beside the hit: those of the table's first column
    /// with its padding and its bar, unless the hit is in it or it leaves the
    /// others too few.
    fn frozen(&self) -> usize {
        let first = self.cells.iter().map(|row| columns(&row[0])).max();
        let first = first.unwrap_or(0) + 3;
        let in_first = self.cells.iter().any(|row| row[0].contains(START));
        let stays = first + BESIDE_FIRST <= usize::from(WIDTH);
        if self.table && stays && !in_first {
            first
        } else {
            0
        }
    }
}

fn text(most: usize) -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec!["a", "bc ", "日", "é", "defgh", "語 x"]);
    prop::collection::vec(part, 0..most).prop_map(|parts| parts.concat())
}

fn hit() -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec!["r", "漢", "stu", "字字"]);
    let parts = prop_oneof![
        5 => prop::collection::vec(part.clone(), 0..5),
        1 => prop::collection::vec(part, 10..60),
    ];
    parts.prop_map(|parts| format!("{START}{}", parts.concat()))
}

fn cells() -> impl Strategy<Value = (Vec<Vec<String>>, bool)> {
    let row = |columns| prop::collection::vec(text(6), columns);
    let table = (2..40usize).prop_flat_map(move |columns| {
        let rows = prop::collection::vec(row(columns), 2..30);
        rows.prop_map(|rows| (rows, true))
    });
    let line = text(80).prop_map(|line| vec![line]);
    let lines = prop::collection::vec(line, 1..30).prop_map(|lines| (lines, false));
    prop_oneof![table, lines]
}

prop_compose! {
    fn case()(
        (mut cells, table) in cells(),
        hit in hit(),
        (row, cell, at) in any::<(prop::sample::Index, prop::sample::Index, prop::sample::Index)>(),
        line in any::<prop::sample::Index>(),
        sideways in 0..400usize,
        (column, typed) in any::<(bool, bool)>(),
    ) -> Case {
        let line = line.index(cells.len()) + 1;
        let row = row.index(cells.len());
        let cell = cell.index(cells[row].len());
        let cell = &mut cells[row][cell];
        let places: Vec<usize> = cell.char_indices().map(|(at, _)| at).chain([cell.len()]).collect();
        cell.insert_str(places[at.index(places.len())], &hit);
        Case { cells, table, hit, line, sideways, column, typed }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    #[test]
    fn a_search_shows_its_hit_or_the_start_of_one_wider_than_the_screen(case in case()) {
        let mut reader = case.doc().open();
        reader.go_to(case.line);
        reader.ok("view.column", json!({ "enabled": case.column }));
        reader.ok("view.hscroll", json!({ "offset": case.sideways }));
        if case.typed {
            reader.type_in("/", &case.hit);
        } else {
            reader.search(&case.hit);
        }
        let room = usize::from(WIDTH) - case.frozen();
        let wanted = if columns(&case.hit) <= room { &case.hit } else { START };
        let shown = reader.column_of(wanted);
        let (sideways, rows) = (reader.sideways(), reader.body());
        prop_assert!(shown.is_some(), "no {wanted}, scrolled to {sideways}: {rows:#?}");
    }
}
