//! `dir.preview` through `Session::dispatch`, on a throwaway directory:
//! the parsed first screen of the entry under the cursor, as a job that
//! ends with `dir.finished`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_command::code;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// `sub/` (`a.txt`, `b.txt`), `blob.dat` (holds a NUL), `notes.md`
/// (a heading and two paragraphs) and `pic.png` (640×480).
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-preview-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("sub/a.txt"), "a\n").unwrap();
    fs::write(base.join("sub/b.txt"), "b\n").unwrap();
    fs::write(base.join("blob.dat"), b"bin\0ary\n").unwrap();
    fs::write(base.join("notes.md"), NOTES).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(640u32.to_be_bytes());
    png.extend(480u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0]);
    fs::write(base.join("pic.png"), png).unwrap();
    (temp, base)
}

const NOTES: &str = "# Notes\n\nThe first paragraph.\n\nThe second paragraph.\n";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with `base` open as a directory and no preview delay.
fn opened(base: &PathBuf) -> Session {
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_delay", "value": 0}),
    );
    call(&mut session, "dir.open", json!({"path": base}));
    session
}

/// Puts the cursor on the entry whose name contains `name`.
fn cursor_on(session: &mut Session, name: &str) {
    call(
        session,
        "dir.find",
        json!({"text": name, "direction": "next"}),
    );
}

/// Starts a preview of the entry under the cursor and returns its job.
fn start(session: &mut Session) -> String {
    let handle = call(session, "dir.preview", json!({}));
    assert_eq!(handle["state"], "running", "{handle}");
    handle_job(&handle).unwrap().to_owned()
}

/// The preview of the entry `name`, waited for.
fn preview(session: &mut Session, name: &str) -> Value {
    cursor_on(session, name);
    let job = start(session);
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

fn job_count(session: &mut Session) -> usize {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn a_markdown_entry_previews_as_a_document_of_its_first_blocks() {
    let (_dir, base) = project("markdown");
    let mut session = opened(&base);
    let finished = session.registry().bus().subscribe("dir.finished");
    cursor_on(&mut session, "notes");
    let handle = call(&mut session, "dir.preview", json!({}));
    assert_eq!(handle["state"], "running");
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();

    let path = base.join("notes.md").to_string_lossy().into_owned();
    assert_eq!(result["kind"], "document");
    assert_eq!(result["path"], path);
    let document = &result["document"];
    assert_eq!(document["kind"], "markdown");
    let parsed = call(&mut session, "doc.parse", json!({"path": path}));
    assert_eq!(document["blocks"], parsed["document"]["blocks"]);
    assert_eq!(result["truncated"], false);

    let events: Vec<_> = finished.try_iter().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].data["command"], "dir.preview");
    assert_eq!(events[0].data["state"], "done");
    assert_eq!(events[0].data["result"], result);
}

#[test]
fn a_binary_entry_previews_as_its_classification() {
    let (_dir, base) = project("binary");
    let mut session = opened(&base);
    let result = preview(&mut session, "blob");
    assert_eq!(
        result,
        json!({
            "kind": "binary",
            "path": base.join("blob.dat"),
            "text": false,
            "document_kind": "binary",
        })
    );
}

#[test]
fn a_png_entry_previews_as_an_image_with_its_size() {
    let (_dir, base) = project("image");
    let mut session = opened(&base);
    let result = preview(&mut session, "pic");
    assert_eq!(
        result,
        json!({
            "kind": "image",
            "path": base.join("pic.png"),
            "width": 640,
            "height": 480,
        })
    );
}

#[test]
fn a_directory_entry_previews_as_a_directory_document_of_its_entries() {
    let (_dir, base) = project("directory");
    let mut session = opened(&base);
    let result = preview(&mut session, "sub");
    assert_eq!(result["kind"], "directory");
    assert_eq!(result["path"], json!(base.join("sub")));
    assert_eq!(result["truncated"], false);
    let document = &result["document"];
    assert_eq!(document["kind"], "directory");
    assert_eq!(document["text"]["text"], "a.txt\nb.txt");
    assert_eq!(document["blocks"].as_array().unwrap().len(), 2);
}

#[test]
fn a_current_document_that_is_no_directory_is_1001_and_starts_no_job() {
    let (_dir, base) = project("no-directory");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("notes.md")}),
    );
    let error = session.dispatch("dir.preview", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(job_count(&mut session), 0);

    let error = Session::new()
        .dispatch("dir.preview", json!({}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND, "nothing open");
}

#[test]
fn a_cursor_on_no_entry_is_1001_and_starts_no_job() {
    let (_dir, base) = project("no-entry");
    fs::create_dir_all(base.join("empty")).unwrap();
    let mut session = opened(&base.join("empty"));
    let error = session.dispatch("dir.preview", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(job_count(&mut session), 0);
}

/// Holds every preview worker at its delay until [`Gate::open`].
struct Gate {
    open: Option<Sender<()>>,
    entered: Arc<AtomicUsize>,
}

impl Gate {
    fn open(&mut self) {
        self.open.take();
    }

    /// How many workers have reached the delay.
    fn entered(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }
}

fn hold(session: &mut Session) -> Gate {
    let (open, opened) = mpsc::channel::<()>();
    let opened = Mutex::new(opened);
    let entered = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&entered);
    session.hold_preview(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    Gate {
        open: Some(open),
        entered,
    }
}

/// Makes `session` report each finished worker on the channel returned.
fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

#[test]
fn a_second_preview_cancels_the_first_so_only_the_entry_the_cursor_rests_on_is_read() {
    let (_dir, base) = project("debounce");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    let woken = woken(&mut session);
    let mut gate = hold(&mut session);
    let finished = session.registry().bus().subscribe("dir.finished");

    cursor_on(&mut session, "notes");
    let first = start(&mut session);
    cursor_on(&mut session, "blob");
    let second = start(&mut session);
    gate.open();
    for _ in 0..2 {
        woken.recv_timeout(TIMEOUT).unwrap();
    }
    session.collect_jobs();

    assert_eq!(gate.entered(), 2, "both workers reached their delay");
    let events: Vec<_> = finished.try_iter().collect();
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0].data["job"], first);
    assert_eq!(events[0].data["state"], "cancelled");
    assert_eq!(events[1].data["job"], second);
    assert_eq!(events[1].data["state"], "done");
    assert_eq!(
        events[1].data["result"]["path"],
        json!(base.join("blob.dat"))
    );
    assert_eq!(
        events.iter().filter(|e| e.data["state"] == "done").count(),
        1
    );
}

#[test]
fn closing_the_directory_cancels_its_preview() {
    let (_dir, base) = project("close");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    let mut gate = hold(&mut session);
    cursor_on(&mut session, "notes");
    let job = start(&mut session);
    call(&mut session, "doc.close", json!({}));
    let status = call(&mut session, "job.status", json!({"job": job}));
    assert_eq!(status["state"], "cancelled");
    gate.open();
}

#[test]
fn dir_preview_blocks_caps_the_blocks_and_says_when_the_file_had_more() {
    let (_dir, base) = project("blocks");
    let long: String = (1..=1000).map(|n| format!("Paragraph {n}.\n\n")).collect();
    fs::write(base.join("long.md"), long).unwrap();
    fs::write(base.join("two.md"), "One.\n\nTwo.\n").unwrap();
    fs::create_dir_all(base.join("many")).unwrap();
    for n in 1..=5 {
        fs::write(base.join(format!("many/f{n}")), "").unwrap();
    }
    let mut session = opened(&base);
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_blocks", "value": 3}),
    );

    let result = preview(&mut session, "long");
    let blocks = result["document"]["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 3);
    assert_eq!(result["truncated"], true);

    let result = preview(&mut session, "two");
    assert_eq!(result["document"]["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(result["truncated"], false);

    let result = preview(&mut session, "many");
    assert_eq!(result["kind"], "directory");
    assert_eq!(result["document"]["text"]["text"], "f1\nf2\nf3");
    assert_eq!(result["truncated"], true);

    let refused = session.dispatch(
        "config.set",
        json!({"name": "dir.preview_blocks", "value": 0}),
    );
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn a_file_larger_than_the_byte_cap_previews_within_it_up_to_a_line_ending() {
    const CAP: usize = 64 * 1024;
    let (_dir, base) = project("bytes");
    let big: String = (1..=20_000).map(|n| format!("line {n}\n")).collect();
    assert!(big.len() > CAP);
    fs::write(base.join("big.txt"), big).unwrap();
    let mut session = opened(&base);

    let result = preview(&mut session, "big");
    assert_eq!(result["kind"], "document");
    assert_eq!(result["truncated"], true);
    let text = result["document"]["text"]["text"].as_str().unwrap();
    assert!(text.len() <= CAP, "{} bytes", text.len());
    assert!(text.len() > CAP / 2, "{} bytes", text.len());
    assert!(text.ends_with('\n'));
}

#[test]
fn the_worker_waits_dir_preview_delay_before_it_reads() {
    const DELAY: Duration = Duration::from_millis(300);
    let (_dir, base) = project("delay");
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_delay", "value": DELAY.as_millis() as u64}),
    );
    call(&mut session, "dir.open", json!({"path": base}));
    cursor_on(&mut session, "notes");
    let started = Instant::now();
    let job = start(&mut session);
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert!(
        started.elapsed() >= DELAY,
        "the preview came after {:?}",
        started.elapsed()
    );
}

#[test]
fn cancelling_stops_a_worker_in_its_delay_at_once() {
    let (_dir, base) = project("cancel-delay");
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_delay", "value": 600_000}),
    );
    call(&mut session, "dir.open", json!({"path": base}));
    let woken = woken(&mut session);
    cursor_on(&mut session, "notes");
    start(&mut session);
    call(&mut session, "doc.close", json!({}));
    woken
        .recv_timeout(TIMEOUT)
        .expect("the worker stopped instead of waiting out its delay");
}

#[test]
fn a_file_of_exactly_as_many_blocks_as_the_cap_is_not_truncated() {
    let (_dir, base) = project("exact-blocks");
    fs::write(base.join("three.md"), "One.\n\nTwo.\n\nThree.\n").unwrap();
    let mut session = opened(&base);
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_blocks", "value": 3}),
    );
    let result = preview(&mut session, "three");
    assert_eq!(result["document"]["blocks"].as_array().unwrap().len(), 3);
    assert_eq!(result["truncated"], false);
}

#[test]
fn a_directory_of_exactly_as_many_entries_as_the_cap_is_not_truncated() {
    let (_dir, base) = project("exact-entries");
    fs::create_dir_all(base.join("three")).unwrap();
    for name in ["f1", "f2", "f3"] {
        fs::write(base.join("three").join(name), "").unwrap();
    }
    let mut session = opened(&base);
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_blocks", "value": 3}),
    );
    let result = preview(&mut session, "three");
    assert_eq!(result["document"]["text"]["text"], "f1\nf2\nf3");
    assert_eq!(result["truncated"], false);
}

#[test]
fn a_file_of_exactly_the_byte_cap_is_not_truncated() {
    const CAP: usize = 64 * 1024;
    let (_dir, base) = project("exact-bytes");
    let mut text = "x".repeat(CAP - 1);
    text.push('\n');
    fs::write(base.join("exact.txt"), &text).unwrap();
    let mut session = opened(&base);
    let result = preview(&mut session, "exact");
    assert_eq!(result["truncated"], false);
    assert_eq!(
        result["document"]["text"]["text"].as_str().unwrap().len(),
        CAP
    );
}

#[test]
fn a_directory_that_vanished_is_not_found() {
    let (_dir, base) = project("vanished");
    fs::create_dir_all(base.join("gone")).unwrap();
    let mut session = opened(&base);

    cursor_on(&mut session, "gone");
    fs::remove_dir(base.join("gone")).unwrap();
    let job = start(&mut session);
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.kind(), "dir.not_found", "{error:?}");
    assert_eq!(error.code(), code::NOT_FOUND);
}

#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_read_is_not_permitted() {
    use std::os::unix::fs::PermissionsExt;
    /// Makes the directory removable again, also when an assert fails.
    struct Unlock(PathBuf);
    impl Drop for Unlock {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    let (_dir, base) = project("locked");
    fs::create_dir_all(base.join("locked")).unwrap();
    let mut session = opened(&base);
    let locked = base.join("locked");
    let _unlock = Unlock(locked.clone());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_err() {
        cursor_on(&mut session, "locked");
        let job = start(&mut session);
        let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
        assert_eq!(error.kind(), "dir.unreadable", "{error:?}");
        assert_eq!(error.code(), code::NOT_PERMITTED);
    }
}
