//! Laying out a header of very many columns over very many short rows does
//! not cost columns times rows: what is laid out, and the memory it takes to
//! lay it out, are bounded by the file.
//!
//! Counts only, no times: the bytes are those allocated on the test's own
//! thread.

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout};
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

/// A header of as many columns as there are rows `|x`, in `bytes` bytes or
/// a few less.
fn hostile(bytes: usize) -> String {
    let n = bytes / 7;
    format!(
        "{}\n{}\n{}",
        "|h".repeat(n),
        "|-".repeat(n),
        "|x\n".repeat(n)
    )
}

fn lay(doc: &Document) -> Layout {
    layout(doc, 80, &LayoutOptions::default(), Glyphs::Unicode)
}

/// At most `16 * bytes + 200 000` runs and `64 * bytes + 500 000` bytes of
/// text. With every missing cell drawn, the file of 8 kB makes 4.1 million
/// runs and 8 MB of text: twelve and eight times these bounds.
#[test]
fn what_is_laid_out_is_in_proportion_to_the_file() {
    for bytes in [8 << 10, 16 << 10] {
        let md = hostile(bytes);
        let laid = lay(&doc(&md));
        let runs = || laid.lines.iter().flat_map(|line| &line.runs);
        let (count, text) = (runs().count(), runs().map(|r| r.text.len()).sum::<usize>());
        let (most_runs, most_text) = (16 * md.len() + 200_000, 64 * md.len() + 500_000);
        assert!(
            count <= most_runs && text <= most_text,
            "{} bytes were laid out as {count} runs (bound {most_runs}) and {text} bytes \
             of text (bound {most_text})",
            md.len()
        );
    }
}

/// Laying out the file of 8 kB has at most 96 MiB in use at once, also what
/// is built on the way and dropped. With every missing cell it is 717 MB.
#[test]
fn laying_out_takes_bounded_memory() {
    let document = doc(&hostile(8 << 10));
    let before = IN_USE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let laid = lay(&document);
    let peak = PEAK.with(Cell::get) - before;
    assert!(!laid.lines.is_empty());
    assert!(peak <= 96 << 20, "{peak} bytes in use at once");
}
