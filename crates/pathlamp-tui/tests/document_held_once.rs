//! A viewer holds the document it shows once (release 5,
//! document-shared-with-the-view, criterion 1): the bytes in use after the
//! opening, a reload and a switch back, beside a session without a view that
//! opened the same file.
//!
//! Counts only, no times: the bytes allocated and not yet freed on all
//! threads, by an allocator of this test program. What a view adds may be
//! half of a copy of the document ([`Sizes::allowed`]): the window that is laid
//! out, the tokens and a copy of the text (`selection::Source`) are within
//! that, a copy of the document is not. The document's own text is shared by
//! its copies, so a copy is its blocks.
//!
//! **Links woven in.** Such a document is there twice in the session itself:
//! as it was opened and with the links, as the detection job wove them. The
//! viewer is held to these two.
//!
//! A worker lets go of what it had a moment after its job is known to have
//! ended, so a count that is over the bound is looked at again for a while:
//! what is held is never under it in between.

mod job_gate_common;
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use job_gate_common::*;
use pathlamp_core::{Document, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::ColorDepth;
use pathlamp_tui::{Client, EventLoop, Viewing};
use serde_json::json;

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
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Held by every test, so that each counts only its own.
static COUNTING: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    COUNTING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn in_use() -> isize {
    IN_USE.load(Ordering::Relaxed)
}

/// The bytes in use, from which [`peak`] is counted.
fn mark() -> isize {
    let used = in_use();
    PEAK.store(used, Ordering::Relaxed);
    used
}

fn peak() -> isize {
    PEAK.load(Ordering::Relaxed)
}

/// How long a count over its bound is looked at again.
const LINGER: Duration = Duration::from_secs(3);

const TABLE: &str = "table.csv";
const LINKED: &str = "linked.md";
const PLAIN: &str = "plain.md";
const SOURCE: &str = "source.rs";
const TEXT: &str = "text.txt";

/// The text of the file `name`, so large that what a view has whatever the
/// file is a small part of its document; `more` ends it with another line.
fn text(name: &str, more: bool) -> String {
    let (lines, line): (usize, fn(usize) -> String) = match name {
        TABLE => (10_000, |i| {
            format!("{i},name {i},Oslo,2026-12-28,{i}.50,kg,open,a note\n")
        }),
        LINKED => (4_000, |i| {
            format!("Words {i} with [a link](away.md) and **more**, see docs/other.md for it.\n\n")
        }),
        PLAIN => (5_000, |i| {
            format!("Words {i} with [a link](away.md) and **more**, and nothing to find.\n\n")
        }),
        SOURCE => (30_000, |i| format!("// words {i}\n")),
        TEXT => (40_000, |i| format!("words {i}\n")),
        _ => unreachable!("{name}"),
    };
    let last = if more { lines + 1 } else { lines };
    (0..last).map(line).collect()
}

struct File {
    name: &'static str,
    path: PathBuf,
    away: PathBuf,
    _tmp: tempfile::TempDir,
}

fn file(name: &'static str) -> File {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-held-once-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    std::fs::create_dir(dir.join(".git")).unwrap();
    std::fs::create_dir(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/other.md"), "# Other\n").unwrap();
    std::fs::write(dir.join("away.md"), "# Away\n").unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text(name, false)).unwrap();
    File {
        name,
        path,
        away: dir.join("away.md"),
        _tmp: tmp,
    }
}

/// What a session without a view takes of a file, in bytes.
struct Sizes {
    /// The document that is open, and beside it, where links are found, the
    /// one with these woven in.
    held: isize,
    /// Of `held`, the document as it was opened.
    opened: isize,
    /// A copy of that.
    plain: isize,
    /// The most in use while it was opened: by a session with a loop, which
    /// has the document of the file's text until a job has parsed it.
    peak: isize,
    /// A copy of the document that a view shows.
    copy: isize,
    /// A copy of its text.
    text: isize,
}

impl Sizes {
    /// The most that a view may add.
    fn allowed(&self) -> isize {
        self.copy / 2
    }

    /// `bytes` in copies of the document.
    fn copies(&self, bytes: isize) -> f64 {
        bytes as f64 / self.copy as f64
    }
}

fn sizes(file: &File) -> Sizes {
    let mut session = session();
    let before = mark();
    let mut run = |method: &str, params| session.dispatch(method, params).unwrap();
    run("doc.open", json!({"path": file.path}));
    let (opened, peak) = (in_use() - before, peak() - before);
    let plain = in_use();
    let copy = session.current_plain().unwrap().clone();
    let copied = in_use() - plain;
    let text = copy.text.text().len() as isize;
    let copied_too = in_use();
    let unparsed = Document::from_text(&*copy.path, copy.text.clone());
    let as_text = match file.name {
        TEXT => 0,
        _ => in_use() - copied_too,
    };
    drop((copy, unparsed));
    let mut sizes = Sizes {
        held: opened,
        opened,
        plain: copied,
        peak: peak + as_text,
        copy: copied,
        text,
    };
    if file.name == LINKED {
        // Without a loop no job runs: the links are found on this thread, and
        // the document with them is made for whoever asks.
        session.dispatch("doc.links", json!({})).unwrap();
        let found = in_use();
        let shown = session.current_document().unwrap();
        assert_eq!(shown.links().count(), 8_000, "written and found");
        sizes.copy = in_use() - found;
        sizes.held = in_use() - before;
        drop(shown);
    }
    // The premise: a copy of the text alone passes, with as much again.
    assert!(4 * sizes.text < sizes.copy, "{}", file.name);
    sizes
}

/// A viewer that shows nothing yet, with the bytes in use before. Its session
/// has its highlighter, which takes some megabytes whatever is highlighted.
fn viewer(mut session: Session) -> (EventLoop, isize) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("small.rs");
    std::fs::write(&path, "// words\n").unwrap();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let job = session.highlight(None, None).unwrap().job;
    session.wait_job(&job, None).unwrap();
    session.dispatch("doc.close", json!({})).unwrap();
    let view = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), SIZE);
    let before = mark();
    (view, before)
}

fn open(view: &mut EventLoop, file: &File) {
    view.open(file.path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    read_whole(view);
}

/// Turns the loop until no job runs and none was started in the last turn.
fn settle_all(view: &mut EventLoop) {
    // Only against waiting for ever: with every allocation counted, a job
    // took over 60 s on a loaded runner.
    let give_up = Instant::now() + Duration::from_secs(300);
    let mut quiet = 0;
    while quiet < 2 {
        let jobs = ok(view, "job.list", json!({}));
        let mut jobs = jobs["jobs"].as_array().unwrap().iter();
        quiet = match jobs.any(|job| job["state"] == "running") {
            true => 0,
            false => quiet + 1,
        };
        assert!(Instant::now() < give_up, "a job never ended");
        std::thread::yield_now();
    }
}

/// Counts what the view adds to `held`, and notes it in `over` when that is
/// more than allowed.
fn check(
    over: &mut Vec<String>,
    (file, sizes): (&File, &Sizes),
    when: &str,
    (before, held): (isize, isize),
) {
    let added = || in_use() - before - held;
    let give_up = Instant::now() + LINGER;
    while added() > sizes.allowed() && Instant::now() < give_up {
        std::thread::sleep(Duration::from_millis(5));
    }
    note(over, (file, sizes), when, added());
}

fn note(over: &mut Vec<String>, (file, sizes): (&File, &Sizes), when: &str, added: isize) {
    let said = format!(
        "{}, {when}: the view adds {added} bytes, {:.2} copies of the document \
         (a copy {}, of the text {:.2} copies)",
        file.name,
        sizes.copies(added),
        sizes.copy,
        sizes.copies(sizes.text),
    );
    println!("{said}");
    if added > sizes.allowed() {
        over.push(said);
    }
}

fn assert_none(over: &[String]) {
    assert!(over.is_empty(), "over half a copy: {over:#?}");
}

/// The viewer after opening `names`, and after a reload with and without a
/// change.
fn after_opening_and_reloads(names: &[&'static str]) {
    let _counting = alone();
    let mut over = Vec::new();
    for name in names {
        let file = file(name);
        let sizes = sizes(&file);
        let (mut view, before) = viewer(session());
        open(&mut view, &file);
        let mut settled = |view: &mut EventLoop, when| {
            settle_all(view);
            check(&mut over, (&file, &sizes), when, (before, sizes.held));
        };
        settled(&mut view, "opened");
        ok(&mut view, "doc.reload", json!({}));
        settled(&mut view, "reloaded as it was");
        std::fs::write(&file.path, text(name, true)).unwrap();
        ok(&mut view, "doc.reload", json!({}));
        settled(&mut view, "reloaded with a change");
    }
    assert_none(&over);
}

/// The view takes the document that the detection job wove as it is.
#[test]
fn a_document_with_links_woven_in_is_not_copied_for_the_view() {
    after_opening_and_reloads(&[LINKED]);
}

/// Until document-shared-with-the-view the view had a copy of its own: some
/// 1.0 to 1.2 copies were added.
#[test]
fn a_document_is_held_once_after_the_opening_and_a_reload() {
    after_opening_and_reloads(&[TABLE, PLAIN, SOURCE, TEXT]);
}

/// Until document-shared-with-the-view also the document with links woven in
/// was copied here, and woven again.
#[test]
fn a_document_is_held_once_after_a_switch_back() {
    let _counting = alone();
    let mut over = Vec::new();
    for name in [TABLE, LINKED, PLAIN, SOURCE, TEXT] {
        let file = file(name);
        let sizes = sizes(&file);
        let (mut view, before) = viewer(session());
        open(&mut view, &file);
        settle_all(&mut view);
        ok(&mut view, "doc.open", json!({"path": file.away}));
        settle_all(&mut view);
        ok(&mut view, "nav.back", json!({}));
        settle_all(&mut view);
        check(&mut over, (&file, &sizes), "back", (before, sizes.held));
    }
    assert_none(&over);
}

/// The jobs are held where they have the document and have done nothing yet:
/// the highlighting, and in markdown the detection of links. Until
/// document-shared-with-the-view each had a copy, and the view one more.
#[test]
fn a_document_is_held_once_while_jobs_run_on_it() {
    let _counting = alone();
    let mut over = Vec::new();
    for (name, jobs) in [(TABLE, 1), (LINKED, 2), (SOURCE, 1), (TEXT, 1)] {
        let file = file(name);
        let mut sizes = sizes(&file);
        // No links are found yet.
        sizes.copy = sizes.plain;
        let gate = Gate::default();
        let mut session = session();
        session.hold_highlighting(gate.hook());
        session.hold_implicit_links(gate.hook());
        let (mut view, before) = viewer(session);
        let come = gate.arrived();
        gate.close();
        open(&mut view, &file);
        gate.wait_arrived(come + jobs);
        check(
            &mut over,
            (&file, &sizes),
            "its jobs held",
            (before, sizes.opened),
        );
        gate.open();
        settle_all(&mut view);
    }
    assert_none(&over);
}

/// The most in use from the opening to the first frame, beside that of
/// `doc.open` alone, which has the document and what it is parsed with. Until
/// document-shared-with-the-view the view, the outline and the highlighting
/// had copies at one time. The job is held, so that what it makes is not in
/// the count.
#[test]
fn opening_takes_little_more_at_the_most_than_reading_does() {
    let _counting = alone();
    let mut over = Vec::new();
    for name in [TABLE, SOURCE, TEXT] {
        let file = file(name);
        let sizes = sizes(&file);
        let gate = Gate::default();
        let mut session = session();
        session.hold_highlighting(gate.hook());
        let (mut view, before) = viewer(session);
        gate.close();
        open(&mut view, &file);
        let added = peak() - before - sizes.peak;
        note(&mut over, (&file, &sizes), "at the most", added);
        gate.open();
        settle_all(&mut view);
    }
    assert_none(&over);
}
