//! `pathlamp render` of a file of large diagrams stays within a bound
//! (release 5, diagrams-take-little-memory). The bytes allocated and not yet
//! freed are counted, on all threads. A binary has no library to call, so the
//! module that renders is compiled into the test.

/// What the module takes from the crate it is part of.
mod opening {
    pub const STDIN: &str = "-";
}
#[path = "../src/render.rs"]
#[allow(dead_code)]
mod render;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: as the caller of this function promises.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller of this function promises.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Held by every test, so that each counts only its own.
static COUNTING: Mutex<()> = Mutex::new(());

/// What rendering such a file may hold at once.
const BOUND: usize = 300_000_000;

/// Past this no more is drawn, so that a rendering with no bound does not
/// take the machine's memory in a test.
const STOP: usize = 700_000_000;

/// The diagram of the finding, 11 kB: 50 participants, 900 messages.
fn large(n: usize) -> String {
    let mut text = "```mermaid\nsequenceDiagram\n".to_owned();
    for i in 0..50 {
        text += &format!("participant a{i}\n");
    }
    text += &"a0->>a49:x\n".repeat(900);
    text + &format!("a0->>a1:{n}\n```\n\n")
}

/// Renders `count` large diagrams within the bound: each has its frame, and
/// the first is drawn.
fn assert_rendered_within_the_bound(count: usize) {
    let _counting = COUNTING.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-diagrams-memory-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("large.md");
    std::fs::write(&path, (0..count).map(large).collect::<String>()).unwrap();
    let mut session = Session::new();
    session.hold_drawing(|| {
        let held = LIVE.load(Ordering::Relaxed);
        assert!(held < STOP, "{held} bytes held");
    });
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let rendered =
        render::render_file(&mut session, path.to_str().unwrap(), 80, Glyphs::Unicode).unwrap();
    let peak = PEAK.load(Ordering::Relaxed) - before;
    println!("{count} large diagrams: {peak} bytes at the most");
    assert!(peak <= BOUND, "{peak} bytes at the most");
    let frames = |of: &str| rendered.lines.iter().filter(|l| l.contains(of)).count();
    assert_eq!(frames("┌ mermaid "), count);
    assert!(frames("sequenceDiagram") < count, "none is drawn");
}

#[test]
fn eight_large_diagrams_are_rendered_within_the_bound() {
    assert_rendered_within_the_bound(8);
}

#[test]
fn a_file_of_one_megabyte_of_diagrams_is_rendered_within_the_bound() {
    assert_rendered_within_the_bound(95);
}
