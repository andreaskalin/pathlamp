//! What the first drawing of a large table takes in memory (release 5,
//! large-tables-open, criterion 4): 32 bytes for each row and a constant,
//! beside the document and its text, which the view has before it lays
//! anything out. It took some thousand bytes a row.
//!
//! Counts only, no times: the bytes in use on the test's own thread, and the
//! most of them, from a client being attached to a view that has the document
//! until its first frame is drawn.

mod mouse_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use mouse_common::file;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::view::render;
use pathlamp_tui::{Size, ViewState};
use serde_json::json;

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
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

/// The rows of the smaller table, some windows long.
const ROWS: usize = 1_500;

/// How many times the rows the larger one has.
const TIMES: usize = 8;

/// The most bytes a row adds.
const FOR_EACH_ROW: isize = 32;

/// The most that the window and the frame take, whatever the table: the rows
/// near the screen laid out, a few pieces of them.
const CONSTANT: isize = 8 * 1024 * 1024;

fn table(csv: bool, wide: bool, rows: usize) -> String {
    let columns = if wide { 8 } else { 3 };
    let line = |cells: Vec<String>| match csv {
        true => cells.join(",") + "\n",
        false => format!("| {} |\n", cells.join(" | ")),
    };
    let mut text = line((0..columns).map(|c| format!("head {c}")).collect());
    if !csv {
        text.push_str(&format!("|{}\n", "---|".repeat(columns)));
    }
    for i in 0..rows {
        text.push_str(&line(
            (0..columns).map(|c| format!("words {c} {i}")).collect(),
        ));
    }
    text
}

/// The bytes that the first drawing leaves in use, and the most it had.
fn first_drawing(csv: bool, wide: bool, rows: usize) -> [isize; 2] {
    let name = if csv { "table.csv" } else { "table.md" };
    let (_dir, path) = file(name, &table(csv, wide, rows));
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let parsed = session.dispatch("doc.parse", json!({ "path": path }));
    let view = session.state_mut::<ViewState>().unwrap();
    view.open(parsed.unwrap(), Glyphs::Unicode).unwrap();
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    view.attach(SIZE);
    let frame = render(view, SIZE);
    let most = PEAK.with(Cell::get) - before;
    drop(frame);
    [IN_USE.with(Cell::get) - before, most]
}

#[test]
fn the_first_drawing_takes_little_for_each_row() {
    let mut over = Vec::new();
    for (csv, wide) in [(true, true), (true, false), (false, true), (false, false)] {
        let [few, many] = [ROWS, TIMES * ROWS].map(|rows| first_drawing(csv, wide, rows));
        let more = (TIMES - 1) * ROWS;
        for (what, few, many) in [("kept", few[0], many[0]), ("at most", few[1], many[1])] {
            let each = (many - few) / more as isize;
            let said = format!(
                "csv {csv}, wide {wide}, {what}: {few} bytes for {ROWS} rows, {many} for {}, \
                 {each} for each row more",
                TIMES * ROWS
            );
            println!("{said}");
            if each > FOR_EACH_ROW || few > CONSTANT + FOR_EACH_ROW * ROWS as isize {
                over.push(said);
            }
        }
    }
    assert!(over.is_empty(), "over {FOR_EACH_ROW} for each: {over:#?}");
}
