// A lease on a file, as a file server takes one. The holder is the test
// process: a thread looks whether the lease is being asked back, and
// gives it back or not. Linux only.

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the obliging holder takes to give the lease back.
const HESITATES: Duration = Duration::from_millis(200);

/// `F_SETSIG` of `<fcntl.h>`, which the `libc` crate does not have.
const F_SETSIG: i32 = 10;

/// A lease on a file, held until dropped or asked back.
pub struct Lease {
    asked: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    holder: Option<JoinHandle<()>>,
}

impl Lease {
    /// Takes the lease; when somebody opens the file it is given back if
    /// `obliging`, and kept if not.
    pub fn on(path: &Path, obliging: bool) -> Lease {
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
        let (asked, done) = <(Arc<AtomicBool>, Arc<AtomicBool>)>::default();
        let holder = {
            let (asked, done) = (Arc::clone(&asked), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    // SAFETY: as above. While it is asked back, the
                    // lease reads as what it is to become.
                    let lease = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLEASE) };
                    if lease != libc::F_WRLCK {
                        asked.store(true, Ordering::Relaxed);
                        if obliging {
                            std::thread::sleep(HESITATES);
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
        assert!(self.asked.load(Ordering::Relaxed), "nobody opened the file");
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        let _ = self.holder.take().unwrap().join();
    }
}
