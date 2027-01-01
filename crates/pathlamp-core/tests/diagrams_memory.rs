//! What a document of large diagrams costs to draw for the viewer (release 5,
//! diagrams-take-little-memory): the bytes that stay in the job table, the
//! events and the drawings kept, and what the turn that takes the ended jobs
//! does, which is what a key waits for. The bytes allocated are counted, on
//! all threads.

mod diagrams_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use diagrams_common::{Client, Gate, all_bytes, has, ids, large};

static LIVE: AtomicUsize = AtomicUsize::new(0);
/// All that was ever allocated.
static TAKEN: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        TAKEN.fetch_add(layout.size(), Ordering::Relaxed);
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
fn counting() -> MutexGuard<'static, ()> {
    static COUNTING: Mutex<()> = Mutex::new(());
    COUNTING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

/// The most that the drawings kept of a document take.
const KEPT: usize = 32_000_000;

/// Four diagrams of 11 kB: what stays is what is kept of the drawings, and
/// little beside it.
#[test]
fn what_stays_of_large_diagrams_is_within_the_limit_of_their_drawings() {
    let _counting = counting();
    let mut client = Client::of((0..4).map(large).collect());
    client.on_screen = ids(1, 1);
    let before = live();
    let events = client.session.registry().bus().subscribe("*");
    let drawn = client.finish();
    // With the events that nobody has read yet.
    let stays = live().saturating_sub(before);
    let queued = events.try_iter().count();
    assert!(queued > 0, "the premise");
    assert!(has(&drawn, "b1"), "the one on the screen is drawn");
    println!("four large diagrams: {stays} bytes stay");
    assert!(stays <= 64_000_000, "{stays} bytes stay");
}

/// Six diagrams: the drawings kept are within their limit, the one on the
/// screen among them.
#[test]
fn the_drawings_kept_of_large_diagrams_are_within_their_limit() {
    let _counting = counting();
    let mut client = Client::of((0..6).map(large).collect());
    client.on_screen = ids(6, 6);
    let drawn = client.finish();
    assert!(has(&drawn, "b6"), "the one on the screen is drawn");
    client.assert_right(&drawn);
    let kept = all_bytes(&drawn);
    assert!(kept <= KEPT, "{kept} bytes of drawings are kept");
}

/// The turn that takes in the jobs that have ended copies no rows: it is
/// what a key waits for. Counted in the bytes it allocates, which are what it
/// copies; no worker draws meanwhile.
#[test]
fn the_turn_that_takes_the_ended_jobs_copies_no_rows() {
    let _counting = counting();
    let mut client = Client::of((0..2).map(large).collect());
    // Room for them at once: none is first too narrow.
    client.width = 300;
    let gate = Gate::hold(&mut client.session);
    let events = client.session.registry().bus().subscribe("*");
    client.ask();
    gate.wait_for(2);
    gate.open();
    // Each worker wakes once it has left its answer.
    for _ in 0..2 {
        client.wakes.recv().expect("a worker ends");
    }
    let before = TAKEN.load(Ordering::Relaxed);
    client.session.collect_jobs();
    let (drawn, _) = client.ask();
    let taken = TAKEN.load(Ordering::Relaxed) - before;
    assert_eq!((client.running(), drawn.len()), (0, 2), "the premise");
    println!("the turn allocated {taken} bytes");
    assert!(taken <= 4_000_000, "the turn allocated {taken} bytes");
    drop(events);
}
