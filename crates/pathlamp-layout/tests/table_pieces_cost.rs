//! What the pieces of a table cost (release 5, table-rows-as-pieces,
//! criterion 3): laying one of them out, or measuring it, allocates the same
//! in a table of N rows and in one of 8N, and to make them holds little for
//! each row.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread. The rows of a table are all alike, and so are its pieces but for
//! the first and the last.

use pathlamp_layout::{
    Glyphs, LayoutOptions, Pieces, TableStage, heights_pieces, layout_pieces, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;

/// A global allocator that keeps, per thread, the bytes allocated in all,
/// the bytes in use and the most that were in use.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<isize> = const { Cell::new(0) };
    static IN_USE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(bytes: isize) {
    let _ = ALLOCATED.try_with(|all| all.set(all.get() + bytes.max(0)));
    let _ = IN_USE.try_with(|used| {
        used.set(used.get() + bytes);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(used.get())));
    });
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// const-initialised thread locals without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const WIDTH: usize = 80;
const GLYPHS: Glyphs = Glyphs::Unicode;

/// How a table comes out at [`WIDTH`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Natural,
    /// Shrunk, with wrapped cells in every row.
    Shrunk,
    Scrolled,
    /// Scrolled for the sake of its last row alone.
    Tall,
    /// Scrolled and capped, with a very wide cell in its header.
    Capped,
}

const SHAPES: [Shape; 5] = [
    Shape::Natural,
    Shape::Shrunk,
    Shape::Scrolled,
    Shape::Tall,
    Shape::Capped,
];

/// The rows of the shorter table: some pieces of every shape.
const ROWS: usize = 1_200;

/// How many times the rows the longer one has.
const TIMES: usize = 8;

/// A table of `rows` rows under its header, all alike but for the last one
/// of a tall table.
fn table(shape: Shape, rows: usize) -> Document {
    let words = "alpha betas gamma";
    let row = match shape {
        Shape::Natural | Shape::Tall => format!("| {words} | 2026-12-26 | 12.50 | {words} |\n"),
        Shape::Shrunk => format!("| {words} | 2026-12-26 | 12.50 | {words} {words} {words} |\n"),
        Shape::Scrolled => format!("|{}\n", format!(" {words} | 12.50 |").repeat(5)),
        Shape::Capped => format!("| x | {words} |\n"),
    };
    let columns = row.matches(" |").count();
    let header = match shape {
        Shape::Capped => format!(" name | {} |", [words; 140].join(" ")),
        _ => " name |".repeat(columns),
    };
    let mut md = format!("|{header}\n|{}\n", "---|".repeat(columns));
    md.push_str(&row.repeat(rows - 1));
    match shape {
        Shape::Tall => md.push_str(&format!("| a | b | c | {} |\n", [words; 20].join(" "))),
        _ => md.push_str(&row),
    }
    let document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert_eq!(document.blocks.len(), 1);
    assert_eq!(document.blocks[0].rows.len(), rows + 1);
    document
}

fn cut(document: &Document) -> Pieces {
    pieces_with_tables(document, WIDTH, &LayoutOptions::default(), GLYPHS)
}

/// The pieces that the longer table has at least: 9,601 rows of two cells.
const FEWEST: usize = 38;

/// What the work on the piece in the middle of the table allocates.
#[derive(Debug, Clone, Copy)]
struct Work {
    laid_out: isize,
    measured: isize,
}

fn work_in_the_middle(shape: Shape, rows: usize) -> (Work, usize, usize) {
    let (document, options) = (table(shape, rows), LayoutOptions::default());
    let pieces = cut(&document);
    let middle = pieces.len() / 2;
    let window = middle..middle + 1;
    let allocated = || ALLOCATED.with(Cell::get);
    let before = allocated();
    let laid = layout_pieces(
        &document,
        &pieces,
        WIDTH,
        &options,
        GLYPHS,
        window.clone(),
        None,
    );
    let between = allocated();
    let measured = heights_pieces(&document, &pieces, WIDTH, &options, GLYPHS, window);
    let work = Work {
        laid_out: between - before,
        measured: allocated() - between,
    };
    assert_eq!(measured[0].height, laid.lines.len());
    let table = &laid.tables[0];
    assert_eq!(
        table.stage,
        match shape {
            Shape::Natural => TableStage::Natural,
            Shape::Shrunk => TableStage::ShrinkWrap,
            Shape::Scrolled | Shape::Tall | Shape::Capped => TableStage::Scroll,
        },
        "{shape:?}"
    );
    (work, table.width, pieces.len())
}

/// Within a tenth, both ways.
fn alike(a: isize, b: isize) -> bool {
    10 * a.max(b) <= 11 * a.min(b)
}

/// The check of one kind of work for every shape.
fn assert_the_same(what: &str, of: impl Fn(Work) -> isize) {
    let mut over = Vec::new();
    for shape in SHAPES {
        let (short, width, _) = work_in_the_middle(shape, ROWS);
        let (long, same_width, pieces) = work_in_the_middle(shape, TIMES * ROWS);
        // Or the rows would not be drawn alike.
        assert_eq!(width, same_width, "{shape:?}");
        let (short, long) = (of(short), of(long));
        let said = format!(
            "{shape:?}: {short} bytes in {ROWS} rows, {long} in {}, of {pieces} pieces",
            TIMES * ROWS
        );
        println!("{said}");
        if !alike(short, long) || pieces < FEWEST {
            over.push(said);
        }
    }
    assert!(
        over.is_empty(),
        "{what} the piece in the middle of a table does not allocate the same, \
         within a tenth, or it is not cut into {FEWEST} pieces:\n{}",
        over.join("\n")
    );
}

#[test]
fn laying_out_a_piece_allocates_the_same_in_a_table_of_eight_times_the_rows() {
    assert_the_same("laying out", |work| work.laid_out);
}

#[test]
fn measuring_a_piece_allocates_the_same_in_a_table_of_eight_times_the_rows() {
    assert_the_same("measuring", |work| work.measured);
}

/// The most bytes in use for each row more.
const BYTES_PER_ROW: isize = 16;

/// The most bytes in use for each piece more: some words, twice over as a
/// list that grows takes up to twice its length.
const BYTES_PER_PIECE: isize = 128;

/// To make the pieces has, at once, at most [`BYTES_PER_ROW`] in use for each
/// further row and [`BYTES_PER_PIECE`] for each further piece, and afterwards
/// those of the pieces only.
#[test]
fn making_the_pieces_holds_little_for_each_row() {
    let mut over = Vec::new();
    for shape in SHAPES {
        let made = |rows| {
            let document = table(shape, rows);
            let before = IN_USE.with(Cell::get);
            PEAK.with(|peak| peak.set(before));
            let pieces = cut(&document);
            let peak = PEAK.with(Cell::get) - before;
            let held = IN_USE.with(Cell::get) - before;
            (peak, held, pieces.len() as isize)
        };
        let (short, long) = (made(ROWS), made(TIMES * ROWS));
        let (peak, held, pieces) = (long.0 - short.0, long.1 - short.1, long.2 - short.2);
        let rows = ((TIMES - 1) * ROWS) as isize;
        let said = format!(
            "{shape:?}: {peak} bytes more at once and {held} held, for {rows} rows \
             and {pieces} pieces more"
        );
        println!("{said}");
        let for_pieces = BYTES_PER_PIECE * pieces;
        if pieces < 7 || peak > BYTES_PER_ROW * rows + for_pieces || held > for_pieces {
            over.push(said);
        }
    }
    assert!(
        over.is_empty(),
        "at most {BYTES_PER_ROW} bytes for each row and {BYTES_PER_PIECE} for each piece, \
         of which there are seven more or more:\n{}",
        over.join("\n")
    );
}
