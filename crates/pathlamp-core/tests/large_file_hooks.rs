//! Hooks and a large file that is parsed beside the loop: the hook on
//! `doc.opened` starts when the document is parsed, and the exchange of the
//! text for the parsed document is no reload to a hook (release 5,
//! programs-wait-for-a-large-file).
#![cfg(unix)]

mod large_file_common;
mod large_file_programs_common;

use std::fs;

use large_file_common::*;
use large_file_programs_common::*;
use serde_json::json;

const OPENED: &str = "hook:doc.opened";
const RELOADED: &str = "hook:doc.reloaded";

/// A program that writes the file it is told of, a line each run, in
/// `told`, and the bytes of its standard input in `given`.
fn telling(programs: &Programs) -> String {
    let (told, given) = (programs.path("told"), programs.path("given"));
    programs.program(
        "tell",
        &format!("echo \"$PATHLAMP_FILE $PATHLAMP_LANG\" >> '{told}'\nwc -c > '{given}'"),
    )
}

fn told(programs: &Programs) -> Vec<String> {
    let told = fs::read_to_string(programs.path("told")).unwrap_or_default();
    told.lines().map(str::to_owned).collect()
}

/// A reader whose hook on `event` is [`telling`].
fn told_of(event: &str) -> (Programs, Reader) {
    let programs = Programs::new();
    let program = telling(&programs);
    let reader = programs.reader(&hook(event, &program, "stdin = \"document\""));
    (programs, reader)
}

#[test]
fn the_hook_on_an_opening_starts_when_the_file_is_parsed() {
    for opening in ["doc.open", "nav.goto"] {
        let (programs, mut reader) = told_of("doc.opened");
        let project = Project::new();
        let path = project.file("big.rs", &source());
        reader.call(opening, json!({ "path": path }));
        reader.turn_often();
        assert_reading(&reader.info(&path));
        assert_eq!(reader.states(OPENED), [""; 0], "{opening}: before");
        reader.release();
        assert_whole(&reader.info(&path), "source", 2);
        assert_eq!(reader.states(OPENED).len(), 1, "{opening}: after");
        reader.settle(OPENED);
        reader.turn_often();
        assert_eq!(told(&programs), [format!("{path} rust")], "{opening}");
        let given = fs::read_to_string(programs.path("given")).unwrap();
        assert_eq!(given.trim(), source().len().to_string());
    }
}

/// The text stays then, and nothing more is awaited.
#[test]
fn the_hook_starts_when_the_parsing_fails_or_is_cancelled() {
    for cancelled in [false, true] {
        let (programs, mut reader) = told_of("doc.opened");
        let project = Project::new();
        let path = project.file("big.md", &markdown());
        let job = reader.open(&path)["job"].clone();
        reader.turn_often();
        assert_eq!(reader.states(OPENED), [""; 0], "{cancelled}: before");
        if cancelled {
            reader.call("job.cancel", json!({ "job": job }));
        } else {
            reader
                .broken
                .store(true, std::sync::atomic::Ordering::SeqCst);
            reader.release();
        }
        assert_whole(&reader.info(&path), "text", 1);
        assert_eq!(reader.states(OPENED).len(), 1, "{cancelled}: after");
        reader.settle(OPENED);
        assert_eq!(told(&programs), [format!("{path} ")], "{cancelled}");
    }
}

#[test]
fn the_hook_does_not_run_for_a_file_closed_before_it_was_parsed() {
    let (_programs, mut reader) = told_of("doc.opened");
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    reader.open(&path);
    reader.call("doc.close", json!({}));
    reader.release();
    reader.turn_often();
    assert_eq!(reader.states(OPENED), [""; 0]);
}

#[test]
fn closed_and_opened_again_the_hook_runs_for_the_second_opening_only() {
    let (_programs, mut reader) = told_of("doc.opened");
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    reader.open(&path);
    reader.call("doc.close", json!({}));
    reader.open(&path);
    reader.turn_often();
    assert_eq!(reader.states(OPENED), [""; 0]);
    reader.release();
    reader.turn_often();
    assert_eq!(reader.states(OPENED).len(), 1);
}

/// `PATHLAMP_FILE` and the standard input are of the file just opened, also
/// when the reader has gone on to another.
#[test]
fn a_hook_that_starts_late_is_told_of_the_file_that_was_opened() {
    let (programs, mut reader) = told_of("doc.opened");
    let project = Project::new();
    let path = project.file("big.rs", &source());
    reader.open(&path);
    let other = project.path("other.md");
    reader.open(&other);
    reader.settle(OPENED);
    assert_eq!(told(&programs), [format!("{other} ")]);
    reader.release();
    reader.settle(OPENED);
    let both = [format!("{other} "), format!("{path} rust")];
    assert_eq!(told(&programs), both);
    let given = fs::read_to_string(programs.path("given")).unwrap();
    assert_eq!(given.trim(), source().len().to_string());
}

/// A hook does not run for what it caused, also not later.
#[test]
fn the_large_file_that_a_hook_opens_does_not_run_it_again() {
    let programs = Programs::new();
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let program = programs.printing("open", &[&open_line(&path)]);
    let mut reader = programs.reader(&hook("doc.opened", &program, COMMANDS));
    reader.open(&project.path("other.md"));
    reader.until("the hook's line", |reader| {
        reader.ask("doc.info", json!({ "path": path })).is_ok()
    });
    reader.release();
    reader.settle(OPENED);
    reader.turn_often();
    assert_whole(&reader.info(&path), "markdown", 2);
    assert_eq!(reader.states(OPENED).len(), 1);
}

#[test]
fn the_exchange_runs_no_hook_on_reloads_and_a_reload_does() {
    let (_programs, mut reader) = told_of("doc.reloaded");
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    reader.open(&path);
    reader.events("");
    reader.release();
    reader.turn_often();
    assert_eq!(reader.events("doc.reloaded").len(), 1, "the event is there");
    assert_eq!(reader.states(RELOADED), [""; 0], "of the exchange");
    reader.call("doc.reload", json!({}));
    reader.settle(READ);
    reader.turn_often();
    assert_eq!(reader.states(RELOADED).len(), 1, "of the reload");
}

/// The exchange and the reload that was waiting for it are one turn. A new
/// text that is small takes the place of the old one without an exchange.
#[test]
fn a_reload_asked_for_while_the_file_is_read_runs_the_hook_once() {
    let large = format!("# New\n\n{}", markdown());
    for (text, revision) in [(large, 3), ("# New\n".to_owned(), 2)] {
        let (_programs, mut reader) = told_of("doc.reloaded");
        let project = Project::new();
        let path = project.file("big.md", &markdown());
        reader.open(&path);
        project.file("big.md", &text);
        reader.call("doc.reload", json!({}));
        reader.release();
        reader.turn_often();
        assert_whole(&reader.info(&path), "markdown", revision);
        assert_eq!(reader.states(RELOADED).len(), 1);
    }
}
