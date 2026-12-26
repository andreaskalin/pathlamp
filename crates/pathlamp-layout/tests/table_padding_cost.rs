//! A table with one very wide cell over many short rows does not cost the
//! cell's width times the rows: the memory it takes to lay it out, and the
//! memory the layout holds, are in proportion to the file.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread. Nothing is said of how padding is represented, or of whether a
//! wide column scrolls or wraps.

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;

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

/// The size of the files, in bytes, or a few less.
const FILE: usize = 16 << 10;

/// `head`, then `row` as often as the file of [`FILE`] bytes has room for.
fn filled(head: String, row: &str) -> String {
    let rows = row.repeat((FILE - head.len()) / row.len());
    head + &rows
}

/// Words of `word` and a space, `bytes` bytes or a few less.
fn words(word: &str, bytes: usize) -> String {
    format!("{word} ").repeat(bytes / (word.len() + 1))
}

/// A header of two columns, `wide` the first, over rows `|x|y`.
fn wide_header(wide: &str, delimiter: &str) -> String {
    filled(format!("|{wide}|b|\n{delimiter}\n"), "|x|y\n")
}

/// Lays `md` out at 80 columns. The layout holds at most 384 bytes for each
/// byte of the file and 512 KiB, 6.8 MB for 16 kB; on the way at most 512
/// for each byte and 1 MiB, 9.4 MB, are in use at once. An ordinary table of
/// short rows holds some 120 bytes for each byte of its file, and a column
/// wrapped or bounded at up to some thousand columns stays below both. A
/// cell of half the file padded in every row takes more than twice the first
/// bound, and four times as much for twice the file.
#[track_caller]
fn assert_in_proportion(md: &str) {
    assert!(md.len() <= FILE, "{} bytes", md.len());
    let document = doc(md);
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    let peak = PEAK.with(Cell::get) - before;
    let held = IN_USE.with(Cell::get) - before;
    assert_eq!(laid.tables.len(), 1, "one table");
    let most_held = (384 * md.len() + (512 << 10)) as isize;
    let most_peak = (512 * md.len() + (1 << 20)) as isize;
    assert!(
        held <= most_held && peak <= most_peak,
        "a file of {} bytes is laid out in {held} bytes (bound {most_held}), \
         with {peak} in use at once (bound {most_peak})",
        md.len()
    );
}

#[test]
fn a_wide_header_cell_over_short_rows() {
    assert_in_proportion(&wide_header(&words("word", FILE / 2), "|-|-|"));
}

#[test]
fn a_wide_cell_in_the_middle_of_the_body() {
    let short = "|x|y\n".repeat(FILE / 2 / 5 / 2);
    let wide = words("word", FILE / 2);
    let head = format!("|a|b|\n|-|-|\n{short}|{wide}|y|\n");
    assert_in_proportion(&filled(head, "|x|y\n"));
}

#[test]
fn several_wide_columns() {
    let wide = words("word", FILE / 8);
    let head = format!("|{wide}|{wide}|{wide}|{wide}|\n|-|-|-|-|\n");
    assert_in_proportion(&filled(head, "|x|y|z|w\n"));
}

/// Two cells wide each, three bytes each.
#[test]
fn a_wide_cell_of_wide_characters() {
    assert_in_proportion(&wide_header(&words("日本語文", FILE / 2), "|-|-|"));
}

/// Right and centre aligned cells have their padding on the left.
#[test]
fn a_wide_cell_in_right_and_centre_aligned_columns() {
    assert_in_proportion(&wide_header(&words("word", FILE / 2), "|--:|:-:|"));
    assert_in_proportion(&wide_header(&words("word", FILE / 2), "|:-:|--:|"));
}

#[test]
fn a_wide_cell_in_a_quote() {
    let wide = words("word", FILE / 2);
    let head = format!("> |{wide}|b|\n> |-|-|\n");
    assert_in_proportion(&filled(head, "> |x|y\n"));
}

#[test]
fn a_wide_cell_in_a_list() {
    let wide = words("word", FILE / 2);
    let head = format!("- |{wide}|b|\n  |-|-|\n");
    assert_in_proportion(&filled(head, "  |x|y\n"));
}
