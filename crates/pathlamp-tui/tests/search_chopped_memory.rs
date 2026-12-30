//! With wrapping off, a `.` typed into `/` on one line of 1 MB allocates a
//! small part of what the full list of its matches takes (release 2,
//! marks-of-a-chopped-long-line): a plain file's line, laid out in pieces
//! of 16 KiB of which the screen has ten, and the line of a code block,
//! which is one row. The bytes allocated are counted, so this is the only
//! test of the program.

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use whole_file::read_whole;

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

/// The most allocated while `run` ran, over what was allocated before it.
fn peak_of(run: impl FnOnce()) -> usize {
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    run();
    PEAK.load(Ordering::Relaxed) - before
}

const WIDTH: u16 = 60;
const HEIGHT: u16 = 12;

/// The most `.` may allocate: the full list divided by this.
const PART: usize = 20;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// What the full list of `.` in `path` takes: every match, without their
/// places in the list.
fn full_list(path: &std::path::Path) -> usize {
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    session
        .dispatch("search.start", json!({ "pattern": ".", "mode": "regex" }))
        .unwrap();
    session.dispatch("search.accept", json!({})).unwrap();
    let mut found = Value::Null;
    let every = json!({
        "range": { "start": { "offset": 0 }, "end": { "offset": 1 << 20 } },
        "index": false,
    });
    let full = peak_of(|| found = session.dispatch("search.matches", every).unwrap());
    assert_eq!(found["matches"].as_array().unwrap().len(), 1 << 20);
    full
}

/// Types `.` into an empty `/` where `view` is, whose row `y` starts with
/// `first`, and returns the most allocated for the key and its frame.
fn typed_a_dot(view: &mut EventLoop, y: u16, first: &str) -> usize {
    ok(view, "keys.feed", json!({ "keys": "/" }));
    view.draw().unwrap();
    let peak = peak_of(|| {
        ok(view, "keys.feed", json!({ "keys": "." }));
        view.draw().unwrap();
    });
    let screen = ok(view, "view.render", json!({}));
    let row = screen["lines"][usize::from(y)].as_str().unwrap();
    assert!(row.starts_with(first), "the premise: {row:?}");
    let marked = (0..WIDTH)
        .filter(|&x| {
            let style = view.front_end().style_at(x, y);
            style.is_some_and(|style| style.reverse)
        })
        .count();
    assert!(marked >= usize::from(WIDTH) - 2, "{marked} cells marked");
    ok(view, "keys.feed", json!({ "keys": "esc" }));
    peak
}

fn viewer(path: &std::path::Path) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    view
}

#[test]
fn a_dot_on_a_chopped_long_line_allocates_a_small_part_of_what_the_full_list_takes() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-memory-")
        .tempdir()
        .unwrap();
    // The number of every eight bytes, so that a row says where it is.
    let line: String = (0..131_072).map(|i| format!("{i:07} ")).collect();
    let plain = tmp.path().join("long.txt");
    std::fs::write(&plain, &line).unwrap();
    let code = tmp.path().join("long.md");
    std::fs::write(&code, format!("```\n{line}\n```\n")).unwrap();
    let full = full_list(&plain);

    let mut view = viewer(&plain);
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    view.draw().unwrap();
    let start = typed_a_dot(&mut view, 1, "0000000 0000001 ");
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 8193 }));
    let at = ok(&mut view, "view.hscroll", json!({ "offset": 8192 }));
    assert_eq!(at["offset"], 8192, "the premise");
    view.draw().unwrap();
    let middle = typed_a_dot(&mut view, 1, "0001024 0001025 ");
    drop(view);

    let mut view = viewer(&code);
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    view.draw().unwrap();
    // Row 1 is the top of the frame.
    let block = typed_a_dot(&mut view, 2, "│ 0000000 0000001 ");

    println!(
        "the full list {full}, `.` from the start {start}, in the middle {middle}, \
         in the code block {block}"
    );
    assert!(
        [start, middle, block].iter().all(|peak| peak * PART < full),
        "the full list {full}, `.` from the start {start}, in the middle {middle}, \
         in the code block {block}"
    );
}
