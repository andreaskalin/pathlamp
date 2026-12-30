//! What is as it was before large files were parsed beside the loop
//! (release 5, large-file-parsed-beside-the-loop): small files, plain text,
//! a session without a change poster, pipes, and every way to a file but
//! `doc.open` and `nav.goto`. The jobs would be held, so a document that is
//! there was parsed at once.

mod large_file_common;

use large_file_common::*;
use pathlamp_core::command::Error;
use serde_json::{Value, json};

#[track_caller]
fn parsed_at_once(reader: &mut Reader, path: &str, kind: &str) {
    assert_whole(&reader.info(path), kind, 1);
    assert_eq!(reader.jobs(READ), [], "{path}");
}

#[test]
fn a_file_of_the_size_or_less_is_parsed_at_once() {
    let project = Project::new();
    let mut text = csv();
    text.truncate(LIMIT);
    let edge = project.file("edge.csv", &text);
    let mut reader = Reader::held();
    reader.open(&edge);
    parsed_at_once(&mut reader, &edge, "table");
    let small = project.path("other.md");
    reader.call("nav.goto", json!({ "path": small }));
    parsed_at_once(&mut reader, &small, "markdown");
}

#[test]
fn a_large_plain_text_file_needs_no_job() {
    let project = Project::new();
    let mut reader = Reader::held();
    // Neither its colours nor its headings make a text of these another.
    let late = format!("{}\u{1b}[31mred\u{1b}[0m\n", plain());
    for (name, text) in [
        ("big.txt", plain()),
        ("NOTES", plain()),
        ("late.log", late),
        ("headings.txt", markdown()),
    ] {
        let path = project.file(name, &text);
        reader.open(&path);
        parsed_at_once(&mut reader, &path, "text");
    }
}

#[test]
fn a_session_without_a_change_poster_parses_at_once() {
    let project = Project::new();
    let mut reader = Reader::at_once();
    for (name, text, kind) in [
        ("big.csv", csv(), "table"),
        ("big.md", markdown(), "markdown"),
        ("big.rs", source(), "source"),
    ] {
        let path = project.file(name, &text);
        assert_whole(&reader.open(&path), kind, 1);
        parsed_at_once(&mut reader, &path, kind);
    }
}

/// A loop alone, with no change poster, is not enough either.
#[test]
fn a_session_with_a_loop_and_no_change_poster_parses_at_once() {
    let project = Project::new();
    let mut reader = Reader::at_once();
    reader.session.set_job_waker(|| {});
    let path = project.file("big.csv", &csv());
    reader.open(&path);
    parsed_at_once(&mut reader, &path, "table");
}

#[test]
fn doc_parse_parses_at_once() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let parsed = reader.call("doc.parse", json!({ "path": path }));
    assert_eq!(parsed["document"]["kind"], "table");
    assert_eq!(reader.jobs(READ), []);
}

#[test]
fn a_followed_link_and_its_heading_are_parsed_at_once() {
    let project = Project::new();
    let big = project.file("big.md", &markdown());
    let links = project.file("links.md", "# Links\n\n[one](big.md#part-300)\n");
    let mut reader = Reader::held();
    reader.open(&links);
    let listed = reader.call("doc.links", json!({}));
    let link = listed["links"][0]["id"].clone();
    let followed = reader.call("nav.follow", json!({ "link": link }));
    assert_eq!(followed["location"]["path"], json!(big));
    let line = markdown().lines().position(|l| l == "## Part 300").unwrap() + 1;
    assert_eq!(followed["location"]["pos"]["line"], json!(line));
    parsed_at_once(&mut reader, &big, "markdown");
}

/// A mark in, and a step back to, a large file that is closed.
#[test]
fn a_mark_and_a_step_back_to_a_closed_file_parse_it_at_once() {
    let project = Project::new();
    let big = project.file("big.csv", &csv());
    let other = project.path("other.md");
    let steps: [(&str, Value); 2] = [("mark.jump", json!({"name": "A"})), ("nav.back", json!({}))];
    for (method, params) in steps {
        let mut reader = Reader::held();
        reader.open(&other);
        reader.call("mark.set", json!({"name": "A", "path": big, "line": 400}));
        // The entry to step back to is made by the mark, too.
        reader.call("mark.jump", json!({"name": "A"}));
        reader.call("nav.goto", json!({"path": other, "line": 3}));
        reader.call("doc.close", json!({ "path": big }));
        let there = reader.call(method, params);
        assert_eq!(there["path"], json!(big), "{method}: {there}");
        assert_eq!(there["pos"]["line"], 400, "{method}: {there}");
        parsed_at_once(&mut reader, &big, "table");
    }
}

/// A pipe is a stream, whatever its size and name: exchanged as it arrives.
#[cfg(unix)]
#[test]
fn a_large_pipe_is_read_as_a_stream() {
    use std::io::Write;

    let project = Project::new();
    let pipe = project.path("pipe.csv");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let (to, text) = (pipe.clone(), csv());
    let writer = std::thread::spawn(move || {
        let mut pipe = std::fs::OpenOptions::new().write(true).open(to).unwrap();
        pipe.write_all(text.as_bytes()).unwrap();
    });
    let mut reader = Reader::held();
    let opened = reader.open(&pipe);
    assert_eq!(opened["kind"], "table", "{opened}");
    while reader.info(&pipe)["complete"] != json!(true) {
        reader.posted.recv_timeout(WATCHDOG).expect("no more came");
        reader.call("doc.reload", json!({ "path": pipe }));
    }
    writer.join().unwrap();
    reader.call("doc.reload", json!({ "path": pipe }));
    let info = reader.info(&pipe);
    assert_eq!(info["kind"], "table", "{info}");
    assert_eq!(info.get("job"), None, "{info}");
    assert!(reader.document().text.text() == csv());
    assert_eq!(reader.jobs(READ), []);
}

/// A place that is not in the text is an error at once, as for any file, and
/// leaves nothing open and no job.
#[test]
fn a_position_that_is_not_in_the_file_is_an_error_and_starts_nothing() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let refused = reader.ask("nav.goto", json!({"path": path, "line": 10_000_000}));
    let kind = refused.as_ref().map_err(Error::kind);
    assert_eq!(kind, Err("nav.invalid_position"));
    assert_eq!(reader.call("doc.list", json!({})), json!({"documents": []}));
    assert!(
        !reader.states(READ).contains(&"running".to_owned()),
        "a job for a file that is not open"
    );
}
