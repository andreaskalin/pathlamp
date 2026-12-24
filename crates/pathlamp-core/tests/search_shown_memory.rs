//! A search keeps no full list of its matches (release 2,
//! search-only-what-is-shown): searching a text where every character
//! matches, looking at the matches of a screen, accepting and stepping
//! allocate a small part of what the full list takes, at any time and
//! afterwards. The bytes allocated are counted, so this is the only test
//! of the program.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_core::Session;
use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counting;

fn taken(bytes: usize) {
    let now = LIVE.fetch_add(bytes, Ordering::Relaxed) + bytes;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        taken(layout.size());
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

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The most allocated while `run` ran, and what stayed, over what was
/// allocated before it.
fn allocated(run: impl FnOnce()) -> (usize, usize) {
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    run();
    (
        PEAK.load(Ordering::Relaxed) - before,
        LIVE.load(Ordering::Relaxed).saturating_sub(before),
    )
}

#[test]
fn a_search_allocates_a_small_part_of_what_the_full_list_takes() {
    let source = "    let other = call(a, b, c) + 1;\n".repeat(30_000);
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-shown-memory-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("f.txt");
    std::fs::write(&path, &source).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));

    let text = TextStore::from_bytes(source.as_bytes());
    let matcher = Matcher::new(&Query {
        pattern: ".".into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap();
    let mut list = Vec::new();
    let (_, full) = allocated(|| list = matcher.find(&text));
    assert!(list.len() > 900_000, "the premise");
    drop(list);

    let screen = json!({
        "range": { "start": { "offset": 0 }, "end": { "offset": 720 } },
        "index": false,
    });
    let (peak, kept) = allocated(|| {
        let params = json!({ "pattern": ".", "mode": "regex" });
        call(&mut session, "search.start", params);
        call(&mut session, "search.matches", screen.clone());
        call(&mut session, "search.update", json!({ "pattern": "." }));
        call(&mut session, "search.matches", screen.clone());
        call(&mut session, "search.accept", json!({}));
        call(&mut session, "search.next", json!({}));
        call(&mut session, "search.matches", screen.clone());
    });

    println!("the full list {full}, a search: at most {peak}, kept {kept}");
    assert!(
        peak * 10 < full && kept * 10 < full,
        "the full list {full}, a search: at most {peak}, kept {kept}"
    );
}
