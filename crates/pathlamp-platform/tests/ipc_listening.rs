//! `ipc::listening`: whether someone listens at a socket file, asked
//! without blocking.
//!
//! In a test binary of its own, starting no process (see `ipc.rs`).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;

use pathlamp_platform::ipc::listening;

fn scratch() -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new().prefix("cl-ls-").tempdir().unwrap();
    let dir = handle.path().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    (handle, dir)
}

#[test]
fn a_socket_someone_listens_at_is_listening() {
    let (_tmp, dir) = scratch();
    let path = dir.join("live.sock");
    let _listener = UnixListener::bind(&path).unwrap();
    assert!(listening(&path).unwrap());
}

#[test]
fn a_socket_file_nobody_listens_at_is_not() {
    let (_tmp, dir) = scratch();
    let path = dir.join("stale.sock");
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    assert!(!listening(&path).unwrap());
}

#[test]
fn a_path_with_no_file_is_not() {
    let (_tmp, dir) = scratch();
    assert!(!listening(&dir.join("none.sock")).unwrap());
}
