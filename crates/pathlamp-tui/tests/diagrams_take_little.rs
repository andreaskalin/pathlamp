//! A small file of diagrams does not take gigabytes in the viewer (release 5,
//! diagrams-take-little-memory). The memory is counted in the bytes allocated
//! and not freed, on all threads; the process has what its allocator keeps
//! besides.

mod draw_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use draw_common::*;
use pathlamp_core::Session;
use pathlamp_core::jobs::State;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
/// All that was ever allocated.
static TAKEN: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// How often this thread has allocated.
    static OWN: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        TAKEN.fetch_add(layout.size(), Ordering::Relaxed);
        let _ = OWN.try_with(|own| own.set(own.get() + 1));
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

/// What a viewer of such a file may hold at once.
const BOUND: usize = 300_000_000;

/// Past this no more is drawn, so that a viewer with no bound does not take
/// the machine's memory in a test.
const STOP: usize = 700_000_000;

/// The diagram of the finding, 11 kB: 50 participants, 900 messages. Another
/// `n` is another diagram.
fn large(n: usize) -> String {
    let mut source = "sequenceDiagram\n".to_owned();
    for i in 0..50 {
        source += &format!("participant a{i}\n");
    }
    source += &"a0->>a49:x\n".repeat(900);
    source + &format!("a0->>a1:{n}\n")
}

fn file_of(count: usize) -> String {
    (0..count).map(|n| fenced(&large(n)) + "\n").collect()
}

/// Turns until no drawing is under way, however long that takes a loaded
/// machine within a quarter of an hour.
fn drawn_all(view: &mut EventLoop) {
    let started = Instant::now();
    let (mut quiet, mut before) = (0, 0);
    while quiet < 2 {
        let late = started.elapsed() > Duration::from_secs(900);
        assert!(!late, "a drawing never ended");
        let jobs = ok(view, "job.list", json!({}));
        let jobs = jobs["jobs"].as_array().unwrap();
        let last = jobs.last().and_then(|job| job["job"].as_str());
        let last: usize = last.map_or(0, |job| job[1..].parse().unwrap());
        let new = std::mem::replace(&mut before, last) != last;
        if new || jobs.iter().any(|job| job["state"] == "running") {
            quiet = 0;
            std::thread::yield_now();
        } else {
            quiet += 1;
        }
    }
}

/// Opens `count` large diagrams and has all drawn that the viewer draws: the
/// most bytes held at once over what was held before.
fn peak_of_viewing(count: usize) -> usize {
    let text = file_of(count);
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let mut v = viewer(
        &text,
        Setup {
            prepare: Some(Box::new(|_, session: &mut Session| {
                session.hold_drawing(|| {
                    let held = LIVE.load(Ordering::Relaxed);
                    assert!(held < STOP, "{held} bytes held");
                });
            })),
            ..Setup::default()
        },
    );
    drawn_all(&mut v.view);
    let peak = PEAK.load(Ordering::Relaxed) - before;
    println!("{count} large diagrams: {peak} bytes at the most");
    // The first one, on the screen, is drawn and not shown as its source.
    let shown = body(&mut v.view).join("\n");
    assert!(shown.contains('┌'), "{shown}");
    assert!(!shown.contains("participant a0"), "{shown}");
    peak
}

#[test]
fn eight_large_diagrams_are_viewed_within_the_bound() {
    let _counting = counting();
    let peak = peak_of_viewing(8);
    assert!(peak <= BOUND, "{peak} bytes at the most");
}

/// 95 diagrams, 1 MB.
#[test]
fn a_file_of_one_megabyte_of_diagrams_is_viewed_within_the_bound() {
    let _counting = counting();
    assert!(file_of(95).len() > 1_000_000, "the premise");
    let peak = peak_of_viewing(95);
    assert!(peak <= BOUND, "{peak} bytes at the most");
}

/// The work of the main loop is counted in its allocations: each row that is
/// laid out makes some hundred.
#[test]
fn a_turn_in_which_drawings_come_beside_the_screen_lays_none_of_them_out() {
    let _counting = counting();
    let text = "words\n\n".repeat(600) + &file_of(4);
    let mut v = held(&text);
    // To the end and back, which has the height of every block measured.
    for notation in ["G", "g", "g"] {
        key(&mut v.view, notation);
    }
    v.gate.open();
    let mut most = 0;
    let is_running = |view: &mut EventLoop| {
        let jobs = view.session_mut().jobs_as_known().into_iter();
        jobs.map(|(.., state)| state)
            .any(|state| state == State::Running)
    };
    while is_running(&mut v.view) {
        let before = OWN.with(Cell::get);
        v.view.turn().unwrap();
        most = most.max(OWN.with(Cell::get) - before);
    }
    println!("{most} allocations in a turn");
    settle(&mut v.view);
    assert!(drawings(&mut v.view).len() >= 4, "the premise");
    assert!(most <= 50_000, "{most} allocations in a turn");
}

/// Once all is drawn that is drawn, a key draws nothing anew: it starts no
/// job and allocates a little only.
#[test]
fn a_key_after_the_drawings_have_come_is_cheap() {
    let _counting = counting();
    let mut v = drawn(&file_of(2));
    let jobs = drawings(&mut v.view);
    let top = body(&mut v.view);
    for notation in ["j", "j", "G", "k", "g", "g"] {
        let before = TAKEN.load(Ordering::Relaxed);
        key(&mut v.view, notation);
        let taken = TAKEN.load(Ordering::Relaxed) - before;
        assert!(taken <= 8_000_000, "{notation} allocated {taken} bytes");
    }
    assert_eq!(body(&mut v.view), top, "the last keys go to the top");
    assert_eq!(drawings(&mut v.view), jobs);
}

/// What a client of the socket is answered to the request `method`.
fn answered(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = channel();
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let line = line.to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    loop {
        if let Ok(line) = answer.try_recv() {
            let response: Value = serde_json::from_str(&line).unwrap();
            assert!(response.get("error").is_none(), "{response}");
            return response["result"].clone();
        }
        view.turn().unwrap();
    }
}

/// A client of the socket asks for a diagram that the viewer's job draws, and
/// for the result of its job once it is done.
#[test]
fn a_socket_client_has_the_rows_of_a_diagram_the_viewer_draws() {
    let _counting = counting();
    let mut v = held("```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n");
    assert_eq!(running(&mut v.view), 1);
    let params = json!({"block": "b1", "width": 76});
    let handle = answered(&mut v.view, "doc.draw", params);
    let job = handle["job"].as_str().unwrap().to_owned();
    v.gate.open();
    settle(&mut v.view);
    let status = answered(&mut v.view, "job.status", json!({"job": job}));
    assert_eq!(status["state"], "done");
    let result = &status["result"];
    assert_eq!(result["rows"].as_array().map(Vec::len), Some(9), "{result}");
    assert_eq!(result["rows"][1][2]["text"], "Alpha");
}
