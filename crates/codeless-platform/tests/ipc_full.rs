//! A socket whose accept queue is full: a session that is suspended
//! (Ctrl-Z) while clients keep connecting. Probing it must not block:
//! binding, binding the first free path and renaming return at once.
//! On Linux such a socket is live; elsewhere only promptness is checked
//! (on macOS a full queue refuses, like a socket nobody listens at).
//!
//! In a test binary of its own, starting no process (see `ipc.rs`).
#![cfg(unix)]

use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use codeless_platform::ipc::Listener;

/// How long an operation is given before it counts as blocked; it
/// returns in far less when it does not block.
const PROMPT: Duration = Duration::from_secs(5);

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-fq-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    (handle, dir)
}

fn address(path: &Path) -> (libc::sockaddr_un, libc::socklen_t) {
    // SAFETY: sockaddr_un is plain data; all zeroes is a valid value.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = path.as_os_str().as_bytes();
    assert!(bytes.len() < address.sun_path.len());
    for (to, from) in address.sun_path.iter_mut().zip(bytes) {
        *to = *from as libc::c_char;
    }
    let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
    (address, len)
}

fn unix_socket() -> OwnedFd {
    // SAFETY: socket(2) with constant arguments; the result is checked.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    assert!(fd >= 0, "{}", io::Error::last_os_error());
    // SAFETY: a descriptor just returned by socket(2), owned here.
    unsafe { OwnedFd::from_raw_fd(fd) }
}

/// A socket listening at `path` with a backlog of one, that never
/// accepts, and the connections that fill its queue: non-blocking
/// connects until one would block or is refused.
pub struct Full {
    _listener: OwnedFd,
    _queued: Vec<OwnedFd>,
}

pub fn full(path: &Path) -> Full {
    let listener = unix_socket();
    let (address, len) = address(path);
    // SAFETY: bind and listen on a descriptor owned here, with an address
    // of the length given.
    unsafe {
        assert_eq!(
            libc::bind(listener.as_raw_fd(), (&raw const address).cast(), len),
            0
        );
        assert_eq!(libc::listen(listener.as_raw_fd(), 1), 0);
    }
    let mut queued = Vec::new();
    for _ in 0..64 {
        let client = unix_socket();
        // SAFETY: fcntl and connect on a descriptor owned here.
        let result = unsafe {
            let flags = libc::fcntl(client.as_raw_fd(), libc::F_GETFL);
            libc::fcntl(client.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
            libc::connect(client.as_raw_fd(), (&raw const address).cast(), len)
        };
        if result != 0 {
            break;
        }
        queued.push(client);
    }
    Full {
        _listener: listener,
        _queued: queued,
    }
}

/// Runs `operation` on a thread and gives up after [`PROMPT`].
fn promptly<T: Send + 'static>(what: &str, operation: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, result) = mpsc::channel();
    thread::spawn(move || {
        let _ = done.send(operation());
    });
    result
        .recv_timeout(PROMPT)
        .unwrap_or_else(|_| panic!("{what} blocked on a socket whose queue is full"))
}

#[test]
fn binding_at_a_socket_with_a_full_queue_returns_at_once() {
    let (_tmp, dir) = scratch("bind");
    let path = dir.join("s.sock");
    let _full = full(&path);
    let probe = path.clone();
    let bound = promptly("bind", move || Listener::bind(&probe).map(drop));
    if cfg!(target_os = "linux") {
        assert_eq!(
            bound.err().map(|e| e.kind()),
            Some(io::ErrorKind::AddrInUse)
        );
        assert!(path.exists());
    }
}

#[test]
fn binding_the_first_free_path_passes_over_a_socket_with_a_full_queue() {
    let (_tmp, dir) = scratch("first");
    let busy = dir.join("busy.sock");
    let free = dir.join("free.sock");
    let _full = full(&busy);
    let paths = vec![busy.clone(), free.clone()];
    let listener = promptly("bind_first", move || Listener::bind_first(&paths).unwrap());
    if cfg!(target_os = "linux") {
        assert_eq!(listener.path(), free);
    }
}

#[test]
fn renaming_onto_a_socket_with_a_full_queue_returns_at_once() {
    let (_tmp, dir) = scratch("rename");
    let mine = dir.join("mine.sock");
    let busy = dir.join("busy.sock");
    let listener = Listener::bind(&mine).unwrap();
    // Dropped before the listener, whose removal would wait for the
    // directory lock a blocked rename holds.
    let _full = full(&busy);
    let endpoint = listener.endpoint();
    let target = busy.clone();
    let renamed = promptly("rename", move || endpoint.rename(&target));
    if cfg!(target_os = "linux") {
        assert_eq!(
            renamed.err().map(|e| e.kind()),
            Some(io::ErrorKind::AddrInUse)
        );
        assert_eq!(listener.path(), mine);
    }
}
