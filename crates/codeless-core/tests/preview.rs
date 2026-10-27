//! `dir.preview` through `Session::dispatch`, on a throwaway directory:
//! the parsed first screen of the entry under the cursor, as a job that
//! ends with `dir.finished`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use codeless_command::code;
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// `sub/` (`a.txt`, `b.txt`), `blob.dat` (holds a NUL), `notes.md`
/// (a heading and two paragraphs) and `pic.png` (640×480).
fn project(name: &str) -> PathBuf {
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-preview-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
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
    base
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
    let base = project("markdown");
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
    let base = project("binary");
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
    let base = project("image");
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
    let base = project("directory");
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
    let base = project("no-directory");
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
    let base = project("no-entry");
    fs::create_dir_all(base.join("empty")).unwrap();
    let mut session = opened(&base.join("empty"));
    let error = session.dispatch("dir.preview", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(job_count(&mut session), 0);
}
