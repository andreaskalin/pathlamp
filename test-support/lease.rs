// A lease on a file, as a file server takes one. The holder is the test
// process: a thread looks whether the lease is being asked back, and
// gives it back or not, at once or after a while. Linux only.

// Not every test needs both ways of holding one.
#![allow(dead_code)]

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the obliging holder takes to give the lease back.
const HESITATES: Duration = Duration::from_millis(200);

/// `F_SETSIG` of `<fcntl.h>`, which the `libc` crate does not have.
const F_SETSIG: i32 = 10;

/// A lease on a file, held until dropped or asked back.
pub struct Lease {
    asked: Arc<OnceLock<Instant>>,
    done: Arc<AtomicBool>,
    holder: Option<JoinHandle<()>>,
}

impl Lease {
    /// Takes the lease; when somebody opens the file it is given back if
    /// `obliging`, and kept if not.
    pub fn on(path: &Path, obliging: bool) -> Lease {
        Lease::held(path, obliging.then_some(HESITATES))
    }

    /// Takes the lease, and gives it back when it has been asked back for
    /// `after`: a test of something that waits for as long as the lease is
    /// kept ends by itself.
    pub fn given_back(path: &Path, after: Duration) -> Lease {
        Lease::held(path, Some(after))
    }

    /// Takes the lease, and keeps it for `after` from when somebody opens
    /// the file; until it is dropped if that is `None`.
    fn held(path: &Path, after: Option<Duration>) -> Lease {
        let file = File::options().read(true).write(true).open(path).unwrap();
        // The signal that says the lease is asked back is SIGIO, which
        // ends a process; SIGURG is ignored unless it is asked for.
        // SAFETY: fcntl with integer arguments on an open descriptor.
        let set =
            |command: i32, value: i32| unsafe { libc::fcntl(file.as_raw_fd(), command, value) };
        assert_eq!(set(F_SETSIG, libc::SIGURG), 0);
        // Refused while the file is open elsewhere, as for a moment in a
        // child that a test beside this one is starting.
        let give_up = Instant::now() + Duration::from_secs(10);
        while set(libc::F_SETLEASE, libc::F_WRLCK) != 0 {
            let error = std::io::Error::last_os_error();
            assert!(
                error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < give_up,
                "no lease on {}: {error}",
                path.display()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let (asked, done) = <(Arc<OnceLock<Instant>>, Arc<AtomicBool>)>::default();
        let holder = {
            let (asked, done) = (Arc::clone(&asked), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    // SAFETY: as above. While it is asked back, the
                    // lease reads as what it is to become.
                    let lease = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLEASE) };
                    if lease != libc::F_WRLCK {
                        let since = asked.get_or_init(Instant::now);
                        if after.is_some_and(|after| since.elapsed() >= after) {
                            // Closing the file gives the lease back.
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            })
        };
        Lease {
            asked,
            done,
            holder: Some(holder),
        }
    }

    /// Without this a test would pass that never met the lease.
    #[track_caller]
    pub fn assert_was_asked_back(&self) {
        assert!(self.asked.get().is_some(), "nobody opened the file");
    }

    /// Since when the lease has been asked back, if it has.
    pub fn asked_at(&self) -> Option<Instant> {
        self.asked.get().copied()
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        let _ = self.holder.take().unwrap().join();
    }
}
