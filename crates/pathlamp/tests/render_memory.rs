//! The memory that `pathlamp render` of a CSV file takes: little more than
//! the file's document (release 5, table-rows-as-pieces, criterion 5).
//!
//! What is counted are the bytes allocated and not yet freed, on all threads,
//! by an allocator of this test, so the numbers are the same on every machine
//! with words of one size; the memory of a process also has what its
//! allocator keeps. A binary has no library to call, so the module that
//! renders is compiled into the test.

/// What the module takes from the crate it is part of.
mod opening {
    pub const STDIN: &str = "-";
}
#[path = "../src/render.rs"]
#[allow(dead_code)]
mod render;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{ColorDepth, Overrides, detect};
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, PoisonError};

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

/// Held by every test, so that each counts only its own.
static COUNTING: Mutex<()> = Mutex::new(());

fn in_use() -> isize {
    IN_USE.load(Ordering::Relaxed)
}

/// What `work` gives, and the most bytes in use at once while it runs, above
/// those before it.
fn peak_of<T>(work: impl FnOnce() -> T) -> (T, isize) {
    let before = in_use();
    PEAK.store(before, Ordering::Relaxed);
    let done = work();
    (done, PEAK.load(Ordering::Relaxed) - before)
}

/// The records of the file, some 1 MB.
const RECORDS: usize = 20_000;

/// An ordinary CSV file: eight columns, some 50 bytes a record.
fn csv() -> String {
    let mut text = "id,name,city,date,amount,unit,state,note\n".to_owned();
    for i in 0..RECORDS {
        let (day, cents) = (i % 28 + 1, i % 100);
        writeln!(
            text,
            "{i},name {i},Västerås,2026-12-{day:02},{i}.{cents:02},kg,open,a note"
        )
        .unwrap();
    }
    text
}

/// The bytes that the document of the file at `path` takes.
fn document_bytes(path: &Path) -> isize {
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let before = in_use();
    let document = session.current_document().unwrap().into_owned();
    let bytes = in_use() - before;
    assert_eq!(document.blocks[0].rows.len(), RECORDS + 1);
    bytes
}

/// Renders the CSV file with `render`, which gives the lines, in at most 1.5
/// times the memory of its document.
fn assert_little_more_than_the_document(
    render: impl FnOnce(&mut Session, &str) -> Result<Vec<String>, pathlamp_command::Error>,
) {
    let _counting = COUNTING.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-memory-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("ordinary.csv");
    let text = csv();
    std::fs::write(&path, &text).unwrap();
    let document = document_bytes(&path);
    let mut session = Session::new();
    let (lines, peak) = peak_of(|| render(&mut session, path.to_str().unwrap()));
    // The header, the divider, the records.
    assert_eq!(lines.unwrap().len(), RECORDS + 2);
    let times = peak as f64 / document as f64;
    let said = format!(
        "a file of {} bytes, its document {document} bytes, rendered with {peak} \
         in use at once: {times:.2} times the document",
        text.len()
    );
    println!("{said}");
    assert!(times <= 1.5, "{said}, more than 1.5");
}

#[test]
fn a_csv_file_is_rendered_plain_in_little_more_than_its_document() {
    assert_little_more_than_the_document(|session, path| {
        render::render_file(session, path, 80, Glyphs::Unicode).map(|rendered| rendered.lines)
    });
}

#[test]
fn a_csv_file_is_rendered_in_colour_in_little_more_than_its_document() {
    let terminal = |name: &str| match name {
        "TERM" => Some("xterm-kitty".to_owned()),
        "COLORTERM" => Some("truecolor".to_owned()),
        _ => None,
    };
    let caps = detect(&terminal, &Overrides::default()).caps;
    assert_eq!(caps.color, ColorDepth::Rgb);
    assert_little_more_than_the_document(|session, path| {
        render::render_file_styled(session, path, 80, Glyphs::Unicode, &caps)
            .map(|rendered| rendered.lines)
    });
}
