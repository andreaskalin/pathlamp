//! What the first drawing of a large table allocates beside the reading of the
//! file (release 5, document-shared-with-the-view, criterion 2): at most a
//! quarter, on the loop's thread, which has all to do before the first frame.
//! The criterion is of the time in a release build, which nothing here
//! measures; what took that time were three copies of the document (for the
//! view, for the highlighting job and for the outline), some 0.75 of the bytes
//! of the reading each.
//!
//! Counts only, no times: the bytes that the test's own thread allocates in
//! all, freed again or not.

mod job_gate_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use job_gate_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_term::ColorDepth;
use pathlamp_tui::{Client, EventLoop, Viewing};
use serde_json::json;

/// A global allocator that counts, per thread, the bytes allocated.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED.try_with(|bytes| bytes.set(bytes.get() + layout.size()));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes that `work` allocates on this thread.
fn allocated(work: impl FnOnce()) -> usize {
    let before = ALLOCATED.with(Cell::get);
    work();
    ALLOCATED.with(Cell::get) - before
}

const ROWS: usize = 20_000;

/// The first drawing allocates at most what the reading does divided by this.
const PART_OF_READING: usize = 4;

fn table(name: &str) -> String {
    let csv = name.ends_with(".csv");
    let line = |cells: [String; 8]| match csv {
        true => cells.join(",") + "\n",
        false => format!("| {} |\n", cells.join(" | ")),
    };
    let mut text = line(std::array::from_fn(|c| format!("column {c}")));
    if !csv {
        text.push_str(&format!("|{}\n", "---|".repeat(8)));
    }
    for i in 0..ROWS {
        text.push_str(&line(std::array::from_fn(|c| format!("cell {c} {i}"))));
    }
    text
}

#[test]
fn the_first_drawing_of_a_table_allocates_at_most_a_quarter_of_the_reading() {
    let mut over = Vec::new();
    for name in ["table.csv", "table.md"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, table(name)).unwrap();
        let path = path.to_str().unwrap();
        let mut alone = session();
        let reading = allocated(|| {
            alone.dispatch("doc.open", json!({ "path": path })).unwrap();
        });
        let client = Client::new_virtual(caps(ColorDepth::Rgb));
        // Parsed before there is a viewer, which would leave that to a job.
        let mut read = session();
        read.dispatch("doc.open", json!({ "path": path })).unwrap();
        let mut view = EventLoop::new(read, client, SIZE);
        // All there is to do until the first frame is drawn.
        let drawing = allocated(|| {
            view.open(path, Glyphs::Unicode).unwrap();
            view.draw().unwrap();
        });
        assert!(rows(&mut view).iter().any(|row| row.contains("cell 0 1")));
        let said = format!(
            "{name}: read with {reading} bytes, drawn with {drawing}, {:.2} of that",
            drawing as f64 / reading as f64
        );
        println!("{said}");
        if PART_OF_READING * drawing > reading {
            over.push(said);
        }
    }
    assert!(over.is_empty(), "over a quarter of the reading: {over:#?}");
}
