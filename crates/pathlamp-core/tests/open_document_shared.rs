//! What reads an open document takes the one the session holds, not a copy
//! (release 5, document-shared-with-the-view): the commands, the jobs for
//! highlighting and links, and `Session::current_document` with links woven
//! in.
//!
//! Counts only, no times: the bytes that the calling thread allocates, beside
//! those of one copy of the document. What a command itself has to make for a
//! large document with few headings and links is a small part of that.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// A global allocator that counts, per thread, the bytes allocated.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED.try_with(|bytes| bytes.set(bytes.get() + layout.size()));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What `work` gives, and the bytes that it allocates on this thread.
fn allocated<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATED.with(Cell::get);
    let done = work();
    (done, ALLOCATED.with(Cell::get) - before)
}

struct Project {
    dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Project {
    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }
}

/// A large table, a large markdown file with a heading, a diagram and, with
/// `mention`, the name of a file that is there, and a small file.
fn project(mention: bool) -> Project {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-open-shared-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    std::fs::create_dir(dir.join(".git")).unwrap();
    let rows: String = (0..5_000)
        .map(|i| format!("{i},name {i},Oslo,open\n"))
        .collect();
    std::fs::write(dir.join("table.csv"), rows).unwrap();
    let mention = if mention { "See small.txt.\n\n" } else { "" };
    let words: String = (0..5_000)
        .map(|i| format!("Some *words* {i}.\n\n"))
        .collect();
    let notes = format!("# One\n\n```mermaid\npie\n  \"a\" : 1\n```\n\n{mention}{words}");
    std::fs::write(dir.join("notes.md"), notes).unwrap();
    std::fs::write(dir.join("small.txt"), "small\n").unwrap();
    Project { dir, _tmp: tmp }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The bytes of a copy of the current document.
fn copy_of(session: &Session) -> usize {
    allocated(|| session.current_plain().unwrap().clone()).1
}

/// `session` with a loop, so that links are found by a job.
fn woken(session: &mut Session) -> mpsc::Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

/// A session that shows the markdown file with the link in it that its
/// detection job found.
fn with_links_woven_in(project: &Project) -> Session {
    let mut session = Session::new();
    let woken = woken(&mut session);
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("notes.md")}),
    );
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(Duration::from_secs(60)).unwrap();
    session.collect_jobs();
    assert!(session.current_woven().is_some());
    session
}

/// Without links found the current document is the one that is held.
#[test]
fn the_current_document_without_links_found_is_the_one_held() {
    let project = project(false);
    for name in ["table.csv", "notes.md"] {
        let mut session = Session::new();
        call(
            &mut session,
            "doc.open",
            json!({"path": project.path(name)}),
        );
        let (shown, bytes) = allocated(|| session.current_document().unwrap());
        assert!(std::ptr::eq(&*shown, session.current_plain().unwrap()));
        assert_eq!(bytes, 0, "{name}");
    }
}

/// What copied nothing before either.
#[test]
fn what_is_told_of_a_table_copies_nothing() {
    let project = project(false);
    let path = project.path("table.csv");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    let copy = copy_of(&session);
    for (method, params) in [
        ("doc.info", json!({ "path": path })),
        ("doc.outline", json!({})),
    ] {
        let (_, bytes) = allocated(|| call(&mut session, method, params));
        assert!(20 * bytes < copy, "{method}: {bytes} bytes, a copy {copy}");
    }
}
