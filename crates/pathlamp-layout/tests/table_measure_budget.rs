//! A table is measured without being laid out (release 5,
//! table-measured-without-layout, criteria 3 and 4): what measuring it
//! holds hardly grows with its rows, and it takes a small part of the time
//! that laying it out does.
//!
//! The memory is a count of the bytes in use on the test's own thread, the
//! most there are at once while the table is measured. The time is a ratio
//! to that of laying the same table out, both measured in turns.
//!
//! The tables are of five shapes, one for each way a table comes out:
//! natural, shrunk with wrapped cells in every row, scrolled as its columns
//! do not fit, scrolled as its last row would be too tall, which is known
//! only when every row has been looked at, and scrolled with its columns
//! capped, as one cell is very wide.
//!
//! The furthest that `view.hscroll` goes comes from the same measure, by
//! [`heights_pieces`] with the lines not wrapped.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_layout::{
    Glyphs, LayoutOptions, TableStage, heights, heights_pieces, layout, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use std::sync::{Mutex, PoisonError};
use thread_time::thread_time;

/// A global allocator that keeps, per thread, the bytes in use and the most
/// that were in use.
struct Counting;

thread_local! {
    static IN_USE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(bytes: isize) {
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

/// The most bytes in use at once while `work` runs, above those before it.
fn peak_of<T>(work: impl FnOnce() -> T) -> isize {
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    std::hint::black_box(work());
    PEAK.with(Cell::get) - before
}

/// Held by every test that times work, so that they do not run beside one
/// another.
static TIMING: Mutex<()> = Mutex::new(());

/// The text of the cells of a table.
#[derive(Debug, Clone, Copy)]
enum Text {
    /// Printable ASCII.
    Plain,
    /// Words with å, ä and ö.
    Letters,
    /// Emphasis, code and a link in every row.
    Emphasis,
}

const TEXTS: [Text; 3] = [Text::Plain, Text::Letters, Text::Emphasis];

impl Text {
    /// Three words, 17 cells wide in all.
    fn words(self) -> &'static str {
        match self {
            Text::Plain => "alpha betas gamma",
            Text::Letters => "ålpha bätas gömma",
            Text::Emphasis => "*alpha* `betas` [gamma](u)",
        }
    }
}

/// How a table comes out at 80 columns.
#[derive(Debug, Clone, Copy)]
enum Shape {
    Natural,
    Shrunk,
    Scrolled,
    /// Scrolled for the sake of its last row alone.
    Tall,
    /// Scrolled, with a very wide cell in its header.
    Capped,
}

const SHAPES: [Shape; 5] = [
    Shape::Natural,
    Shape::Shrunk,
    Shape::Scrolled,
    Shape::Tall,
    Shape::Capped,
];

/// A markdown table of `rows` rows under its header, all alike but for the
/// last one of a tall table.
fn table(shape: Shape, text: Text, rows: usize) -> Document {
    let words = text.words();
    let row = match shape {
        Shape::Natural | Shape::Tall => format!("| {words} | 2026-12-26 | 12.50 | {words} |\n"),
        Shape::Shrunk => format!("| {words} | 2026-12-26 | 12.50 | {words} {words} {words} |\n"),
        Shape::Scrolled => format!("|{}\n", format!(" {words} | 12.50 |").repeat(5)),
        Shape::Capped => format!("| x | {words} |\n"),
    };
    let columns = row.matches(" |").count();
    let header = match shape {
        Shape::Capped => format!(" name | {} |", [words; 120].join(" ")),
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

fn options() -> LayoutOptions {
    LayoutOptions::default()
}

fn lay_out(document: &Document) -> pathlamp_layout::Layout {
    layout(document, 80, &options(), Glyphs::Unicode)
}

/// That the table of a shape comes out so.
fn assert_comes_out(shape: Shape, document: &Document) {
    let laid = lay_out(document);
    let expected = match shape {
        Shape::Natural => TableStage::Natural,
        Shape::Shrunk => TableStage::ShrinkWrap,
        Shape::Scrolled | Shape::Tall | Shape::Capped => TableStage::Scroll,
    };
    assert_eq!(laid.tables[0].stage, expected, "{shape:?}");
    let rows = document.blocks[0].rows.len();
    let wraps = laid.lines.len() > rows + rows / 2;
    assert_eq!(wraps, matches!(shape, Shape::Shrunk), "{shape:?}");
    let header = laid.tables[0]
        .frozen
        .map_or(0, |frozen| frozen.header_lines);
    assert_eq!(header > 2, matches!(shape, Shape::Capped), "{shape:?}");
}

/// The rows of the shorter table whose memory is measured.
const ROWS: usize = 250;

/// The most bytes that measuring holds for each row more.
const BYTES_PER_ROW: isize = 16;

/// Measuring a table of four times the rows holds at most
/// [`BYTES_PER_ROW`] more for each further row, with every shape and text.
/// `measure` is one of the ways a table is measured, with what `ready` makes
/// of it before.
fn assert_holds_little<T>(
    ready: impl Fn(&Document) -> T,
    measure: impl Fn(&Document, &T) -> usize,
) {
    let mut over = Vec::new();
    for shape in SHAPES {
        for text in TEXTS {
            let (short, long) = (table(shape, text, ROWS), table(shape, text, 4 * ROWS));
            assert_comes_out(shape, &short);
            let tables = [short, long].map(|document| (ready(&document), document));
            let counted = tables.each_ref().map(|(made, table)| measure(table, made));
            assert!(counted[0] > ROWS && counted[1] > 4 * ROWS);
            let peaks = tables
                .each_ref()
                .map(|(made, table)| peak_of(|| measure(table, made)));
            let further = 3 * ROWS as isize;
            let said = format!(
                "{shape:?}, {text:?}: {} bytes for {ROWS} rows, {} for {}, {} for each further row",
                peaks[0],
                peaks[1],
                4 * ROWS,
                (peaks[1] - peaks[0]) / further
            );
            println!("{said}");
            if peaks[1] - peaks[0] > BYTES_PER_ROW * further {
                over.push(said);
            }
        }
    }
    assert!(
        over.is_empty(),
        "measuring holds more than {BYTES_PER_ROW} bytes for each further row:\n{}",
        over.join("\n")
    );
}

#[test]
fn measuring_a_table_holds_at_most_16_bytes_for_each_further_row() {
    assert_holds_little(
        |_| (),
        |document, ()| heights(document, 80, &options(), Glyphs::Unicode).blocks[0].height,
    );
}

/// How `view.hscroll` asks for the widest line: of all pieces, not wrapped.
/// They are there already; what making them holds is in `table_pieces_cost.rs`.
#[test]
fn the_reach_of_a_sideways_scroll_holds_at_most_16_bytes_for_each_further_row() {
    let options = LayoutOptions {
        wrap_lines: false,
        ..options()
    };
    let cut = |document: &Document| pieces_with_tables(document, 80, &options, Glyphs::Unicode);
    assert_holds_little(cut, |document, all| {
        let range = 0..all.len();
        let measured = heights_pieces(document, all, 80, &options, Glyphs::Unicode, range);
        measured.iter().map(|piece| piece.height).sum()
    });
}

/// The rows of the tables whose times are measured.
const TIMED_ROWS: usize = 200;

/// The least number of times longer that laying a table out takes than
/// measuring it does. Measuring by laying out would be once; a plain cell is
/// laid out straight from its text, for some times its measure.
const TIMES: u32 = 3;

/// Measuring a table of `text` takes at most a third of the time of laying
/// it out, in every shape: the fastest of each, in turns.
fn assert_takes_a_third(text: Text) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut over = Vec::new();
    for shape in SHAPES {
        let document = table(shape, text, TIMED_ROWS);
        assert_comes_out(shape, &document);
        let measured = in_turns(
            3,
            || {
                let measure = || heights(&document, 80, &options(), Glyphs::Unicode);
                let (_, measuring) = thread_time(|| std::hint::black_box(measure()));
                let (_, laying) = thread_time(|| std::hint::black_box(lay_out(&document)));
                [measuring, laying]
            },
            |&[measuring, laying]| measuring * TIMES <= laying,
        );
        let (Ok([measuring, laying]) | Err([measuring, laying])) = measured;
        let said = format!(
            "{shape:?}, {text:?}: measured in {measuring:?}, laid out in {laying:?}, {:.1} times",
            laying.as_secs_f64() / measuring.as_secs_f64()
        );
        println!("{said}");
        if measured.is_err() {
            over.push(said);
        }
    }
    assert!(
        over.is_empty(),
        "laying out takes less than {TIMES} times the time of measuring:\n{}",
        over.join("\n")
    );
}

#[test]
fn measuring_a_plain_table_takes_at_most_a_third_of_laying_it_out() {
    assert_takes_a_third(Text::Plain);
}

#[test]
fn measuring_a_table_with_other_letters_takes_at_most_a_third_of_laying_it_out() {
    assert_takes_a_third(Text::Letters);
}

#[test]
fn measuring_a_table_with_emphasis_takes_at_most_a_third_of_laying_it_out() {
    assert_takes_a_third(Text::Emphasis);
}
