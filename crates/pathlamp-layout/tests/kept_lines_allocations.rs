//! What the lines cost that a window keeps when it slides (release 5,
//! kept-lines-are-moved, criterion 1): a line that is kept makes no
//! allocation of its own, whatever it shows, nor does a cell, a run, a table
//! or a block of code that is kept.
//!
//! Counts only, no times: the allocations of the test's own thread, a block
//! that is grown counted again. A document is compared with one of [`TIMES`]
//! times the lines, or the columns. What is made once for a layout, the lists
//! of its lines and the tables of its position map, is grown some more times
//! then, which [`MOST`] leaves room for.

mod common;
mod picture_common;
mod table_measured_common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, Pieces, layout_pieces, pieces_with_tables};
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use picture_common::{sized, spans};
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use std::ops::Range;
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

/// How many times the lines, or the columns, the larger document has.
const TIMES: usize = 4;

/// The most allocations more for the larger one: a list of [`TIMES`] times
/// the length is grown twice more, and there is room for 16 such lists.
const MOST: usize = 32;

/// The least lines, or cells, more that the larger one keeps, so that one
/// allocation for every fourth of them would be too many.
const LEAST: usize = 4 * MOST;

struct Shown {
    document: Document,
    width: usize,
    options: LayoutOptions,
}

impl Shown {
    fn new(document: Document) -> Shown {
        let options = LayoutOptions::default();
        Shown {
            document,
            width: 60,
            options,
        }
    }

    fn pieces(&self) -> Pieces {
        pieces_with_tables(&self.document, self.width, &self.options, Glyphs::Unicode)
    }
}

/// What a window that slides from the pieces `before` to `after` lets its
/// kept lines cost.
struct Slide {
    lines: usize,
    allocations: usize,
}

/// Lays out the pieces `after` with a layout of `before`. The allocations are
/// those above what the pieces that are new, `fresh`, take alone.
fn slide(shown: &Shown, before: Range<usize>, after: Range<usize>, fresh: Range<usize>) -> Slide {
    let pieces = shown.pieces();
    let made = |window: Range<usize>, previous| {
        let (d, w, o) = (&shown.document, shown.width, &shown.options);
        let start = ALLOCATIONS.with(Cell::get);
        let laid = layout_pieces(d, &pieces, w, o, Glyphs::Unicode, window, previous);
        (laid, ALLOCATIONS.with(Cell::get) - start)
    };
    let previous = made(before.clone(), None).0;
    let (laid, all) = made(after, Some((previous, before)));
    let (alone, new) = match fresh.is_empty() {
        true => (0, 0),
        false => {
            let (alone, new) = made(fresh, None);
            (alone.lines.len(), new)
        }
    };
    Slide {
        lines: laid.lines.len() - alone,
        allocations: all.saturating_sub(new),
    }
}

/// The windows that `shown` is seen through: all of it again, and when it has
/// more than some pieces the middle of it, and one that goes on by a piece,
/// down and up.
fn slides(shown: &Shown) -> Vec<(&'static str, Slide)> {
    let count = shown.pieces().len();
    let mut all = vec![("the same again", slide(shown, 0..count, 0..count, 0..0))];
    if count >= 8 {
        let last = count - 1;
        let middle = count / 8..count - count / 8;
        all.extend([
            ("the middle", slide(shown, 0..count, middle, 0..0)),
            ("a piece down", slide(shown, 0..last, 1..count, last..count)),
            ("a piece up", slide(shown, 1..count, 0..last, 0..1)),
        ]);
    }
    all
}

/// That `large` keeps many more lines than `small` (or, by its `cells` for
/// each line, more cells) for no more allocations.
fn assert_kept_for_nothing(what: &str, small: &Shown, large: &Shown, cells: [usize; 2]) {
    let mut over = Vec::new();
    let (small, large) = (slides(small), slides(large));
    assert_eq!(small.len(), large.len(), "{what}: the windows");
    for ((window, few), (_, many)) in small.into_iter().zip(large) {
        let more = (many.lines * cells[1]).saturating_sub(few.lines * cells[0]);
        assert!(more >= LEAST, "{what}, {window}: only {more} more are kept");
        let said = format!(
            "{what}, {window}: {} allocations for {} kept lines and {} for {}",
            few.allocations, few.lines, many.allocations, many.lines
        );
        println!("{said}");
        if many.allocations > few.allocations + MOST {
            over.push(said);
        }
    }
    assert!(
        over.is_empty(),
        "more than {MOST} allocations more:\n{}",
        over.join("\n")
    );
}

/// [`assert_kept_for_nothing`] of `make` for `size` and [`TIMES`] times that.
fn assert_lines_kept_for_nothing(what: &str, size: usize, make: impl Fn(usize) -> Shown) {
    assert_kept_for_nothing(what, &make(size), &make(TIMES * size), [1, 1]);
}

/// A delimited file, which is cut between its rows.
fn table(columns: usize, rows: usize) -> Shown {
    let cells = ["alpha beta", "12.50", "smörgås", "日本"];
    let cell = |row: usize, c: usize| cells[(row + c) % cells.len()].to_owned();
    let rows: Vec<Vec<String>> = (0..rows)
        .map(|row| (0..columns).map(|c| cell(row, c)).collect())
        .collect();
    Shown::new(delimited_file(&rows))
}

#[test]
fn the_kept_rows_of_a_table_make_no_allocation() {
    assert_lines_kept_for_nothing("rows of 8 columns", 600, |rows| table(8, rows));
}

#[test]
fn the_kept_cells_of_a_table_make_no_allocation() {
    let columns = [8, TIMES * 8];
    let [small, large] = columns.map(|columns| table(columns, 600));
    assert_kept_for_nothing("600 rows of 8 and 32 columns", &small, &large, columns);
}

/// Tables that are not cut, each with an entry of its own in the layout.
#[test]
fn kept_tables_that_are_whole_blocks_make_no_allocation() {
    let one = "| a | b |\n|---|---|\n| [c](d) | `e` |\n\n- | f |\n  |---|\n  | g |\n\n";
    assert_lines_kept_for_nothing("small tables", 100, |count| {
        Shown::new(doc(&one.repeat(count)))
    });
}

fn numbered(md: &str) -> Shown {
    let mut shown = Shown::new(doc(md));
    shown.options.code_line_numbers = true;
    shown
}

#[test]
fn the_kept_lines_of_a_block_of_code_make_no_allocation() {
    assert_lines_kept_for_nothing("a block of code", 400, |lines| {
        numbered(&format!(
            "```rust\n{}```\n",
            "let a = \"å\";\tb();\n".repeat(lines)
        ))
    });
}

/// Each has an entry of its own in the layout, for its line numbers.
#[test]
fn kept_blocks_of_code_make_no_allocation() {
    assert_lines_kept_for_nothing("blocks of code", 100, |count| {
        numbered(&"```rust\nlet a = 1;\nb();\n```\n\n".repeat(count))
    });
}

/// `count` times a sentence with links and formulas, every other formula
/// with a picture within the line, in paragraphs of `each` sentences.
fn sentences(count: usize, each: usize) -> Shown {
    let sentence = "A [link *to* it](u), $x^2$ and `code`, **more** $y$ of <http://a.b>. ";
    let paragraph = format!("{}\n\n", sentence.repeat(each));
    let mut shown = Shown::new(doc(&paragraph.repeat(count / each)));
    let formulas = spans(&shown.document).into_iter().step_by(2);
    shown.options.drawings = formulas.map(|(id, _)| (id, sized(3, 1))).collect();
    shown
}

#[test]
fn the_kept_lines_of_a_paragraph_with_links_and_formulas_make_no_allocation() {
    assert_lines_kept_for_nothing("a paragraph", 400, |count| sentences(count, count));
}

#[test]
fn kept_paragraphs_with_links_and_formulas_make_no_allocation() {
    assert_lines_kept_for_nothing("paragraphs", 400, |count| sentences(count, 4));
}

/// `pieces` pieces of one source line, less some bytes.
fn long_line(pieces: usize, wrap_lines: bool) -> Shown {
    let words = "key\tvalue, smörgås and some words 日本 ";
    let bytes = pieces * pathlamp_layout::PIECE_BYTES;
    let mut shown = Shown::new(text(&words.repeat(bytes / words.len())));
    shown.options.wrap_lines = wrap_lines;
    shown
}

fn text(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

#[test]
fn the_kept_rows_of_a_cut_line_make_no_allocation() {
    assert_lines_kept_for_nothing("a wrapped line", 8, |pieces| long_line(pieces, true));
}

/// A piece is a line, whose units are many.
#[test]
fn the_kept_pieces_of_a_chopped_line_make_no_allocation() {
    assert_lines_kept_for_nothing("a chopped line", 60, |pieces| long_line(pieces, false));
}

/// Each is a block of its own.
#[test]
fn the_kept_lines_of_a_text_make_no_allocation() {
    assert_lines_kept_for_nothing("lines of text", 400, |lines| {
        Shown::new(text(&"\tsome words of text\n".repeat(lines)))
    });
}
