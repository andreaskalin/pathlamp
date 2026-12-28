//! A file that is something else at the open than it was when it was
//! looked at: a named pipe that nobody typed is not waited for, however
//! the two take turns under the name (story leased-document-in-time).
//! Linux only, where two names change places in one step.
#![cfg(target_os = "linux")]

mod common;
mod typed_pipes_common;

use std::ffi::CString;
use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::json;
use typed_pipes_common::Place;

const TEXT: &str = "# Head\n\nits text\n";

/// How long the reloads go on.
const FOR: Duration = Duration::from_secs(3);

/// A reload that has not ended by now waits for a writer.
const WAITS: Duration = Duration::from_secs(2);

/// The files `one` and `other` change places.
fn change_places(one: &CString, other: &CString) {
    // By its number: musl's library has no function for it.
    // SAFETY: two NUL-terminated paths that live across the call.
    let changed = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            one.as_ptr(),
            libc::AT_FDCWD,
            other.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    assert_eq!(changed, 0, "{}", std::io::Error::last_os_error());
}

/// Lets go whoever waits in an open of the pipe, which is at one of
/// `paths`: a writer comes, writes nothing and leaves.
fn let_go(paths: [&str; 2]) {
    for path in paths {
        if std::fs::metadata(path).is_ok_and(|metadata| !metadata.is_file()) {
            let mut options = OpenOptions::new();
            options.write(true).custom_flags(libc::O_NONBLOCK);
            drop(options.open(path));
        }
    }
}

#[test]
fn a_reload_never_waits_for_a_pipe_that_takes_the_place_of_the_file() {
    let place = Place::new();
    place.write("a.md", TEXT);
    let (path, pipe) = (place.path("a.md"), place.pipe("pipe"));
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let ended = AtomicBool::new(false);
    // Since when the reload that runs has run.
    let since = Mutex::new(Instant::now());
    let waited = std::thread::scope(|scope| {
        let exchanging = scope.spawn(|| {
            let names = [&path, &pipe].map(|path| CString::new(path.as_str()).unwrap());
            let mut waited = 0;
            while !ended.load(Ordering::Relaxed) {
                if since.lock().unwrap().elapsed() < WAITS {
                    change_places(&names[0], &names[1]);
                } else {
                    waited += 1;
                    let_go([&path, &pipe]);
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            waited
        });
        let began = Instant::now();
        let (mut read, mut refused) = (0, 0);
        while began.elapsed() < FOR {
            *since.lock().unwrap() = Instant::now();
            match session.dispatch("doc.reload", json!({})) {
                Ok(_) => read += 1,
                Err(error) => {
                    refused += 1;
                    assert_eq!(error.kind(), "doc.unreadable", "{error:?}");
                    let message = error.message();
                    assert!(message.ends_with("is a named pipe"), "{error:?}");
                }
            }
            if since.lock().unwrap().elapsed() >= WAITS {
                break;
            }
            let text = session.dispatch("doc.text", json!({})).unwrap();
            assert_eq!(text["text"], TEXT);
        }
        ended.store(true, Ordering::Relaxed);
        println!("{read} read, {refused} refused");
        (exchanging.join().unwrap(), read, refused)
    });
    let (waited, read, refused) = waited;
    assert_eq!(
        waited, 0,
        "a reload waited for the pipe, after {read} read and {refused} refused"
    );
    assert!(read > 0 && refused > 0, "{read} read, {refused} refused");
}
