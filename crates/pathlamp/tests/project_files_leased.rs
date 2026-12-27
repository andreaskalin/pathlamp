//! A file that another process holds a lease on, as a file server does:
//! an open that does not wait is refused until the holder has given the
//! lease back. pathlamp waits for that for a while, so that it finds what
//! it finds without the lease, and goes on when the holder keeps it.
//! Linux only. Story project-files-looked-at-first, settled after the
//! review.
//!
//! The holder is this test process: a thread looks whether the lease is
//! being asked back, and gives it back or not.
#![cfg(target_os = "linux")]

mod common;
mod project_files_common;

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use project_files_common::{Ended, Project};
use serde_json::{Value, json};

/// The time an answer may take when the lease is kept: some seconds, and
/// far less than the 45 after which the system takes it back.
const KEPT: Duration = Duration::from_secs(15);

/// How long the obliging holder takes to give the lease back.
const HESITATES: Duration = Duration::from_millis(200);

/// `F_SETSIG` of `<fcntl.h>`, which the `libc` crate does not have.
const F_SETSIG: i32 = 10;

/// A lease on a file, held until dropped or asked back.
struct Lease {
    asked: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    holder: Option<JoinHandle<()>>,
}

impl Lease {
    /// Takes the lease; when somebody opens the file it is given back if
    /// `obliging`, and kept if not.
    fn on(path: &Path, obliging: bool) -> Lease {
        let file = File::options().read(true).write(true).open(path).unwrap();
        // The signal that says the lease is asked back is SIGIO, which
        // ends a process; SIGURG is ignored unless it is asked for.
        // SAFETY: fcntl with integer arguments on an open descriptor.
        let set =
            |command: i32, value: i32| unsafe { libc::fcntl(file.as_raw_fd(), command, value) };
        assert_eq!(set(F_SETSIG, libc::SIGURG), 0);
        assert_eq!(
            set(libc::F_SETLEASE, libc::F_WRLCK),
            0,
            "no lease on {}: {}",
            path.display(),
            std::io::Error::last_os_error()
        );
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
    fn assert_was_asked_back(&self) {
        assert!(self.asked.load(Ordering::Relaxed), "nobody opened the file");
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        let _ = self.holder.take().unwrap().join();
    }
}

/// `a.rs` and `b.rs`, which `.gitignore` leaves out, a file with no
/// extension, and an `.editorconfig` beside the project and in it.
fn project() -> Project {
    let project = Project::new();
    project.write("project/a.rs", "\tfn main() {}\n");
    project.write("project/b.rs", "\tfn main() {}\n");
    project.write("project/plain", "text\n");
    project.write("project/.gitignore", "b.rs\nplain\n");
    project.write(".editorconfig", "[*]\ntab_width = 3\n");
    project.write("project/.editorconfig", "[*]\ntab_width = 7\n");
    project
}

const SEARCH: [&str; 4] = ["run", "--wait", "search.tree", "pattern=main"];
const FINDER: [&str; 4] = ["run", "--wait", "search.files", "pattern="];
const INDEX: [&str; 3] = ["run", "--wait", "sym.index"];
const LIST: [&str; 4] = ["run", "fs.list", "path=.", "ignore=true"];
const CLASSIFY: [&str; 3] = ["run", "fs.classify", "path=plain"];
const RENDER: [&str; 2] = ["render", "a.rs"];

fn run_with_lease(args: &[&str], file: &str, obliging: bool) -> Ended {
    let project = project();
    let lease = Lease::on(&project.root.join(file), obliging);
    let ended = project.pathlamp_within(KEPT, args, "", None);
    lease.assert_was_asked_back();
    ended
}

/// `args` print the same whether `file` is leased or not, when the
/// holder gives the lease back.
#[track_caller]
fn as_without_the_lease(args: &[&str], file: &str) {
    let plain = project().pathlamp(args, "");
    assert_eq!(plain.code, Some(0), "{}", plain.stderr);
    let leased = run_with_lease(args, file, true);
    assert_eq!(leased.code, Some(0), "{args:?}: {}", leased.stderr);
    // What differs from run to run: the root, and the times.
    let same = |ended: &Ended| match serde_json::from_str::<Value>(&ended.stdout) {
        Ok(Value::Object(mut answer)) => {
            answer.remove("root");
            if let Some(Value::Array(entries)) = answer.get_mut("entries") {
                for entry in entries {
                    entry.as_object_mut().unwrap().remove("mtime");
                }
            }
            json!(answer).to_string()
        }
        _ => ended.stdout.clone(),
    };
    assert_eq!(same(&leased), same(&plain), "{args:?} with {file} leased");
    assert_eq!(leased.stderr, "", "{args:?}");
}

#[test]
fn the_rules_of_a_leased_ignore_file_hold() {
    for args in [&SEARCH[..], &FINDER, &INDEX, &LIST] {
        as_without_the_lease(args, ".gitignore");
    }
}

#[test]
fn a_leased_editorconfig_holds() {
    as_without_the_lease(&RENDER, ".editorconfig");
}

#[test]
fn a_leased_file_is_classified() {
    as_without_the_lease(&CLASSIFY, "plain");
}

/// The files that a walk finds are opened the same way.
#[test]
fn a_leased_file_is_searched_and_indexed() {
    for args in [&SEARCH[..], &INDEX] {
        as_without_the_lease(args, "a.rs");
    }
}

// A holder that keeps it.

#[test]
fn guard_the_commands_answer_when_the_lease_of_a_settings_file_is_kept() {
    for args in [&SEARCH[..], &FINDER, &INDEX, &LIST] {
        let ended = run_with_lease(args, ".gitignore", false);
        assert!(ended.result().is_object(), "{args:?}");
    }
    let ended = run_with_lease(&RENDER, ".editorconfig", false);
    assert_eq!(ended.code, Some(0), "{}", ended.stderr);
    // The width that the next file up gives.
    assert_eq!(ended.stdout, "   fn main() {}\n");
}

#[test]
fn guard_a_file_whose_lease_is_kept_is_an_error_to_classify() {
    let ended = run_with_lease(&CLASSIFY, "plain", false);
    assert_eq!(ended.code, Some(1), "{}", ended.stdout);
    assert!(ended.stderr.contains("fs.unreadable"), "{}", ended.stderr);
}

/// However many of them there are, they are waited for together.
#[test]
fn the_editorconfig_files_above_a_file_are_waited_for_together() {
    let project = project();
    let mut dir = String::from("project/");
    let mut leases = Vec::new();
    for _ in 0..5 {
        dir.push_str("d/");
        let settings = format!("{dir}.editorconfig");
        project.write(&settings, "[*]\ntab_width = 2\n");
        let settings = project.root.parent().unwrap().join(settings);
        leases.push(Lease::on(&settings, false));
    }
    let file = format!("{}a.rs", dir.strip_prefix("project/").unwrap());
    project.write(&format!("{dir}a.rs"), "\tx\n");
    let began = Instant::now();
    let ended = project.pathlamp_within(KEPT, &["render", &file], "", None);
    let took = began.elapsed();
    for lease in &leases {
        lease.assert_was_asked_back();
    }
    assert_eq!(ended.stdout, "       x\n", "{}", ended.stderr);
    // Two seconds for all of them, and not for each.
    assert!(took < Duration::from_secs(6), "{took:?}");
}
