//! The local socket: mode, path limit, live and stale sockets, and
//! removal on drop.
//!
//! In a test binary of its own: a test elsewhere that starts a process
//! forks, and a forked child holds every listening socket open until
//! it execs, which makes a just-dropped listener look live.
#![cfg(unix)]

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;

use codeless_platform::ipc::{Listener, Stream, max_path_len};

/// A fresh private directory, short enough for socket paths.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from("/tmp").join(format!("cl-ipc-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

#[test]
fn the_limit_leaves_room_for_the_terminating_nul() {
    let expected = if cfg!(any(target_os = "macos", target_os = "freebsd")) {
        103
    } else {
        107
    };
    assert_eq!(max_path_len(), expected);
}

#[test]
fn a_bound_socket_has_mode_0600_and_carries_bytes_both_ways() {
    let dir = scratch("mode");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    assert_eq!(fs::symlink_metadata(&path).unwrap().mode() & 0o777, 0o600);

    let mut client = Stream::connect(&path).unwrap();
    let mut server = listener.accept().unwrap();
    client.write_all(b"ping\n").unwrap();
    let mut line = String::new();
    BufReader::new(server.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "ping\n");
    server.write_all(b"pong\n").unwrap();
    line.clear();
    BufReader::new(client).read_line(&mut line).unwrap();
    assert_eq!(line, "pong\n");

    drop(listener);
    assert!(!path.exists(), "dropping the listener removes the socket");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_path_at_the_limit_binds_and_one_byte_longer_is_refused_naming_it() {
    let dir = scratch("len");
    let prefix = dir.join("x").as_os_str().len() - 1;
    let at_limit = dir.join("s".repeat(max_path_len() - prefix));
    assert_eq!(at_limit.as_os_str().len(), max_path_len());
    drop(Listener::bind(&at_limit).unwrap());

    let too_long = dir.join("s".repeat(max_path_len() - prefix + 1));
    let error = Listener::bind(&too_long).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert!(
        error.to_string().contains(&*too_long.to_string_lossy()),
        "{error}"
    );
    assert!(!too_long.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_live_socket_is_not_replaced() {
    let dir = scratch("live");
    let path = dir.join("s.sock");
    let first = Listener::bind(&path).unwrap();
    let error = Listener::bind(&path).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
    let _client = Stream::connect(&path).unwrap();
    first.accept().unwrap();
    drop(first);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_stale_socket_is_replaced() {
    let dir = scratch("stale");
    let path = dir.join("s.sock");
    // A listener that went away without cleaning up.
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    let listener = Listener::bind(&path).unwrap();
    let _client = Stream::connect(&path).unwrap();
    listener.accept().unwrap();
    drop(listener);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_that_is_not_a_socket_is_left_alone() {
    let dir = scratch("file");
    let path = dir.join("s.sock");
    fs::write(&path, "keep").unwrap();
    let error = Listener::bind(&path).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dropping_a_listener_leaves_a_socket_that_replaced_its_file() {
    let dir = scratch("replaced");
    let path = dir.join("s.sock");
    let old = Listener::bind(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let new = Listener::bind(&path).unwrap();
    drop(old);
    assert!(path.exists());
    drop(new);
    assert!(!path.exists());
    fs::remove_dir_all(dir).unwrap();
}
