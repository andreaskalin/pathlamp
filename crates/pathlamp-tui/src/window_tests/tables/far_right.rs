//! What stays as it is in a table of 250 columns when its cells and its window
//! cost less (release 5, plain-cell-costs-little): the first column in place
//! far below the header and far to the right, the last column at the furthest
//! sideways scroll, a click and a selection in a far column, and a search hit
//! there.
//!
//! Every cell names its row and its column, so what is expected is read off
//! the file.

use pathlamp_core::runtime::{Mouse, MouseButton};
use serde_json::{Value, json};

use super::{Size, Viewer};

const SIZE: Size = Size {
    width: 80,
    height: 16,
};

/// The rows of the document that are shown.
const SHOWN: usize = 14;

const COLUMNS: usize = 250;
const ROWS: usize = 600;

/// The display columns of a cell with its padding and its bar: ` r0007c012 │`.
const CELL: usize = 12;

fn cell(row: usize, column: usize) -> String {
    format!("r{row:04}c{column:03}")
}

struct Table {
    viewer: Viewer,
    csv: bool,
    text: String,
    _dir: tempfile::TempDir,
}

impl Table {
    fn new(csv: bool) -> Table {
        let line = |row: usize| {
            let cells: Vec<String> = (0..COLUMNS).map(|c| cell(row, c)).collect();
            match csv {
                true => cells.join(",") + "\n",
                false => format!("| {} |\n", cells.join(" | ")),
            }
        };
        let rule = format!("|{}\n", "---|".repeat(COLUMNS));
        let rule = if csv { "" } else { &rule };
        let rows: String = (1..=ROWS).map(line).collect();
        let text = format!("{}{rule}{rows}", line(0));
        let name = if csv { "right.csv" } else { "right.md" };
        let (dir, path) = super::super::temp_file(name, &text);
        Table {
            viewer: Viewer::new(&path, SIZE, false),
            csv,
            text,
            _dir: dir,
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.viewer.ok(method, params)
    }

    /// The source line of row `row`, which is not the header.
    fn line_of(&self, row: usize) -> usize {
        row + if self.csv { 1 } else { 2 }
    }

    fn go_to_row(&mut self, row: usize) {
        let line = self.line_of(row);
        self.ok("view.goto", json!({"target": "line", "value": line}));
    }

    /// Where the cell is in its line, from 1.
    fn column_of(&self, row: usize, column: usize) -> usize {
        let line = self.text.lines().nth(self.line_of(row) - 1).unwrap();
        line.find(&cell(row, column)).unwrap() + 1
    }

    /// The rows of the document on the screen.
    fn body(&mut self) -> Vec<String> {
        self.viewer.rows()[1..=SHOWN].to_vec()
    }

    /// The place on the screen, from 1, of the first character of a cell.
    fn on_screen(&mut self, row: usize, column: usize) -> (u16, u16) {
        let (rows, name) = (self.viewer.rows(), cell(row, column));
        let found = rows.iter().enumerate().find_map(|(y, shown)| {
            let x = shown[..shown.find(&name)?].chars().count();
            Some((x + 1, y + 1))
        });
        let (x, y) = found.unwrap_or_else(|| panic!("no {name}: {rows:#?}"));
        (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
    }

    /// Whether the cell at `x` and `y`, from 0, is drawn reversed, as a hit is.
    fn reversed(&mut self, x: u16, y: u16) -> bool {
        self.viewer.view.draw().unwrap();
        self.viewer.view.front_end().style_at(x, y).unwrap().reverse
    }

    fn place(&mut self) -> (u64, u64) {
        let at = self.ok("view.cursor", json!({}));
        (at["line"].as_u64().unwrap(), at["col"].as_u64().unwrap())
    }

    /// The place of a cell in the file, from 1, `skip` characters in.
    fn in_file(&self, row: usize, column: usize, skip: usize) -> (u64, u64) {
        let (line, col) = (self.line_of(row), self.column_of(row, column) + skip);
        (line as u64, col as u64)
    }
}

/// Checks that `rows` are those from row `first` on, each with its first cell
/// in place and the cells from column `column` on beside it.
#[track_caller]
fn assert_beside_the_first(rows: &[String], first: usize, column: usize) {
    for (i, shown) in rows.iter().enumerate() {
        let of_row = |c| cell(first + i, c);
        let want = format!(
            " {} │ {} │ {}",
            of_row(0),
            of_row(column),
            of_row(column + 1)
        );
        let shown = shown.trim_start_matches(' ');
        assert!(shown.starts_with(want.trim_start()), "{want}: {rows:#?}");
    }
}

#[test]
fn the_first_column_stays_far_down_and_far_to_the_right() {
    for csv in [true, false] {
        let mut table = Table::new(csv);
        table.go_to_row(400);
        // The first column stays, so that many cells further is the column
        // after as many others.
        for column in [100, 200, 40] {
            let offset = CELL * (column - 1);
            table.ok("view.hscroll", json!({ "offset": offset }));
            assert_beside_the_first(&table.body(), 400, column);
        }
        table.ok("view.scroll", json!({"unit": "page", "count": 1}));
        let row = table.body()[0].trim_start()[1..5].parse().unwrap();
        assert!((408..=414).contains(&row), "{row}");
        assert_beside_the_first(&table.body(), row, 40);
    }
}

#[test]
fn the_furthest_sideways_scroll_ends_at_the_last_column() {
    for csv in [true, false] {
        let mut table = Table::new(csv);
        table.go_to_row(300);
        let gone = table.ok("view.hscroll", json!({"offset": 1_000_000}));
        // The last cell has no bar after it.
        let furthest = CELL * COLUMNS - 1 - usize::from(SIZE.width);
        assert_eq!(gone["offset"], json!(furthest));
        for (i, row) in table.body().iter().enumerate() {
            let (first, last) = (cell(300 + i, 0), cell(300 + i, COLUMNS - 1));
            assert!(row.contains(&first), "{row}");
            assert!(row.trim_end().ends_with(&last), "{row}");
        }
    }
}

#[test]
fn a_click_and_a_drag_in_a_far_column_find_its_text() {
    for csv in [true, false] {
        let mut table = Table::new(csv);
        table.go_to_row(350);
        table.ok("view.hscroll", json!({"offset": CELL * 219}));
        table.ok("view.column", json!({"enabled": true}));
        let (x, y) = table.on_screen(353, 222);
        table.viewer.mouse(Mouse::Click {
            button: MouseButton::Left,
            col: x + 3,
            row: y,
        });
        assert_eq!(table.place(), table.in_file(353, 222, 3));
        // From one cell to the next but one, in the same row.
        let (from, to) = (table.on_screen(355, 221), table.on_screen(355, 223));
        let (button, to) = (MouseButton::Left, (to.0 + 8, to.1));
        table.viewer.mouse(Mouse::Motion { button, from, to });
        table.viewer.mouse(Mouse::Drag { button, from, to });
        let copied = super::copied().pop();
        let selected = table.ok("sel.get", json!({}));
        let text = copied.unwrap_or_else(|| selected["text"].as_str().unwrap().to_owned());
        let [first, second, third] = [221, 222, 223].map(|column| cell(355, column));
        let between = if csv { "," } else { " | " };
        assert_eq!(text, [first, second, third].join(between), "{selected}");
    }
}

#[test]
fn a_selection_by_keys_over_far_columns_and_rows_is_the_source_between() {
    for csv in [true, false] {
        let mut table = Table::new(csv);
        table.ok("view.column", json!({"enabled": true}));
        let (line, col) = table.in_file(450, 230, 0);
        table.ok("view.cursor", json!({"line": line, "col": col}));
        table.ok("sel.start", json!({"mode": "char"}));
        let (line, col) = table.in_file(452, 240, 8);
        table.ok("view.cursor", json!({"line": line, "col": col}));
        let text = table.ok("sel.get", json!({}))["text"].clone();
        let start = table.text.find(&cell(450, 230)).unwrap();
        let end = table.text.find(&cell(452, 240)).unwrap() + 9;
        assert_eq!(text, json!(table.text[start..end]));
    }
}

/// A search goes to the row of the hit and does not scroll sideways to it; it
/// keeps the scroll with the column cursor on, which goes to the hit itself.
#[test]
fn a_search_hit_in_a_far_column_is_gone_to_and_shown_where_the_view_is_scrolled_to() {
    for csv in [true, false] {
        let mut table = Table::new(csv);
        table.ok("view.hscroll", json!({"offset": CELL * 238}));
        table.ok("view.column", json!({"enabled": true}));
        for (row, column) in [(500, 240), (100, 243), (560, 241)] {
            let pattern = cell(row, column);
            table.ok("search.start", json!({ "pattern": pattern }));
            assert_eq!(table.place(), table.in_file(row, column, 0));
            // The first column, and the others from the one after so many.
            let (x, y) = table.on_screen(row, column);
            assert_eq!(usize::from(x), 2 + CELL * (column - 238));
            assert!(table.viewer.rows()[usize::from(y) - 1].contains(&cell(row, 0)));
            let marked: Vec<u16> = (0..SIZE.width)
                .filter(|&x| table.reversed(x, y - 1))
                .collect();
            assert_eq!(marked, (x - 1..x + 8).collect::<Vec<_>>());
        }
    }
}
