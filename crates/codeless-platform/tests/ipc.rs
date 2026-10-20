//! The local socket: mode, path limit, live and stale sockets, and
//! removal on drop.
//!
//! In a test binary of its own: a test elsewhere that starts a process
//! forks, and a forked child holds every listening socket open until
//! it execs, which makes a just-dropped listener look live.
#![cfg(unix)]

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier, mpsc};
use std::thread;
use std::time::Duration;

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

/// Device and inode of the file at `path`.
fn identity(path: &Path) -> (u64, u64) {
    let metadata = fs::symlink_metadata(path).unwrap();
    (metadata.dev(), metadata.ino())
}

/// A socket file nobody listens on: a listener that went away without
/// cleaning up.
fn make_stale(path: &Path) {
    drop(UnixListener::bind(path).unwrap());
    assert!(path.exists());
}

/// How long a `bind` waiting for the lock is given to show that it does
/// not return. A `bind` that does not wait returns in far less.
const STILL_WAITING: Duration = Duration::from_millis(300);

/// How long a `bind` is given to return once nothing holds it up.
const RETURNS: Duration = Duration::from_secs(20);

#[test]
fn a_bind_waits_for_the_lock_and_then_finds_the_socket_that_replaced_the_stale_one() {
    let dir = scratch("lock");
    let path = dir.join("s.sock");
    make_stale(&path);

    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(".lock"))
        .unwrap();
    // SAFETY: flock on a file descriptor this test owns and keeps open.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);

    let (done, result) = mpsc::channel();
    let starter = {
        let path = path.clone();
        thread::spawn(move || {
            let bound = Listener::bind(&path);
            done.send(bound.map(drop)).unwrap();
        })
    };
    match result.recv_timeout(STILL_WAITING) {
        Err(mpsc::RecvTimeoutError::Timeout) => {}
        other => panic!("bind returned while the lock was held: {other:?}"),
    }

    // Another starter, holding the lock, replaces the stale file.
    fs::remove_file(&path).unwrap();
    let ours = UnixListener::bind(&path).unwrap();
    let before = identity(&path);
    // SAFETY: as above.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) }, 0);

    let bound = result
        .recv_timeout(RETURNS)
        .expect("bind returns once the lock is released");
    starter.join().unwrap();
    assert_eq!(
        bound.err().map(|e| e.kind()),
        Some(io::ErrorKind::AddrInUse)
    );
    assert_eq!(identity(&path), before, "our socket is untouched");
    drop(ours);
    fs::remove_dir_all(dir).unwrap();
}

/// Starters per round, and rounds. The race this guards against showed
/// up within a few rounds; enough rounds make it show up in every run.
const STARTERS: usize = 16;
const ROUNDS: usize = 200;

#[test]
fn of_many_starters_from_a_stale_socket_exactly_one_binds_and_the_others_are_told_it_is_in_use() {
    let dir = scratch("many");
    let path = dir.join("s.sock");
    for round in 0..ROUNDS {
        make_stale(&path);
        let barrier = Arc::new(Barrier::new(STARTERS));
        let starters: Vec<_> = (0..STARTERS)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let path = path.clone();
                thread::spawn(move || {
                    barrier.wait();
                    Listener::bind(&path)
                })
            })
            .collect();
        let results: Vec<_> = starters.into_iter().map(|t| t.join().unwrap()).collect();
        let mut bound = Vec::new();
        let mut refused = Vec::new();
        for result in results {
            match result {
                Ok(listener) => bound.push(listener),
                Err(error) => refused.push(error),
            }
        }
        assert_eq!(
            bound.len(),
            1,
            "round {round}: {} bound, not one",
            bound.len()
        );
        for error in &refused {
            assert_eq!(
                error.kind(),
                io::ErrorKind::AddrInUse,
                "round {round}: {error}"
            );
        }
        let _client = Stream::connect(&path).unwrap();
        bound[0].accept().unwrap();
        drop(bound);
        assert!(
            !path.exists(),
            "round {round}: the listener removed its socket"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_socket_that_cannot_be_probed_for_another_reason_than_refusal_is_left_alone() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("skipped: running as root, where a mode 0000 socket can still be connected to");
        return;
    }
    let dir = scratch("denied");
    let path = dir.join("s.sock");
    let live = Listener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    let before = identity(&path);

    let error = Listener::bind(&path).err();
    let after = fs::symlink_metadata(&path).map(|m| (m.dev(), m.ino()));
    assert_eq!(
        error.map(|e| e.kind()),
        Some(io::ErrorKind::PermissionDenied)
    );
    assert_eq!(after.ok(), Some(before), "the file is left alone");

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let _client = Stream::connect(&path).unwrap();
    live.accept().unwrap();
    drop(live);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_lock_file_has_mode_0600_and_stays_when_a_listener_is_dropped() {
    let dir = scratch("lockfile");
    let path = dir.join("s.sock");
    let lock = dir.join(".lock");
    drop(Listener::bind(&path).unwrap());
    assert!(!path.exists(), "dropping the listener removes the socket");
    let metadata = fs::symlink_metadata(&lock).expect("the lock file is there");
    assert!(metadata.is_file());
    assert_eq!(metadata.mode() & 0o777, 0o600);
    fs::remove_dir_all(dir).unwrap();
}

/// How long a test waits for something that must happen; a harness
/// limit, not a behaviour.
const HARNESS: Duration = Duration::from_secs(5);

#[test]
fn a_wake_returns_one_blocked_accept_as_interrupted_and_the_listener_still_accepts() {
    let dir = scratch("wake");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    let waker = listener.waker();
    let (kinds, results) = mpsc::channel();
    let accepting = thread::spawn(move || {
        for _ in 0..2 {
            let kind = match listener.accept() {
                Ok(_) => None,
                Err(error) => Some(error.kind()),
            };
            kinds.send(kind).unwrap();
        }
        listener
    });

    // The thread may not be inside accept yet: a wake before the call
    // is not lost.
    waker.wake();
    assert_eq!(
        results.recv_timeout(HARNESS),
        Ok(Some(io::ErrorKind::Interrupted)),
        "the wake returns the first accept"
    );

    let _client = Stream::connect(&path).unwrap();
    assert_eq!(
        results.recv_timeout(HARNESS),
        Ok(None),
        "one wake returns one accept; the second gets the connection"
    );
    drop(accepting.join().unwrap());
    fs::remove_dir_all(dir).unwrap();
}

/// The stream `accept` returns blocks: on macOS and the BSDs an accepted
/// socket inherits a non-blocking listener's flag, so the code must set
/// it blocking again. Observed through a read with nothing to read,
/// which blocks (`O_NONBLOCK` clear) instead of failing with
/// `WouldBlock`. Passes on Linux before the fix.
#[test]
fn the_accepted_stream_blocks_on_read() {
    let dir = scratch("blocking");
    let path = dir.join("s.sock");
    let listener = Listener::bind(&path).unwrap();
    let mut client = Stream::connect(&path).unwrap();
    let mut accepted = listener.accept().unwrap();

    let (outcomes, results) = mpsc::channel();
    let reading = thread::spawn(move || {
        let mut byte = [0u8; 1];
        outcomes
            .send(accepted.read(&mut byte).map_err(|e| e.kind()))
            .unwrap();
    });
    assert_eq!(
        results.recv_timeout(Duration::from_millis(300)),
        Err(mpsc::RecvTimeoutError::Timeout),
        "a read with nothing to read blocks"
    );
    client.write_all(b"x").unwrap();
    assert_eq!(results.recv_timeout(HARNESS), Ok(Ok(1)));
    reading.join().unwrap();
    drop(listener);
    fs::remove_dir_all(dir).unwrap();
}
