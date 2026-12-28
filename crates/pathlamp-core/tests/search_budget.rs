//! `search.tree` within its budget: the result cap, the time to the
//! first batch, the memory a search holds, and how soon a cancelled
//! search lets its worker go. The searches run over a generated tree (a
//! `.git`, ten directories of small files, each with its matching
//! lines). The tests of this binary run one at a time, as some of them
//! time or measure the whole process.
//!
//! **Memory** is counted by this binary's global allocator, a wrapper of
//! `System` that keeps the bytes outstanding and their peak: Rust has
//! no portable allocator statistics, and only this binary needs them.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use pathlamp_command::{Event, code};
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(60);

/// The pattern every generated matching line holds.
const PATTERN: &str = "needle";

/// The bytes allocated and not yet freed, and their peak.
static OUTSTANDING: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// `System`, counting.
struct Counting;

fn allocated(bytes: usize) {
    let now = OUTSTANDING.fetch_add(bytes, Ordering::SeqCst) + bytes;
    PEAK.fetch_max(now, Ordering::SeqCst);
}

fn freed(bytes: usize) {
    OUTSTANDING.fetch_sub(bytes, Ordering::SeqCst);
}

// SAFETY: every call is passed on to `System` unchanged; the counters
// only observe it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            allocated(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            allocated(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        freed(layout.size());
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, layout, size) };
        if !q.is_null() {
            allocated(size);
            freed(layout.size());
        }
        q
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Holds the tests of this binary to one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A generated project, removed on drop: `files` files in ten
/// directories, each a few lines of which `matches` hold the pattern.
struct Tree {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Tree {
    fn new(files: usize, matches: usize) -> Tree {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-search-budget-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join(".git")).unwrap();
        for d in 0..10 {
            fs::create_dir_all(dir.join(format!("d{d}"))).unwrap();
        }
        for n in 0..files {
            let mut text = format!("// file {n}\nfn f{n}() {{}}\n");
            for m in 0..matches {
                text.push_str(&format!("let {PATTERN}_{m} = {n};\n"));
            }
            text.push_str("// end\n");
            fs::write(dir.join(format!("d{}/f{n:05}.rs", n % 10)), text).unwrap();
        }
        Tree {
            root: fs::canonicalize(dir).unwrap(),
            _temp: temp,
        }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Starts `search.tree` for the pattern over `tree` and returns its
/// job's id.
fn start(session: &mut Session, tree: &Tree) -> String {
    let handle = call(
        session,
        "search.tree",
        json!({"pattern": PATTERN, "path": tree.path().to_string_lossy()}),
    );
    handle_job(&handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned()
}

/// The lines of the current document's text.
fn lines(session: &mut Session) -> Vec<String> {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

fn set_cap(session: &mut Session, cap: u64) {
    call(
        session,
        "config.set",
        json!({"name": "search.result_cap", "value": cap}),
    );
}

#[test]
fn a_search_beyond_the_default_cap_stops_at_5000_and_says_so() {
    let _serial = serial();
    let tree = Tree::new(600, 10);
    let mut session = Session::new();
    let finished = session.registry().bus().subscribe("search.finished");
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], true);
    assert_eq!(result["matches"], 5_000);
    let listed: u64 = result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["matches"].as_u64().unwrap())
        .sum();
    assert_eq!(listed, 5_000);
    let event = finished.recv_timeout(TIMEOUT).expect("search.finished");
    assert_eq!(event.data["state"], "done");
    assert_eq!(event.data["result"], result);
    let lines = lines(&mut session);
    assert_eq!(
        lines.last().unwrap(),
        "not listed: more than 5000 matches",
        "{:?}",
        &lines[lines.len().saturating_sub(3)..]
    );
    assert_eq!(lines.iter().filter(|l| l.starts_with("  ")).count(), 5_000);
}

#[test]
fn with_the_cap_set_to_10_a_search_stops_at_10_and_reads_no_further() {
    let _serial = serial();
    let tree = Tree::new(600, 10);
    let mut session = Session::new();
    set_cap(&mut session, 10);
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], true);
    assert_eq!(result["matches"], 10);
    // The first file holds the ten; the second the eleventh, where the
    // walk stops.
    assert_eq!(result["searched"], 2);
    assert_eq!(
        lines(&mut session).last().unwrap(),
        "not listed: more than 10 matches"
    );
}

#[test]
fn a_search_whose_matches_fill_the_cap_exactly_is_not_capped() {
    let _serial = serial();
    let tree = Tree::new(1, 10);
    let mut session = Session::new();
    set_cap(&mut session, 10);
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], false);
    assert_eq!(result["matches"], 10);
    let lines = lines(&mut session);
    assert!(
        !lines.iter().any(|l| l.starts_with("not listed")),
        "{lines:?}"
    );
}

#[test]
fn the_result_cap_is_5000_by_default_and_refuses_0() {
    let _serial = serial();
    let mut session = Session::new();
    let cap = call(
        &mut session,
        "config.get",
        json!({"name": "search.result_cap"}),
    );
    assert_eq!(cap, 5_000);
    let error = session
        .dispatch(
            "config.set",
            json!({"name": "search.result_cap", "value": 0}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

/// A session whose job waker reports on the returned receiver, and
/// whose worker threads report on the other when they end.
fn with_loop() -> (Session, Receiver<()>, Receiver<ThreadId>) {
    /// Reports the end of the thread it lives on.
    struct Ends(Sender<ThreadId>);
    impl Drop for Ends {
        fn drop(&mut self) {
            let _ = self.0.send(thread::current().id());
        }
    }
    thread_local! {
        static ENDS: RefCell<Option<Ends>> = const { RefCell::new(None) };
    }
    let mut session = Session::new();
    let (woken, wakes) = mpsc::channel();
    let (end, ended) = mpsc::channel();
    let end = Mutex::new(end);
    session.set_job_waker(move || {
        ENDS.with(|ends| {
            ends.borrow_mut()
                .get_or_insert_with(|| Ends(end.lock().unwrap().clone()));
        });
        let _ = woken.send(());
    });
    (session, wakes, ended)
}

/// Collects the jobs each time the worker wakes the loop, handing every
/// event of `events` to `seen`, until `seen` says it has had enough.
fn run_loop(
    session: &mut Session,
    wakes: &Receiver<()>,
    events: &Receiver<Event>,
    mut seen: impl FnMut(&Event) -> bool,
) {
    loop {
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker wakes the loop");
        session.collect_jobs();
        for event in events.try_iter() {
            if seen(&event) {
                return;
            }
        }
    }
}

/// Runs a search of `tree` in a session with a loop until it finishes.
fn search_to_the_end(session: &mut Session, wakes: &Receiver<()>, tree: &Tree) -> Value {
    let events = session.registry().bus().subscribe("search.*");
    let job = start(session, tree);
    let mut result = Value::Null;
    run_loop(session, wakes, &events, |event| {
        let done = event.name == "search.finished" && event.data["job"] == job.as_str();
        if done {
            result = event.data["result"].clone();
        }
        done
    });
    result
}

#[test]
fn the_first_batch_of_a_search_of_10000_files_arrives_within_a_second() {
    let _serial = serial();
    let tree = Tree::new(10_000, 1);
    // A busy machine can make any one search slow: the fastest of some
    // counts.
    let round = || {
        let (mut session, wakes, _) = with_loop();
        let events = session.registry().bus().subscribe("search.*");
        let called = Instant::now();
        let job = start(&mut session, &tree);
        let mut first = None;
        run_loop(&mut session, &wakes, &events, |event| {
            if event.name == "search.progressed" && first.is_none() {
                first = Some(called.elapsed());
            }
            event.name == "search.finished"
        });
        let first = first.unwrap_or_else(|| panic!("no search.progressed of {job}"));
        println!(
            "search.tree: first batch after {} ms on 10000 files",
            first.as_millis()
        );
        [first]
    };
    in_turns(1, round, |&[first]| first < Duration::from_secs(1))
        .unwrap_or_else(|[first]| panic!("the first batch after {first:?}"));
}

/// The peak of the bytes outstanding, above those outstanding before,
/// during a search of `files` files of `matches` matching lines each,
/// with the cap `cap`; and the search's result.
fn peak_of_a_search(files: usize, matches: usize, cap: Option<u64>) -> (usize, Value) {
    let tree = Tree::new(files, matches);
    let (mut session, wakes, _) = with_loop();
    if let Some(cap) = cap {
        set_cap(&mut session, cap);
    }
    let before = OUTSTANDING.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let result = search_to_the_end(&mut session, &wakes, &tree);
    (PEAK.load(Ordering::SeqCst) - before, result)
}

const MIB: usize = 1 << 20;

/// What a search may hold of the generated tree with every one of its
/// 10 000 matches listed. Measured on 2026-10-19: 68 MiB, nearly all of
/// it the results document (about 2 KiB a line) while it is rebuilt
/// beside the one it replaces; a walk without a match holds 300 KiB.
const CEILING: usize = 96 * MIB;

#[test]
fn a_search_of_10000_files_listing_every_match_stays_under_a_fixed_ceiling() {
    let _serial = serial();
    let (peak, result) = peak_of_a_search(10_000, 1, Some(10_000));
    println!("search.tree: peak {} KiB on 10000 files", peak / 1024);
    assert_eq!(result["matches"], 10_000);
    assert_eq!(result["capped"], false);
    assert!(peak < CEILING, "{} MiB", peak / MIB);
}

#[test]
fn ten_times_the_matches_per_file_does_not_raise_the_peak_in_proportion() {
    let _serial = serial();
    let (one, result) = peak_of_a_search(10_000, 1, None);
    assert_eq!(result["capped"], true);
    let (ten, result) = peak_of_a_search(10_000, 10, None);
    assert_eq!(result["capped"], true);
    println!(
        "search.tree: peak {} KiB with 1 match per file, {} KiB with 10",
        one / 1024,
        ten / 1024
    );
    // What is held is bounded by the cap, not by the matches the tree
    // holds: ten times as many does not even double it.
    assert!(ten < 2 * one, "{one} then {ten}");
}

#[test]
fn a_cancelled_search_publishes_no_more_progress_and_its_worker_ends_within_200_ms() {
    let _serial = serial();
    let tree = Tree::new(10_000, 1);
    let bound = Duration::from_millis(200);
    // As above, the fastest of some rounds.
    let round = || {
        let (mut session, wakes, ended) = with_loop();
        // The worker waits at a gate after it has reported matches, so
        // that it has not ended when the search is cancelled. The gate
        // also opens when its sender is dropped.
        let (gate, gated) = mpsc::channel::<()>();
        let gated = Mutex::new(gated);
        session.hold_tree_search(move || {
            let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
        });
        let events = session.registry().bus().subscribe("search.*");
        let job = start(&mut session, &tree);
        run_loop(&mut session, &wakes, &events, |event| {
            event.name == "search.progressed"
        });
        let cancelled = Instant::now();
        call(&mut session, "job.cancel", json!({ "job": job }));
        assert_eq!(
            call(&mut session, "job.status", json!({ "job": job }))["state"],
            "cancelled"
        );
        drop(gate);
        ended.recv_timeout(TIMEOUT).expect("the worker thread ends");
        let took = cancelled.elapsed();
        session.collect_jobs();
        // `job.cancel` collects what was reported before it cancels: what is
        // published after the job's `search.finished` is what may not be.
        let after: Vec<String> = events
            .try_iter()
            .skip_while(|event| event.name != "search.finished")
            .map(|event| format!("{} {}", event.name, event.data["state"]))
            .collect();
        assert_eq!(after, ["search.finished \"cancelled\""]);
        [took]
    };
    in_turns(1, round, |&[took]| took < bound)
        .unwrap_or_else(|[took]| panic!("the worker ended {took:?} after the cancel"));
}
