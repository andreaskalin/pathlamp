//! What a search from a view that is scrolled sideways lays out (release 5,
//! search-shows-a-far-hit, criterion 4): the place it goes to, and not once
//! more the place it leaves, which costs as much and is not shown.
//!
//! `DocView::source_probe` tells the bytes that are laid out: they are of rows
//! near the hit. A document that wraps counts other rows once its scroll ends,
//! so the place that is laid out for the one left may be another, further up.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Size, Viewer};

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

const COLUMNS: usize = 250;

/// The row that is left, and the one of the hit, many windows further down.
const LEFT: usize = 100;
const HIT: usize = 450;

/// The columns of a cell in the file.
const CELL: usize = 10;

fn cell(row: usize, column: usize) -> String {
    format!("r{row:04}c{column:03}")
}

/// 500 rows of 2.5 KB: a CSV file, or lines of text.
fn rows() -> String {
    let row = |row| (0..COLUMNS).map(move |column| cell(row, column));
    let rows = (0..=500).map(|n| row(n).collect::<Vec<_>>().join(",") + "\n");
    rows.collect()
}

struct Probed {
    viewer: Viewer,
    laid: Arc<Mutex<Vec<Range<usize>>>>,
    _dir: TempDir,
}

impl Probed {
    /// A viewer on [`rows`] saved as `name`, at row [`LEFT`], scrolled
    /// `sideways` columns, that notes what it lays out from then on.
    fn new(name: &str, sideways: usize) -> Probed {
        let (dir, path) = super::super::temp_file(name, &rows());
        let laid = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&laid);
        let viewer = Viewer::with(&path, SIZE, |area| {
            area.source_probe = Some(Arc::new(move |run| noted.lock().unwrap().push(run)));
        });
        let mut probed = Probed {
            viewer,
            laid,
            _dir: dir,
        };
        let to_left = json!({"target": "line", "value": LEFT + 1});
        probed.does("view.goto", to_left);
        let at = probed.does("view.hscroll", json!({ "offset": sideways }));
        assert_eq!(at["offset"], json!(sideways), "the premise");
        probed.laid.lock().unwrap().clear();
        probed
    }

    fn does(&mut self, method: &str, params: Value) -> Value {
        let done = self.viewer.ok(method, params);
        self.viewer.view.draw().unwrap();
        done
    }

    /// Searches for the hit in `column`, by typing it if `typed`, and returns
    /// what is laid out for it that is not near the hit.
    fn laid_out_elsewhere(&mut self, column: usize, typed: bool) -> Vec<Range<usize>> {
        let pattern = cell(HIT, column);
        if typed {
            self.does("prompt.open", json!({"kind": "search"}));
            let insert = json!({"action": "insert", "text": pattern});
            self.does("prompt.edit", insert);
        } else {
            self.does("search.start", json!({ "pattern": pattern }));
        }
        let mut laid = std::mem::take(&mut *self.laid.lock().unwrap());
        let row = |row: usize| row * COLUMNS * CELL;
        assert!(
            laid.iter().any(|run| run.contains(&row(HIT))),
            "the premise: the hit is laid out: {laid:?}"
        );
        laid.retain(|run| run.start < row(usize::midpoint(LEFT, HIT)));
        laid
    }
}

/// From a view scrolled to `sideways` to a hit in each of `columns`: on the
/// screen, and off it to either side.
#[track_caller]
fn assert_not_laid_out_again(name: &str, sideways: usize, columns: &[usize]) {
    let mut again = Vec::new();
    for &column in columns {
        for typed in [false, true] {
            let mut probed = Probed::new(name, sideways);
            let laid = probed.laid_out_elsewhere(column, typed);
            if let [first, ..] = &laid[..] {
                let count = laid.len();
                again.push(format!(
                    "column {column}, typed {typed}: {count} runs, first {first:?}"
                ));
            }
        }
    }
    assert!(again.is_empty(), "{name} from {sideways}: {again:#?}");
}

#[test]
fn a_search_from_a_table_scrolled_sideways_does_not_lay_out_the_place_it_leaves() {
    assert_not_laid_out_again("long.csv", 1_000, &[0, 1, 40, 85, 240]);
}

/// To hits that the lines are still scrolled for. At the left edge they wrap
/// again, for which more may be laid out.
#[test]
fn a_search_from_lines_scrolled_sideways_does_not_lay_out_the_place_it_leaves() {
    assert_not_laid_out_again("long.txt", 820, &[40, 85, 240]);
}

/// From the left edge nothing of it is laid out today.
#[test]
fn guard_a_search_from_the_left_edge_does_not_lay_out_the_place_it_leaves() {
    assert_not_laid_out_again("long.csv", 0, &[0, 1, 40, 85, 240]);
    assert_not_laid_out_again("long.txt", 0, &[0, 1, 40, 85, 240]);
}
