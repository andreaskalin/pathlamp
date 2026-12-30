//! `v` on one line of 1 MB with `.` searched for, wrapping off (release 2,
//! marks-of-a-chopped-long-line): it asks for the match it begins on, not
//! for those of its line. The bytes allocated are counted, so this is the
//! only test of the program.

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

#[test]
fn v_on_an_unwrapped_line_of_a_megabyte_asks_for_one_match() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-column-memory-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("long.md");
    let line = "0123456 ".repeat(131_072);
    std::fs::write(&path, format!("```\n{line}\n```\n")).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    view.draw().unwrap();
    ok(&mut view, "keys.feed", json!({ "keys": "/ . enter" }));

    let mut at = Value::Null;
    let peak = peak_of(|| {
        ok(&mut view, "keys.feed", json!({ "keys": "v" }));
        at = ok(&mut view, "view.column", json!({ "enabled": true }));
    });

    assert_eq!((&at["line"], &at["col"]), (&json!(2), &json!(1)));
    println!("`v` allocated {peak}");
    // The text itself is copied a few times over.
    assert!(peak < 50 * line.len(), "`v` allocated {peak}");
}
