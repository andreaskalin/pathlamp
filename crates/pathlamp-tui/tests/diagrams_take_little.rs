//! The viewer's keys and its socket with diagrams drawn (release 5,
//! diagrams-take-little-memory). These guards pass before the story.

mod draw_common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, PoisonError};

use draw_common::*;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};

/// All that was ever allocated.
static TAKEN: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TAKEN.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller of this function promises.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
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

/// Once all is drawn that is drawn, a key draws nothing anew: it starts no
/// job and allocates a little only.
#[test]
fn a_key_after_the_drawings_have_come_is_cheap() {
    let _counting = counting();
    let mut v = drawn(&file_of(2));
    let jobs = drawings(&mut v.view);
    for notation in ["j", "j", "G", "k", "g", "j"] {
        let before = TAKEN.load(Ordering::Relaxed);
        key(&mut v.view, notation);
        let taken = TAKEN.load(Ordering::Relaxed) - before;
        assert!(taken <= 8_000_000, "{notation} allocated {taken} bytes");
    }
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
