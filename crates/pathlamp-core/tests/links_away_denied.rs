//! A directory on the way to a document that the reader may not look at, as
//! on a company's share, where the rights begin farther down: the document
//! is read, searched and asked git about as without it.
//!
//! The session reads paths as Windows does, on a Unix system.
#![cfg(unix)]

mod git_support;
#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use git_support::Repo;
use links_away::{Place, link_to_share};
use pathlamp_core::Session;
use pathlamp_fs::Untold;
use pathlamp_platform::links::{self, Node};
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::sight::{Look, Sight};
use serde_json::{Value, json};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

/// The disk, where the reader may not look at this one path.
struct Denied(PathBuf);

impl Look for Denied {
    fn exists(&self, path: &Path) -> bool {
        path != self.0 && path.exists()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        paths::canonicalize(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        if path == self.0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        links::node(path)
    }
}

fn session(denied: &Path) -> Session {
    let mut session = Session::new();
    session.set_sight(Sight::new(
        Os::Windows,
        Arc::new(Denied(denied.to_path_buf())),
    ));
    session
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn wait(session: &mut Session, handle: &Value) -> Value {
    let job = handle["job"].as_str().unwrap();
    session.wait_job(job, Some(WAIT)).unwrap()
}

#[test]
fn a_document_below_a_part_that_is_denied_is_read_searched_and_completed() {
    let place = Place::new();
    place.directory(".git");
    let file = place.write("hr/x/a.md", "# Before\n");
    let mut session = session(&place.dir.join("hr"));
    call(&mut session, "doc.open", json!({"path": file}));
    fs::write(&file, "# After\n").unwrap();
    call(&mut session, "doc.reload", json!({"path": file}));
    let text = call(&mut session, "doc.text", json!({}));
    assert!(text["text"].as_str().unwrap().contains("After"), "{text}");

    let line = "doc.open path=";
    let params = json!({"line": line, "cursor": line.len()});
    let completed = call(&mut session, "prompt.complete", params);
    assert_eq!(completed["candidates"], json!(["a.md"]));

    let search = json!({"pattern": "After", "scope": "visited"});
    let handle = call(&mut session, "search.tree", search);
    let result = wait(&mut session, &handle);
    assert_eq!(result["files"].as_array().map(Vec::len), Some(1));
}

#[test]
fn git_is_started_in_a_directory_that_is_denied() {
    let mut repo = Repo::new("denied");
    repo.write("a.txt", b"one\n");
    repo.commit("Add a");
    let mut session = session(&repo.root());
    let file = repo.path("a.txt");
    call(&mut session, "doc.open", json!({"path": file}));
    let handle = call(&mut session, "git.status", json!({}));
    wait(&mut session, &handle);
}

#[test]
fn git_is_started_above_a_git_that_is_denied() {
    let mut repo = Repo::new("denied-git");
    repo.write("in/a.txt", b"one\n");
    repo.commit("Add a");
    let git = repo.root().join("in/.git");
    fs::create_dir(&git).unwrap();
    let mut session = session(&git);
    let file = repo.path("in/a.txt");
    call(&mut session, "doc.open", json!({"path": file}));
    let handle = call(&mut session, "git.status", json!({}));
    wait(&mut session, &handle);
}

/// As when the look for it said that there was none.
#[test]
fn a_git_that_is_denied_is_none() {
    let place = Place::new();
    place.directory(".git");
    let git = place.directory("hr/.git");
    let file = place.write("hr/a.md", "a\n");
    let mut session = session(&git);
    call(&mut session, "doc.open", json!({"path": file}));
    let root = call(&mut session, "fs.root", json!({}));
    assert_eq!(root["root"], place.dir.to_str().unwrap());
}

/// Nobody knows whether there is one, so the reader is told of none.
#[test]
fn a_tags_file_that_is_denied_is_not_told_of() {
    let place = Place::new();
    place.directory(".git");
    let file = place.write("a.md", "a\n");
    let tags = place.write("tags", "far\ta.md\t1\n");
    let mut session = session(&tags);
    let mut untold = Untold::new();
    call(&mut session, "doc.open", json!({"path": file}));
    let answer = session.dispatch("sym.definition", json!({"name": "far"}));
    assert_eq!(answer.unwrap_err().kind(), "sym.not_found");
    let mut told = untold.take();
    told.retain(|file| file.path.starts_with(&place.dir));
    assert_eq!(told, []);
}

/// What comes after the denied part is still looked at one by one.
#[test]
fn a_link_below_a_part_that_is_denied_is_met() {
    let place = Place::new();
    let file = place.write("hr/x/a.md", "# Before\n");
    let mut session = session(&place.dir.join("hr"));
    call(&mut session, "doc.open", json!({"path": file}));
    let before = place.dir.join("before");
    fs::rename(&file, &before).unwrap();
    fs::rename(&before, link_to_share(&file)).unwrap();
    let error = session.dispatch("doc.reload", json!({})).unwrap_err();
    assert_eq!(error.kind(), "doc.not_found", "{error:?}");
    assert!(error.message().contains("another server"), "{error:?}");
}
