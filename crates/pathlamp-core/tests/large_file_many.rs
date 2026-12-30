//! Many large files opened at once are parsed a few at a time: what a parse
//! takes beside its document is not taken once for each of them, and one
//! that was closed before its turn is not parsed at all (release 5,
//! large-file-answers-a-script).

mod large_file_common;

use std::time::Duration;

use large_file_common::*;
use serde_json::json;

/// How many files are parsed at once.
const AT_ONCE: usize = 4;

/// Long enough for a thread that nothing holds to come to the gate.
const A_WHILE: Duration = Duration::from_millis(300);

/// `count` large files, opened; the jobs of the first ones are at the gate.
fn opened(count: usize) -> (Project, Reader, Vec<String>) {
    let project = Project::new();
    let mut reader = Reader::held();
    let paths: Vec<String> = (0..count)
        .map(|n| project.file(&format!("big{n}.csv"), &csv()))
        .collect();
    for path in &paths {
        assert_reading(&reader.open(path));
    }
    reader.gate.wait_arrived(AT_ONCE);
    (project, reader, paths)
}

#[test]
fn a_few_files_are_parsed_at_once_and_the_others_after_them() {
    let (_project, mut reader, paths) = opened(AT_ONCE + 3);
    std::thread::sleep(A_WHILE);
    assert_eq!(reader.gate.arrived(), AT_ONCE);
    reader.release();
    for path in &paths {
        assert_whole(&reader.info(path), "table", 2);
    }
}

#[test]
fn a_file_closed_before_its_turn_is_not_parsed() {
    let (_project, mut reader, paths) = opened(AT_ONCE + 1);
    for path in &paths {
        reader.call("doc.close", json!({ "path": path }));
    }
    reader.gate.open();
    // The job of a file opened now has its turn after them.
    reader.open(&paths[0]);
    reader.settle(READ);
    assert_whole(&reader.info(&paths[0]), "table", 2);
    std::thread::sleep(A_WHILE);
    assert_eq!(reader.gate.arrived(), AT_ONCE + 1, "and the one opened now");
}

#[test]
fn a_job_that_fails_gives_its_turn_to_the_next() {
    let project = Project::new();
    let mut reader = Reader::held();
    reader
        .broken
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let broken: Vec<String> = (0..AT_ONCE)
        .map(|n| project.file(&format!("broken{n}.csv"), &csv()))
        .collect();
    for path in &broken {
        reader.open(path);
    }
    reader.release();
    reader
        .broken
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let path = project.file("big.csv", &csv());
    reader.open(&path);
    reader.settle(READ);
    assert_whole(&reader.info(&path), "table", 2);
}
