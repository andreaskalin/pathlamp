//! Shared by the tests of a click that leaves the view where it is: the texts
//! with a line taller than the screen, the view some way down in it, and a
//! click on each row of the screen with what must hold after it.
//!
//! The viewer is 40 columns by 12 rows: 10 rows of the document, rows 2 to
//! 11 of the screen.

use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

pub use crate::mouse_common::*;
pub use crate::mouse_select_common::highlight;

pub const WIDTH: u16 = 40;
pub const HEIGHT: u16 = 12;
/// How far down the view is scrolled from the top of the document.
const DOWN: u64 = 25;
/// The columns clicked on every row: the left edge (the margin, when there
/// is one), in words and between them, and the right edge.
const COLS: [u16; 6] = [1, 4, 12, 17, 23, WIDTH];

/// `count` words `w00000`, `w00001` and on.
pub fn words(count: usize) -> String {
    let words: Vec<String> = (0..count).map(|i| format!("w{i:05}")).collect();
    words.join(" ")
}

/// A file with a source line taller than the screen.
pub struct Text {
    pub name: &'static str,
    pub text: String,
    /// The source line that is tall.
    pub line: u64,
    /// Whether its table is made to wrap to the screen.
    pub wrapped: bool,
}

pub fn texts() -> Vec<Text> {
    let text = |name, text, line, wrapped| Text {
        name,
        text,
        line,
        wrapped,
    };
    let table = |count, rows| {
        format!(
            "| k | wide |\n|--|--|\n| a | first |\n| b | {} |\n{}",
            words(count),
            "| x | y |\n".repeat(rows)
        )
    };
    vec![
        text(
            "long.txt",
            format!("first\n{}\nlast\n", words(600)),
            2,
            false,
        ),
        text(
            "paragraph.md",
            format!("first\n\n{}\n\nlast\n", words(600)),
            3,
            false,
        ),
        text("wrapped.md", table(600, 3), 4, true),
        // So many short rows that the columns are capped.
        text("capped.md", table(4000, 1500), 4, false),
    ]
}

impl Text {
    /// A viewer on the text, with the column cursor on or off and line
    /// numbers in the margin or not.
    pub fn view(&self, column: bool, numbers: bool) -> (EventLoop, TempDir) {
        let size = Size {
            width: WIDTH,
            height: HEIGHT,
        };
        let (mut view, dir) = viewing_file(self.name, &self.text, size, true);
        set_numbers(&mut view, numbers);
        if self.wrapped {
            ok(&mut view, "view.wrap", json!({"enabled": true}));
        }
        ok(&mut view, "view.column", json!({ "enabled": column }));
        (view, dir)
    }
}

pub fn set_numbers(view: &mut EventLoop, numbers: bool) {
    let setting = json!({"name": "view.line_numbers", "value": numbers});
    ok(view, "config.set", setting);
}

/// Puts the top of the view `down` lines below the top of the document.
pub fn scrolled(view: &mut EventLoop, down: u64) {
    ok(view, "view.goto", json!({"target": "top"}));
    // The cursor keeps its margin, so the top may need some steps more.
    for _ in 0..4 {
        let count = down - top(view);
        ok(view, "view.scroll", json!({"unit": "line", "count": count}));
        if top(view) == down {
            return;
        }
    }
    panic!("the top is {}, not {down}", top(view));
}

/// The rows of the document as drawn.
pub fn document_rows(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

fn cursor_place(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

/// The rows of the screen, from 1, drawn in the style of the cursor's line.
/// The words are plain, so only that line is bold.
fn bold_rows(view: &EventLoop, x: u16, height: u16) -> Vec<u16> {
    (2..height)
        .filter(|row| {
            let style = view.front_end().style_at(x - 1, row - 1);
            style.is_some_and(|style| style.bold)
        })
        .collect()
}

/// What a click on the cell (`col`, `row`), which shows source line `line`,
/// must do: the screen stays, and the cursor is on the row and the line
/// clicked. With the column cursor on, it is on the character clicked, or
/// where the cell shows none of a word, on one of that row.
pub fn check_cell(
    view: &mut EventLoop,
    (col, row): (u16, u16),
    line: u64,
    column: bool,
) -> Result<(), String> {
    let before = (top(view), document_rows(view));
    let shown = before.1[usize::from(row - 2)].clone();
    let cell = shown.chars().nth(usize::from(col - 1));
    let under = source_offset(view.view_mut(), col, row);

    click(view, col, row);

    let what = format!("cell ({col}, {row}) of {shown:?}");
    let after = (top(view), document_rows(view));
    if after != before {
        return Err(format!(
            "{what}: the view moved from top {} to top {}: {:#?}",
            before.0, after.0, after.1
        ));
    }
    let place = cursor_place(view);
    let index = before.0 + u64::from(row - 2);
    if place["index"] != index || place["line"] != line {
        return Err(format!(
            "{what}: the cursor is on {place}, not on layout line {index} of line {line}"
        ));
    }
    if column {
        let size = view.view_mut().size().unwrap();
        let cells = highlight(view, size.width, size.height);
        if cells.is_empty() || cells.iter().any(|cell| cell.1 != row) {
            return Err(format!("{what}: reversed cells {cells:?}"));
        }
        if cell.is_some_and(char::is_alphanumeric) {
            let on = place["offset"].as_u64();
            if on != under.map(|offset| offset as u64) || !cells.contains(&(col, row)) {
                return Err(format!(
                    "{what}: the column cursor is at {on:?}, not {under:?}: {cells:?}"
                ));
            }
        }
    } else {
        // A cell of the text: right of the margin and of a table's first
        // column.
        let size = view.view_mut().size().unwrap();
        let bold = bold_rows(view, size.width / 2, size.height);
        if bold != [row] {
            return Err(format!("{what}: the rows drawn as the cursor's: {bold:?}"));
        }
    }
    Ok(())
}

/// A click on every row of the screen, in several columns, with the view some
/// way down in the tall line.
pub fn every_row_is_clicked(column: bool, numbers: bool) {
    let mut failures = Vec::new();
    for text in texts() {
        let (mut view, _dir) = text.view(column, numbers);
        'rows: for row in 2..HEIGHT {
            for col in COLS {
                scrolled(&mut view, DOWN);
                if let Err(why) = check_cell(&mut view, (col, row), text.line, column) {
                    failures.push(format!(
                        "{}, column {column}, numbers {numbers}: {why}",
                        text.name
                    ));
                    // One failure of a text says enough.
                    break 'rows;
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The short lines of [`short_lines`], clicked on the two rows at each edge
/// of the screen, where the margin of the cursor is.
pub fn edge_rows_of_short_lines_are_clicked(column: bool) {
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let (mut view, _dir) = viewing_file("short.txt", &short_lines(), size, true);
    ok(&mut view, "view.column", json!({ "enabled": column }));
    let mut failures = Vec::new();
    for row in [2, 3, HEIGHT - 2, HEIGHT - 1] {
        scrolled(&mut view, DOWN);
        let line = DOWN + u64::from(row - 2) + 1;
        if let Err(why) = check_cell(&mut view, (3, row), line, column) {
            failures.push(why);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn short_lines() -> String {
    (0..100).map(|i| format!("w{i:05}\n")).collect()
}

/// A click somewhere in a tall line of a random text.
#[derive(Debug, Clone)]
pub struct Clicked {
    kind: usize,
    words: Vec<String>,
    size: (u16, u16),
    down: u64,
    row: u16,
    col: u16,
    numbers: bool,
}

pub fn clicked() -> impl Strategy<Value = Clicked> {
    let word = prop_oneof![
        6 => "[a-z]{1,9}",
        1 => Just("é".to_string()),
        1 => "[a-z]{20,30}",
    ];
    (
        0..3_usize,
        (24..60_u16, 6..16_u16),
        5..12_u64,
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        any::<bool>(),
    )
        .prop_flat_map(move |(kind, size, down, row, col, numbers)| {
            let rows = usize::from(size.1 - 2);
            let (row, col) = (row.index(rows), col.index(usize::from(size.0)));
            // Words enough that the line is taller than the scroll into it
            // and the screen below that: a word takes two cells at least,
            // its blank among them, and a row holds the width and the blank
            // it is wrapped at at most.
            let lines = usize::try_from(down).unwrap() + rows + 3;
            let least = lines * usize::from(size.0 + 1) / 2 + 1;
            let words = prop::collection::vec(word.clone(), least..least + 50);
            words.prop_map(move |words| Clicked {
                kind,
                words,
                size,
                down,
                row: 2 + u16::try_from(row).unwrap(),
                col: 1 + u16::try_from(col).unwrap(),
                numbers,
            })
        })
}

pub fn property_config() -> ProptestConfig {
    ProptestConfig {
        cases: 32,
        failure_persistence: None,
        max_shrink_iters: 64,
        ..ProptestConfig::default()
    }
}

impl Clicked {
    pub fn check(&self, column: bool) -> Result<(), TestCaseError> {
        // A table wraps only when its longest word fits the column it is in:
        // there the words are cut to what a screen of this width has for it.
        let longest = match self.kind {
            2 => usize::from(self.size.0) - 10,
            _ => usize::MAX,
        };
        let cut = |word: &String| word.chars().take(longest).collect::<String>();
        let words: Vec<String> = self.words.iter().map(cut).collect();
        let words = words.join(" ");
        let (name, text, line) = match self.kind {
            0 => ("long.txt", format!("first\n{words}\nlast\n"), 2),
            1 => ("paragraph.md", format!("first\n\n{words}\n\nlast\n"), 3),
            _ => (
                "table.md",
                format!("| k | wide |\n|--|--|\n| a | first |\n| b | {words} |\n| c | last |\n"),
                4,
            ),
        };
        let size = Size {
            width: self.size.0,
            height: self.size.1,
        };
        let (mut view, _dir) = viewing_file(name, &text, size, true);
        set_numbers(&mut view, self.numbers);
        if self.kind == 2 {
            ok(&mut view, "view.wrap", json!({"enabled": true}));
        }
        ok(&mut view, "view.column", json!({ "enabled": column }));
        scrolled(&mut view, self.down);
        check_cell(&mut view, (self.col, self.row), line, column)
            .map_err(|why| TestCaseError::fail(format!("{name}: {why}")))
    }
}
