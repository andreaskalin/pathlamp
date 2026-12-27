//! Shared by the tests of the colours of formulas in `pathlamp render`
//! (markdown 6, tex-colours-in-render): the program is run both ways, the
//! viewer in a terminal, and what each has drawn is compared cell by cell.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Size};
use vt100::Color;

/// Generous, so a loaded machine does not fail a test; the wait ends as soon
/// as the viewer has drawn its last colour.
const TIMEOUT: Duration = Duration::from_secs(30);

const SIZE: Size = Size { cols: 60, rows: 60 };

/// The first row, on which the viewer may show its cursor, is no formula; the
/// last code has the colours that the viewer draws last.
pub const FORMULAS: &str = "\
start

so $\\alpha + 12$ and $`\\beta = 3`$ in a paragraph, *soft $x^4$* and **loud $y^5$**

# On $\\gamma = 6$ now

## Of $z^7$

to [the $\\delta + 8$ there](a.md)

- item $\\eta - 9$
  1. deep $\\theta = 10$

| $f^2$ | g |
|---|---|
| $P(A\\|B) = 11$ | 漢 $漢 + 12$ |

> quoted $\\iota +
> 13 = \\kappa$ here

$$
\\lambda + 14 = \\frac{a}{b}
$$

```math
\\mu + 15 = 漢^2
```

long $\\nu + 16 + \\nu + 17 + \\nu + 18 + \\nu + 19 + \\nu + 20 + \\nu + 21 = \\xi$ wrapped

Costs $5 or $10 in $HOME:$PATH.

```rust
fn last
```
";

pub const NO_FORMULAS: &str = "\
# Costs $5

It is $5 or $10, *not* `$x$`, in $HOME/bin:$PATH and [US$6](a.md).

| $5 | **b** |
|---|---|
| $HOME | $7 |

```rust
fn f() -> u8 { 1 }
```
";

pub fn fixture(content: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-tex-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    (dir, path)
}

pub fn render(path: &Path, color: &str) -> String {
    let output = crate::common::command(env!("CARGO_BIN_EXE_pathlamp"))
        .args(["--no-query", "render", "--width", &SIZE.cols.to_string()])
        .arg(format!("--color={color}"))
        .arg(path)
        .env("LANG", "C.UTF-8")
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .env_remove("NO_COLOR")
        .env_remove("COLUMNS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// What a cell shows. A blank shows no colour of its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Cell {
    /// Whether it is as `other` but for its text.
    fn looks_as(&self, other: &Cell) -> bool {
        let text = self.text.clone();
        *self
            == Cell {
                text,
                ..other.clone()
            }
    }
}

/// The rows a terminal of [`SIZE`] shows after `output`.
fn rows_of(output: &[u8]) -> Vec<Vec<Cell>> {
    let mut terminal = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    terminal.process(output);
    let screen = terminal.screen();
    let cell = |row, col| {
        let cell = screen.cell(row, col).unwrap();
        let text = cell.contents().trim().to_owned();
        let blank = text.is_empty();
        Cell {
            fg: if blank {
                Color::Default
            } else {
                cell.fgcolor()
            },
            bg: cell.bgcolor(),
            bold: !blank && cell.bold(),
            italic: !blank && cell.italic(),
            underline: cell.underline(),
            text,
        }
    };
    let row = |row| (0..SIZE.cols).map(|col| cell(row, col)).collect();
    (0..SIZE.rows).map(row).collect()
}

pub fn printed(path: &Path, color: &str) -> Vec<Vec<Cell>> {
    rows_of(render(path, color).replace('\n', "\r\n").as_bytes())
}

pub fn text_of(row: &[Cell]) -> String {
    let text = row.iter().map(|cell| match &*cell.text {
        "" => " ",
        text => text,
    });
    text.collect::<String>().trim_end().to_owned()
}

/// The cells of `text`, which has no wide characters, where `rows` first show
/// it, in a row that has `beside` too.
#[track_caller]
pub fn cells_of<'r>(rows: &'r [Vec<Cell>], beside: &str, text: &str) -> &'r [Cell] {
    let row = rows.iter().find(|row| text_of(row).contains(beside));
    let row = row.unwrap_or_else(|| panic!("no row with {beside:?}"));
    let len = text.len();
    let mut starts = 0..=row.len() - len;
    let shows = |at: &usize| {
        let cells = row[*at..*at + len].iter().zip(text.chars());
        cells
            .into_iter()
            .all(|(cell, c)| cell.text == c.to_string().trim())
    };
    let at = starts.find(shows);
    let at = at.unwrap_or_else(|| panic!("no {text:?} in {:?}", text_of(row)));
    &row[at..at + len]
}

/// The rows of the document in the viewer, with all its colours: the last
/// code, `last`, has a keyword in the colour that `render` gives it.
fn viewed(path: &Path, color: &str, last: &str, keyword: &Color) -> Vec<Vec<Cell>> {
    let harness = Harness::spawn(
        env!("CARGO_BIN_EXE_pathlamp"),
        &[&format!("--color={color}"), path.to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    let coloured = |output: &[u8]| {
        let rows = rows_of(output);
        let row = rows.iter().find(|row| text_of(row).contains(last));
        row.is_some_and(|row| row.iter().any(|cell| cell.fg == *keyword))
    };
    let output = harness.wait_for_output(coloured, TIMEOUT).unwrap();
    // Without the breadcrumbs and the status line.
    let mut rows = rows_of(&output);
    rows.pop();
    rows.remove(0);
    rows
}

/// `render` shows each cell of `text` as the viewer does, but for the first
/// row, where the viewer's cursor is.
#[track_caller]
pub fn assert_as_viewed(text: &str, color: &str, last: &str) {
    let (_dir, path) = fixture(text);
    let printed = printed(&path, color);
    let keyword = &cells_of(&printed, last, "fn")[0].fg;
    assert_ne!(*keyword, Color::Default, "the premise");
    let viewed = viewed(&path, color, last, keyword);
    let mut cells = 0;
    let mut differ: Vec<(usize, Cell, Cell)> = Vec::new();
    for (n, (printed, viewed)) in printed.iter().zip(&viewed).enumerate() {
        assert_eq!(text_of(printed), text_of(viewed), "row {n}");
        if n == 0 {
            continue;
        }
        let pairs = printed.iter().zip(viewed);
        for (printed, viewed) in pairs.filter(|(printed, viewed)| printed != viewed) {
            cells += 1;
            match differ.last_mut() {
                Some((row, p, v)) if *row == n && p.looks_as(printed) && v.looks_as(viewed) => {
                    p.text.push_str(&printed.text);
                    v.text.push_str(&viewed.text);
                }
                _ => differ.push((n, printed.clone(), viewed.clone())),
            }
        }
    }
    let differ: Vec<_> = differ
        .iter()
        .map(|(row, printed, viewed)| format!("{row}: printed {printed:?}\n    viewed {viewed:?}"))
        .collect();
    let rows: Vec<_> = viewed.iter().map(|row| text_of(row)).collect();
    assert!(
        differ.is_empty(),
        "{cells} cells differ in {color}:\n{}\n{rows:#?}",
        differ.join("\n"),
    );
}
