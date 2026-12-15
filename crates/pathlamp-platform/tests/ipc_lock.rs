//! The lock file of each socket, `NAME.lock` beside `NAME.sock`: held
//! by its listener while the socket lives, it says whether the socket
//! is live whatever a connect says. On macOS and the BSDs a listener
//! whose accept queue is full (a suspended session) refuses connections
//! like a socket nobody listens at; its held lock file keeps its name.
//! A socket that refuses is simulated here by a stale socket file (a
//! listener that went away), which refuses on every platform.
//!
//! In a test binary of its own, starting no process (see `ipc.rs`).
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use pathlamp_platform::ipc::{Listener, live};

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-lk-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    (handle, dir)
}

/// A socket file nobody listens at, which refuses connections.
fn make_stale(path: &Path) {
    drop(UnixListener::bind(path).unwrap());
    assert!(path.exists());
}

fn identity(path: &Path) -> (u64, u64) {
    let metadata = fs::symlink_metadata(path).unwrap();
    (metadata.dev(), metadata.ino())
}

/// Opens (creating it) the lock file at `path` and holds an exclusive
/// lock on it until the file is dropped: a live listener's lock file.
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

/// Whether someone holds a lock on the file at `path`.
fn held(path: &Path) -> bool {
    let file = File::open(path).unwrap();
    // SAFETY: flock on a descriptor `file` owns; closing it releases
    // what is taken here.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
    if locked == 0 {
        return false;
    }
    let error = io::Error::last_os_error();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock, "{error}");
    true
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

// A socket whose lock file is held is live.

#[test]
fn a_socket_that_refuses_but_whose_lock_file_is_held_is_live_and_kept() {
    let (_tmp, dir) = scratch("held");
    let path = dir.join("s.sock");
    make_stale(&path);
    let _held = hold(&dir.join("s.lock"));
    let before = identity(&path);
    assert!(live(&path).unwrap());
    let error = Listener::bind(&path).err().map(|e| e.kind());
    assert_eq!(error, Some(io::ErrorKind::AddrInUse));
    assert_eq!(identity(&path), before, "the socket file is left alone");
}

#[test]
fn binding_the_first_free_path_passes_over_a_refusing_socket_whose_lock_file_is_held() {
    let (_tmp, dir) = scratch("first");
    let busy = dir.join("busy.sock");
    let free = dir.join("free.sock");
    make_stale(&busy);
    let _held = hold(&dir.join("busy.lock"));
    let before = identity(&busy);
    let listener = Listener::bind_first(&[busy.clone(), free.clone()]).unwrap();
    assert_eq!(listener.path(), free);
    assert_eq!(identity(&busy), before);
}

#[test]
fn renaming_onto_a_refusing_socket_whose_lock_file_is_held_is_refused() {
    let (_tmp, dir) = scratch("rename");
    let mine = dir.join("mine.sock");
    let busy = dir.join("busy.sock");
    let listener = Listener::bind(&mine).unwrap();
    make_stale(&busy);
    let _held = hold(&dir.join("busy.lock"));
    let error = listener.endpoint().rename(&busy).err().map(|e| e.kind());
    assert_eq!(error, Some(io::ErrorKind::AddrInUse));
    assert_eq!(listener.path(), mine);
    assert!(held(&dir.join("mine.lock")));
}

fn unix_socket() -> OwnedFd {
    // SAFETY: socket(2) with constant arguments; the result is checked.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    assert!(fd >= 0, "{}", io::Error::last_os_error());
    // SAFETY: a descriptor just returned by socket(2), owned here.
    unsafe { OwnedFd::from_raw_fd(fd) }
}

/// Non-blocking connections to `path` until one would wait or is
/// refused, at most `max`: they fill the accept queue of a listener
/// that never accepts (on macOS its 128 places; on Linux its queue is
/// longer, and every connection made says the listener is live).
fn fill(path: &Path, max: usize) -> Vec<OwnedFd> {
    // SAFETY: sockaddr_un is plain data; all zeroes is a valid value.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = path.as_os_str().as_bytes();
    assert!(bytes.len() < address.sun_path.len());
    for (to, from) in address.sun_path.iter_mut().zip(bytes) {
        *to = *from as libc::c_char;
    }
    let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
    let mut queued = Vec::new();
    for _ in 0..max {
        let client = unix_socket();
        // SAFETY: fcntl and connect on a descriptor owned here, with an
        // address of the length given.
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
    queued
}

/// The fixture of session-names with a listener of this crate: one that
/// never accepts, its queue filled. On macOS (CI) a connect is refused;
/// the lock file keeps the name.
#[test]
fn a_listener_whose_queue_is_full_and_that_never_accepts_keeps_its_socket() {
    let (_tmp, dir) = scratch("full");
    let busy = dir.join("busy.sock");
    let free = dir.join("free.sock");
    let suspended = Listener::bind(&busy).unwrap();
    let _queued = fill(&busy, 256);
    let before = identity(&busy);
    let error = Listener::bind(&busy).err().map(|e| e.kind());
    assert_eq!(error, Some(io::ErrorKind::AddrInUse));
    let other = Listener::bind_first(&[busy.clone(), free.clone()]).unwrap();
    assert_eq!(other.path(), free);
    assert_eq!(identity(&busy), before);
    assert_eq!(suspended.path(), busy);
}

// A socket whose process is gone is replaced.

#[test]
fn a_refusing_socket_whose_lock_file_is_free_is_replaced_and_its_lock_file_taken() {
    let (_tmp, dir) = scratch("free");
    let path = dir.join("s.sock");
    let lock = dir.join("s.lock");
    make_stale(&path);
    drop(hold(&lock));
    assert!(!live(&path).unwrap());
    let listener = Listener::bind(&path).unwrap();
    assert!(held(&lock), "the new listener holds the lock file");
    assert!(live(&path).unwrap());
    drop(listener);
}

#[test]
fn a_refusing_socket_without_a_lock_file_is_replaced_as_today() {
    let (_tmp, dir) = scratch("old");
    let path = dir.join("s.sock");
    make_stale(&path);
    assert!(!live(&path).unwrap());
    let listener = Listener::bind(&path).unwrap();
    assert!(held(&dir.join("s.lock")));
    drop(listener);
}

#[test]
fn a_socket_without_a_lock_file_that_accepts_is_live_as_today() {
    let (_tmp, dir) = scratch("older");
    let path = dir.join("s.sock");
    // A session of an older pathlamp, which has no lock file.
    let older = UnixListener::bind(&path).unwrap();
    assert!(live(&path).unwrap());
    let error = Listener::bind(&path).err().map(|e| e.kind());
    assert_eq!(error, Some(io::ErrorKind::AddrInUse));
    assert!(!dir.join("s.lock").exists());
    drop(older);
}

#[test]
fn a_listener_holds_a_lock_file_of_mode_0600_beside_its_socket() {
    let (_tmp, dir) = scratch("mode");
    let path = dir.join("s.sock");
    let lock = dir.join("s.lock");
    let listener = Listener::bind(&path).unwrap();
    let metadata = fs::symlink_metadata(&lock).expect("the lock file is there");
    assert!(metadata.is_file());
    assert_eq!(metadata.mode() & 0o777, 0o600);
    assert!(held(&lock));
    drop(listener);
}

// The lock file moves with a rename and goes with the socket.

#[test]
fn a_rename_moves_the_lock_file_with_the_socket() {
    let (_tmp, dir) = scratch("move");
    let listener = Listener::bind(&dir.join("a.sock")).unwrap();
    listener.endpoint().rename(&dir.join("b.sock")).unwrap();
    assert_eq!(names(&dir), [".lock", "b.lock", "b.sock"]);
    assert!(held(&dir.join("b.lock")));
    drop(listener);
    assert_eq!(names(&dir), [".lock"]);
}

#[test]
fn a_rename_onto_a_stale_socket_replaces_it_and_its_lock_file() {
    let (_tmp, dir) = scratch("stale");
    let listener = Listener::bind(&dir.join("a.sock")).unwrap();
    make_stale(&dir.join("b.sock"));
    drop(hold(&dir.join("b.lock")));
    listener.endpoint().rename(&dir.join("b.sock")).unwrap();
    assert_eq!(names(&dir), [".lock", "b.lock", "b.sock"]);
    assert!(held(&dir.join("b.lock")));
    drop(listener);
    assert_eq!(names(&dir), [".lock"]);
}

#[test]
fn removing_the_socket_removes_its_lock_file_and_releases_the_lock() {
    let (_tmp, dir) = scratch("remove");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    let lock = File::open(dir.join("s.lock")).unwrap();
    listener.endpoint().remove();
    assert_eq!(names(&dir), [".lock"]);
    // SAFETY: flock on a descriptor `lock` owns.
    let locked = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
    assert_eq!(locked, 0, "the lock is released");
    drop(listener);
    assert_eq!(names(&dir), [".lock"]);
}

#[test]
fn dropping_a_listener_leaves_the_lock_file_of_one_that_replaced_its_socket() {
    let (_tmp, dir) = scratch("replaced");
    let path = dir.join("s.sock");
    let old = Listener::bind(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let new = Listener::bind(&path).unwrap();
    drop(old);
    assert_eq!(names(&dir), [".lock", "s.lock", "s.sock"]);
    assert!(held(&dir.join("s.lock")));
    drop(new);
    assert_eq!(names(&dir), [".lock"]);
}

// A file at `NAME.lock` that is not a regular file is no lock file: it
// never blocks, and the socket beside it is judged by a connect, as one
// without a lock file is.

/// Makes a FIFO at `path`, which blocks a plain read-only open until
/// someone opens it for writing.
fn make_fifo(path: &Path) {
    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: mkfifo with a NUL-terminated path that lives across the call.
    let made = unsafe { libc::mkfifo(name.as_ptr(), 0o600) };
    assert_eq!(made, 0, "{}", io::Error::last_os_error());
}

/// Runs `work` on a thread of its own and returns what it returns,
/// waiting ten seconds at most: work blocked on the FIFO at `fifo`
/// fails the test, and is freed by opening the FIFO for writing.
fn without_blocking<T: Send + 'static>(
    fifo: &Path,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    match finished.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(value) => value,
        Err(_) => {
            let _writer = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(fifo);
            panic!("blocked on the FIFO at {}", fifo.display());
        }
    }
}

#[test]
fn a_fifo_at_the_lock_file_of_a_stale_socket_does_not_block_live() {
    let (_tmp, dir) = scratch("fifo-stale");
    let path = dir.join("s.sock");
    make_stale(&path);
    make_fifo(&dir.join("s.lock"));
    let asked = path.clone();
    let answer = without_blocking(&dir.join("s.lock"), move || live(&asked).ok());
    assert_eq!(answer, Some(false), "refused, so stale");
}

#[test]
fn a_fifo_at_the_lock_file_of_a_listening_socket_does_not_block_live() {
    let (_tmp, dir) = scratch("fifo-live");
    let path = dir.join("s.sock");
    let _listening = UnixListener::bind(&path).unwrap();
    make_fifo(&dir.join("s.lock"));
    let asked = path.clone();
    let answer = without_blocking(&dir.join("s.lock"), move || live(&asked).ok());
    assert_eq!(answer, Some(true), "someone listens");
}

#[test]
fn binding_over_a_stale_socket_with_a_fifo_at_its_lock_file_replaces_both() {
    let (_tmp, dir) = scratch("fifo-bind");
    let path = dir.join("s.sock");
    let lock = dir.join("s.lock");
    make_stale(&path);
    make_fifo(&lock);
    let at = path.clone();
    let listener = without_blocking(&lock, move || Listener::bind(&at)).unwrap();
    assert_eq!(listener.path(), path);
    assert!(fs::symlink_metadata(&lock).unwrap().is_file());
    assert!(held(&lock));
}

#[test]
fn binding_the_first_free_path_with_a_fifo_at_a_lock_file_takes_that_name() {
    let (_tmp, dir) = scratch("fifo-first");
    let stale = dir.join("a.sock");
    let lock = dir.join("a.lock");
    make_stale(&stale);
    make_fifo(&lock);
    let paths = vec![stale.clone(), dir.join("b.sock")];
    let listener = without_blocking(&lock, move || Listener::bind_first(&paths)).unwrap();
    assert_eq!(listener.path(), stale);
    assert!(held(&lock));
}

#[test]
fn a_socket_file_at_the_lock_file_is_no_lock_file() {
    let (_tmp, dir) = scratch("sock-lock");
    let path = dir.join("s.sock");
    let lock = dir.join("s.lock");
    make_stale(&path);
    make_stale(&lock);
    assert!(!live(&path).unwrap(), "refused, so stale");
    let listener = Listener::bind(&path).unwrap();
    assert_eq!(listener.path(), path);
    assert!(held(&lock));
}

#[test]
fn a_directory_at_the_lock_file_of_a_listening_socket_leaves_it_live() {
    let (_tmp, dir) = scratch("dir-lock");
    let path = dir.join("s.sock");
    let _listening = UnixListener::bind(&path).unwrap();
    fs::create_dir(dir.join("s.lock")).unwrap();
    assert!(live(&path).unwrap(), "someone listens");
    let error = Listener::bind(&path).err().map(|e| e.kind());
    assert_eq!(error, Some(io::ErrorKind::AddrInUse));
}
