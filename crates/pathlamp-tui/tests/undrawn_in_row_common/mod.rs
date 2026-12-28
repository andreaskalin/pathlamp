//! Shared by the tests of a place that is not drawn in a tall table row: a
//! table with one tall cell, and the layout line a command puts the cursor on.
//!
//! The viewer is 100 columns by 12 rows.
#![allow(dead_code)]

use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

pub use crate::mouse_common::*;

pub const SIZE: Size = Size {
    width: 100,
    height: 12,
};

/// How the table of a text is laid out.
#[derive(Debug, Clone, Copy)]
pub enum Table {
    /// So many short rows that the columns are capped; it scrolls sideways.
    Capped,
    /// Made to wrap to the screen.
    Wrapped,
}

pub const TABLES: [Table; 2] = [Table::Capped, Table::Wrapped];

/// Which row and which column the tall cell is of.
#[derive(Debug, Clone, Copy)]
pub struct Cell {
    pub header: bool,
    /// Whether another cell follows it in its row.
    pub followed: bool,
}

pub const CELLS: [Cell; 4] = [
    Cell {
        header: false,
        followed: false,
    },
    Cell {
        header: false,
        followed: true,
    },
    Cell {
        header: true,
        followed: false,
    },
    Cell {
        header: true,
        followed: true,
    },
];

/// A viewer on a table with a tall cell.
pub struct Viewer {
    pub view: EventLoop,
    /// The source line of the tall row, from 1, and its text.
    pub line: usize,
    pub source: String,
    pub what: String,
    _dir: TempDir,
}

fn words(count: usize) -> String {
    let words: Vec<String> = (0..count).map(|i| format!("w{i:05}")).collect();
    words.join(" ")
}

impl Viewer {
    /// A table whose tall cell holds many words and then `ending`, in the
    /// column of `cell`.
    pub fn new(table: Table, cell: Cell, ending: &str) -> Self {
        let (count, rows) = match table {
            Table::Capped => (4000, 1500),
            Table::Wrapped => (600, 3),
        };
        let tall = format!("{} {ending}", words(count));
        let columns = if cell.followed { 3 } else { 2 };
        let row = |cells: &[&str]| format!("| {} |\n", cells[..columns].join(" | "));
        let tall_row = |first| row(&[first, &tall, "tail"]);
        let (head, first, line) = if cell.header {
            (tall_row("k"), String::new(), 1)
        } else {
            (row(&["k", "wide", "more"]), row(&["a", "first", "one"]), 4)
        };
        let second = if cell.header {
            String::new()
        } else {
            tall_row("b")
        };
        let rule = row(&["--", "--", "--"]);
        let rest = row(&["x", "y", "z"]).repeat(rows);
        let text = format!("{head}{rule}{first}{second}{rest}");
        let what = format!("{table:?}, {cell:?}, ending {ending:?}");
        Self::of(&text, line, table, what)
    }

    /// A viewer on `text`, saved as `doc.md`, whose source line `line` is the
    /// one gone to.
    pub fn of(text: &str, line: usize, table: Table, what: String) -> Self {
        let (mut view, dir) = viewing_file("doc.md", text, SIZE, true);
        if matches!(table, Table::Wrapped) {
            ok(&mut view, "view.wrap", json!({"enabled": true}));
        }
        let source = text.lines().nth(line - 1).unwrap().to_string();
        Self {
            view,
            line,
            source,
            what,
            _dir: dir,
        }
    }

    /// The column, from 1, of the first `needle` on the line.
    pub fn col_of(&self, needle: &str) -> usize {
        let at = self.source.find(needle).unwrap();
        self.source[..at].chars().count() + 1
    }

    /// Goes to the top of the document, at the left.
    pub fn go_top(&mut self) {
        ok(&mut self.view, "view.goto", json!({"target": "top"}));
        ok(&mut self.view, "view.hscroll", json!({"offset": 0}));
    }

    /// The layout line of the cursor.
    pub fn index(&mut self) -> u64 {
        let place = ok(&mut self.view, "view.cursor", json!({}));
        place["index"].as_u64().unwrap()
    }

    /// The layout line that `nav.goto` to column `col` of the line, from the
    /// top, puts the cursor on.
    pub fn gone_to(&mut self, col: usize) -> u64 {
        self.go_top();
        let path = ok(&mut self.view, "doc.info", json!({}))["path"].clone();
        let place = json!({"path": path, "line": self.line, "col": col});
        ok(&mut self.view, "nav.goto", place);
        self.index()
    }

    /// The layout line that a search for `pattern`, from the top, puts the
    /// cursor on.
    pub fn found(&mut self, pattern: &str) -> u64 {
        ok(&mut self.view, "search.clear", json!({}));
        self.go_top();
        ok(
            &mut self.view,
            "search.start",
            json!({ "pattern": pattern }),
        );
        self.index()
    }

    /// Whether the screen row of the cursor shows `word`, at some sideways
    /// scroll.
    pub fn cursor_row_shows(&mut self, word: &str) -> bool {
        let row = 1 + usize::try_from(self.index() - top(&mut self.view)).unwrap();
        let was = info(&mut self.view)["hscroll"].clone();
        let end = ok(&mut self.view, "view.hscroll", json!({"offset": 100_000}));
        let end = end["offset"].as_u64().unwrap();
        let shown = (0..end).step_by(80).chain([end]).any(|offset| {
            ok(&mut self.view, "view.hscroll", json!({ "offset": offset }));
            screen(&mut self.view)[row].contains(word)
        });
        ok(&mut self.view, "view.hscroll", json!({ "offset": was }));
        shown
    }
}

/// The empty cell of a tall row.
#[derive(Debug, Clone, Copy)]
pub enum Empty {
    First,
    /// Another cell follows it.
    Middle,
    Last,
}

/// A place in the empty cell `empty` of a tall row, in the header or the
/// body, shows the row's first line.
#[track_caller]
pub fn an_empty_cell_shows_the_first_line(empty: Empty, header: bool) {
    let tall = words(600);
    let row = match empty {
        Empty::First => format!("|  | {tall} | b | c |"),
        Empty::Middle => format!("| a | {tall} |  | c |"),
        Empty::Last => format!("| a | {tall} | b |  |"),
    };
    let head = "| k | wide | more | last |";
    let rule = "|--|--|--|--|";
    let (text, line, first) = if header {
        (format!("{row}\n{rule}\n{head}\n"), 1, 0)
    } else {
        (format!("{head}\n{rule}\n{row}\n"), 3, 2)
    };
    let what = format!("{empty:?} cell empty, header {header}");
    let mut viewer = Viewer::of(&text, line, Table::Wrapped, what);
    // The second space between the two bars of the empty cell.
    let col = viewer.col_of("|  |") + 2;
    assert_eq!(viewer.gone_to(col), first, "{}", viewer.what);
}
