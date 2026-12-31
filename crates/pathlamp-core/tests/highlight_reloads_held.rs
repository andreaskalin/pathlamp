//! A large source file that is followed is highlighted again after each
//! reload, and the highlighting of the text before is cancelled: what is
//! in use stays a few copies of the document (release 5,
//! highlighting-stops-when-cancelled, criterion 2).
//!
//! Counts only, no times: the bytes allocated and not yet freed on all
//! threads, by an allocator of this test program. Each highlighting job
//! waits before it highlights until the job after it has started, so it
//! is known to be cancelled when it goes on; the test never waits for it.

mod large_again_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use large_again_common::*;

/// A global allocator that keeps the bytes in use and the most that were in
/// use.
struct Counting;

static IN_USE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn count(bytes: isize) {
    let used = IN_USE.fetch_add(bytes, Ordering::Relaxed) + bytes;
    PEAK.fetch_max(used, Ordering::Relaxed);
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// atomics, which neither allocate nor panic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps `alloc`'s contract.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            count(layout.size().cast_signed());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller keeps `dealloc`'s contract.
        unsafe { System.dealloc(pointer, layout) };
        count(-layout.size().cast_signed());
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller keeps `realloc`'s contract.
        let new = unsafe { System.realloc(pointer, layout, size) };
        if !new.is_null() {
            count(size.cast_signed() - layout.size().cast_signed());
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn in_use() -> isize {
    IN_USE.load(Ordering::Relaxed)
}

/// Holds each highlighting job until the next has started, or until all
/// are let go.
#[derive(Default)]
struct Latest {
    /// The jobs that have started, and whether all may go on.
    state: Mutex<(usize, bool)>,
    changed: Condvar,
}

impl Latest {
    fn wait(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        let own = state.0;
        self.changed.notify_all();
        while state.0 == own && !state.1 {
            state = self.changed.wait(state).unwrap();
        }
    }

    fn open(&self) {
        self.state.lock().unwrap().1 = true;
        self.changed.notify_all();
    }

    fn started(&self) -> usize {
        self.state.lock().unwrap().0
    }
}

const RELOADS: usize = 20;

/// How many copies of the document may be in use beyond what the open
/// file and one highlighting of it take: the old one and the new one of
/// a reload, what parsing needs, and the job that is being cancelled.
const COPIES: isize = 8;

#[test]
fn cancelled_highlighting_keeps_a_few_copies_of_the_document() {
    let mut text = source();
    text.push_str(&source().replace("item_", "other_"));
    let (project, path, mut reader) = reading_again("big.rs", &text);
    assert!(
        text.len() > 256 * 1024,
        "read again by a job: {}",
        text.len()
    );

    // A copy: the blocks of the document, and its text.
    let before = in_use();
    let clone = reader.document();
    let copy = in_use() - before + text.len().cast_signed();
    drop(clone);

    // The highlighter and its caches are there from the first job on.
    let lines = text.lines().count();
    let view = lines - 39..lines + 1;
    let first = reader.session.highlight(None, Some(view.clone())).unwrap();
    reader.settle("doc.highlight");
    reader.events("");
    drop(first);

    let latest = Arc::new(Latest::default());
    let hold = Arc::clone(&latest);
    reader.session.hold_highlighting(move || hold.wait());
    let base = in_use();
    PEAK.store(base, Ordering::Relaxed);
    reader.session.highlight(None, Some(view.clone())).unwrap();
    for i in 0..RELOADS {
        project.file("big.rs", &format!("{text}// {i}\n"));
        let old = info(&mut reader, &path);
        reload_begins(&mut reader, &path, &old);
        release_one(&mut reader);
        reader.session.highlight(None, Some(view.clone())).unwrap();
        reader.events("");
    }
    // The last job has started: every one before it was let go.
    while latest.started() <= RELOADS {
        std::thread::yield_now();
    }
    let most = PEAK.load(Ordering::Relaxed) - base;
    latest.open();
    reader.settle("doc.highlight");

    assert_eq!(latest.started(), RELOADS + 1, "a job for each reload");
    println!("a copy is {copy} bytes, the most {most}");
    assert!(
        most <= COPIES * copy,
        "{} copies of the document of {copy} bytes",
        most / copy
    );
}
