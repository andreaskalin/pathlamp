//! Shared by the tests of a search hit that is off the screen sideways:
//! documents wider than the screen with [`HITS`] in them, and a viewer that
//! says where on the screen a text is.
//!
//! The viewer is [`WIDTH`] by [`HEIGHT`] cells: the breadcrumbs bar, ten rows
//! of document and the status line or the prompt.
#![allow(dead_code)]

pub use crate::mouse_select_common::*;
use pathlamp_text::{WidthOptions, width_of};
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

pub const WIDTH: u16 = 40;
pub const HEIGHT: u16 = 12;

/// In every document of [`documents`]: far to the right, less far and further
/// down, and at the left edge further down again.
pub const HITS: [&str; 3] = ["HIT1xyz", "HIT2xyz", "HIT3xyz"];

/// What finds them and nothing else.
pub const PATTERN: &str = "HIT.xyz";

/// The columns of a table of [`cells`] that one of its columns takes, with its
/// padding and its bar.
pub const CELL: usize = 10;

/// The columns `text` is drawn in.
pub fn columns(text: &str) -> usize {
    width_of(text, WidthOptions::default())
}

#[derive(Clone)]
pub struct Doc {
    pub name: &'static str,
    pub text: String,
    /// The line of what `view.wrap` stops wrapping, when it wraps at first.
    pub wraps: Option<usize>,
    /// The columns at the left edge that stay when the view scrolls sideways.
    pub frozen: usize,
}

/// 61 rows of 250 cells, each named by its row and column (`r07c012`), but for
/// the [`HITS`].
pub fn cells() -> Vec<Vec<String>> {
    let row = |r: usize| (0..250).map(|c| format!("r{r:02}c{c:03}")).collect();
    let mut cells: Vec<Vec<String>> = (0..=60).map(row).collect();
    for ((row, column), hit) in [(5, 200), (30, 120), (45, 1)].into_iter().zip(HITS) {
        cells[row][column] = hit.to_owned();
    }
    cells
}

pub fn csv(name: &'static str, cells: &[Vec<String>]) -> Doc {
    let rows = cells.iter().map(|row| row.join(",") + "\n");
    Doc {
        name,
        text: rows.collect(),
        wraps: None,
        frozen: CELL,
    }
}

pub fn table(name: &'static str, cells: &[Vec<String>]) -> Doc {
    let mut rows: Vec<String> = cells
        .iter()
        .map(|row| format!("| {} |\n", row.join(" | ")))
        .collect();
    rows.insert(1, format!("|{}\n", "---|".repeat(cells[0].len())));
    Doc {
        text: rows.concat(),
        ..csv(name, cells)
    }
}

/// 60 lines of 300 columns with the [`HITS`].
pub fn long_lines() -> String {
    let mut lines: Vec<String> = (0..60)
        .map(|n| format!("{n:02} {}", "abcdefghi ".repeat(30)))
        .collect();
    for ((line, col), hit) in [(5, 250), (30, 120), (45, 3)].into_iter().zip(HITS) {
        lines[line].replace_range(col..col + hit.len(), hit);
    }
    lines.join("\n") + "\n"
}

/// `text` in lines that are not wrapped.
pub fn chopped(text: &str) -> Doc {
    Doc {
        name: "long.txt",
        text: text.to_owned(),
        wraps: Some(1),
        frozen: 0,
    }
}

/// [`long_lines`] in a code block that does not wrap.
pub fn code() -> Doc {
    Doc {
        name: "code.md",
        text: format!("words\n\n```text\n{}```\n", long_lines()),
        wraps: Some(4),
        frozen: 0,
    }
}

pub fn documents() -> [Doc; 4] {
    [
        csv("wide.csv", &cells()),
        table("wide.md", &cells()),
        chopped(&long_lines()),
        code(),
    ]
}

/// A viewer on a [`Doc`].
pub struct Reader {
    pub view: EventLoop,
    pub doc: Doc,
    _dir: TempDir,
}

impl Doc {
    pub fn open(self) -> Reader {
        let (view, dir) = selecting(&self.text, self.name, WIDTH, HEIGHT);
        let mut reader = Reader::new(view, self, dir);
        if let Some(line) = reader.doc.wraps {
            reader.go_to(line);
            reader.ok("view.wrap", json!({ "enabled": false }));
            reader.go_to(1);
        }
        reader
    }
}

impl Reader {
    /// On a viewer that shows something else yet.
    pub fn new(view: EventLoop, doc: Doc, dir: TempDir) -> Reader {
        Reader {
            view,
            doc,
            _dir: dir,
        }
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    pub fn key(&mut self, notation: &str) {
        key(&mut self.view, notation);
    }

    pub fn go_to(&mut self, line: usize) {
        self.ok("view.goto", json!({ "target": "line", "value": line }));
    }

    /// Scrolls sideways to `offset`, which the document must reach.
    pub fn scroll_to(&mut self, offset: usize) {
        let at = self.ok("view.hscroll", json!({ "offset": offset }));
        assert_eq!(at["offset"], json!(offset), "the premise");
    }

    pub fn search(&mut self, pattern: &str) {
        let params = json!({ "pattern": pattern, "mode": "regex" });
        self.ok("search.start", params);
    }

    /// Opens the search prompt with `open` (`/` or `?`) and types `text`.
    pub fn type_in(&mut self, open: &str, text: &str) {
        self.key(open);
        self.type_more(text);
    }

    pub fn type_more(&mut self, text: &str) {
        let params = json!({ "action": "insert", "text": text });
        self.ok("prompt.edit", params);
    }

    pub fn sideways(&mut self) -> usize {
        usize::try_from(info(&mut self.view)["hscroll"].as_u64().unwrap()).unwrap()
    }

    /// The rows of the document on the screen.
    pub fn body(&mut self) -> Vec<String> {
        let rows = screen(&mut self.view);
        rows[1..rows.len() - 1].to_vec()
    }

    /// The top, the cursor, the sideways scroll and the rows shown.
    pub fn shown(&mut self) -> (Value, Vec<String>) {
        let info = info(&mut self.view);
        let place = json!([info["top"], info["cursor"], info["hscroll"]]);
        (place, self.body())
    }

    /// The column of the screen, from 0, that the first of `text` is in, when
    /// a row shows all of it.
    pub fn column_of(&mut self, text: &str) -> Option<usize> {
        let rows = self.body();
        let row = rows.iter().find_map(|row| row.split_once(text));
        row.map(|(before, _)| columns(before))
    }

    /// Where the session is in the text.
    pub fn at(&mut self) -> usize {
        let at = self.ok("session.info", json!({}))["location"]["pos"]["offset"].as_u64();
        usize::try_from(at.unwrap()).unwrap()
    }

    /// The search is at `hit`, and all of it is on the screen, not at the edge
    /// of what scrolls unless the view is at the left edge of the document.
    #[track_caller]
    pub fn assert_shows(&mut self, hit: &str, what: &str) {
        let what = format!("{}, {what}", self.doc.name);
        let at = self.doc.text.find(hit);
        assert_eq!(Some(self.at()), at, "{what}: the search is at {hit}");
        let column = self.column_of(hit);
        let (sideways, rows) = (self.sideways(), self.body());
        let Some(column) = column else {
            panic!("{what}: {hit} is not on the screen, scrolled to {sideways}: {rows:#?}");
        };
        assert!(
            sideways == 0 || column > self.doc.frozen,
            "{what}: nothing is shown left of {hit}: {rows:#?}"
        );
    }
}
