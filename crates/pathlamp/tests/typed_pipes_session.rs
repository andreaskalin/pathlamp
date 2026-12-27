//! A pipe that a path names, in a session that streams (`serve`): the
//! commands do with it what they do with `-` (story
//! process-substitution-opens). The real binary serving headless, asked
//! over its socket.
//!
//! The pipes are written to by the test. The pipe of a `<(…)` is one
//! that `bash` made and the server has inherited, as `/dev/fd/N`.
//! Every wait has a limit; every program ends with the test.
#![cfg(unix)]

mod common;
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
mod typed_pipes_common;

use std::os::unix::fs::symlink;
use std::time::{Duration, Instant};

use in_turns::in_turns;
use serde_json::{Value, json};
use typed_pipes_common::*;

const HEAD: &str = "# Head\n\nfirst words\n\n";
const MORE: &str = "second words\n";
const LAST: &str = "last words\n";

/// The path of the pipe that [`substituted`] gives the server.
const FD: &str = "/dev/fd/7";

/// A server that has the pipe of a `<(…)` as `FD`, and the writer of it.
fn substituted() -> (Place, Feed, Server) {
    let place = Place::new();
    let (from, feed) = place.feed("from");
    let server = Server::start_after(&place, &substitution(7, &from));
    (place, feed, server)
}

/// A server beside the named pipe `name`: also its path and its writer.
fn named(name: &str) -> (Place, String, Feed, Server) {
    let place = Place::new();
    let (path, feed) = place.feed(name);
    let server = Server::start(&place);
    (place, path, feed, server)
}

// `doc.open`, `nav.goto` and `doc.info`.

#[test]
fn doc_open_of_a_substitution_streams_it() {
    let (_place, mut feed, server) = substituted();
    feed.write(HEAD);
    assert_eq!(server.open(FD)["path"], FD);
    server.shows(FD, HEAD);
    let info = server.info(FD);
    assert_eq!(info["kind"], "markdown", "{info}");
    assert_eq!(info["complete"], false, "{info}");
    feed.write(MORE);
    server.shows(FD, &[HEAD, MORE].concat());
    assert_eq!(server.info(FD)["complete"], false);
    drop(feed);
    server.complete(FD);
    assert_eq!(server.text(FD), [HEAD, MORE].concat());
}

#[test]
fn doc_open_of_a_named_pipe_streams_it() {
    for name in ["p.md", "p.unknownext", "p"] {
        let (_place, path, mut feed, server) = named(name);
        feed.write(HEAD);
        assert_eq!(server.open(&path)["path"], *path);
        server.shows(&path, HEAD);
        assert_eq!(server.info(&path)["complete"], false, "{name}");
        feed.write(MORE);
        server.shows(&path, &[HEAD, MORE].concat());
        drop(feed);
        server.complete(&path);
        assert_eq!(server.text(&path), [HEAD, MORE].concat(), "{name}");
    }
}

#[test]
fn nav_goto_streams_a_pipe_as_doc_open_does() {
    let (place, mut feed, server) = substituted();
    let (path, mut other) = place.feed("p.md");
    for (pipe, feed) in [(FD, &mut feed), (path.as_str(), &mut other)] {
        let location = server.result("nav.goto", json!({ "path": pipe }));
        assert_eq!(location["path"], pipe, "{location}");
        assert_eq!(server.current(), pipe);
        feed.write(HEAD);
        server.shows(pipe, HEAD);
        assert_eq!(server.info(pipe)["complete"], false);
        let location = server.result("nav.goto", json!({"path": pipe, "line": 3}));
        assert_eq!(location["pos"]["line"], 3, "{location}");
        // A line that has not arrived, as for `-`.
        let error = server.error("nav.goto", json!({"path": pipe, "line": 99}));
        assert_error(&error, -32602, "nav.invalid_position");
    }
}

/// Nothing is written and, for the named pipe, there is no writer, so an
/// open of it waits. The bound is the one `-` is held to in
/// `stdin_idle_producer.rs`.
#[test]
fn a_pipe_that_nobody_writes_to_opens_empty_at_once() {
    const OPEN_WITHIN: Duration = Duration::from_millis(900);
    for method in ["doc.open", "nav.goto"] {
        // A busy machine can make any one run slow: the fastest counts.
        let open = || {
            let place = Place::new();
            let path = place.pipe("p");
            let (from, _feed) = place.feed("from");
            let server = Server::start_after(&place, &substitution(7, &from));
            [path.as_str(), FD].map(|pipe| {
                let started = Instant::now();
                server.result(method, json!({ "path": pipe }));
                let took = started.elapsed();
                assert_eq!(server.text(pipe), "");
                assert_eq!(server.info(pipe)["complete"], false, "{pipe}");
                took
            })
        };
        in_turns(1, open, |took| took.iter().all(|&took| took < OPEN_WITHIN))
            .unwrap_or_else(|took| panic!("{method} took {took:?}"));
    }
}

#[test]
fn a_writer_that_comes_late_is_read() {
    let place = Place::new();
    let path = place.pipe("p.md");
    let server = Server::start(&place);
    server.open(&path);
    assert_eq!(server.info(&path)["complete"], false);
    let _writer = waiting_writer(&place, &path, HEAD);
    server.complete(&path);
    server.shows(&path, HEAD);
}

/// By the code that reads `-`: a character whose bytes come apart is
/// not shown until it is whole.
#[test]
fn a_character_cut_between_two_writes_is_shown_when_it_is_whole() {
    let (_place, path, mut feed, server) = named("p");
    server.open(&path);
    feed.write(b"caf\xC3");
    server.shows(&path, "caf");
    feed.write(b"\xA9 au lait\n");
    server.shows(&path, "caf\u{e9} au lait\n");
}

#[test]
fn doc_reloaded_is_published_as_a_pipe_arrives() {
    let (_place, path, mut feed, server) = named("p.md");
    feed.write(HEAD);
    server.open(&path);
    server.shows(&path, HEAD);
    let before = server.info(&path)["revision"].as_u64().unwrap();
    feed.write(MORE);
    server.shows(&path, &[HEAD, MORE].concat());
    let after = server.info(&path);
    assert!(after["revision"].as_u64().unwrap() > before, "{after}");
    assert_eq!(after["blocks"], 3, "{after}");
}

// The path.

#[test]
fn a_typed_name_is_made_absolute_and_names_one_document() {
    let (_place, path, mut feed, server) = named("p.md");
    feed.write(HEAD);
    assert_eq!(server.open("p.md")["path"], *path);
    server.shows(&path, HEAD);
    assert_eq!(server.open("./p.md")["path"], *path);
    assert_eq!(server.open(&path)["path"], *path);
    let location = server.result("nav.goto", json!({"path": "p.md"}));
    assert_eq!(location["path"], *path);
    assert_eq!(server.open_paths(), [path.as_str()]);
    assert_eq!(server.info("p.md")["complete"], false);
    server.result("doc.close", json!({"path": "p.md"}));
    assert!(server.open_paths().is_empty());
}

/// The last step of the path is not followed: the document has the name
/// typed, and its kind by that name.
#[test]
fn a_symbolic_link_to_a_pipe_keeps_its_own_name() {
    let (place, real, mut feed, server) = named("real");
    let way = place.path("way.md");
    symlink(&real, &way).unwrap();
    let opened = server.open(&way);
    assert_eq!(opened["path"], *way, "{opened}");
    assert_eq!(opened["kind"], "markdown", "{opened}");
    feed.write("plain words\n");
    server.shows(&way, "plain words\n");
    assert_eq!(server.info(&way)["kind"], "markdown");
}

// The kind.

/// `first` and then `more` written to the pipe `name`: the kind before
/// any text, after the first and after more.
#[track_caller]
fn kinds(name: &str, first: &str, more: &str) -> [Value; 3] {
    let (_place, path, mut feed, server) = named(name);
    server.open(&path);
    let empty = server.info(&path)["kind"].clone();
    feed.write(first);
    server.shows(&path, first);
    let begun = server.info(&path)["kind"].clone();
    feed.write(more);
    server.shows(&path, &[first, more].concat());
    [empty, begun, server.info(&path)["kind"].clone()]
}

#[test]
fn a_name_that_says_the_kind_decides_it_whatever_the_text() {
    // Text that by itself would be of another kind.
    assert_eq!(kinds("p.md", "plain\n", "words\n"), ["markdown"; 3]);
    assert_eq!(kinds("p.rs", "# Head\n", "fn main() {}\n"), ["source"; 3]);
    assert_eq!(kinds("p.csv", "a,b\n", "1,2\n"), ["table"; 3]);
}

#[test]
fn without_an_extension_the_first_text_decides_the_kind() {
    for (first, more, kind) in [
        ("# Head\n", "words\n", "markdown"),
        ("#!/bin/sh\necho 1\n", "echo 2\n", "source"),
        // Not looked for again: with its first line blank the text is
        // plain, though a heading comes.
        ("\n", "# Head\n", "text"),
    ] {
        let [_, begun, later] = kinds("p", first, more);
        assert_eq!([&begun, &later], [kind; 2], "{first:?}");
    }
}

// Several at once.

#[test]
fn pipes_standard_input_and_a_file_are_open_beside_each_other() {
    let place = Place::new();
    let (from, mut one) = place.feed("from");
    let (path, mut two) = place.feed("p.md");
    let mut server = Server::start_after(&place, &substitution(7, &from));
    let file = place.path("other.md");
    for name in [FD, &path, "-", &file] {
        server.open(name);
    }
    let mut all = vec![FD.to_owned(), path.clone(), "-".to_owned(), file.clone()];
    all.sort();
    assert_eq!(server.open_paths(), all);
    // Each in two parts, in turn.
    for part in ["a", "b"] {
        two.write(format!("named {part}\n"));
        server.write_stdin(&format!("input {part}\n"));
        one.write(format!("made {part}\n"));
    }
    server.shows(FD, "made a\nmade b\n");
    server.shows(&path, "named a\nnamed b\n");
    server.shows("-", "input a\ninput b\n");
    // One ends, and the others go on.
    drop(two);
    server.complete(&path);
    assert_eq!(server.info(FD)["complete"], false);
    assert_eq!(server.info("-")["complete"], false);
    server.result("doc.close", json!({ "path": path }));
    one.write("made c\n");
    server.shows(FD, "made a\nmade b\nmade c\n");
    assert_eq!(server.text(&file), "# Other\n\nbeside\n");
}

// `doc.reload`.

#[test]
fn doc_reload_of_a_pipe_takes_what_has_arrived_and_reads_nothing_again() {
    let (_place, path, mut feed, server) = named("p.md");
    feed.write(HEAD);
    server.open(&path);
    server.shows(&path, HEAD);
    for params in [json!({ "path": path }), json!({})] {
        let before = server.info(&path)["revision"].clone();
        let reloaded = server.result("doc.reload", params);
        assert_eq!(reloaded["path"], *path, "{reloaded}");
        // Nothing new: as for `-`, no new revision.
        assert_eq!(reloaded["revision"], before, "{reloaded}");
        assert!(reloaded.get("line").is_none(), "{reloaded}");
    }
    feed.write(MORE);
    server.shows(&path, &[HEAD, MORE].concat());
    drop(feed);
    server.complete(&path);
    let reloaded = server.result("doc.reload", json!({ "path": path }));
    assert_eq!(reloaded["path"], *path, "{reloaded}");
    assert_eq!(server.text(&path), [HEAD, MORE].concat());
}

#[test]
fn doc_reload_of_a_pipe_that_is_not_open_is_refused() {
    let (_place, path, mut feed, server) = named("p.md");
    feed.write(HEAD);
    server.open(&path);
    server.shows(&path, HEAD);
    server.result("doc.close", json!({ "path": path }));
    let error = server.error("doc.reload", json!({ "path": path }));
    assert_error(&error, 1001, "doc.not_open");
}

// `doc.close`, and opening it again.

/// Opens a pipe, closes it, has more arrive, and opens it again by
/// `opener`: it holds everything.
fn opens_again(before: &[(&str, Value)], opener: (&str, Value)) {
    let (place, path, mut feed, server) = named("p.md");
    let filled = |params: &Value| {
        let text = params.to_string().replace("PIPE", &path);
        serde_json::from_str::<Value>(&text).unwrap()
    };
    server.open(&place.path("other.md"));
    feed.write(HEAD);
    server.open(&path);
    server.shows(&path, HEAD);
    for (method, params) in before {
        server.result(method, filled(params));
    }
    server.result("doc.close", json!({ "path": path }));
    assert_eq!(server.open_paths(), [place.path("other.md")]);
    feed.write(MORE);
    server.result(opener.0, filled(&opener.1));
    assert_eq!(server.current(), *path);
    server.shows(&path, &[HEAD, MORE].concat());
    feed.write(LAST);
    server.shows(&path, &[HEAD, MORE, LAST].concat());
    // Again, when the writer has ended.
    drop(feed);
    server.complete(&path);
    server.result("doc.close", json!({ "path": path }));
    server.result(opener.0, filled(&opener.1));
    assert_eq!(server.text(&path), [HEAD, MORE, LAST].concat());
    let info = server.info(&path);
    assert_eq!(info["complete"], true, "{info}");
    assert_eq!(info["kind"], "markdown", "{info}");
}

#[test]
fn doc_open_of_a_closed_pipe_shows_all_that_has_arrived() {
    opens_again(&[], ("doc.open", json!({"path": "PIPE"})));
}

#[test]
fn nav_goto_of_a_closed_pipe_shows_all_that_has_arrived() {
    opens_again(&[], ("nav.goto", json!({"path": "PIPE"})));
}

#[test]
fn mark_jump_to_a_closed_pipe_shows_all_that_has_arrived() {
    // Upper case: a lower-case mark belongs to the current document.
    let mark = json!({"name": "A", "path": "PIPE", "line": 3});
    opens_again(&[("mark.set", mark)], ("mark.jump", json!({"name": "A"})));
}

#[test]
fn a_closed_substitution_opens_again_with_all_that_has_arrived() {
    let (_place, mut feed, server) = substituted();
    feed.write(HEAD);
    server.open(FD);
    server.shows(FD, HEAD);
    server.result("doc.close", json!({ "path": FD }));
    feed.write(MORE);
    drop(feed);
    server.open(FD);
    server.shows(FD, &[HEAD, MORE].concat());
    server.complete(FD);
}

// It is no file.

#[test]
fn bookmark_set_refuses_a_pipe() {
    let (_place, mut feed, server) = substituted();
    feed.write(HEAD);
    let error = server.error("bookmark.set", json!({"name": "a", "path": FD}));
    assert_error(&error, 1003, "doc.not_a_file");
    server.open(FD);
    let error = server.error("bookmark.set", json!({"name": "a", "path": FD}));
    assert_error(&error, 1003, "doc.not_a_file");
}

#[test]
fn bookmark_set_refuses_a_named_pipe_open_or_not() {
    let (_place, path, _feed, server) = named("p.md");
    for typed in [path.as_str(), "p.md"] {
        let error = server.error("bookmark.set", json!({"name": "a", "path": typed}));
        assert_error(&error, 1003, "doc.not_a_file");
    }
    server.open(&path);
    let error = server.error("bookmark.set", json!({"name": "a", "path": path}));
    assert_error(&error, 1003, "doc.not_a_file");
    let list = server.result("bookmark.list", json!({}));
    assert_eq!(list["bookmarks"], json!([]), "{list}");
}

#[test]
fn a_pipe_is_not_watched_and_is_no_visited_file() {
    let (_place, path, _feed, server) = named("p.md");
    server.open(&path);
    server.open("other.md");
    let info = server.info(&path);
    assert_eq!(info["complete"], false, "{info}");
    // The reason a file is not watched: there is none for a pipe.
    assert!(info.get("unwatched").is_none(), "{info}");
    let visited = server.result("nav.visited", json!({}));
    let visited = visited["entries"].as_array().unwrap();
    assert_eq!(visited.len(), 1, "only the file: {visited:?}");
}

/// P103: a closed document that cannot be read again leaves the history.
#[test]
fn a_closed_pipe_leaves_the_history_and_back_goes_on_to_the_place_before() {
    let place = Place::new();
    let (from, mut one) = place.feed("from");
    let (path, mut two) = place.feed("p.md");
    let server = Server::start_after(&place, &substitution(7, &from));
    let file = place.path("other.md");
    one.write(HEAD);
    two.write(HEAD);
    server.open(&file);
    server.open(FD);
    server.open(&path);
    assert_eq!(server.history(), [file.as_str(), FD, &path]);
    // Open, it is gone back to as any document.
    let back = server.result("nav.back", json!({}));
    assert_eq!(back["path"], FD, "{back}");
    let forward = server.result("nav.forward", json!({}));
    assert_eq!(forward["path"], *path, "{forward}");
    server.result("doc.close", json!({ "path": FD }));
    assert_eq!(server.history(), [file.as_str(), &path]);
    let back = server.result("nav.back", json!({}));
    assert_eq!(back["path"], *file, "{back}");
    server.result("doc.close", json!({ "path": path }));
    assert_eq!(server.history(), [file.as_str()]);
    let error = server.error("nav.forward", json!({}));
    assert_eq!(error["code"], 1002, "{error}");
}

// What is done in it.

#[test]
fn a_search_goes_on_in_what_arrives() {
    let (_place, mut feed, server) = substituted();
    feed.write(HEAD);
    server.open(FD);
    server.shows(FD, HEAD);
    let pattern = json!({"pattern": "words", "mode": "regex", "direction": "forward"});
    let found = server.result("search.start", pattern);
    assert_eq!(found["match"]["start"]["line"], 3, "{found}");
    server.result("search.accept", json!({}));
    feed.write(MORE);
    server.shows(FD, &[HEAD, MORE].concat());
    let next = server.result("search.next", json!({}));
    assert_eq!(next["pos"]["line"], 5, "{next}");
    let matches = server.result("text.search", json!({"path": FD, "pattern": "words"}));
    assert_eq!(matches["ranges"].as_array().unwrap().len(), 2, "{matches}");
}

#[test]
fn marks_are_set_and_jumped_to_in_a_pipe() {
    let (place, mut feed, server) = substituted();
    feed.write(HEAD);
    server.open(FD);
    server.shows(FD, HEAD);
    server.result("mark.set", json!({"name": "a", "path": FD, "line": 3}));
    server.result("mark.set", json!({"name": "B", "path": FD, "line": 3}));
    feed.write(MORE);
    server.shows(FD, &[HEAD, MORE].concat());
    let jumped = server.result("mark.jump", json!({"name": "a"}));
    assert_eq!(jumped["pos"]["line"], 3, "{jumped}");
    server.open(&place.path("other.md"));
    let jumped = server.result("mark.jump", json!({"name": "B"}));
    assert_eq!(jumped["path"], FD, "{jumped}");
    assert_eq!(jumped["pos"]["line"], 3, "{jumped}");
}

/// A link in what a command prints is relative to the working directory,
/// as in standard input.
#[test]
fn a_link_in_a_substitution_leads_from_the_working_directory_as_in_dash() {
    let (place, mut feed, mut server) = substituted();
    let text = "[beside](other.md)\n";
    let text = format!("# Head\n\n{text}");
    feed.write(&text);
    server.write_stdin(&text);
    for name in ["-", FD] {
        server.open(name);
        server.shows(name, &text);
        let links = server.result("doc.links", json!({"path": name, "check": true}));
        assert_eq!(links["links"][0]["broken"], false, "{name}: {links}");
        let followed = server.result("nav.follow", json!({"link": "l1"}));
        let path = &followed["location"]["path"];
        assert_eq!(*path, place.path("other.md"), "{name}: {followed}");
    }
}

/// Nobody typed it, though a reader typed the path of the document.
#[test]
fn a_link_in_a_pipe_to_a_pipe_is_refused() {
    let (place, mut feed, server) = substituted();
    let target = place.pipe("q.md");
    feed.write("# Head\n\n[go](q.md)\n");
    server.open(FD);
    server.shows(FD, "# Head\n\n[go](q.md)\n");
    let error = server.error("nav.follow", json!({"link": "l1"}));
    assert_says(&error, &target, "named pipe");
    assert!(nobody_reads(&target));
}

// The commands that only read a `path`.

const READERS: [(&str, &str); 10] = [
    ("doc.parse", "{}"),
    ("doc.blocks", "{}"),
    ("doc.links", "{}"),
    ("doc.outline", "{}"),
    ("doc.text", "{}"),
    ("sym.outline", "{}"),
    ("text.search", r#"{"pattern": "first"}"#),
    ("mark.set", r#"{"name": "a"}"#),
    ("mark.set", r#"{"name": "b", "line": 1}"#),
    ("sym.definition", r#"{"line": 1, "col": 3}"#),
];

fn reading(params: &str, path: &str) -> Value {
    let mut params: Value = serde_json::from_str(params).unwrap();
    params["path"] = json!(path);
    params
}

/// As for `-`, and with nothing taken from the pipe: only the reader
/// thread of an open pipe reads it.
#[test]
fn a_reader_of_a_pipe_that_is_not_open_is_refused_and_does_not_open_it() {
    let mut failures = Vec::new();
    for (method, params) in READERS {
        let place = Place::new();
        let path = place.pipe("p.md");
        let server = Server::start(&place);
        match server.answer(method, reading(params, &path)) {
            Ok(Err(error)) if error["data"]["kind"] == "doc.not_open" => {}
            other => failures.push(format!("{method}: {other:?}")),
        }
        if !nobody_reads(&path) {
            failures.push(format!("{method}: the pipe was opened"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn a_reader_of_an_open_pipe_reads_the_document_and_takes_nothing() {
    let mut failures = Vec::new();
    for (method, params) in READERS {
        let (_place, path, mut feed, server) = named("p.md");
        feed.write(HEAD);
        server.open(&path);
        server.shows(&path, HEAD);
        match server.answer(method, reading(params, &path)) {
            Ok(Ok(_)) => {}
            // The identifier was found in it; nothing defines it.
            Ok(Err(error)) if error["data"]["kind"] == "sym.not_found" => {}
            other => failures.push(format!("{method}: {other:?}")),
        }
        feed.write(MORE);
        server.shows(&path, &[HEAD, MORE].concat());
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

// `/dev/stdin`, `/dev/fd/0` and `/proc/self/fd/0` are `-`.

/// The other names of standard input; the last on Linux only, as other
/// systems have no `/proc`.
fn names_of_stdin() -> &'static [&'static str] {
    const NAMES: [&str; 3] = ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0"];
    if cfg!(target_os = "linux") {
        &NAMES
    } else {
        &NAMES[..2]
    }
}

#[test]
fn the_other_names_of_standard_input_open_dash() {
    for name in names_of_stdin() {
        for method in ["doc.open", "nav.goto"] {
            let place = Place::new();
            let mut server = Server::start(&place);
            server.write_stdin(HEAD);
            let opened = server.result(method, json!({ "path": name }));
            assert_eq!(opened["path"], "-", "{method} {name}: {opened}");
            server.shows("-", HEAD);
            // One document and one reader, by whichever name.
            server.write_stdin(MORE);
            server.shows("-", &[HEAD, MORE].concat());
            assert_eq!(server.open("-")["path"], "-");
            assert_eq!(server.open(name)["path"], "-");
            assert_eq!(server.open_paths(), ["-"], "{name}");
        }
    }
}

#[test]
fn the_other_names_of_standard_input_are_dash_to_the_other_commands() {
    for name in names_of_stdin() {
        let place = Place::new();
        let mut server = Server::start(&place);
        server.write_stdin(HEAD);
        let error = server.error("doc.text", json!({ "path": name }));
        assert_error(&error, 1001, "doc.not_open");
        let error = server.error("bookmark.set", json!({"name": "a", "path": name}));
        assert_error(&error, 1003, "doc.not_a_file");
        server.open("-");
        server.shows("-", HEAD);
        assert_eq!(server.text(name), HEAD, "{name}");
        let info = server.info(name);
        assert_eq!(info["path"], "-", "{name}: {info}");
        assert_eq!(info["complete"], false, "{name}: {info}");
        let reloaded = server.result("doc.reload", json!({ "path": name }));
        assert_eq!(reloaded["path"], "-", "{name}: {reloaded}");
        server.result("doc.close", json!({ "path": name }));
        assert!(server.open_paths().is_empty(), "{name}");
    }
}

// The end of the session.

#[test]
fn session_close_ends_the_server_whatever_the_writers_do() {
    let place = Place::new();
    let (from, _feed) = place.feed("from");
    let unwritten = place.pipe("p");
    let mut server = Server::start_after(&place, &substitution(7, &from));
    server.open(FD);
    server.open(&unwritten);
    server.result("session.close", json!({}));
    assert_eq!(server.exit(), Some(0));
}
