//! What it costs to measure a block with a drawing (release 5,
//! diagrams-take-little-memory, criterion 2): its rows are counted and not
//! laid out, in whatever containers it is. The viewer does so on its main loop
//! for each drawing that comes beside the screen.
//!
//! Counts only, no times: the allocations of the test's own thread.

mod common;

use common::doc;
use pathlamp_draw::{Role, Run, TextDrawing};
use pathlamp_layout::{Glyphs, LayoutOptions, heights};
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use std::sync::Arc;

/// A global allocator that counts, per thread, the allocations.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|all| all.set(all.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A drawing of so many `rows`, each of 20 runs.
fn drawing(rows: usize) -> Arc<TextDrawing> {
    let run = |text: &str, role| Run {
        text: text.to_owned(),
        role,
    };
    let pair = vec![run("│ ab ", Role::Node), run("──", Role::Edge)];
    let row = vec![pair; 10].concat();
    Arc::new(TextDrawing {
        rows: vec![row; rows],
        width: 70,
    })
}

#[test]
fn the_rows_of_a_drawing_are_measured_without_being_laid_out() {
    let blocks = [
        ("b1", "```mermaid\na\n```\n"),
        ("b1.1.1", "- ```mermaid\n  a\n  ```\n"),
        ("b1.2", "> said\n>\n> ```mermaid\n> a\n> ```\n"),
    ];
    for (id, text) in blocks {
        let document = doc(text);
        let [few, many] = [100, 1_000].map(|rows| {
            let mut options = LayoutOptions::default();
            options.drawings.insert(id.into(), drawing(rows).into());
            let before = ALLOCATIONS.with(Cell::get);
            let measured = heights(&document, 40, &options, Glyphs::Unicode);
            let allocations = ALLOCATIONS.with(Cell::get) - before;
            assert!(measured.blocks[0].height > rows, "{id}: the premise");
            allocations
        });
        assert!(
            many <= few + 32,
            "{id}: {few} allocations for 100 rows and {many} for 1,000"
        );
    }
}
