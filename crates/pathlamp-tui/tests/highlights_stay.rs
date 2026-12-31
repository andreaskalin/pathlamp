//! The hits of an accepted search stay highlighted while more of standard
//! input or of a pipe arrives, and when the parsed document of a large
//! file takes the place of its text; after the reload of a file that
//! changed they are gone, as before (release 5,
//! highlights-stay-when-a-stream-grows).
//!
//! The reloads that the reader thread and the watcher ask for are posted by
//! the test.

#![cfg(unix)]

#[allow(dead_code)]
#[path = "search_held_common/gate.rs"]
mod gate;
mod large_file_common;

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gate::{Hold, WAIT};
use large_file_common::{WIDE, held, markdown, project, release};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

const LIMIT: Duration = Duration::from_secs(30);

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewer(path: &str) -> EventLoop {
    viewer_on(path, Session::with_extensions(&[pathlamp_tui::register]))
}

fn viewer_on(path: &str, mut session: Session) -> EventLoop {
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.session_mut().set_change_poster(|_| {});
    view.open(path, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params: params.clone(),
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method} {params}: {e:?}"));
        }
    }
}

fn keys(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys, "wait": true }));
}

/// [`marked`] once the search worker, which wakes the loop when it has
/// looked through what the screen shows, has marked something.
fn marked_when_found(view: &mut EventLoop, size: Size) -> Vec<String> {
    let give_up = Instant::now() + LIMIT;
    loop {
        let found = marked(view, size);
        if !found.is_empty() || Instant::now() >= give_up {
            return found;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The document rows that have a highlighted cell, from the top, each with
/// its highlighted cells in brackets.
fn marked(view: &mut EventLoop, size: Size) -> Vec<String> {
    let screen = ok(view, "view.render", json!({}));
    let text: Vec<String> = serde_json::from_value(screen["lines"].clone()).unwrap();
    let mut marked = Vec::new();
    for y in 1..size.height - 1 {
        let mut row = String::new();
        let mut open = false;
        for (x, c) in (0..).zip(text[usize::from(y)].chars()) {
            let style = view.front_end().style_at(x, y).unwrap();
            if style.reverse != open {
                row.push(if open { ']' } else { '[' });
                open = style.reverse;
            }
            row.push(c);
        }
        if open {
            row.push(']');
        }
        if row.contains('[') {
            marked.push(row.trim_end().to_owned());
        }
    }
    marked
}

fn line(view: &mut EventLoop) -> u64 {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    location["pos"]["line"].as_u64().unwrap()
}

/// Turns the loop, asking for what has arrived on `name`, until the
/// document has `lines` lines.
fn arrived(view: &mut EventLoop, name: &str, lines: u64) {
    let give_up = Instant::now() + LIMIT;
    while (ok(view, "doc.text", json!({}))["text"].as_str())
        .is_none_or(|text| (text.lines().count() as u64) < lines)
    {
        assert!(Instant::now() < give_up, "no {lines} lines of {name}");
        std::thread::sleep(Duration::from_millis(10));
        ok(view, "doc.reload", json!({ "path": name }));
    }
}

fn mkfifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
}

/// A viewer on a pipe that has given `text`, its writer and its path.
fn piped(text: &str) -> (EventLoop, fs::File, String, tempfile::TempDir) {
    piped_in(Session::with_extensions(&[pathlamp_tui::register]), text)
}

/// [`piped`] in `session`.
fn piped_in(session: Session, text: &str) -> (EventLoop, fs::File, String, tempfile::TempDir) {
    let temp = tempfile::Builder::new().prefix("pl-hs-").tempdir().unwrap();
    let dir: PathBuf = fs::canonicalize(temp.path()).unwrap();
    let pipe = dir.join("log");
    mkfifo(&pipe);
    let mut writer = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&pipe)
        .unwrap();
    let name = pipe.to_str().unwrap().to_owned();
    let mut view = viewer_on(&name, session);
    writer.write_all(text.as_bytes()).unwrap();
    arrived(&mut view, &name, text.lines().count() as u64);
    (view, writer, name, temp)
}

#[test]
fn hits_stay_highlighted_when_a_pipe_grows_and_the_new_ones_are_too() {
    let (mut view, mut writer, pipe, _temp) = piped("one err\nfine\n");
    keys(&mut view, "/ e r r enter");
    assert_eq!(marked(&mut view, SIZE), ["one [err]"]);
    for (text, lines) in [("two err\n", 3), ("fine\nthree err\n", 5)] {
        writer.write_all(text.as_bytes()).unwrap();
        arrived(&mut view, &pipe, lines);
    }
    assert_eq!(
        marked(&mut view, SIZE),
        ["one [err]", "two [err]", "three [err]"]
    );
}

/// The search worker is late with the matches of the new text, as it is
/// with a slow pattern that can match across lines: those of the text
/// before, which is still where it was, stay until it has them.
#[test]
fn the_marks_stay_while_those_of_a_grown_text_are_looked_for() {
    let hold = Hold::default();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.hold_search(hold.0.hook());
    session.set_search_wait(Some(WAIT));
    let (mut view, mut writer, pipe, _temp) = piped_in(session, "one err\n");
    keys(&mut view, "/ e r r enter");
    assert_eq!(marked_when_found(&mut view, SIZE), ["one [err]"]);
    hold.0.close();
    writer.write_all(b"two err\n").unwrap();
    arrived(&mut view, &pipe, 2);
    // Twice: the first turn must not forget what the second goes by.
    for _ in 0..2 {
        assert_eq!(marked(&mut view, SIZE), ["one [err]"]);
    }
    hold.0.open();
    let give_up = Instant::now() + LIMIT;
    while marked(&mut view, SIZE) != ["one [err]", "two [err]"] {
        assert!(Instant::now() < give_up, "the new hit was never marked");
        std::thread::sleep(Duration::from_millis(10));
    }
    hold.0.check();
}

#[test]
fn the_next_hit_after_the_pipe_has_grown_is_the_one_after_the_reader() {
    let (mut view, mut writer, pipe, _temp) = piped("err\nerr\nfine\n");
    keys(&mut view, "/ e r r enter");
    assert_eq!(line(&mut view), 1);
    writer.write_all(b"err\n").unwrap();
    arrived(&mut view, &pipe, 4);
    keys(&mut view, "n");
    assert_eq!(line(&mut view), 2);
    keys(&mut view, "n");
    assert_eq!(line(&mut view), 4, "the one that has arrived");
    assert_eq!(marked(&mut view, SIZE), ["[err]", "[err]", "[err]"]);
}

#[test]
fn highlights_that_were_ended_stay_ended_when_the_pipe_grows() {
    let (mut view, mut writer, pipe, _temp) = piped("one err\n");
    keys(&mut view, "/ e r r enter");
    keys(&mut view, "esc");
    assert_eq!(marked(&mut view, SIZE), [""; 0], "esc ends them today");
    writer.write_all(b"two err\n").unwrap();
    arrived(&mut view, &pipe, 2);
    assert_eq!(marked(&mut view, SIZE), [""; 0]);
}

#[test]
fn hits_stay_highlighted_when_standard_input_grows() {
    const CHILD: &str = "PATHLAMP_TEST_GROWING_STDIN";
    const NAME: &str = "hits_stay_highlighted_when_standard_input_grows";
    const SEARCHED: &str = "searched";
    if std::env::var_os(CHILD).is_some() {
        let mut view = viewer("-");
        arrived(&mut view, "-", 1);
        keys(&mut view, "/ e r r enter");
        assert_eq!(marked(&mut view, SIZE), ["one [err]"]);
        println!("\n{SEARCHED}");
        arrived(&mut view, "-", 2);
        assert_eq!(marked(&mut view, SIZE), ["one [err]", "two [err]"]);
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"one err\n").unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut said = String::new();
    // The child ends on every failure, by its own limit at the latest, and
    // its output with it.
    while out.read_line(&mut said).unwrap() > 0 {
        if said.ends_with(&format!("\n{SEARCHED}\n")) {
            input.write_all(b"two err\n").unwrap();
        }
    }
    let status = child.wait().unwrap();
    let mut err = child.stderr.take().unwrap();
    err.read_to_string(&mut said).unwrap();
    assert!(status.success() && said.contains("1 passed"), "{said}");
}

#[test]
fn a_large_file_searched_while_it_is_read_stays_highlighted_once_parsed() {
    let (_tmp, path) = project("big.md", &markdown());
    let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
    keys(&mut view, "/ W o r d s enter");
    let before = marked_when_found(&mut view, WIDE);
    assert!(
        before.iter().any(|row| row.contains("[Words]")),
        "{before:#?}"
    );
    let revision = ok(&mut view, "doc.info", json!({}))["revision"].clone();
    release(&mut view, &held);
    assert_ne!(ok(&mut view, "doc.info", json!({}))["revision"], revision);
    let after = marked_when_found(&mut view, WIDE);
    assert!(
        after.iter().any(|row| row.contains("[Words]")),
        "{after:#?}"
    );
}

#[test]
fn the_reload_of_a_file_that_changed_ends_the_highlights() {
    let temp = tempfile::Builder::new().prefix("pl-hs-").tempdir().unwrap();
    let file = fs::canonicalize(temp.path()).unwrap().join("log.txt");
    fs::write(&file, "one err\n").unwrap();
    let name = file.to_str().unwrap();
    let mut view = viewer(name);
    keys(&mut view, "/ e r r enter");
    assert_eq!(marked(&mut view, SIZE), ["one [err]"]);
    fs::write(&file, "one err\ntwo err\n").unwrap();
    ok(&mut view, "doc.reload", json!({ "path": name }));
    assert_eq!(marked(&mut view, SIZE), [""; 0]);
}
