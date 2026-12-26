//! A CSV file with one very wide field over short records does not cost the
//! field's width times the records to lay out.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread.

use pathlamp_core::Session;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::Document;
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

/// At most 384 bytes held for each byte of the file and 512 KiB, and 512 for
/// each and 1 MiB in use at once: the bounds of a markdown table, which the
/// tests of the layout explain.
#[test]
fn a_wide_field_over_short_records_takes_bounded_memory() {
    let head = format!("{},b\n", "word ".repeat(1_600));
    let text = head.clone() + &"x,y\n".repeat(((16 << 10) - head.len()) / 4);
    assert!(text.len() <= 16 << 10, "{} bytes", text.len());
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-padded-csv-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("wide.csv");
    std::fs::write(&path, &text).unwrap();
    let mut parsed = Session::new()
        .dispatch("doc.parse", serde_json::json!({ "path": path }))
        .unwrap();
    let document: Document = serde_json::from_value(parsed["document"].take()).unwrap();
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    let peak = PEAK.with(Cell::get) - before;
    let held = IN_USE.with(Cell::get) - before;
    assert_eq!(laid.tables.len(), 1, "one table");
    let most_held = (384 * text.len() + (512 << 10)) as isize;
    let most_peak = (512 * text.len() + (1 << 20)) as isize;
    assert!(
        held <= most_held && peak <= most_peak,
        "a file of {} bytes is laid out in {held} bytes (bound {most_held}), \
         with {peak} in use at once (bound {most_peak})",
        text.len()
    );
}
