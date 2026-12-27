//! What a plain cell of a table costs to lay out (release 5,
//! plain-cell-costs-little, criterion 2): at most [`MOST`] allocations for
//! each cell that is one plain span and fits its column.
//!
//! Counts only, no times: the allocations of the test's own thread, a block
//! that is grown counted again. A table is compared with one of [`TIMES`]
//! times the cells, by its rows and by its columns, so that what does not go
//! by the cells is left out. What it lays out is what the viewer does, the
//! pieces of the table with the table planned before.

mod table_measured_common;

use pathlamp_layout::{Glyphs, LayoutOptions, Line, TableStage, layout_pieces, pieces_with_tables};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use table_measured_common::delimited_file;

/// A global allocator that counts, per thread, the allocations.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    let _ = ALLOCATIONS.try_with(|all| all.set(all.get() + 1));
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: AllocLayout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The most allocations for a cell.
const MOST: usize = 10;

/// How many times the cells the larger table has.
const TIMES: usize = 4;

const ROWS: usize = 100;
const COLUMNS: usize = 8;

#[derive(Debug, Clone, Copy)]
enum File {
    Markdown,
    Delimited,
}

/// How a table comes out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Natural,
    /// Shrunk for the sake of its header, whose cells alone are wrapped.
    Shrunk,
    Scrolled,
}

/// The cells of the rows, in turns.
#[derive(Debug, Clone, Copy)]
enum Text {
    Plain,
    /// Words with å, ä and ö.
    Letters,
    Wide,
}

impl Text {
    fn cells(self) -> [&'static str; 4] {
        match self {
            Text::Plain => ["alpha beta", "12.50", "2026-12-27", "x"],
            Text::Letters => ["ålpha bäta", "tolv", "smörgås", "ö"],
            Text::Wide => ["日本", "界", "日本 語", "x"],
        }
    }
}

struct Table {
    document: Document,
    width: usize,
}

fn table(file: File, shape: Shape, text: Text, columns: usize, rows: usize) -> Table {
    let header = match shape {
        Shape::Shrunk => "head words over the column",
        _ => "head",
    };
    let mut all = vec![vec![header.to_owned(); columns]];
    let cells = text.cells();
    all.extend((0..rows).map(|row| {
        let cell = |c: usize| cells[(row + c) % cells.len()].to_owned();
        (0..columns).map(cell).collect::<Vec<_>>()
    }));
    let document = match file {
        File::Delimited => delimited_file(&all),
        File::Markdown => {
            let mut lines: Vec<String> = all
                .iter()
                .map(|row| format!("| {} |\n", row.join(" | ")))
                .collect();
            // Every kind of alignment, in turns.
            let marks = ["---|", ":---|", "---:|", ":---:|"];
            let rule: String = (0..columns).map(|c| marks[c % marks.len()]).collect();
            lines.insert(1, format!("|{rule}\n"));
            parse("t.md", TextStore::from_bytes(lines.concat().as_bytes()))
        }
    };
    let width = match shape {
        Shape::Natural => 20 * columns,
        // The widest cell of a row has 10 cells.
        Shape::Shrunk => 15 * columns,
        Shape::Scrolled => 40,
    };
    Table { document, width }
}

/// The allocations made to lay all of `table` out.
fn allocations(table: &Table, shape: Shape) -> usize {
    let (options, glyphs) = (LayoutOptions::default(), Glyphs::Unicode);
    let Table { document, width } = table;
    let pieces = pieces_with_tables(document, *width, &options, glyphs);
    let before = ALLOCATIONS.with(Cell::get);
    let all = 0..pieces.len();
    let laid = layout_pieces(document, &pieces, *width, &options, glyphs, all, None);
    let made = ALLOCATIONS.with(Cell::get) - before;
    let stage = match shape {
        Shape::Natural => TableStage::Natural,
        Shape::Shrunk => TableStage::ShrinkWrap,
        Shape::Scrolled => TableStage::Scroll,
    };
    assert_eq!(laid.tables[0].stage, stage);
    // One line for each row but a shrunk header, whose cells are wrapped.
    let of_header = |line: &&Line| line.row == Some(0);
    let header = laid.lines.iter().filter(of_header).count();
    assert_eq!(header > 2, shape == Shape::Shrunk, "{header} header lines");
    let rows = document.blocks[0].rows.len() - 1;
    assert_eq!(laid.lines.len() - header, rows, "{shape:?}");
    made
}

#[test]
fn a_plain_cell_that_fits_its_column_takes_at_most_ten_allocations() {
    let mut over = Vec::new();
    for file in [File::Markdown, File::Delimited] {
        for shape in [Shape::Natural, Shape::Shrunk, Shape::Scrolled] {
            for text in [Text::Plain, Text::Letters, Text::Wide] {
                let made =
                    |columns, rows| allocations(&table(file, shape, text, columns, rows), shape);
                let few = made(COLUMNS, ROWS);
                let more = [
                    ("rows", made(COLUMNS, TIMES * ROWS)),
                    ("columns", made(TIMES * COLUMNS, ROWS)),
                ];
                for (what, many) in more {
                    // A header more is some cells that may be wrapped.
                    if (shape, what) == (Shape::Shrunk, "columns") {
                        continue;
                    }
                    let cells = (TIMES - 1) * COLUMNS * (ROWS + usize::from(what == "columns"));
                    let each = (many - few) as f64 / cells as f64;
                    let said = format!(
                        "{file:?}, {shape:?}, {text:?}, {TIMES} times the {what}: {each:.1} a cell"
                    );
                    println!("{said}");
                    if many - few > MOST * cells {
                        over.push(said);
                    }
                }
            }
        }
    }
    assert!(
        over.is_empty(),
        "over {MOST} allocations:\n{}",
        over.join("\n")
    );
}
