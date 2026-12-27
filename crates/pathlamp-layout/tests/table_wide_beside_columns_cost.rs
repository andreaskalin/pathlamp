//! A small delimited file with one wide field beside very many short ones,
//! over records of one field, takes memory in proportion to its size (release
//! 5, wide-cell-beside-many-columns, criteria 1 and 3): where the wide cell is
//! wrapped, every further line has an empty cell for each of the columns.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread.

mod table_measured_common;

use pathlamp_layout::{Glyphs, LayoutOptions, layout, layout_pieces, pieces_with_tables};
use pathlamp_model::Document;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use table_measured_common::sparse_delimited_file;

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

/// The eighths of a file that are its wide field and its short ones; the rest
/// is records.
#[derive(Debug, Clone, Copy)]
struct Shares {
    wide: usize,
    short: usize,
}

/// Mostly the wide field, over as much of short ones as of records.
const MOSTLY_WIDE: Shares = Shares { wide: 6, short: 1 };

/// About as much of each.
const EVEN: Shares = Shares { wide: 3, short: 3 };

const MOSTLY_SHORT: Shares = Shares { wide: 1, short: 6 };

/// A file of `kilobytes` or a few bytes less: words, then fields `a`, over
/// records `x`. So many fields are missing that the records are not filled up.
fn file(shares: Shares, kilobytes: usize) -> Document {
    let eighth = (kilobytes << 10) / 8;
    let mut header = vec!["word ".repeat(shares.wide * eighth / 5)];
    header.extend(vec!["a".to_owned(); shares.short * eighth / 2]);
    let mut rows = vec![header];
    let records = (8 - shares.wide - shares.short) * eighth / 2;
    rows.extend(vec![vec!["x".to_owned()]; records]);
    sparse_delimited_file(&rows)
}

fn size(document: &Document) -> isize {
    document.text.text().len() as isize
}

#[derive(Debug, Clone, Copy)]
struct Memory {
    /// The bytes that the layout holds.
    held: isize,
    /// The most in use at once to make it.
    peak: isize,
}

fn memory<T>(lay_out: impl FnOnce() -> T) -> Memory {
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let laid = lay_out();
    let held = IN_USE.with(Cell::get) - before;
    let peak = PEAK.with(Cell::get) - before;
    drop(laid);
    Memory { held, peak }
}

/// The whole table laid out.
fn whole(document: &Document) -> Memory {
    memory(|| layout(document, 80, &LayoutOptions::default(), Glyphs::Unicode))
}

/// The first piece alone, as the viewer and `render` lay it out: the header is
/// in it.
fn first_piece(document: &Document) -> Memory {
    let (options, glyphs) = (LayoutOptions::default(), Glyphs::Unicode);
    let pieces = pieces_with_tables(document, 80, &options, glyphs);
    assert!(pieces.len() > 1, "the table is not cut");
    memory(|| layout_pieces(document, &pieces, 80, &options, glyphs, 0..1, None))
}

/// The bounds that `table_padding_cost.rs` has for its shapes, on this one.
#[test]
fn a_file_of_16_kb_is_within_the_bounds_of_any_wide_cell() {
    let mut over = Vec::new();
    for shares in [MOSTLY_WIDE, EVEN, MOSTLY_SHORT] {
        let document = file(shares, 16);
        let (size, memory) = (size(&document), whole(&document));
        let said = format!("{shares:?}: {memory:?} for {size} bytes");
        println!("{said}");
        if memory.held > 384 * size + (512 << 10) || memory.peak > 512 * size + (1 << 20) {
            over.push(said);
        }
    }
    assert!(over.is_empty(), "over the bounds:\n{}", over.join("\n"));
}

#[test]
fn twice_the_file_takes_at_most_two_and_a_half_times_the_memory() {
    let mut over = Vec::new();
    for shares in [MOSTLY_WIDE, EVEN] {
        let held = [64, 128, 256].map(|kilobytes| whole(&file(shares, kilobytes)).held);
        println!("{shares:?}: {held:?} bytes");
        for two in held.windows(2) {
            if 2 * two[1] > 5 * two[0] {
                let times = two[1] as f64 / two[0] as f64;
                over.push(format!("{shares:?}: {two:?} bytes, {times:.2} times"));
            }
        }
    }
    assert!(over.is_empty(), "over 2.5 times:\n{}", over.join("\n"));
}

/// Checks that a layout holds at most `most` bytes for each byte of a file of
/// each of the shares and sizes in `files`, whole and its first piece.
#[track_caller]
fn assert_held(files: &[(Shares, usize)], most: isize) {
    let mut over = Vec::new();
    for &(shares, kilobytes) in files {
        let document = file(shares, kilobytes);
        let ways = [
            ("whole", whole(&document)),
            ("first piece", first_piece(&document)),
        ];
        for (what, Memory { held, .. }) in ways {
            let each = held / size(&document);
            let said = format!("{shares:?}, {kilobytes} kB, {what}: {held} bytes, {each} a byte");
            println!("{said}");
            if held > most * size(&document) {
                over.push(said);
            }
        }
    }
    assert!(over.is_empty(), "over {most} a byte:\n{}", over.join("\n"));
}

#[test]
fn a_mostly_wide_field_holds_at_most_256_bytes_for_each_byte() {
    assert_held(&[64, 128, 256].map(|size| (MOSTLY_WIDE, size)), 256);
}

/// A field or a record of one character takes some 330 bytes for each of its
/// two bytes in any table, so a file of many cannot hold 256: twice that.
#[test]
fn as_many_short_fields_or_more_hold_at_most_512_bytes_for_each_byte() {
    let files = [EVEN, MOSTLY_SHORT].map(|shares| [64, 128].map(|size| (shares, size)));
    assert_held(files.as_flattened(), 512);
}
