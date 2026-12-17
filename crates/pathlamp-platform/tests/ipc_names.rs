//! The local socket under several names: binding the first free path of
//! a list, and renaming a bound socket file while it accepts.
//!
//! In a test binary of its own, starting no process (see `ipc.rs`).
#![cfg(unix)]

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;

use pathlamp_platform::ipc::{Listener, Stream, max_path_len};

/// A fresh private directory, short enough for socket paths.
fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-nm-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    (handle, dir)
}

fn make_stale(path: &Path) {
    drop(UnixListener::bind(path).unwrap());
    assert!(path.exists());
}

/// Sends `ping` on `client` and answers it on `server`'s side.
fn exchange(client: &mut Stream, server: &mut Stream) {
    client.write_all(b"ping\n").unwrap();
    let mut line = String::new();
    BufReader::new(server.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "ping\n");
    server.write_all(b"pong\n").unwrap();
    line.clear();
    BufReader::new(client.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "pong\n");
}

#[test]
fn the_first_free_path_is_bound_passing_over_live_sockets_and_other_files() {
    let (_tmp, dir) = scratch("first");
    let paths: Vec<PathBuf> = ["a", "b", "c", "d"]
        .iter()
        .map(|n| dir.join(format!("{n}.sock")))
        .collect();
    let _live = Listener::bind(&paths[0]).unwrap();
    fs::write(&paths[1], "keep").unwrap();
    make_stale(&paths[2]);
    let listener = Listener::bind_first(&paths).unwrap();
    assert_eq!(listener.path(), paths[2], "the stale one is replaced");
    assert_eq!(fs::read_to_string(&paths[1]).unwrap(), "keep");
    let _client = Stream::connect(&paths[2]).unwrap();
    listener.accept().unwrap();
}

#[test]
fn a_path_too_long_for_a_socket_is_passed_over() {
    let (_tmp, dir) = scratch("long");
    let long = dir.join("s".repeat(max_path_len()));
    let short = dir.join("ok.sock");
    let listener = Listener::bind_first(&[long, short.clone()]).unwrap();
    assert_eq!(listener.path(), short);
}

#[test]
fn with_every_path_taken_the_error_is_addr_in_use() {
    let (_tmp, dir) = scratch("full");
    let paths = vec![dir.join("a.sock"), dir.join("b.sock")];
    let _a = Listener::bind(&paths[0]).unwrap();
    let _b = Listener::bind(&paths[1]).unwrap();
    let error = Listener::bind_first(&paths).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
}

#[test]
fn twenty_starters_given_the_same_paths_bind_twenty_different_ones() {
    let (_tmp, dir) = scratch("many");
    let paths: Vec<PathBuf> = (1..=30).map(|n| dir.join(format!("{n}.sock"))).collect();
    let barrier = Arc::new(Barrier::new(20));
    let starters: Vec<_> = (0..20)
        .map(|_| {
            let barrier = Arc::clone(&barrier);
            let paths = paths.clone();
            thread::spawn(move || {
                barrier.wait();
                Listener::bind_first(&paths).unwrap()
            })
        })
        .collect();
    let listeners: Vec<Listener> = starters.into_iter().map(|t| t.join().unwrap()).collect();
    let mut bound: Vec<PathBuf> = listeners.iter().map(Listener::path).collect();
    bound.sort();
    bound.dedup();
    assert_eq!(bound.len(), 20);
}

#[test]
fn a_renamed_socket_accepts_at_the_new_path_and_its_connections_stay_open() {
    let (_tmp, dir) = scratch("rename");
    let old = dir.join("old.sock");
    let new = dir.join("new.sock");
    let listener = Listener::bind(&old).unwrap();
    let mut before = Stream::connect(&old).unwrap();
    let mut served = listener.accept().unwrap();

    listener.endpoint().rename(&new).unwrap();
    assert!(!old.exists());
    assert_eq!(listener.path(), new);
    assert_eq!(listener.endpoint().path(), new);
    assert_eq!(
        fs::symlink_metadata(&new).unwrap().permissions().mode() & 0o777,
        0o600
    );

    exchange(&mut before, &mut served);
    let mut after = Stream::connect(&new).unwrap();
    let mut served_after = listener.accept().unwrap();
    exchange(&mut after, &mut served_after);
    assert!(Stream::connect(&old).is_err());

    drop(listener);
    assert!(
        !new.exists(),
        "dropping removes the file under its new name"
    );
}

#[test]
fn renaming_to_the_current_path_changes_nothing() {
    let (_tmp, dir) = scratch("same");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    listener.endpoint().rename(&path).unwrap();
    assert_eq!(listener.path(), path);
    let _client = Stream::connect(&path).unwrap();
    listener.accept().unwrap();
}

#[test]
fn renaming_onto_a_live_socket_is_addr_in_use_and_leaves_both() {
    let (_tmp, dir) = scratch("taken");
    let mine = dir.join("mine.sock");
    let theirs = dir.join("theirs.sock");
    let listener = Listener::bind(&mine).unwrap();
    let other = Listener::bind(&theirs).unwrap();
    let error = listener.endpoint().rename(&theirs).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
    assert_eq!(listener.path(), mine);
    let _a = Stream::connect(&mine).unwrap();
    listener.accept().unwrap();
    let _b = Stream::connect(&theirs).unwrap();
    other.accept().unwrap();
}

#[test]
fn renaming_onto_a_file_that_is_not_a_socket_leaves_it() {
    let (_tmp, dir) = scratch("file");
    let mine = dir.join("mine.sock");
    let file = dir.join("file.sock");
    fs::write(&file, "keep").unwrap();
    let listener = Listener::bind(&mine).unwrap();
    let error = listener.endpoint().rename(&file).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&file).unwrap(), "keep");
    assert!(mine.exists());
}

#[test]
fn renaming_onto_a_stale_socket_replaces_it() {
    let (_tmp, dir) = scratch("stale");
    let mine = dir.join("mine.sock");
    let stale = dir.join("stale.sock");
    make_stale(&stale);
    let listener = Listener::bind(&mine).unwrap();
    listener.endpoint().rename(&stale).unwrap();
    let _client = Stream::connect(&stale).unwrap();
    listener.accept().unwrap();
}

#[test]
fn renaming_to_a_path_too_long_is_invalid_input() {
    let (_tmp, dir) = scratch("toolong");
    let mine = dir.join("mine.sock");
    let listener = Listener::bind(&mine).unwrap();
    let long = dir.join("s".repeat(max_path_len()));
    let error = listener.endpoint().rename(&long).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(mine.exists());
}

#[test]
fn after_a_rename_a_socket_bound_under_the_old_name_is_left_alone() {
    let (_tmp, dir) = scratch("reuse");
    let old = dir.join("old.sock");
    let new = dir.join("new.sock");
    let listener = Listener::bind(&old).unwrap();
    let endpoint = listener.endpoint();
    endpoint.rename(&new).unwrap();
    let other = Listener::bind(&old).unwrap();
    endpoint.remove();
    assert!(!new.exists(), "remove takes the file under its new name");
    assert!(old.exists(), "the other socket stays");
    drop(listener);
    let _client = Stream::connect(&old).unwrap();
    other.accept().unwrap();
}

#[test]
fn remove_leaves_a_file_that_is_no_longer_the_listeners() {
    let (_tmp, dir) = scratch("gone");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let other = Listener::bind(&path).unwrap();
    listener.endpoint().remove();
    assert!(path.exists());
    let error = listener
        .endpoint()
        .rename(&dir.join("x.sock"))
        .err()
        .unwrap();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(path.exists());
    drop(other);
}

/// A path in `dir` of exactly [`max_path_len`] bytes: the longest a
/// socket can have.
fn longest(dir: &Path) -> PathBuf {
    let name = max_path_len() - dir.as_os_str().len() - 1;
    let path = dir.join("s".repeat(name));
    assert_eq!(path.as_os_str().len(), max_path_len());
    path
}

#[test]
fn a_path_of_the_longest_length_is_bound_from_a_list() {
    let (_tmp, dir) = scratch("exact");
    let exact = longest(&dir);
    let listener = Listener::bind_first(std::slice::from_ref(&exact)).unwrap();
    assert_eq!(listener.path(), exact);
    let _client = Stream::connect(&exact).unwrap();
    listener.accept().unwrap();
}

#[test]
fn renaming_to_a_path_of_the_longest_length_works() {
    let (_tmp, dir) = scratch("renexact");
    let mine = dir.join("mine.sock");
    let listener = Listener::bind(&mine).unwrap();
    let exact = longest(&dir);
    listener.endpoint().rename(&exact).unwrap();
    assert!(exact.exists());
    assert!(!mine.exists());
    let _client = Stream::connect(&exact).unwrap();
    listener.accept().unwrap();
}

#[test]
fn a_failure_other_than_a_taken_name_is_returned_not_passed_over() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root is not refused write access
    }
    let (_tmp, dir) = scratch("denied");
    let stale = dir.join("stale.sock");
    let (_other_tmp, other) = scratch("denied-other");
    let free = other.join("free.sock");
    // The directory's lock file exists before the directory is sealed.
    drop(Listener::bind(&dir.join("first.sock")).unwrap());
    make_stale(&stale);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let result = Listener::bind_first(&[stale.clone(), free.clone()]);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let error = result.err().expect("a stale socket that cannot be removed");
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(stale.exists());
    assert!(!free.exists(), "the next name was not tried");
}
