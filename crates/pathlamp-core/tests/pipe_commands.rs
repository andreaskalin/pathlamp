//! What the commands do in a session that streams with a named pipe the
//! reader has typed: with a hit in it, beside it on the disk, and when it
//! has left the disk (story process-substitution-opens; the pipe itself
//! is tested over the socket, in `pathlamp`'s `typed_pipes_*`).
//!
//! The pipes are held open for writing by the test, so an open of one
//! waits for nobody.
#![cfg(unix)]

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_command::Error;
use pathlamp_core::Session;
use serde_json::{Value, json};

const TEXT: &str = "# Head\n\nfirst words\n\n[beside](a.md) [own](#head)\n";

struct Place {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Place {
    /// A directory with the files `a.md` and `z.md`.
    fn new() -> Place {
        let temp = tempfile::Builder::new()
            .prefix("pl-pipes-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        for name in ["a.md", "z.md"] {
            fs::write(root.join(name), "# File\n").unwrap();
        }
        Place { root, _temp: temp }
    }

    fn path(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    /// The named pipe `name` with [`TEXT`] in it, and its writer.
    fn pipe(&self, name: &str) -> (String, File) {
        let path = self.path(name);
        let made = Command::new("mkfifo").arg(&path).status().unwrap();
        assert!(made.success());
        let mut writer = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        writer.write_all(TEXT.as_bytes()).unwrap();
        (path, writer)
    }
}

/// A session that streams, whose posts nobody hears.
fn streaming() -> Session {
    let mut session = Session::new();
    session.set_change_poster(|_| {});
    session
}

#[track_caller]
fn ok(session: &mut Session, method: &str, params: Value) -> Value {
    let asked = format!("{method} {params}");
    let result = session.dispatch(method, params);
    result.unwrap_or_else(|error| panic!("{asked}: {error:?}"))
}

#[track_caller]
fn refused(session: &mut Session, method: &str, params: Value) -> Error {
    let asked = format!("{method} {params}");
    match session.dispatch(method, params) {
        Ok(result) => panic!("{asked} was not refused: {result}"),
        Err(error) => error,
    }
}

/// Opens the pipe `path` and takes what arrives until all of [`TEXT`]
/// has.
#[track_caller]
fn open(session: &mut Session, path: &str) {
    ok(session, "doc.open", json!({ "path": path }));
    let give_up = Instant::now() + Duration::from_secs(20);
    while ok(session, "doc.text", json!({ "path": path }))["text"] != TEXT {
        assert!(Instant::now() < give_up, "{path} never came");
        std::thread::sleep(Duration::from_millis(10));
        ok(session, "doc.reload", json!({ "path": path }));
    }
}

#[test]
fn a_hit_in_a_pipe_leads_to_its_line_also_when_it_was_closed() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    let filter = json!({"path": path, "pattern": "words"});
    ok(&mut session, "search.filter_lines", filter);
    let hits = ok(&mut session, "doc.info", json!({}));
    let links = json!({"path": hits["path"], "check": true});
    let links = ok(&mut session, "doc.links", links);
    assert_eq!(links["links"][0]["broken"], false, "{links}");
    let follow = json!({"link": links["links"][0]["id"]});
    for close in [false, true] {
        if close {
            ok(&mut session, "doc.close", json!({ "path": path }));
        }
        ok(&mut session, "doc.open", json!({"path": hits["path"]}));
        let followed = ok(&mut session, "nav.follow", follow.clone());
        assert_eq!(followed["location"]["path"], *path, "{followed}");
        assert_eq!(followed["location"]["pos"]["line"], 3, "{followed}");
    }
}

#[test]
fn a_link_in_a_named_pipe_leads_from_its_directory_or_into_itself() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    let links = ok(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(links["links"][0]["broken"], false, "{links}");
    assert_eq!(links["links"][1]["broken"], false, "{links}");
    let followed = ok(&mut session, "nav.follow", json!({"link": "l2"}));
    assert_eq!(followed["location"]["path"], *path, "{followed}");
    let followed = ok(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], place.path("a.md"));
}

#[test]
fn what_needs_a_file_is_refused_for_a_pipe_as_for_standard_input() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    // Typed, and not opened for it.
    for method in ["git.diff", "git.blame"] {
        let error = refused(&mut session, method, json!({ "path": path }));
        assert_eq!(error.kind(), "doc.not_a_file", "{method}");
    }
    open(&mut session, &path);
    for method in ["git.diff", "git.blame", "user.open_with"] {
        let error = refused(&mut session, method, json!({}));
        assert_eq!(error.kind(), "doc.not_a_file", "{method}");
    }
    let next = json!({"direction": "next"});
    let error = refused(&mut session, "dir.sibling", next);
    assert_eq!(error.kind(), "dir.not_a_file");
}

/// What has arrived is the session's.
#[test]
fn a_pipe_that_has_left_the_disk_is_opened_again_with_what_arrived() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    fs::remove_file(&path).unwrap();
    ok(&mut session, "doc.close", json!({ "path": path }));
    ok(&mut session, "doc.open", json!({ "path": path }));
    let text = ok(&mut session, "doc.text", json!({}));
    assert_eq!(text["text"], TEXT);
}

#[test]
fn a_file_in_the_place_of_a_closed_pipe_is_that_file() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    ok(&mut session, "doc.close", json!({ "path": path }));
    fs::rename(place.path("a.md"), &path).unwrap();
    ok(&mut session, "doc.open", json!({ "path": path }));
    let text = ok(&mut session, "doc.text", json!({}));
    assert_eq!(text["text"], "# File\n");
    let info = ok(&mut session, "doc.info", json!({}));
    assert!(info.get("complete").is_none(), "{info}");
    let reloaded = ok(&mut session, "doc.reload", json!({}));
    assert_eq!(reloaded["revision"], 2, "{reloaded}");
}

#[test]
fn a_pipe_that_may_not_be_read_is_an_error_and_not_an_empty_document() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    fs::set_permissions(&path, Permissions::from_mode(0o200)).unwrap();
    if File::open(&path).is_ok() {
        return; // The superuser may read it.
    }
    let mut session = streaming();
    let error = refused(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(error.kind(), "doc.unreadable");
    let list = ok(&mut session, "doc.list", json!({}));
    assert_eq!(list["documents"], json!([]));
}

// A stream that is let go of.

/// The pipe `path` open in `session` and closed again, and its only
/// writer, which is told when nobody reads any more. What the session
/// posts is in the list.
fn closed_with_a_writer(path: &str) -> (Session, File, Arc<Mutex<Vec<String>>>) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
    let posts: Arc<Mutex<Vec<String>>> = Arc::default();
    let posted = Arc::clone(&posts);
    let mut session = Session::new();
    session.set_change_poster(move |path| posted.lock().unwrap().push(path));
    ok(&mut session, "doc.open", json!({ "path": path }));
    // The reader waits in its open, so this one does not wait for long.
    let writer = OpenOptions::new().write(true).open(path).unwrap();
    (session, writer, posts)
}

/// The writer is told by one of its next writes that the pipe is closed.
#[track_caller]
fn is_let_go(mut writer: File) {
    for _ in 0..200 {
        if writer.write_all(b"more words\n").is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the pipe is still read");
}

#[test]
fn a_pipe_replaced_by_a_file_is_let_go_and_posts_no_more() {
    let place = Place::new();
    let path = place.path("p.md");
    let (mut session, mut writer, posts) = closed_with_a_writer(&path);
    ok(&mut session, "doc.close", json!({ "path": path }));
    fs::remove_file(&path).unwrap();
    fs::write(&path, "# File\n").unwrap();
    // A post of it is due when the file is opened.
    writer.write_all(b"words\n").unwrap();
    ok(&mut session, "doc.open", json!({ "path": path }));
    posts.lock().unwrap().clear();
    is_let_go(writer);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(*posts.lock().unwrap(), Vec::<String>::new());
}

#[test]
fn a_pipe_replaced_by_a_directory_is_let_go_and_the_listing_stays() {
    for close in [false, true] {
        let place = Place::new();
        let path = place.path("p");
        let (mut session, mut writer, _) = closed_with_a_writer(&path);
        if close {
            ok(&mut session, "doc.close", json!({ "path": path }));
        }
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        fs::write(place.path("p/in.md"), "in\n").unwrap();
        let opened = ok(&mut session, "doc.open", json!({ "path": path }));
        assert_eq!(opened["kind"], "directory", "{opened}");
        // It may be taken up to the time the reader sees that it is let go.
        let _ = writer.write_all(b"words\n");
        std::thread::sleep(Duration::from_millis(200));
        let error = refused(&mut session, "doc.reload", json!({ "path": path }));
        assert_eq!(error.kind(), "doc.not_a_file");
        let info = ok(&mut session, "doc.info", json!({ "path": path }));
        assert_eq!(info["kind"], "directory", "{info}");
        assert!(info.get("complete").is_none(), "{info}");
        let text = ok(&mut session, "doc.text", json!({}));
        assert!(text["text"].as_str().unwrap().contains("in.md"), "{text}");
        is_let_go(writer);
    }
}

// One pipe by several names, and several pipes by one.

#[test]
fn a_pipe_by_another_name_is_the_document_it_has_already() {
    let place = Place::new();
    let (path, mut writer) = place.pipe("p.md");
    fs::create_dir(place.path("sub")).unwrap();
    symlink(&path, place.path("way")).unwrap();
    let names = [place.path("sub/../p.md"), place.path("way")];
    let mut session = streaming();
    open(&mut session, &path);
    for method in ["doc.open", "nav.goto"] {
        for name in &names {
            let opened = ok(&mut session, method, json!({ "path": name }));
            assert_eq!(opened["path"], *path, "{method} {name}: {opened}");
        }
    }
    let list = ok(&mut session, "doc.list", json!({}));
    assert_eq!(list["documents"].as_array().unwrap().len(), 1, "{list}");
    for name in &names {
        for method in ["doc.text", "doc.parse", "doc.info", "doc.reload"] {
            ok(&mut session, method, json!({ "path": name }));
        }
        // Closed by one name and opened again by another.
        ok(&mut session, "doc.close", json!({ "path": name }));
        writer.write_all(b"more\n").unwrap();
        let opened = ok(&mut session, "doc.open", json!({ "path": name }));
        assert_eq!(opened["path"], *path, "{name}: {opened}");
    }
    let give_up = Instant::now() + Duration::from_secs(20);
    let whole = [TEXT, "more\n", "more\n"].concat();
    while ok(&mut session, "doc.text", json!({}))["text"] != whole {
        assert!(Instant::now() < give_up, "a part went elsewhere");
        std::thread::sleep(Duration::from_millis(10));
        ok(&mut session, "doc.reload", json!({}));
    }
}

/// Waits until the open pipe `path` has ended.
#[track_caller]
fn ends(session: &mut Session, path: &str) {
    let give_up = Instant::now() + Duration::from_secs(20);
    while ok(session, "doc.info", json!({ "path": path }))["complete"] != true {
        assert!(Instant::now() < give_up, "{path} never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A new pipe in the place of `path`, with `text` in it, and its writer.
/// The file system may give it the inode the old one had.
fn new_pipe(path: &str, text: &str) -> File {
    fs::remove_file(path).unwrap();
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
    let mut both = OpenOptions::new();
    let mut writer = both.read(true).write(true).open(path).unwrap();
    writer.write_all(text.as_bytes()).unwrap();
    writer
}

#[test]
fn a_new_pipe_by_the_name_of_one_that_has_ended_is_read_when_that_is_closed() {
    let place = Place::new();
    let (path, writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    drop(writer);
    ends(&mut session, &path);
    ok(&mut session, "mark.set", json!({"name": "A"}));
    let _new = new_pipe(&path, "the new one\n");
    // Open, the name is that document.
    ok(&mut session, "doc.open", json!({ "path": path }));
    ok(&mut session, "doc.reload", json!({ "path": path }));
    assert_eq!(ok(&mut session, "doc.text", json!({}))["text"], TEXT);
    ok(&mut session, "doc.close", json!({ "path": path }));
    // Nobody types the new one here.
    let error = refused(&mut session, "mark.jump", json!({"name": "A"}));
    assert_eq!(error.kind(), "doc.unreadable");
    ok(&mut session, "doc.open", json!({ "path": path }));
    let give_up = Instant::now() + Duration::from_secs(20);
    while ok(&mut session, "doc.text", json!({}))["text"] != "the new one\n" {
        assert!(Instant::now() < give_up, "the new pipe was not read");
        std::thread::sleep(Duration::from_millis(10));
        ok(&mut session, "doc.reload", json!({}));
    }
}

#[test]
fn a_new_pipe_by_the_name_of_one_that_goes_on_is_not_read() {
    let place = Place::new();
    let (path, _writer) = place.pipe("p.md");
    let mut session = streaming();
    open(&mut session, &path);
    let _new = new_pipe(&path, "the new one\n");
    ok(&mut session, "doc.close", json!({ "path": path }));
    ok(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(ok(&mut session, "doc.text", json!({}))["text"], TEXT);
}
