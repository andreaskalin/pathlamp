//! Every word of a table with a cell much wider than the screen is reached
//! in the viewer, by scrolling sideways and down, or where the column is
//! wrapped, by scrolling down; and the short cells of the other columns are
//! under their headers.

mod mouse_common;

use std::collections::HashSet;

use mouse_common::*;
use serde_json::json;

/// Words `w0.`, `w1.` and so on in the wide cell, some thousand columns.
const WORDS: usize = 200;

/// The short rows.
const ROWS: usize = 6;

const WIDTH: usize = 40;

fn wide() -> String {
    (0..WORDS).map(|i| format!("w{i}. ")).collect()
}

/// Every screen of the document `md`: at each line down, at offsets half a
/// screen apart or less.
fn screens(md: &str) -> Vec<Vec<String>> {
    let (mut view, _tmp) = viewing(md, WIDTH as u16, 40);
    let mut screens = Vec::new();
    loop {
        ok(&mut view, "view.hscroll", json!({"offset": 0}));
        let top = top(&mut view);
        let end = ok(&mut view, "view.hscroll", json!({"offset": 100_000}));
        let end = end["offset"].as_u64().unwrap();
        for offset in (0..end).step_by(16).chain([end]) {
            ok(&mut view, "view.hscroll", json!({"offset": offset}));
            screens.push(screen(&mut view));
        }
        ok(&mut view, "view.hscroll", json!({"offset": 0}));
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 1}),
        );
        if self::top(&mut view) == top {
            return screens;
        }
    }
}

/// The column `word` starts at in `line`, if it is a word of it.
fn column_of(line: &str, word: &str) -> Option<usize> {
    let at = line.find(&format!(" {word}"))? + 1;
    Some(line[..at].chars().count())
}

/// The words of the wide cell and the cells of the short rows are all on a
/// screen, and where a screen has both the header `zz.` and a cell `z0.` to
/// `z5.`, the cell is under it.
#[track_caller]
fn assert_all_reached(screens: &[Vec<String>]) {
    let shown: HashSet<&str> = screens
        .iter()
        .flatten()
        .flat_map(|line| line.split_whitespace())
        .collect();
    let missing: Vec<String> = (0..WORDS)
        .map(|i| format!("w{i}."))
        .chain((0..ROWS).map(|i| format!("z{i}.")))
        .chain(["zz.".to_string()])
        .filter(|word| !shown.contains(word.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "{} words are never on the screen, {:?} first",
        missing.len(),
        &missing[..missing.len().min(5)]
    );
    let mut compared = 0;
    for screen in screens {
        let header = screen.iter().find_map(|line| column_of(line, "zz."));
        for (line, i) in screen.iter().flat_map(|l| (0..ROWS).map(move |i| (l, i))) {
            if let (Some(header), Some(cell)) = (header, column_of(line, &format!("z{i}."))) {
                assert_eq!(cell, header, "{screen:#?}");
                compared += 1;
            }
        }
    }
    assert!(compared > 0, "no screen has a short cell under its header");
}

#[test]
fn a_wide_cell_in_a_column_after_the_first_is_reached_to_its_end() {
    let rows: String = (1..ROWS).map(|i| format!("| x | y | z{i}. |\n")).collect();
    let md = format!(
        "| id | {} | zz. |\n|---|---|---|\n| x | y | z0. |\n{rows}",
        wide()
    );
    assert_all_reached(&screens(&md));
}

#[test]
fn a_wide_cell_in_the_body_is_reached_to_its_end() {
    let rows: String = (1..ROWS).map(|i| format!("| x | y | z{i}. |\n")).collect();
    let md = format!(
        "| id | a | zz. |\n|---|---|---|\n| x | {} | z0. |\n{rows}",
        wide()
    );
    assert_all_reached(&screens(&md));
}

/// The first column stays in place when the table scrolls sideways, also
/// when it is wider than the screen.
#[test]
fn a_wide_cell_in_the_first_column_is_reached_to_its_end() {
    let rows: String = (1..ROWS).map(|i| format!("| x | z{i}. |\n")).collect();
    let md = format!("| {} | zz. |\n|---|---|\n| x | z0. |\n{rows}", wide());
    assert_all_reached(&screens(&md));
}
