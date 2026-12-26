//! Listing sessions when one of them has a full accept queue (a viewer
//! suspended with Ctrl-Z while clients kept connecting): the listing
//! must not block on it, so `session.list` keeps its half second. On
//! Linux such a session is listed, with its name and socket only.
#![cfg(unix)]

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_rpc::client::{list_sessions, session_list_result};
use pathlamp_rpc::{Server, socket_path_in};
use serde_json::{Value, json};

/// How long a call is given before it counts as blocked.
const PROMPT: Duration = Duration::from_secs(5);

fn dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-lf-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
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

/// A socket at `path` with a backlog of one that never accepts, and the
/// non-blocking connections that fill its queue.
fn full(path: &Path) -> Vec<OwnedFd> {
    let listener = unix_socket();
    let (address, len) = address(path);
    // SAFETY: bind and listen on a descriptor owned here.
    unsafe {
        assert_eq!(
            libc::bind(listener.as_raw_fd(), (&raw const address).cast(), len),
            0
        );
        assert_eq!(libc::listen(listener.as_raw_fd(), 1), 0);
    }
    let mut held = vec![listener];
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
        held.push(client);
    }
    held
}

/// A session that answers `session.info` with a root.
fn answering(dir: &Path, name: &str) -> Server {
    let sink = |line: String, reply: Sender<String>| {
        let request: Value = serde_json::from_str(&line).unwrap();
        let info = json!({"name": "ok", "root": "/r", "current": null});
        let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": info});
        let _ = reply.send(response.to_string());
        true
    };
    Server::bind(&socket_path_in(dir, name).unwrap(), sink).unwrap()
}

fn promptly<T: Send + 'static>(what: &str, call: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, result) = mpsc::channel();
    thread::spawn(move || {
        let _ = done.send(call());
    });
    result
        .recv_timeout(PROMPT)
        .unwrap_or_else(|_| panic!("{what} blocked on a socket whose queue is full"))
}

#[test]
fn listing_does_not_block_on_a_session_with_a_full_queue() {
    let (_tmp, dir) = dir("names");
    let _ok = answering(&dir, "ok");
    let _full = full(&dir.join("busy.sock"));
    let probe = dir.clone();
    let names: Vec<String> = promptly("list_sessions", move || {
        list_sessions(&probe).into_iter().map(|s| s.name).collect()
    });
    if cfg!(target_os = "linux") {
        assert_eq!(names, ["busy", "ok"]);
    }
}

#[test]
fn session_list_keeps_its_half_second_with_a_session_with_a_full_queue() {
    let (_tmp, dir) = dir("result");
    let _ok = answering(&dir, "ok");
    let _full = full(&dir.join("busy.sock"));
    // A busy machine can make any one call slow: the fastest of some
    // counts.
    let mut answer = None;
    let round = || {
        let probe = dir.clone();
        let started = Instant::now();
        answer = Some(promptly("session.list", move || {
            session_list_result(&probe)
        }));
        [started.elapsed()]
    };
    in_turns(1, round, |&[took]| took < Duration::from_millis(1500))
        .unwrap_or_else(|[took]| panic!("took {took:?}"));
    let result = answer.expect("one round at least");
    let sessions = result["sessions"].as_array().unwrap();
    let ok = sessions.iter().find(|s| s["name"] == "ok").unwrap();
    assert_eq!(ok["root"], "/r");
    if let Some(busy) = sessions.iter().find(|s| s["name"] == "busy") {
        assert_eq!(
            *busy,
            json!({"name": "busy", "socket": dir.join("busy.sock").to_string_lossy()})
        );
    }
}
