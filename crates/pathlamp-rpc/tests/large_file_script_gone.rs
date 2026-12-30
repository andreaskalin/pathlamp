//! A script that ends its connection while it waits for a large file leaves
//! the file and the job to the viewer, and no thread behind (release 5,
//! large-file-answers-a-script). The only test of its binary, because it
//! counts the process's threads.

#![cfg(unix)]

mod large_file_socket;

use std::thread;
use std::time::{Duration, Instant};

use large_file_socket::*;
use pathlamp_platform::host;
use serde_json::json;

/// The count of threads once it is `expected`, or the last one read.
fn settled_count(expected: Option<usize>) -> Option<usize> {
    let give_up = Instant::now() + Duration::from_secs(10);
    loop {
        let count = host::thread_count();
        if count == expected || Instant::now() >= give_up {
            return count;
        }
        thread::yield_now();
    }
}

#[test]
fn a_script_that_goes_away_while_it_waits_leaves_the_file_and_no_thread() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut other = viewer.client();
    // With a file open the session has the threads that watch it.
    let small = viewer.project.path("other.md");
    other.call(1, "doc.open", json!({ "path": small }));
    let before = host::thread_count();
    let mut script = viewer.client();
    script.send(2, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    script.disconnect();
    let info = as_opened(other.call(3, "doc.info", json!({})));
    assert_eq!(info["path"], path);
    assert_reading(&info);
    viewer.gate.open();
    other.call(4, "job.wait", json!({"job": info["job"]}));
    let info = other.call(5, "doc.info", json!({ "path": path }));
    assert_whole(&as_opened(info), "table", 2);
    if before.is_none() {
        println!("skipped: this system does not count a process's threads");
    }
    assert_eq!(settled_count(before), before, "threads");
}
