//! Listing sessions beside their lock files (`NAME.lock`, one beside
//! each socket): each session is listed once, no lock file is listed as
//! a session, and a session whose lock file is held is listed though
//! its socket refuses connections (as a suspended viewer's with a full
//! queue does on macOS).
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use pathlamp_rpc::client::list_sessions;
use pathlamp_rpc::{Server, socket_path_in};

fn dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-ll-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    (handle, dir)
}

fn serve(dir: &Path, name: &str) -> Server {
    let sink = |_line: String, _reply: Sender<String>| true;
    Server::bind(&socket_path_in(dir, name).unwrap(), sink).unwrap()
}

/// Holds an exclusive lock on the lock file at `path` until dropped.
fn hold(path: &Path) -> File {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
        .unwrap();
    // SAFETY: flock on a descriptor `file` owns and keeps open.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    assert_eq!(locked, 0, "{}", io::Error::last_os_error());
    file
}

fn names(dir: &Path) -> Vec<String> {
    list_sessions(dir).into_iter().map(|s| s.name).collect()
}

#[test]
fn each_session_is_listed_once_and_no_lock_file_as_a_session() {
    let (_tmp, dir) = dir("once");
    let _a = serve(&dir, "a");
    let _b = serve(&dir, "b");
    let mut files: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    files.sort();
    assert_eq!(files, [".lock", "a.lock", "a.sock", "b.lock", "b.sock"]);
    assert_eq!(names(&dir), ["a", "b"]);
}

#[test]
fn a_session_whose_socket_refuses_but_whose_lock_file_is_held_is_listed() {
    let (_tmp, dir) = dir("held");
    let _a = serve(&dir, "a");
    drop(UnixListener::bind(dir.join("held.sock")).unwrap());
    let _held = hold(&dir.join("held.lock"));
    drop(UnixListener::bind(dir.join("gone.sock")).unwrap());
    drop(hold(&dir.join("gone.lock")));
    assert_eq!(names(&dir), ["a", "held"]);
}
